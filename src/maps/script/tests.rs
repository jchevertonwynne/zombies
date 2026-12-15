use bevy::prelude::*;
use bevy::state::app::StatesPlugin;

use super::vm::{FUEL_PER_RUN, MAX_AWARD, MAX_EFFECTS, MAX_SCRIPT_BYTES, MAX_SPAWN};
use super::*;
use crate::authority::{Authority, AuthorityPlugin};
use crate::economy::points::{Points, PointsPlugin};
use crate::maps::library::tests::{fork_of_the_greybox, pick};
use crate::state::Pause;
use crate::storage::map_file::load::{self, MapSource};
use crate::storage::save::tests::TempDir;

/// The mechanic these tests play: a Bounty Round, every fifth, pays every Player 500 Points.
pub(crate) const BOUNTY: &str = r#"
-- Bounty Rounds: every fifth Round pays each Player 500 Points.
game.on("round_started", function(round)
  if round % 5 == 0 then
    game.award_points(500)
  end
end)
"#;

fn host(source: &str) -> ScriptHost {
    ScriptHost::load([("test", source.as_bytes())]).unwrap()
}

fn round(round: u32) -> ScriptEvent {
    ScriptEvent::RoundStarted { round }
}

#[test]
fn a_bounty_round_pays_every_fifth_round_and_no_other() {
    let mut scripts = host(BOUNTY);
    for n in 1..=11 {
        let effects = scripts.fire(round(n)).unwrap();
        let expected = if n % 5 == 0 { vec![ScriptEffect::AwardPoints(500)] } else { vec![] };
        assert_eq!(effects, expected, "Round {n}");
    }
}

#[test]
fn the_same_events_give_the_same_effects_every_time() {
    let source = r#"
        local count = 0
        game.on("round_started", function(round)
          count = count + round
          if count % 3 == 0 then game.award_points(count) end
        end)
    "#;
    let play = || {
        let mut scripts = host(source);
        (1..=30).map(|n| scripts.fire(round(n)).unwrap()).collect::<Vec<_>>()
    };
    let first = play();
    assert!(first.iter().any(|effects| !effects.is_empty()));
    assert_eq!(first, play());
}

#[test]
fn scripts_run_in_order_and_share_one_sandbox() {
    let first = b"shared = 7".as_slice();
    let second = b"game.on('round_started', function() game.award_points(shared) end)".as_slice();
    let mut scripts = ScriptHost::load([("first", first), ("second", second)]).unwrap();
    assert_eq!(scripts.fire(round(1)).unwrap(), vec![ScriptEffect::AwardPoints(7)]);
}

#[test]
fn a_script_reaches_nothing_outside_its_sandbox() {
    // Each of these would let a Script touch the machine, load other code, or differ from one run
    // to the next.
    for name in ["io", "os", "require", "load", "loadfile", "dofile", "loadstring", "print", "collectgarbage", "debug", "package"] {
        let source = format!("assert({name} == nil, '{name} is reachable')");
        assert!(ScriptHost::load([("probe", source.as_bytes())]).is_ok(), "{name}");
    }
    for name in ["random", "randomseed"] {
        let source = format!("assert(math.{name} == nil, 'math.{name} is reachable')");
        assert!(ScriptHost::load([("probe", source.as_bytes())]).is_ok(), "math.{name}");
    }
    // The prelude's insides are locals no Script can name.
    host("assert(award == nil and handlers == nil and events == nil)");
    // What it does have still works.
    host("assert(string.upper('a') == 'A' and math.floor(2.5) == 2 and type(table.unpack) == 'function')");
}

#[test]
fn a_probe_that_finds_something_fails() {
    assert!(matches!(ScriptHost::load([("probe", b"assert(game == nil)".as_slice())]), Err(ScriptError::Runtime(_))));
}

#[test]
fn a_script_that_never_ends_is_stopped_and_stays_stopped() {
    let mut scripts = host("game.on('round_started', function() while true do end end)");
    assert_eq!(scripts.fire(round(1)), Err(ScriptError::TooLong));
    assert!(scripts.is_broken());
    assert_eq!(scripts.fire(round(2)), Err(ScriptError::Broken));
    // Its top level too.
    assert_eq!(ScriptHost::load([("loop", b"while true do end".as_slice())]).unwrap_err(), ScriptError::TooLong);
}

#[test]
fn a_long_but_finite_event_is_allowed() {
    let mut scripts = host(&format!("game.on('round_started', function() local n = 0 for i = 1, {} do n = n + 1 end end)", FUEL_PER_RUN / 20));
    assert_eq!(scripts.fire(round(1)), Ok(vec![]));
}

