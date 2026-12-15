//! Map Scripts in Co-op (ADR 0013): only the Host runs them, and what they do reaches every
//! client through what the Host already sends.

use super::tests::Run;
use super::*;
use crate::economy::points::PointsPlugin;
use crate::maps::library::tests::{fork_of_the_greybox, pick};
use crate::maps::script::tests::BOUNTY;
use crate::maps::script::{MapScriptPlugin, MapScripts};
use crate::run::round::{Round, RoundStarted};
use crate::storage::map_file::load;
use crate::storage::map_file::model::AssetKind;
use crate::storage::save::tests::TempDir;

fn balance_on(run: &mut Run, on: usize, seat: u8) -> u64 {
    let player = run.player(on, seat);
    run.world(on).get::<Points>(player).unwrap().balance
}

#[test]
fn a_bounty_round_on_a_scripted_map_pays_every_player_on_every_game() {
    let temp = TempDir::new("coop-script");
    let mut map = fork_of_the_greybox("Tester", "Bounty");
    let dir = load::player_map_dir(&temp.0, map.id);
    map.assets.push(load::store_asset(&dir, AssetKind::Script, "lua", BOUNTY.as_bytes()).unwrap());
    let map = pick(&temp.0, &map);

    let mut run = Run::on(map, 2, &|app| {
        app.add_plugins((PointsPlugin, MapScriptPlugin)).insert_resource(Round::in_progress(1));
    });
    assert!(run.world(0).non_send::<MapScripts>().0.is_some(), "the Host runs the Map's Scripts");
    for on in 1..3 {
        assert!(run.world(on).non_send::<MapScripts>().0.is_none(), "client {on} never loads them");
    }
    for seat in 0..3 {
        run.give_points(seat, 0);
    }
    run.step(30);

    run.world(0).resource_mut::<Round>().number = 5;
    run.world(0).write_message(RoundStarted);
    run.step(30);
    for seat in 0..3 {
        assert_eq!(run.balance(seat), 500, "the Host paid seat {seat}");
    }
    for on in 1..3 {
        for seat in 0..3 {
            assert_eq!(balance_on(&mut run, on, seat), 500, "game {on} sees seat {seat}'s bounty");
        }
    }
}

#[test]
fn every_game_is_told_when_the_scripts_stop() {
    use crate::maps::script::{ScriptStop, StopReason};
    let temp = TempDir::new("coop-script-stop");
    let mut map = fork_of_the_greybox("Tester", "Stops");
    let dir = load::player_map_dir(&temp.0, map.id);
    let source = "game.on('round_started', function() error('boom') end)";
    map.assets.push(load::store_asset(&dir, AssetKind::Script, "lua", source.as_bytes()).unwrap());
    let map = pick(&temp.0, &map);
    let mut run = Run::on(map, 2, &|app| {
        app.add_plugins((PointsPlugin, MapScriptPlugin)).insert_resource(Round::in_progress(1));
    });
    run.step(30);
    for on in 0..3 {
        assert_eq!(run.world(on).resource::<ScriptStop>().0, None, "game {on}");
    }
    run.world(0).write_message(RoundStarted);
    run.step(60);
    for on in 0..3 {
        assert_eq!(run.world(on).resource::<ScriptStop>().0, Some(StopReason::Error), "game {on} is told");
    }
}

#[derive(Resource, Default)]
struct Seen {
    lines: Vec<String>,
    cues: Vec<crate::audio::cues::Cue>,
    assets: Vec<u16>,
}

fn note(
    mut lines: MessageReader<crate::maps::script::ScriptText>,
    mut cues: MessageReader<crate::audio::PlayCue>,
    mut assets: MessageReader<crate::maps::script::ScriptAssetSound>,
    mut seen: ResMut<Seen>,
) {
    seen.assets.extend(assets.read().map(|sound| sound.0));
    seen.lines.extend(lines.read().map(|line| line.0.clone()));
    seen.cues.extend(cues.read().map(|cue| cue.cue));
}

