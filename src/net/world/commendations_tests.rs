//! Each machine earns its own Commendations: the Host's word of the Round and the Elites reaches a
//! client, which logs and pays its own Player.

use bevy::ecs::system::RunSystemOnce;

use super::tests::Run;
use super::*;
use crate::run::gauntlet::arc::{RunArc, clear_boss_rounds, infer_win, win_round};
use crate::run::gauntlet::commendations::{CommendationEarned, RunCommendations, RunLog, earn_commendations, log_run};
use crate::run::gauntlet::heat::RunHeat;
use crate::run::gauntlet::progress::GauntletFile;
use crate::run::gauntlet::{ActiveRanks, ChosenKit, HeldBoons, PickRound, RoundVariety, UnlockAll, pay_scrip};
use crate::run::mode::Mode;
use crate::state::RunType;
use crate::storage::map_file::MapHash;
use crate::storage::records::{MapKey, RecordsFile, RecordsPlugin, RunMap, RunWon, SaveRecord};
use crate::storage::save::{self, tests::TempDir};
use crate::storage::settings::{SaveDir, Settings};
use crate::ui::menu::GameOverLines;

fn gauntlet(app: &mut App) {
    app.insert_resource(RunType::Coop)
        .insert_resource(Round::in_progress(3))
        .init_resource::<HeldPacts>()
        .init_resource::<RunLog>()
        .init_resource::<RunCommendations>()
        .init_resource::<GauntletFile>()
        .init_resource::<RunArc>()
        .init_resource::<RunWon>()
        .init_resource::<ActiveRanks>()
        .init_resource::<UnlockAll>()
        .init_resource::<RunElitesKilled>()
        .init_resource::<crate::storage::records::RunTainted>()
        .init_resource::<RunMap>()
        .add_message::<CommendationEarned>()
        .add_message::<crate::audio::PlayCue>()
        .add_systems(Update, give_boons)
        .add_systems(
            Update,
            (
                clear_boss_rounds.in_set(HostSimulation),
                infer_win.run_if(in_state(Authority::Client)),
                (log_run, earn_commendations).chain(),
            )
                .chain(),
        );
}

/// Every Player holds Boons, as Gauntlet gives them.
fn give_boons(mut commands: Commands, players: Query<Entity, (With<Player>, Without<HeldBoons>)>) {
    for player in &players {
        commands.entity(player).insert(HeldBoons::default());
    }
}

fn earned(run: &mut Run, on: usize) -> Vec<String> {
    run.world(on).resource::<GauntletFile>().commendations.clone()
}

#[test]
fn a_client_earns_the_win_commendations_on_its_own_machine() {
    let mut run = Run::with(1, &gauntlet);
    run.world(0).insert_resource(Round::in_progress(win_round()));
    run.step(10);
    run.world(0).write_message(RoundEnded);
    run.world(0).resource_mut::<Round>().phase = RoundPhase::Intermission(INTERMISSION_SECS);
    run.step(20);
    for on in 0..2 {
        assert!(run.world(on).resource::<RunArc>().won, "game {on} has not won");
        let got = earned(&mut run, on);
        assert!(got.iter().any(|id| id == "win"), "game {on}: {got:?}");
        assert!(got.iter().any(|id| id == "win_no_pact"), "game {on}: {got:?}");
    }
}

#[test]
fn a_client_earns_elites_100_from_the_hosts_count_and_the_host_does_not() {
    let mut run = Run::with(1, &gauntlet);
    run.step(10);
    run.world(0).resource_mut::<RunElitesKilled>().0 = 100;
    run.step(20);
    assert_eq!(earned(&mut run, 1), ["elites_100"]);
    assert!(earned(&mut run, 0).is_empty(), "the Host's own Run counted none");
}

#[test]
fn a_client_banks_the_same_act_scrip_as_the_host_for_a_cleared_boss_round() {
    let mut run = Run::with(1, &gauntlet);
    run.world(0).insert_resource(Round::in_progress(10));
    run.step(10);
    run.world(0).write_message(RoundEnded);
    run.world(0).resource_mut::<Round>().phase = RoundPhase::Intermission(INTERMISSION_SECS);
    run.step(20);
    let host = run.world(0).resource::<RunArc>().act_scrip;
    assert!(host > 0);
    assert_eq!(run.world(1).resource::<RunArc>().act_scrip, host);
}

/// On a Custom Map each machine writes its own Run Record under the Map's key, and neither is paid.
#[test]
fn on_a_custom_map_each_machine_records_the_run_and_neither_pays_scrip() {
    let dirs = [TempDir::new("coop-custom-host"), TempDir::new("coop-custom-client")];
    let mut run = Run::with(1, &|app| {
        gauntlet(app);
        app.add_plugins(RecordsPlugin)
            .insert_resource(Mode::Gauntlet)
            .init_resource::<Settings>()
            .insert_resource(SaveDir(None))
            .init_resource::<RoundVariety>()
            .add_message::<PickRound>()
            .init_resource::<RunHeat>()
            .init_resource::<ChosenKit>()
            .init_resource::<GameOverLines>();
    });
    let custom = RunMap {
        key: MapKey { id: uuid::Uuid::from_u128(621), creator: "Ana".into() },
        name: "Fort".into(),
        hash: Some(MapHash::of_bytes(b"fort")),
        shipped: false,
    };
    // Each machine has built its own from the same Map File, and saves into its own directory.
    for (on, dir) in dirs.iter().enumerate() {
        run.world(on).insert_resource(custom.clone());
        run.world(on).insert_resource(SaveDir(Some(dir.0.clone())));
    }
    run.world(0).insert_resource(Round::in_progress(win_round()));
    run.step(10);
    run.world(0).write_message(RoundEnded);
    run.world(0).resource_mut::<Round>().phase = RoundPhase::Intermission(INTERMISSION_SECS);
    run.step(20);
    // The Run ends for each Player: its Record is saved and its Scrip paid. This harness has no
    // other state to leave Playing for, so each machine is asked directly.
    for on in 0..2 {
        assert!(run.world(on).resource::<RunArc>().won, "game {on} has not won");
        run.world(on).write_message(SaveRecord);
    }
    run.step(5);
    for on in 0..2 {
        run.world(on).run_system_once(pay_scrip).unwrap();
    }
    for (on, dir) in dirs.iter().enumerate() {
        let saved = save::load::<RecordsFile>(&dir.0);
        assert_eq!(saved.lifetime.runs, 1, "game {on}");
        let board: Vec<_> = saved.records.board(&custom.key, Mode::Gauntlet, 2).collect();
        assert_eq!(board.len(), 1, "game {on}");
        assert_eq!((board[0].map_name.as_str(), board[0].hash, board[0].won), ("Fort", custom.hash, true), "game {on}");
        let progress = run.world(on).resource::<GauntletFile>();
        assert_eq!((progress.scrip, progress.has_won, progress.elites_killed), (0, false, 0), "game {on}");
        assert!(progress.commendations.is_empty(), "game {on}");
        let lines = &run.world(on).resource::<GameOverLines>().0;
        assert!(lines.iter().any(|line| line == "Custom Map: no Scrip"), "game {on}: {lines:?}");
    }
}