#[test]
fn a_script_that_eats_memory_is_stopped() {
    let source = r#"
        local kept, chunk = {}, "0123456789abcdef"
        for i = 1, 6 do chunk = chunk .. chunk end
        game.on("round_started", function()
          for i = 1, 1000000000 do kept[i] = chunk .. i end
        end)
    "#;
    let mut scripts = host(source);
    assert_eq!(scripts.fire(round(1)), Err(ScriptError::OutOfMemory));
    assert!(scripts.is_broken());
}

#[test]
fn a_doubling_string_is_stopped_before_it_is_allocated() {
    // Sixty-four instructions would grow this by 2^64 without the check inside the VM.
    let mut scripts = host("game.on('round_started', function() local s = 'x' for i = 1, 64 do s = s .. s end end)");
    assert_eq!(scripts.fire(round(1)), Err(ScriptError::OutOfMemory));
    assert!(scripts.is_broken());
}

#[test]
fn one_concat_of_many_copies_is_stopped_too() {
    let source = r#"
        game.on("round_started", function()
          local s = "x"
          for i = 1, 20 do s = s .. s end -- 1 MiB, allowed
          for i = 1, 20 do local t = s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s .. s; s = t end
        end)
    "#;
    assert_eq!(host(source).fire(round(1)), Err(ScriptError::OutOfMemory));
}

#[test]
fn a_big_string_under_the_cap_is_fine() {
    let mut scripts = host("game.on('round_started', function() local s = 'x' for i = 1, 20 do s = s .. s end end)");
    assert_eq!(scripts.fire(round(1)), Ok(vec![]));
}

#[test]
fn the_new_events_are_heard_with_their_facts() {
    let source = r#"
        game.on("door_bought", function(price) game.award_points(price) end)
        game.on("power_on", function() game.open_all_doors() end)
        game.on("zombie_killed", function(headshot) if headshot then game.spawn_zombies(2) end end)
    "#;
    let mut scripts = host(source);
    assert_eq!(scripts.fire(ScriptEvent::DoorBought { price: 750 }), Ok(vec![ScriptEffect::AwardPoints(750)]));
    assert_eq!(scripts.fire(ScriptEvent::PowerOn), Ok(vec![ScriptEffect::OpenAllDoors]));
    assert_eq!(scripts.fire(ScriptEvent::ZombieKilled { headshot: false }), Ok(vec![]));
    assert_eq!(scripts.fire(ScriptEvent::ZombieKilled { headshot: true }), Ok(vec![ScriptEffect::SpawnZombies(2)]));
}

#[test]
fn a_spawn_is_a_whole_number_within_bounds() {
    for bad in ["0", "-1", "2.5", "nil", &(MAX_SPAWN + 1).to_string()] {
        let mut scripts = host(&format!("game.on('round_started', function() game.spawn_zombies({bad}) end)"));
        assert!(matches!(scripts.fire(round(1)), Err(ScriptError::Runtime(_))), "{bad}");
    }
    let mut scripts = host("game.on('round_started', function() game.spawn_zombies(3) game.switch_power_on() end)");
    assert_eq!(scripts.fire(round(1)), Ok(vec![ScriptEffect::SpawnZombies(3), ScriptEffect::SwitchPowerOn]));
}

#[test]
fn game_random_is_seeded_so_the_same_seed_gives_the_same_effects() {
    let source = "game.on('round_started', function() game.award_points(game.random(1000)) end)";
    let play = |seed: u64| {
        let mut scripts = ScriptHost::load_seeded([("test", source.as_bytes())], seed).unwrap();
        (1..=20).map(|n| scripts.fire(round(n)).unwrap()).collect::<Vec<_>>()
    };
    assert_eq!(play(7), play(7));
    assert_ne!(play(7), play(8));
    for effects in play(7) {
        assert!(matches!(effects[..], [ScriptEffect::AwardPoints(n)] if (1..=1000).contains(&n)));
    }
}

#[test]
fn game_random_gives_a_fraction_with_no_argument_and_refuses_a_bad_one() {
    let mut scripts = host("game.on('round_started', function() local r = game.random() if r >= 0 and r < 1 then game.award_points(1) end end)");
    assert_eq!(scripts.fire(round(1)).unwrap().len(), 1);
    for bad in ["0", "-3", "1.5", "'x'"] {
        let mut scripts = host(&format!("game.on('round_started', function() game.random({bad}) end)"));
        assert!(matches!(scripts.fire(round(1)), Err(ScriptError::Runtime(_))), "{bad}");
    }
    // math.random stays gone: only the seeded one exists.
    assert_eq!(host("game.on('round_started', function() if math.random == nil then game.award_points(1) end end)").fire(round(1)).unwrap().len(), 1);
}