#[test]
fn a_scripts_text_and_sound_reach_every_player_and_a_zone_entered_event_fires_on_the_host() {
    use crate::audio::cues::Cue;
    use crate::maps::zone::{PlayerZone, ZoneId};
    let temp = TempDir::new("coop-script-fx");
    let mut map = fork_of_the_greybox("Tester", "Fx");
    let dir = load::player_map_dir(&temp.0, map.id);
    let source = "game.on('zone_entered', function(zone) game.show_text('Welcome to ' .. zone); game.play_sound('round_end') end)";
    map.assets.push(load::store_asset(&dir, AssetKind::Script, "lua", source.as_bytes()).unwrap());
    let map = pick(&temp.0, &map);
    let layout = map.layout();
    let (first, second) = (ZoneId(0), ZoneId(1));
    let name = layout.zones[1].name;

    let mut run = Run::on(map, 2, &|app| {
        app.add_plugins((PointsPlugin, MapScriptPlugin)).insert_resource(Round::in_progress(1)).init_resource::<Seen>().add_systems(Update, note);
    });
    let host = run.player(0, 0);
    run.world(0).entity_mut(host).insert(PlayerZone(first));
    run.step(10);
    for on in 0..3 {
        assert!(run.world(on).resource::<Seen>().lines.is_empty(), "game {on}: the Zone a Player starts in isn't entered");
    }
    run.world(0).entity_mut(host).insert(PlayerZone(second));
    run.step(30);
    for on in 0..3 {
        let seen = run.world(on).resource::<Seen>();
        assert_eq!(seen.lines, vec![format!("Welcome to {name}")], "game {on} reads the line");
        assert_eq!(seen.cues, vec![Cue::RoundEnd], "game {on} hears the sound");
    }
}

#[test]
fn a_scripts_own_map_sound_plays_on_every_game_and_a_hash_the_map_lacks_plays_nowhere() {
    let temp = TempDir::new("coop-script-asset-sound");
    let mut map = fork_of_the_greybox("Tester", "Sounds");
    let dir = load::player_map_dir(&temp.0, map.id);
    let first = load::store_asset(&dir, AssetKind::Sound, "ogg", b"OggS first").unwrap();
    let second = load::store_asset(&dir, AssetKind::Sound, "ogg", b"OggS second").unwrap();
    let source = format!(
        "game.on('round_started', function(round) if round == 1 then game.play_sound('{}') elseif round == 2 then game.play_sound('{}') else game.play_sound('deadbeefdeadbeef') end end)",
        second.hash, &first.hash[..12]
    );
    map.assets.push(first);
    map.assets.push(second);
    map.assets.push(load::store_asset(&dir, AssetKind::Script, "lua", source.as_bytes()).unwrap());
    let map = pick(&temp.0, &map);
    let mut run = Run::on(map, 2, &|app| {
        app.add_plugins((PointsPlugin, MapScriptPlugin)).insert_resource(Round::in_progress(1)).init_resource::<Seen>().add_systems(Update, note);
    });
    for round in 1..=3 {
        run.world(0).resource_mut::<Round>().number = round;
        run.world(0).write_message(RoundStarted);
        run.step(30);
    }
    for on in 0..3 {
        // The sounds are the Map's, in the order its assets list them: the second, then the first
        // (by the start of its hash), then nothing for a hash it doesn't hold.
        assert_eq!(run.world(on).resource::<Seen>().assets, vec![1, 0], "game {on}");
    }
}

#[test]
fn a_scripts_door_price_and_off_switch_reach_every_game_and_the_host_judges_the_buy() {
    use crate::economy::buy::{Buyable, Refused};
    use crate::maps::door::Door;
    use crate::net::world::{NetId, NetIds};
    let temp = TempDir::new("coop-script-door");
    let mut map = fork_of_the_greybox("Tester", "Doors");
    let dir = load::player_map_dir(&temp.0, map.id);
    // Round 1 makes the first bought Door joining two named Zones cost 123; round 2 switches it
    // off, round 3 on again.
    let layout = pick(&temp.0, &map).layout();
    let named = |door: &Door| door.route().map(|(a, b)| (layout.zones[usize::from(a.0)].name, layout.zones[usize::from(b.0)].name));
    let mut probe = Run::on(pick(&temp.0, &map), 1, &|_| {});
    let target = probe.find::<Door>(0, |door| door.price.is_some() && door.route().is_some());
    let (a, b) = named(probe.world(0).get::<Door>(target).unwrap()).unwrap();
    drop(probe);
    let source = format!(
        "game.on('round_started', function(round) if round == 1 then game.set_door_price({a:?}, {b:?}, 123) elseif round == 2 then game.set_door_enabled({b:?}, {a:?}, false) else game.set_door_enabled({a:?}, {b:?}, true) end end)"
    );
    map.assets.push(load::store_asset(&dir, AssetKind::Script, "lua", source.as_bytes()).unwrap());
    let map = pick(&temp.0, &map);
    let mut run = Run::on(map, 2, &|app| {
        app.add_plugins((PointsPlugin, MapScriptPlugin)).insert_resource(Round::in_progress(1));
    });
    let door = run.find::<Door>(0, |door| door.price.is_some() && door.route().is_some());
    let id = *run.world(0).get::<NetId>(door).unwrap();
    for on in 0..3 {
        run.give_points(on as u8, 100_000);
    }

    let price_everywhere = |run: &mut Run, price: u64, refused: bool, what: &str| {
        for on in 0..3 {
            let door = run.world(on).resource::<NetIds>().entity(id.0).expect("every game names the Door alike");
            assert_eq!(run.world(on).get::<Door>(door).unwrap().price, Some(price), "{what}: game {on}'s Door");
            assert_eq!(run.world(on).get::<Buyable>(door).unwrap().price, Some(price), "{what}: game {on}'s Prompt");
            assert_eq!(run.world(on).get::<Refused>(door).is_some(), refused, "{what}: game {on}'s buzzer");
        }
    };
    run.world(0).resource_mut::<Round>().number = 1;
    run.world(0).write_message(RoundStarted);
    run.step(30);
    price_everywhere(&mut run, 123, false, "priced");

    run.world(0).resource_mut::<Round>().number = 2;
    run.world(0).write_message(RoundStarted);
    run.step(30);
    price_everywhere(&mut run, 123, true, "switched off");
    let before = run.balance(1);
    let on_client = door_on(&mut run, 1, id.0);
    run.use_buyable(1, on_client, false);
    run.step(30);
    assert_eq!(run.balance(1), before, "a Door that is off charges nothing");
    for on in 0..3 {
        let door = run.world(on).resource::<NetIds>().entity(id.0).unwrap();
        assert!(!run.world(on).get::<Door>(door).unwrap().open, "game {on}: the Door stays shut while off");
    }

    run.world(0).resource_mut::<Round>().number = 3;
    run.world(0).write_message(RoundStarted);
    run.step(30);
    price_everywhere(&mut run, 123, false, "switched on");
    let before = run.balance(1);
    let on_client = door_on(&mut run, 1, id.0);
    run.use_buyable(1, on_client, false);
    run.step(30);
    assert_eq!(run.balance(1), before - 123, "the Host charged the client the Script's price");
    for on in 0..3 {
        let door = run.world(on).resource::<NetIds>().entity(id.0).unwrap();
        assert!(run.world(on).get::<Door>(door).unwrap().open, "game {on}: the Door opened");
    }
}

fn door_on(run: &mut Run, on: usize, id: u16) -> Entity {
    run.world(on).resource::<crate::net::world::NetIds>().entity(id).unwrap()
}