#[test]
fn a_failing_event_asks_for_nothing_at_all() {
    let mut scripts = host("game.on('round_started', function() game.award_points(100) error('boom') end)");
    assert!(matches!(scripts.fire(round(1)), Err(ScriptError::Runtime(why)) if why.contains("boom")));
    assert_eq!(scripts.fire(round(2)), Err(ScriptError::Broken));
}

#[test]
fn an_award_is_a_whole_number_within_bounds() {
    for bad in ["0", "-5", "1.5", "'100'", "nil", &(MAX_AWARD + 1).to_string()] {
        let mut scripts = host(&format!("game.on('round_started', function() game.award_points({bad}) end)"));
        assert!(matches!(scripts.fire(round(1)), Err(ScriptError::Runtime(_))), "{bad}");
    }
    for good in ["1", "250.0", &MAX_AWARD.to_string()] {
        let mut scripts = host(&format!("game.on('round_started', function() game.award_points({good}) end)"));
        assert_eq!(scripts.fire(round(1)).unwrap().len(), 1, "{good}");
    }
}

#[test]
fn an_event_asks_for_a_bounded_number_of_effects() {
    let mut scripts = host(&format!("game.on('round_started', function() for i = 1, {} do game.award_points(1) end end)", MAX_EFFECTS));
    assert_eq!(scripts.fire(round(1)).unwrap().len(), MAX_EFFECTS);
    let mut scripts = host(&format!("game.on('round_started', function() for i = 1, {} do game.award_points(1) end end)", MAX_EFFECTS + 1));
    assert!(scripts.fire(round(1)).is_err());
}

#[test]
fn nothing_is_asked_for_before_the_run_begins() {
    assert!(matches!(ScriptHost::load([("eager", b"game.award_points(5)".as_slice())]), Err(ScriptError::Runtime(_))));
}

#[test]
fn listening_for_an_event_that_does_not_exist_fails_at_load() {
    let failed = ScriptHost::load([("typo", b"game.on('round_begun', function() end)".as_slice())]).unwrap_err();
    assert!(matches!(&failed, ScriptError::Runtime(why) if why.contains("round_begun")), "{failed}");
}

#[test]
fn a_script_is_checked_without_running_it() {
    assert_eq!(check_source("ok", b"while true do end"), Ok(()));
    assert!(matches!(check_source("bad", b"function ("), Err(ScriptError::Compile { .. })));
    assert_eq!(check_source("bin", b"\xff\xfe"), Err(ScriptError::NotText("bin".into())));
    let big = vec![b' '; MAX_SCRIPT_BYTES + 1];
    assert_eq!(check_source("big", &big), Err(ScriptError::TooBig("big".into())));
    // The parser's recursion limit stops deep nesting before it can overflow the stack.
    let deep = format!("x = {}1{}", "(".repeat(100_000), ")".repeat(100_000));
    assert!(check_source("deep", deep.as_bytes()).is_err());
}

#[test]
fn a_map_file_carries_its_scripts_as_assets_its_hash_covers() {
    let temp = TempDir::new("script-map-file");
    let mut map = fork_of_the_greybox("Tester", "Bounty");
    let script = load::store_asset(&temp.0, AssetKind::Script, "lua", BOUNTY.as_bytes()).unwrap();
    map.assets.push(script);
    let hash = load::store(&temp.0, &map).unwrap();
    let loaded = load::load_dir(&temp.0, MapSource::Player).unwrap();
    assert_eq!(loaded.hash, hash);
    let scripts = read_scripts(&loaded.dir, &loaded.map).unwrap();
    assert_eq!(scripts.len(), 1);
    assert_eq!(scripts[0].source, BOUNTY.as_bytes());

    // Another Script is another Map.
    let other = TempDir::new("script-map-file-other");
    let mut changed = fork_of_the_greybox("Tester", "Bounty");
    changed.id = map.id;
    changed.assets.push(load::store_asset(&other.0, AssetKind::Script, "lua", b"-- nothing").unwrap());
    assert_ne!(load::store(&other.0, &changed).unwrap(), hash);
}

#[test]
fn a_script_that_does_not_compile_makes_the_map_unplayable() {
    let temp = TempDir::new("script-broken-map");
    let mut map = fork_of_the_greybox("Tester", "Broken");
    let dir = load::player_map_dir(&temp.0, map.id);
    map.assets.push(load::store_asset(&dir, AssetKind::Script, "lua", b"game.on(").unwrap());
    load::store(&dir, &map).unwrap();
    let loaded = load::load_dir(&dir, MapSource::Player).unwrap();
    let why = crate::maps::map::custom::check(loaded).err().unwrap();
    assert!(why.iter().any(|why| why.contains("compile")), "{why:?}");
    assert!(crate::maps::validate::assets::vet(AssetKind::Script, b"game.on(").is_err());
    assert_eq!(crate::maps::validate::assets::vet(AssetKind::Script, BOUNTY.as_bytes()), Ok(None));
}

/// A Run on a Fork of the Greybox carrying `source` as its one Script, as `authority`, with
/// `players` Players on 0 Points. The folder is kept for as long as the Run.
fn run_on_scripted_map(name: &str, source: &str, authority: Authority, players: usize) -> (TempDir, App) {
    let temp = TempDir::new(name);
    let mut map = fork_of_the_greybox("Tester", name);
    let dir = load::player_map_dir(&temp.0, map.id);
    map.assets.push(load::store_asset(&dir, AssetKind::Script, "lua", source.as_bytes()).unwrap());
    let map_id = pick(&temp.0, &map);
    assert_eq!(map_id.layout().scripts.len(), 1);

    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin))
        .insert_state(authority)
        .insert_state(GameState::MainMenu)
        .add_sub_state::<Pause>()
        .add_message::<crate::enemies::zombie::ZombieHit>()
        .add_message::<crate::enemies::zombie::ZombieKilled>()
        .add_plugins((AuthorityPlugin, PointsPlugin, MapScriptPlugin))
        .insert_resource(map_id)
        .insert_resource(Round::in_progress(1));
    for _ in 0..players {
        app.world_mut().spawn((Player, Points::default()));
    }
    app.update();
    app.world_mut().resource_mut::<NextState<GameState>>().set(GameState::Playing);
    app.update();
    (temp, app)
}

fn begin_round(app: &mut App, number: u32) {
    app.world_mut().resource_mut::<Round>().number = number;
    app.world_mut().write_message(RoundStarted);
    app.update();
    app.update();
}

fn balances(app: &mut App) -> Vec<u64> {
    let world = app.world_mut();
    world.query_filtered::<&Points, With<Player>>().iter(world).map(|points| points.balance).collect()
}

#[test]
fn a_scripted_map_pays_a_bounty_round_to_every_player() {
    let (_temp, mut app) = run_on_scripted_map("script-run", BOUNTY, Authority::Host, 2);
    assert!(app.world().non_send::<MapScripts>().0.is_some(), "the Host started the Map's Scripts");
    begin_round(&mut app, 4);
    assert_eq!(balances(&mut app), vec![0, 0]);
    begin_round(&mut app, 5);
    assert_eq!(balances(&mut app), vec![500, 500]);
    begin_round(&mut app, 6);
    assert_eq!(balances(&mut app), vec![500, 500]);
}

#[test]
fn a_client_never_runs_the_maps_scripts() {
    let (_temp, mut app) = run_on_scripted_map("script-client", BOUNTY, Authority::Client, 1);
    assert!(app.world().non_send::<MapScripts>().0.is_none(), "a client never loads them");
    begin_round(&mut app, 5);
    assert_eq!(balances(&mut app), vec![0]);
}

#[test]
fn a_script_that_fails_in_a_run_turns_off_and_the_run_goes_on() {
    let source = "game.on('round_started', function(round) if round == 2 then error('no') end game.award_points(10) end)";
    let (_temp, mut app) = run_on_scripted_map("script-fails", source, Authority::Host, 1);
    begin_round(&mut app, 1);
    assert_eq!(balances(&mut app), vec![10]);
    assert_eq!(app.world().resource::<ScriptStop>().0, None);
    begin_round(&mut app, 2);
    assert!(app.world().non_send::<MapScripts>().0.is_none());
    assert_eq!(app.world().resource::<ScriptStop>().0, Some(StopReason::Error), "the Players are told why");
    begin_round(&mut app, 3);
    assert_eq!(balances(&mut app), vec![10]);
}

#[test]
fn a_scripted_map_hears_power_and_kills_and_pays_for_them() {
    let source = r#"
        game.on("power_on", function() game.award_points(100) end)
        game.on("zombie_killed", function(headshot) game.award_points(headshot and 20 or 10) end)
    "#;
    let (_temp, mut app) = run_on_scripted_map("script-events", source, Authority::Host, 1);
    app.insert_resource(crate::maps::power::Power::default());
    app.update();
    assert_eq!(balances(&mut app), vec![0]);
    let zombie = app.world_mut().spawn_empty().id();
    let kill = |headshot| crate::enemies::zombie::ZombieKilled {
        player: None,
        pay: crate::enemies::zombie::Pay::Unpaid,
        headshot,
        zone: crate::enemies::zombie::HitZone::Torso,
        attack: crate::enemies::zombie::Attack::Bullet,
        at: Vec3::ZERO,
        surge: false,
        zombie,
    };
    app.world_mut().write_message(kill(true));
    app.world_mut().write_message(kill(false));
    app.update();
    app.update();
    assert_eq!(balances(&mut app), vec![30]);
    app.world_mut().resource_mut::<crate::maps::power::Power>().switch_on();
    app.update();
    app.update();
    assert_eq!(balances(&mut app), vec![130]);
}

#[test]
fn a_script_that_fails_to_load_tells_the_players_too() {
    let (_temp, app) = run_on_scripted_map("script-bad-load", "game.award_points(5)", Authority::Host, 1);
    assert_eq!(app.world().resource::<ScriptStop>().0, Some(StopReason::Error));
}

#[test]
fn zone_entered_and_buyable_used_reach_the_handlers_with_what_happened() {
    let source = r#"
        game.on("zone_entered", function(zone) if zone == "Yard" then game.award_points(5) end end)
        game.on("buyable_used", function(price) game.award_points(price + 1) end)
    "#;
    let mut scripts = host(source);
    assert_eq!(scripts.fire(ScriptEvent::ZoneEntered { zone: "Yard" }), Ok(vec![ScriptEffect::AwardPoints(5)]));
    assert_eq!(scripts.fire(ScriptEvent::ZoneEntered { zone: "Hall" }), Ok(vec![]));
    assert_eq!(scripts.fire(ScriptEvent::BuyableUsed { price: 99 }), Ok(vec![ScriptEffect::AwardPoints(100)]));
}

#[test]
fn show_text_and_play_sound_are_checked() {
    let mut scripts = host("game.on('round_started', function() game.show_text('Hello'); game.play_sound('round_end') end)");
    assert_eq!(scripts.fire(round(1)), Ok(vec![ScriptEffect::ShowText("Hello".into()), ScriptEffect::PlaySound("round_end")]));
    for bad in ["game.show_text('')", "game.show_text(5)", "game.show_text(string.rep)", "game.show_text('a\\nb')", "game.play_sound('nope')", "game.play_sound()"] {
        let source = format!("game.on('round_started', function() {bad} end)");
        assert!(host(&source).fire(round(1)).is_err(), "{bad}");
    }
    let long = format!("game.on('round_started', function() game.show_text('{}') end)", "x".repeat(vm::MAX_TEXT_CHARS + 1));
    assert!(host(&long).fire(round(1)).is_err());
}

#[test]
fn every_script_sound_is_a_cue_the_game_has() {
    for name in vm::SOUNDS {
        assert!(sound_cue(name).is_some(), "{name}");
    }
}

#[test]
fn door_and_map_sound_effects_are_checked() {
    let mut scripts = host(
        "game.on('round_started', function() game.set_door_price('Yard', 'Hall', 250); game.set_door_enabled('Yard', 'Hall', false); game.play_sound('DEADBEEF01') end)",
    );
    assert_eq!(
        scripts.fire(round(1)),
        Ok(vec![
            ScriptEffect::DoorPrice { a: "Yard".into(), b: "Hall".into(), price: 250 },
            ScriptEffect::DoorEnabled { a: "Yard".into(), b: "Hall".into(), on: false },
            ScriptEffect::PlayAsset("deadbeef01".into()),
        ])
    );
    for bad in [
        "game.set_door_price('Yard', 'Hall', -1)",
        "game.set_door_price('Yard', 'Hall', 100001)",
        "game.set_door_price('Yard', 'Hall', 1.5)",
        "game.set_door_price('Yard', 5, 10)",
        "game.set_door_price('', 'Hall', 10)",
        "game.set_door_price('Yard')",
        "game.set_door_enabled('Yard', 'Hall', 1)",
        "game.set_door_enabled('Yard', 'Hall')",
        "game.play_sound('dead')",
        "game.play_sound('not hex at all')",
    ] {
        let source = format!("game.on('round_started', function() {bad} end)");
        assert!(host(&source).fire(round(1)).is_err(), "{bad}");
    }
}
