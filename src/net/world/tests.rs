//! Two or three headless games on the real Map, joined by a `Hub`: a client uses things in the
//! world and the Host confirms, and every game shows the result.

use crate::maps::map::zones;
use super::*;
use crate::economy::buy::resolve_use;
use crate::maps::door::DoorPlugin;
use crate::weapons::gun_model::GunModels;
use crate::weapons::mystery_box::MysteryBoxPlugin;
use crate::net::link::Hub;
use crate::net::away::Rejoin;
use crate::net::play::{Held, install_client, install_host};
use crate::net::protocol::{BUILD, PROTOCOL, ToHost};
use crate::weapons::pack_a_punch::PackAPunchPlugin;
use crate::economy::power_up::PowerUpAssets;
use crate::maps::trap::TrapPlugin;
use crate::net::movement::machine_on;
use crate::maps::power::PowerPlugin;
use crate::weapons::wall_weapon::{WallWeapon, WallWeaponPlugin};

/// What a game has been told so far.
#[derive(Resource, Default)]
pub(super) struct Seen {
    pub(super) cant_afford: Vec<Entity>,
    pub(super) refused: u32,
    pub(super) bought: u32,
    pub(super) torn: u32,
    pub(super) rounds_started: u32,
    pub(super) round_ends: u32,
}

fn count(
    mut seen: ResMut<Seen>,
    mut cant_afford: MessageReader<CantAfford>,
    mut refused: MessageReader<BuyRefused>,
    mut bought: MessageReader<Purchased>,
    mut torn: MessageReader<PlankTorn>,
    mut started: MessageReader<RoundStarted>,
    mut ended: MessageReader<RoundEnded>,
) {
    seen.cant_afford.extend(cant_afford.read().map(|tried| tried.player));
    seen.refused += refused.read().count() as u32;
    seen.bought += bought.read().count() as u32;
    seen.torn += torn.read().count() as u32;
    seen.rounds_started += started.read().count() as u32;
    seen.round_ends += ended.read().count() as u32;
}

/// One game of the Run: the Map and all `seats` Players, the one in `local` the `LocalPlayer`, and
/// the machines these tests use.
fn game(map: crate::maps::map::MapId, local: u8, seats: u8, extra: &dyn Fn(&mut App), install: impl FnOnce(&mut App)) -> App {
    machine_on(map, local, seats, |app| {
        app.init_resource::<Seen>()
            .init_resource::<GunModels>()
            .init_resource::<crate::modifier::RunModifiers>()
            .init_resource::<PowerUpAssets>()
            .insert_resource(crate::maps::zone::ActiveZones(Default::default()))
            .add_plugins((DoorPlugin, PowerPlugin, MysteryBoxPlugin, PackAPunchPlugin, WallWeaponPlugin, TrapPlugin, crate::maps::shifting::ShiftingPlugin))
            .add_systems(Update, (resolve_use.in_set(HostSimulation), count))
            .add_systems(Update, give_perks);
        extra(app);
        install(app);
    })
}

/// What the Player in `seat` comes back by in these tests.
pub(super) fn token_of(seat: u8) -> u64 {
    1000 + u64::from(seat)
}

/// A Host and `clients` clients over a quick, clean network.
pub(super) struct Run {
    hub: Hub,
    apps: Vec<App>,
}

impl Run {
    pub(super) fn new(clients: u8) -> Self {
        Self::with(clients, &|_| {})
    }

    /// The same, with `extra` added to every game before it starts.
    pub(super) fn with(clients: u8, extra: &dyn Fn(&mut App)) -> Self {
        Self::on(crate::maps::map::MapId::Greybox, clients, extra)
    }

    /// The same on `map`.
    pub(super) fn on(map: crate::maps::map::MapId, clients: u8, extra: &dyn Fn(&mut App)) -> Self {
        let hub = Hub::new(1, 0.0);
        let seats = clients + 1;
        let host_link = hub.host();
        let links: Vec<_> = (0..clients).map(|_| hub.join()).collect();
        let remotes: Vec<(Peer, u8)> = links.iter().map(|link| (link.peer(), link.peer() as u8)).collect();
        let tokens: Vec<(u8, u64)> = remotes.iter().map(|&(_, seat)| (seat, token_of(seat))).collect();
        let mut apps = vec![game(map, 0, seats, extra, |app| {
            install_host(app, host_link, remotes);
            app.world_mut().insert_resource(Held { tokens, away: Vec::new() });
        })];
        for link in links {
            let seat = link.peer() as u8;
            apps.push(game(map, seat, seats, extra, |app| {
                install_client(app, link);
                let hello = ToHost::Hello {
                    version: PROTOCOL,
                    build: BUILD.into(),
                    back: None,
                    name: format!("P{seat}"),
                    password: String::new(),
                    unlocks: Default::default(),
                    map: None,
                };
                app.world_mut().insert_resource(Rejoin::new(token_of(seat), hello));
            }));
        }
        let mut run = Run { hub, apps };
        run.step(30);
        run
    }

    /// The way between the Host and the Player in `seat` breaks.
    pub(super) fn cut(&mut self, seat: u8) {
        self.hub.cut(u32::from(seat));
    }

    /// A stranger dials the Host and says Hello coming back by `back`; what the Host answers.
    pub(super) fn knock(&mut self, back: Option<u64>) -> Option<crate::net::protocol::ToPlayer> {
        use crate::net::link::{Event, Link};
        use crate::net::protocol::{HOST, decode, encode};
        let mut link = self.hub.join();
        link.send(
            HOST,
            encode(&ToHost::Hello {
                version: PROTOCOL,
                build: BUILD.into(),
                back,
                name: "Stranger".into(),
                password: String::new(),
                unlocks: Default::default(),
                map: None,
            }),
        );
        let mut answer = None;
        for _ in 0..30 {
            self.step(1);
            while let Some(event) = link.poll() {
                if let Event::Message(_, bytes) = event {
                    answer = decode(&bytes).ok();
                }
            }
        }
        answer
    }

    pub(super) fn step(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.hub.step();
            for app in &mut self.apps {
                app.update();
            }
        }
    }

    pub(super) fn world(&mut self, on: usize) -> &mut World {
        self.apps[on].world_mut()
    }

    /// The Player in `seat`, as game `on` has them.
    pub(super) fn player(&mut self, on: usize, seat: u8) -> Entity {
        let world = self.world(on);
        let mut query = world.query_filtered::<(Entity, &PlayerSeat), With<Player>>();
        query.iter(world).find(|(_, held)| held.0 == seat).unwrap().0
    }

    pub(super) fn give_points(&mut self, seat: u8, balance: u64) {
        let player = self.player(0, seat);
        self.world(0).get_mut::<Points>(player).unwrap().balance = balance;
    }

    /// The Points the Host has for the Player in `seat`.
    pub(super) fn balance(&mut self, seat: u8) -> u64 {
        let player = self.player(0, seat);
        self.world(0).get::<Points>(player).unwrap().balance
    }

    /// Game `on`'s `LocalPlayer` uses `buyable`, as the Use key does.
    pub(super) fn use_buyable(&mut self, on: usize, buyable: Entity, hold: bool) {
        let player = self.player(on, on as u8);
        self.world(on).write_message(UseRequest { player, buyable, hold });
    }

    /// The first entity with `T` that `with` takes, as game `on` has it.
    pub(super) fn find<T: Component>(&mut self, on: usize, with: impl Fn(&T) -> bool) -> Entity {
        let world = self.world(on);
        let mut query = world.query::<(Entity, &T)>();
        query.iter(world).find(|(_, item)| with(item)).unwrap().0
    }

    /// What game `on` has been told so far.
    pub(super) fn seen(&mut self, on: usize) -> &Seen {
        self.world(on).resource::<Seen>()
    }
}

/// The Door of a Gate that costs 750 or less, as game `on` has it.
fn cheap_door(run: &mut Run, on: usize) -> Entity {
    run.find::<Door>(on, |door| door.price.is_some_and(|price| price <= 1000))
}

#[test]
fn a_client_buys_a_door_and_every_machine_sees_it_open() {
    let mut run = Run::new(2);
    run.give_points(1, 5000);
    let others = run.balance(2);
    let on_client = cheap_door(&mut run, 1);
    let cost = run.world(1).get::<Door>(on_client).unwrap().price.unwrap();
    let id = *run.world(1).get::<NetId>(on_client).unwrap();
    run.use_buyable(1, on_client, false);
    run.step(20);
    for on in 0..3 {
        let door = run.world(on).resource::<NetIds>().entity(id.0).expect("every game names the Door alike");
        assert!(run.world(on).get::<Door>(door).unwrap().open, "game {on} still has the Door shut");
    }
    assert_eq!(run.balance(1), 5000 - cost, "the Host charged the buyer");
    assert_eq!(run.balance(2), others, "and no one else");
    assert_eq!(run.seen(1).bought, 1, "the buyer is told the buy went through");
    assert_eq!(run.seen(2).bought, 0);
}

/// A two-Player Run on the Dam as far as a Held Generator, each machine having built it from the
/// Map File for itself: they number its Doors and path nodes alike, the client buys a Door and a
/// Generator's Claim, and stands on the plate until the Section is Powered in both games.
#[test]
fn a_two_player_run_on_the_dam_claims_and_holds_a_generator() {
    use crate::enemies::nav::NavGraph;
    use crate::maps::generator::{GeneratorPlate, GeneratorPlugin, GeneratorState, Generators};
    use crate::maps::map::{MapId, dam::zones};

    let mut run = Run::on(MapId::Dam, 1, &|app| {
        app.add_message::<crate::audio::PlayCue>().insert_resource(crate::state::RunType::Coop).add_plugins(GeneratorPlugin);
        app.world_mut().insert_resource(Generators::for_map(MapId::Dam));
    });
    run.give_points(1, 20_000);
    let built: Vec<(Vec<u16>, usize, usize)> = (0..2)
        .map(|on| {
            let world = run.world(on);
            let mut doors: Vec<u16> = world.query::<(&NetId, &Door)>().iter(world).map(|(id, _)| id.0).collect();
            doors.sort_unstable();
            let graph = NavGraph::new(*world.resource::<MapId>());
            (doors, graph.nodes.len(), graph.edges.len())
        })
        .collect();
    assert_eq!(built[0], built[1], "both games build the file alike");
    assert_eq!(built[0].0.len(), 14);

    let door = run.find::<Door>(1, |door| door.route() == Some((zones::CREST_ROAD, zones::TOWER_HEAD)));
    let id = *run.world(1).get::<NetId>(door).unwrap();
    run.use_buyable(1, door, false);
    run.step(20);
    for on in 0..2 {
        let door = run.world(on).resource::<NetIds>().entity(id.0).expect("every game names the Door alike");
        assert!(run.world(on).get::<Door>(door).unwrap().open, "game {on} still has the Door shut");
    }

    let plate = run.find::<GeneratorPlate>(1, |plate| plate.0 == 0);
    let generator = MapId::Dam.layout().generators[0];
    let before = run.balance(1);
    run.use_buyable(1, plate, false);
    run.step(20);
    assert_eq!(run.balance(1), before - generator.price, "the Host charged the client for the Claim");
    for on in 0..2 {
        assert!(matches!(run.world(on).resource::<Generators>().states()[0], GeneratorState::Charging { .. }), "game {on}");
    }

    // The client stands on the plate for the Charge.
    let ticks = (crate::maps::generator::ChargeRules::DEFAULT.claim_secs * FIXED_HZ as f32) as u32 + FIXED_HZ * 3;
    for _ in 0..ticks {
        for on in 0..2 {
            let player = run.player(on, 1);
            let at = generator.at + Vec3::Y * crate::enemies::target::half_height_above_feet(None);
            run.world(on).get_mut::<Transform>(player).unwrap().translation = at;
            run.world(on).entity_mut(player).insert(avian3d::prelude::Position(at));
        }
        run.step(1);
    }
    for on in 0..2 {
        assert_eq!(run.world(on).resource::<Generators>().states()[0], GeneratorState::Held, "game {on}");
    }
}

/// A two-Player Run on the Greybox as far as the Power, each machine having built it from the Map
/// File for itself: they number its Doors, windows and path nodes alike, the client buys its way
/// from the Start Room round to the Power Room, its Planks are torn for both, it throws the Power
/// Switch and then buys a Perk and a Wall Weapon.
#[test]
fn a_two_player_run_on_the_greybox_gets_through_the_power() {
    use crate::enemies::nav::NavGraph;
    use crate::maps::map::{BarrierId, MapId, zones::greybox};
    use crate::maps::power::{Power, PowerSwitch};
    use crate::maps::barrier::Barriers;
    use crate::economy::perk::{Perk, PerkMachine, Perks};
    use crate::weapons::wall_weapon::WallWeapon;

    let mut run = Run::with(1, &|app| {
        app.add_message::<crate::audio::PlayCue>().insert_resource(crate::state::RunType::Coop).add_plugins(crate::economy::perk::PerkPlugin);
    });
    run.give_points(1, 20_000);
    let built: Vec<(Vec<u16>, usize, usize)> = (0..2)
        .map(|on| {
            let world = run.world(on);
            let mut doors: Vec<u16> = world.query::<(&NetId, &Door)>().iter(world).map(|(id, _)| id.0).collect();
            doors.sort_unstable();
            let graph = NavGraph::new(*world.resource::<MapId>());
            (doors, graph.nodes.len(), graph.edges.len())
        })
        .collect();
    assert_eq!(built[0], built[1], "both games build the file alike");
    assert_eq!(built[0].0.len(), 12);

    for (a, b) in [(greybox::START_ROOM, greybox::WEST_HALL), (greybox::WEST_HALL, greybox::DINING_ROOM), (greybox::DINING_ROOM, greybox::POWER_ROOM)] {
        let door = run.find::<Door>(1, |door| door.route().is_some_and(|joins| joins == (a, b) || joins == (b, a)));
        let id = *run.world(1).get::<NetId>(door).unwrap();
        run.use_buyable(1, door, false);
        run.step(20);
        for on in 0..2 {
            let door = run.world(on).resource::<NetIds>().entity(id.0).expect("every game names the Door alike");
            assert!(run.world(on).get::<Door>(door).unwrap().open, "game {on} still has the Door shut");
        }
    }

    // A window of the Start Room.
    run.world(0).resource_mut::<Barriers>().tear(BarrierId(0));
    run.step(10);
    assert_eq!(run.world(1).resource::<Barriers>().planks(BarrierId(0)), BARRIER_PLANKS - 1);

    let switch = run.find::<PowerSwitch>(1, |_| true);
    run.use_buyable(1, switch, false);
    run.step((POWER_SWITCH_FLIP_SECS * FIXED_HZ as f32) as u32 + 40);
    for on in 0..2 {
        assert!(run.world(on).resource::<Power>().is_on(), "game {on} didn't see the Power go on");
    }

    let machine = run.find::<PerkMachine>(1, |machine| machine.perk == Perk::Juggernog);
    run.use_buyable(1, machine, false);
    run.step(FIXED_HZ * 6);
    let player = run.player(0, 1);
    assert!(run.world(0).get::<Perks>(player).unwrap().has(Perk::Juggernog), "the Host gave the client the Perk");
    let chalk = run.find::<WallWeapon>(1, |wall| wall.0 == WeaponId::M14);
    let before = run.balance(1);
    run.use_buyable(1, chalk, false);
    run.step(20);
    assert!(run.balance(1) < before, "the Host sold the client the M14");
    assert!(run.world(0).get::<Loadout>(player).unwrap().weapons().any(|copy| copy.id == WeaponId::M14));
}

/// A Custom Map is played in both Modes, by one Player and by two: every machine builds it from
/// its file, its Rounds start, and a Door bought on one is open on all.
#[test]
fn a_custom_map_is_played_in_classic_and_gauntlet_alone_and_as_host() {
    use crate::maps::library::tests::{fork_of_the_greybox, pick};
    use crate::run::mode::Mode;
    let save = crate::storage::save::tests::TempDir::new("world-custom");
    let map = pick(&save.0, &fork_of_the_greybox("Hostess", "Fort"));
    assert!(!map.is_shipped());
    for mode in [Mode::Classic, Mode::Gauntlet] {
        for clients in [0, 1] {
            let mut run = Run::on(map, clients, &|app| {
                app.insert_resource(mode);
            });
            let buyer = clients;
            run.give_points(buyer, 5000);
            let door = cheap_door(&mut run, usize::from(buyer));
            let id = *run.world(usize::from(buyer)).get::<NetId>(door).unwrap();
            run.use_buyable(usize::from(buyer), door, false);
            run.step(20);
            for on in 0..=usize::from(clients) {
                assert_eq!(run.world(on).resource::<crate::maps::map::MapId>().name(), "Fort");
                let door = run.world(on).resource::<NetIds>().entity(id.0).expect("every game names the Door alike");
                assert!(run.world(on).get::<Door>(door).unwrap().open, "{mode:?}, {clients} clients: game {on} still has the Door shut");
            }
            assert!(run.balance(buyer) < 5000);
        }
    }
}

/// A two-Player Run on the Quarry, each machine having built it from the Map File for itself:
/// they number its Doors and path nodes alike, the client buys two Doors, the Power goes on in
/// both games, and the Jump Pad on the pit floor throws the client up to the Rail Yard.
#[test]
fn a_two_player_run_on_the_quarry_throws_a_client_up_to_the_rail_yard() {
    use crate::enemies::nav::NavGraph;
    use crate::maps::map::{MapId, STOREY, zones::quarry};
    use crate::maps::power::{Power, PowerSwitch};

    let mut run = Run::on(MapId::Quarry, 1, &|_| {});
    run.give_points(1, 20_000);
    let built: Vec<(Vec<u16>, usize, usize)> = (0..2)
        .map(|on| {
            let world = run.world(on);
            let mut doors: Vec<u16> = world.query::<(&NetId, &Door)>().iter(world).map(|(id, _)| id.0).collect();
            doors.sort_unstable();
            let graph = NavGraph::new(*world.resource::<MapId>());
            (doors, graph.nodes.len(), graph.edges.len())
        })
        .collect();
    assert_eq!(built[0], built[1], "both games build the file alike");
    assert_eq!(built[0].0.len(), 11);

    for (a, b) in [(quarry::PUMP_HOUSE, quarry::QUARRY_FLOOR), (quarry::QUARRY_FLOOR, quarry::RAIL_YARD)] {
        let door = run.find::<Door>(1, |door| door.route().is_some_and(|joins| joins == (a, b) || joins == (b, a)));
        let id = *run.world(1).get::<NetId>(door).unwrap();
        run.use_buyable(1, door, false);
        run.step(20);
        for on in 0..2 {
            let door = run.world(on).resource::<NetIds>().entity(id.0).expect("every game names the Door alike");
            assert!(run.world(on).get::<Door>(door).unwrap().open, "game {on} still has the Door shut");
        }
    }

    let switch = run.find::<PowerSwitch>(0, |_| true);
    let player = run.player(0, 0);
    run.world(0).write_message(crate::economy::buy::Purchased { player, buyable: switch });
    run.step(400);
    for on in 0..2 {
        assert!(run.world(on).resource::<Power>().is_on(), "game {on} didn't see the Power go on");
    }

    let pad = MapId::Quarry.layout().jump_pads[0];
    let half = PLAYER_RADIUS + PLAYER_CAPSULE_LENGTH / 2.0;
    for on in 0..2 {
        let player = run.player(on, 1);
        run.world(on).get_mut::<Transform>(player).unwrap().translation = pad.at + Vec3::Y * half;
        run.world(on).entity_mut(player).insert(avian3d::prelude::Position(pad.at + Vec3::Y * half));
    }
    run.step(FIXED_HZ * 4);
    for on in 0..2 {
        let player = run.player(on, 1);
        let feet = run.world(on).get::<Transform>(player).unwrap().translation - Vec3::Y * half;
        assert!((feet.y - STOREY).abs() < 0.3 && feet.distance(pad.to) < 1.5, "game {on} has the client's feet at {feet}");
    }
}

/// A two-Player Run on the Cove, each machine having built it from the Map File for itself: they
/// number its Doors, path nodes, Ziplines and pools alike, the client buys two Doors, the Power goes
/// on in both games, and the client stands in the surf in both.
#[test]
fn a_two_player_run_on_the_cove_builds_alike_and_the_client_buys_doors_and_wades() {
    use crate::enemies::nav::NavGraph;
    use crate::maps::map::{MapId, zones::cove};
    use crate::maps::power::{Power, PowerSwitch};
    use crate::maps::water::wading;

    let mut run = Run::on(MapId::Cove, 1, &|_| {});
    run.give_points(1, 20_000);
    let built: Vec<(Vec<u16>, usize, usize)> = (0..2)
        .map(|on| {
            let world = run.world(on);
            let mut doors: Vec<u16> = world.query::<(&NetId, &Door)>().iter(world).map(|(id, _)| id.0).collect();
            doors.sort_unstable();
            let graph = NavGraph::new(*world.resource::<MapId>());
            (doors, graph.nodes.len(), graph.edges.len())
        })
        .collect();
    assert_eq!(built[0], built[1], "both games build the file alike");
    assert_eq!(built[0].0.len(), 19);

    for (a, b) in [(cove::STRAND, cove::BOATHOUSE), (cove::STRAND, cove::FISH_MARKET)] {
        let door = run.find::<Door>(1, |door| door.route().is_some_and(|joins| joins == (a, b) || joins == (b, a)));
        let id = *run.world(1).get::<NetId>(door).unwrap();
        run.use_buyable(1, door, false);
        run.step(20);
        for on in 0..2 {
            let door = run.world(on).resource::<NetIds>().entity(id.0).expect("every game names the Door alike");
            assert!(run.world(on).get::<Door>(door).unwrap().open, "game {on} still has the Door shut");
        }
    }

    let switch = run.find::<PowerSwitch>(0, |_| true);
    let player = run.player(0, 0);
    run.world(0).write_message(crate::economy::buy::Purchased { player, buyable: switch });
    run.step(400);
    for on in 0..2 {
        assert!(run.world(on).resource::<Power>().is_on(), "game {on} didn't see the Power go on");
    }

    // The surf and the three Ziplines are the same in both.
    for on in 0..2 {
        let layout = run.world(on).resource::<MapId>().layout();
        assert_eq!(layout.ziplines.len(), 3);
        assert!(wading(layout, Default::default(), layout.wading[0].1), "game {on}: the Wading Point is in the surf");
    }
}

/// Every peer builds the Archive from its Map File alike: they number its Doors, path nodes and
/// Pieces alike, a client buys the first Range's gate, and rolls that Range with a Wheel, and both
/// games agree on the Door and the Piece's phase.
#[test]
fn a_two_player_run_on_the_archive_buys_a_range_gate_and_rolls_the_range_for_both() {
    use crate::enemies::nav::NavGraph;
    use crate::maps::map::MapId;
    use crate::maps::shifting::{PieceId, PiecePhase, PieceState, WheelPost};

    let mut run = Run::on(MapId::Archive, 1, &|_| {});
    run.give_points(1, 20_000);
    let built: Vec<(Vec<u16>, usize, usize, usize)> = (0..2)
        .map(|on| {
            let world = run.world(on);
            let mut doors: Vec<u16> = world.query::<(&NetId, &Door)>().iter(world).map(|(id, _)| id.0).collect();
            doors.sort_unstable();
            let pieces = world.query::<&PieceState>().iter(world).count();
            let graph = NavGraph::new(*world.resource::<MapId>());
            (doors, graph.nodes.len(), graph.edges.len(), pieces)
        })
        .collect();
    assert_eq!(built[0], built[1], "both games build the file alike");
    assert_eq!(built[0].3, 5, "five Ranges");

    let zones = MapId::Archive.layout().shifting[0].door.expect("the Great Range has a gate");
    let door = run.find::<Door>(1, |door| door.route().is_some_and(|joins| joins == zones || joins == (zones.1, zones.0)));
    let id = *run.world(1).get::<NetId>(door).unwrap();
    run.use_buyable(1, door, false);
    run.step(20);
    for on in 0..2 {
        let door = run.world(on).resource::<NetIds>().entity(id.0).expect("every game names the Door alike");
        assert!(run.world(on).get::<Door>(door).unwrap().open, "game {on} still has the gate shut");
    }

    let wheel = run.find::<WheelPost>(1, |post| post.piece == PieceId(0) && post.rest == 0);
    run.use_buyable(1, wheel, false);
    run.step(30);
    for on in 0..2 {
        let world = run.world(on);
        let phase = world.query::<&PieceState>().iter(world).find(|state| state.id() == PieceId(0)).unwrap().phase();
        assert!(matches!(phase, PiecePhase::Warning { from: 2, to: 0, .. }), "game {on}: {phase:?}");
    }
}

/// A two-Player Run on the Polder, each machine having built it from the Map File for itself: they
/// number its Doors, path nodes and Shifting Pieces alike, the client buys a Door, and the Power
/// goes on in both games. The Tide and the Pieces' Rests are the Host's alone to move, so nothing
/// about the file goes on the wire.
#[test]
fn a_two_player_run_on_the_polder_builds_alike_and_opens_a_door_and_the_power_goes_on_for_both() {
    use crate::enemies::nav::NavGraph;
    use crate::maps::map::{MapId, zones::polder};
    use crate::maps::power::{Power, PowerSwitch};

    let mut run = Run::on(MapId::Polder, 1, &|_| {});
    run.give_points(1, 20_000);
    let built: Vec<(Vec<u16>, usize, usize, usize)> = (0..2)
        .map(|on| {
            let world = run.world(on);
            let mut doors: Vec<u16> = world.query::<(&NetId, &Door)>().iter(world).map(|(id, _)| id.0).collect();
            doors.sort_unstable();
            let graph = NavGraph::new(*world.resource::<MapId>());
            (doors, graph.nodes.len(), graph.edges.len(), MapId::Polder.layout().shifting.len())
        })
        .collect();
    assert_eq!(built[0], built[1], "both games build the file alike");
    assert_eq!(built[0].0.len(), 26);
    assert_eq!(built[0].3, 6);

    let door = run.find::<Door>(1, |door| door.price == Some(750) && door.route() == Some((polder::TOWN_SQUARE, polder::CHEESE_MARKET)));
    let id = *run.world(1).get::<NetId>(door).unwrap();
    run.use_buyable(1, door, false);
    run.step(20);
    for on in 0..2 {
        let door = run.world(on).resource::<NetIds>().entity(id.0).expect("every game names the Door alike");
        assert!(run.world(on).get::<Door>(door).unwrap().open, "game {on} still has the Door shut");
    }

    let switch = run.find::<PowerSwitch>(0, |_| true);
    let player = run.player(0, 0);
    run.world(0).write_message(crate::economy::buy::Purchased { player, buyable: switch });
    run.step(400);
    for on in 0..2 {
        assert!(run.world(on).resource::<Power>().is_on(), "game {on} didn't see the Power go on");
    }
}

/// Every peer builds the Sanatorium from the same `Layout`: a client buys one of its Doors, and the
/// Power Switch (in the Boiler House) is thrown, and both reach the Host and the other client alike,
/// each of whom has the same Doors by `NetId`.
#[test]
fn a_two_player_run_on_the_sanatorium_opens_a_door_and_the_power_goes_on_for_both() {
    use crate::maps::power::{Power, PowerSwitch};
    let mut run = Run::on(crate::maps::map::MapId::Sanatorium, 2, &|_| {});
    run.give_points(1, 5000);
    for on in 0..3 {
        assert!(!run.world(on).resource::<Power>().is_on(), "game {on}");
        let world = run.world(on);
        let doors = world.query::<&Door>().iter(world).count();
        assert_eq!(doors, 19, "game {on} builds all 19 Doors from the Layout");
    }
    // D2, Hall to West Corridor, the cheapest.
    let door = run.find::<Door>(1, |door| door.price == Some(750) && door.route() == Some((zones::sanatorium::WEST_CORRIDOR, zones::sanatorium::ENTRANCE_HALL)));
    let id = *run.world(1).get::<NetId>(door).unwrap();
    run.use_buyable(1, door, false);
    run.step(20);
    for on in 0..3 {
        let door = run.world(on).resource::<NetIds>().entity(id.0).expect("every game names the Door alike");
        assert!(run.world(on).get::<Door>(door).unwrap().open, "game {on} still has the Door shut");
    }
    // The Power Switch is thrown on the Host, and the Power goes on in every game.
    let switch = run.find::<PowerSwitch>(0, |_| true);
    let player = run.player(0, 0);
    run.world(0).write_message(crate::economy::buy::Purchased { player, buyable: switch });
    run.step(400);
    for on in 0..3 {
        assert!(run.world(on).resource::<Power>().is_on(), "game {on} didn't see the Power go on");
    }
}

/// Every peer builds the Archive from the same `Layout`, and nothing about the Map goes on the wire but what a Door and the Power already do: a client
/// buys one of its Doors (D1, the cheapest, from the Catalogue Hall to the Theatre's crossover), and the Power Switch (in the Pump Room) is thrown,
/// and both reach the Host and the other client alike, each of whom has the same Doors by `NetId`.
#[test]
fn a_two_player_run_on_the_archive_opens_a_door_and_the_power_goes_on_for_both() {
    use crate::maps::map::MapId;
    use crate::maps::power::{Power, PowerSwitch};
    let mut run = Run::on(MapId::Archive, 2, &|_| {});
    run.give_points(1, 5000);
    for on in 0..3 {
        assert!(!run.world(on).resource::<Power>().is_on(), "game {on}");
        let world = run.world(on);
        let doors = world.query::<&Door>().iter(world).count();
        assert_eq!(doors, 15, "game {on} builds all 15 Doors from the Layout");
    }
    // D1, Catalogue Hall to the Lecture Theatre, one of the two 750s (G0 is the other).
    let door = run.find::<Door>(1, |door| door.price == Some(750) && door.route() == Some((zones::archive::CATALOGUE_HALL, zones::archive::LECTURE_THEATRE)));
    let id = *run.world(1).get::<NetId>(door).unwrap();
    run.use_buyable(1, door, false);
    run.step(20);
    for on in 0..3 {
        let door = run.world(on).resource::<NetIds>().entity(id.0).expect("every game names the Door alike");
        assert!(run.world(on).get::<Door>(door).unwrap().open, "game {on} still has the Door shut");
    }
    // The Power Switch is thrown on the Host, and the Power goes on in every game.
    let switch = run.find::<PowerSwitch>(0, |_| true);
    let player = run.player(0, 0);
    run.world(0).write_message(crate::economy::buy::Purchased { player, buyable: switch });
    run.step(400);
    for on in 0..3 {
        assert!(run.world(on).resource::<Power>().is_on(), "game {on} didn't see the Power go on");
    }
}

/// Every peer builds the Refinery from the same `Layout`, and nothing about the Map goes on the wire but what a Door and the Power already do: a
/// client buys one of its Doors (D1, from the Gatehouse to the Tanker Dock, one of the three 750s), and the Power Switch (in the Control House) is
/// thrown, and both reach the Host and the other client alike, each of whom has the same Doors by `NetId`. The plan (120 by 90 m) fits the wire's
/// `i16` positions (`far_maps_show_the_hosts_player_and_zombie_where_they_are`), and no wire format changes.
#[test]
fn a_two_player_run_on_the_refinery_opens_a_door_and_the_power_goes_on_for_both() {
    use crate::maps::map::MapId;
    use crate::maps::power::{Power, PowerSwitch};
    let mut run = Run::on(MapId::Refinery, 2, &|_| {});
    run.give_points(1, 5000);
    for on in 0..3 {
        assert!(!run.world(on).resource::<Power>().is_on(), "game {on}");
        let world = run.world(on);
        let doors = world.query::<&Door>().iter(world).count();
        assert_eq!(doors, 21, "game {on} builds all 21 Doors from the Layout");
    }
    // D1, the Gatehouse to the Tanker Dock.
    let door = run.find::<Door>(1, |door| door.price == Some(750) && door.route() == Some((zones::refinery::GATEHOUSE, zones::refinery::TANKER_DOCK)));
    let id = *run.world(1).get::<NetId>(door).unwrap();
    run.use_buyable(1, door, false);
    run.step(20);
    for on in 0..3 {
        let door = run.world(on).resource::<NetIds>().entity(id.0).expect("every game names the Door alike");
        assert!(run.world(on).get::<Door>(door).unwrap().open, "game {on} still has the Door shut");
    }
    // The Power Switch is thrown on the Host, and the Power goes on in every game.
    let switch = run.find::<PowerSwitch>(0, |_| true);
    let player = run.player(0, 0);
    run.world(0).write_message(crate::economy::buy::Purchased { player, buyable: switch });
    run.step(400);
    for on in 0..3 {
        assert!(run.world(on).resource::<Power>().is_on(), "game {on} didn't see the Power go on");
    }
}

/// In Co-op the world runs on under the Host's Pause menu, and so does every teammate's Use: the
/// Host's own menu being open is no reason to drop a client's buy (#589).
#[test]
fn a_client_buys_a_door_while_the_hosts_pause_menu_is_open() {
    let mut run = Run::new(1);
    for on in 0..2 {
        run.world(on).insert_resource(crate::state::RunType::Coop);
    }
    run.world(0).resource_mut::<NextState<crate::state::Pause>>().set(crate::state::Pause::Paused);
    run.step(2);
    assert_eq!(*run.world(0).resource::<State<crate::state::Pause>>().get(), crate::state::Pause::Paused);
    run.give_points(1, 5000);
    let door = cheap_door(&mut run, 1);
    let cost = run.world(1).get::<Door>(door).unwrap().price.unwrap();
    let id = *run.world(1).get::<NetId>(door).unwrap();
    run.use_buyable(1, door, false);
    run.step(20);
    for on in 0..2 {
        let door = run.world(on).resource::<NetIds>().entity(id.0).unwrap();
        assert!(run.world(on).get::<Door>(door).unwrap().open, "game {on} still has the Door shut");
    }
    assert_eq!(run.balance(1), 5000 - cost);
    assert_eq!(run.seen(1).bought, 1, "the buyer is told the buy went through");
}

#[test]
fn a_client_who_cant_afford_a_door_gets_the_refusal_and_the_door_stays_shut() {
    let mut run = Run::new(1);
    run.give_points(1, 10);
    let door = cheap_door(&mut run, 1);
    run.use_buyable(1, door, false);
    run.step(20);
    let client = run.player(1, 1);
    assert_eq!(run.seen(1).cant_afford, [client]);
    assert_eq!(run.seen(1).bought, 0);
    assert_eq!(run.balance(1), 10);
    let id = *run.world(1).get::<NetId>(door).unwrap();
    for on in 0..2 {
        let door = run.world(on).resource::<NetIds>().entity(id.0).unwrap();
        assert!(!run.world(on).get::<Door>(door).unwrap().open);
    }
    // The Host's own game hears the request it judged too, but it names the teammate.
    let teammate = run.player(0, 1);
    assert_eq!(run.seen(0).cant_afford, [teammate]);
    assert_ne!(teammate, run.player(0, 0));
}

/// Has `spinner` use the Box: a spin, or taking what it offers.
fn spin_box(run: &mut Run, spinner: usize) {
    let mystery_box = run.find::<MysteryBox>(spinner, |_| true);
    run.use_buyable(spinner, mystery_box, false);
}

#[test]
fn the_box_weapon_is_offered_to_the_spinner_alone() {
    let mut run = Run::new(2);
    // The Host rolls the spin, so rig it there to always offer a Weapon: no Teddy Bear, and give
    // the spinner Monkey Bombs, which keeps the Monkey Bomb out of the pool while they hold some.
    let host_box = run.find::<MysteryBox>(0, |_| true);
    run.world(0).get_mut::<MysteryBox>(host_box).unwrap().teddy = false;
    let spinner_on_host = run.player(0, 1);
    run.world(0).get_mut::<Equipment>(spinner_on_host).unwrap().take_monkey_bombs();
    run.give_points(1, 5000);
    run.give_points(2, 5000);
    spin_box(&mut run, 1);
    run.step((BOX_SPIN_SECS * f32::from(FIXED_HZ as u16)) as u32 + 30);
    // Every game sees the Weapon in the Box and who spun it.
    for on in 0..3 {
        let spinner = run.player(on, 1);
        let mystery_box = run.find::<MysteryBox>(on, |_| true);
        let state = run.world(on).get::<MysteryBox>(mystery_box).unwrap().state;
        assert!(
            matches!(state, BoxState::Offering { spinner: held, .. } if held == spinner),
            "game {on}: {state:?}"
        );
    }
    let before: Vec<WeaponId> = {
        let teammate = run.player(0, 2);
        run.world(0).get::<Loadout>(teammate).unwrap().weapons().map(|weapon| weapon.id).collect()
    };
    // The other Player takes it: nothing happens.
    spin_box(&mut run, 2);
    run.step(20);
    let teammate = run.player(2, 2);
    let held: Vec<WeaponId> = run.world(2).get::<Loadout>(teammate).unwrap().weapons().map(|weapon| weapon.id).collect();
    assert_eq!(held, before, "the Weapon went to someone who didn't spin");
    // The spinner takes it, and gets it by the Host's word alone.
    let spinner = run.player(1, 1);
    let had = run.world(1).get::<Loadout>(spinner).unwrap().weapons().count();
    spin_box(&mut run, 1);
    run.step(20);
    assert_eq!(run.world(1).get::<Loadout>(spinner).unwrap().weapons().count(), had + 1, "the spinner has the Weapon");
    assert_eq!(run.world(0).get::<Loadout>(spinner_on_host).unwrap().weapons().count(), had + 1);
    for on in 0..3 {
        let mystery_box = run.find::<MysteryBox>(on, |_| true);
        assert!(
            matches!(run.world(on).get::<MysteryBox>(mystery_box).unwrap().state, BoxState::Rearming { .. }),
            "game {on} still offers it"
        );
    }
}

#[test]
fn a_full_ammo_wall_weapon_buy_is_refused_and_charges_nothing() {
    let mut run = Run::new(1);
    run.give_points(1, 5000);
    let chalk = run.find::<WallWeapon>(1, |wall| wall.0 == WeaponId::M14);
    run.use_buyable(1, chalk, false);
    run.step(20);
    let player = run.player(1, 1);
    assert!(run.world(1).get::<Loadout>(player).unwrap().slot_of(WeaponId::M14).is_some(), "the Weapon came");
    let paid = 5000 - run.balance(1);
    assert!(paid > 0);
    // Its ammo is full, so the client's own view refuses a second buy.
    run.step(5);
    run.use_buyable(1, chalk, false);
    run.step(20);
    assert_eq!(run.balance(1), 5000 - paid, "a full-ammo buy was charged");
    assert_eq!(run.seen(1).refused, 1);
    // After firing some, the ammo buy goes through and fills it.
    {
        let mut loadout = run.world(1).get_mut::<Loadout>(player).unwrap();
        loadout.held_mut().reserve = 3;
    }
    run.step(5);
    run.use_buyable(1, chalk, false);
    run.step(20);
    assert!(run.balance(1) < 5000 - paid, "the ammo buy wasn't charged");
    let loadout = run.world(1).get::<Loadout>(player).unwrap();
    assert!(loadout.held().reserve > 3, "the Host's refill reached the client");
}

/// Gives the Host's copy of the Player in `seat` a Weapon, as a buy would.
pub(super) fn give_weapon(run: &mut Run, seat: u8, id: WeaponId) {
    let player = run.player(0, seat);
    run.world(0).get_mut::<Loadout>(player).unwrap().give(id);
}

/// Every Player holds Perks, as the Perk machines' plugin gives them.
fn give_perks(mut commands: Commands, players: Query<Entity, (With<Player>, Without<Perks>)>) {
    for player in &players {
        commands.entity(player).insert(Perks::default());
    }
}

/// Game `on`'s own copy of the Points of the Player in `seat`.
fn points_on(run: &mut Run, on: usize, seat: u8) -> u64 {
    let player = run.player(on, seat);
    run.world(on).get::<Points>(player).unwrap().balance
}

#[test]
fn teammates_points_reach_every_client_by_event() {
    let mut run = Run::new(2);
    run.give_points(0, 4_321);
    run.give_points(1, 1_234);
    run.give_points(2, 777);
    run.step(30);
    for on in 0..3 {
        for (seat, balance) in [(0, 4_321), (1, 1_234), (2, 777)] {
            assert_eq!(points_on(&mut run, on, seat), balance, "game {on}'s view of seat {seat}");
        }
    }
}

#[test]
fn a_seats_points_are_told_at_most_eight_times_a_second() {
    let mut run = Run::new(1);
    run.step(30);
    let mut changes = 0;
    let mut seen = points_on(&mut run, 1, 0);
    // The Host's Points change on every tick for a second.
    for tick in 0..64u64 {
        run.give_points(0, 1_000 + tick);
        run.step(1);
        let now = points_on(&mut run, 1, 0);
        changes += u32::from(now != seen);
        seen = now;
    }
    assert!(changes <= 9, "{changes} changes in a second");
    assert!(changes >= 4, "{changes} changes in a second");
    // And the last one is not lost to the gap.
    run.step(30);
    assert_eq!(points_on(&mut run, 1, 0), 1_063);
}

#[test]
fn a_clients_own_points_come_from_own_not_the_event() {
    let mut run = Run::new(2);
    run.give_points(1, 900);
    run.step(30);
    // The Host never sends a Player their own Points as an event, only teammates'.
    let told = run.world(0).resource::<Mirror>().points.get(&1).copied();
    assert_eq!(told.map(|(points, _)| points), Some(900));
    assert_eq!(points_on(&mut run, 1, 1), 900);
    assert_eq!(points_on(&mut run, 2, 1), 900);
}

/// A Walker on the Host's floor, an Elite of `elite`.
pub(super) fn spawn_elite(run: &mut Run, elite: crate::run::gauntlet::EliteTrait, at: Vec3) -> Entity {
    use crate::enemies::zombie::{SpeedTier, ZombieAssetsParam, spawn_zombie};
    use bevy::ecs::system::RunSystemOnce;
    let zombie = run
        .world(0)
        .run_system_once(move |mut commands: Commands, assets: ZombieAssetsParam| {
            spawn_zombie(&mut commands, &assets, at, 1000.0, SpeedTier::Walker, None)
        })
        .unwrap();
    run.world(0).entity_mut(zombie).insert(crate::run::gauntlet::Elite(elite));
    zombie
}

/// The Elite traits of the puppets game `on` has, by Zombie id.
pub(super) fn elites_on(run: &mut Run, on: usize) -> Vec<(u16, crate::run::gauntlet::EliteTrait)> {
    let world = run.world(on);
    let mut found: Vec<_> = world
        .query::<(&crate::net::zombies::ZombieId, &crate::run::gauntlet::Elite)>()
        .iter(world)
        .map(|(id, elite)| (id.0, elite.0))
        .collect();
    found.sort_by_key(|(id, _)| *id);
    found
}

#[test]
fn an_elites_trait_reaches_every_clients_puppet() {
    use crate::run::gauntlet::EliteTrait;
    let mut run = Run::new(2);
    let start = crate::maps::map::PLAYER_START;
    let rallier = spawn_elite(&mut run, EliteTrait::Rallying, start + Vec3::new(8.0, 0.0, 4.0));
    let armoured = spawn_elite(&mut run, EliteTrait::Armoured, start + Vec3::new(10.0, 0.0, 4.0));
    run.step(60);
    let id = |run: &mut Run, zombie| run.world(0).get::<crate::net::zombies::ZombieId>(zombie).unwrap().0;
    let mut want = vec![(id(&mut run, rallier), EliteTrait::Rallying), (id(&mut run, armoured), EliteTrait::Armoured)];
    want.sort_by_key(|(id, _)| *id);
    for on in 0..3 {
        assert_eq!(elites_on(&mut run, on), want, "game {on}");
    }
}

#[test]
fn an_elites_tag_is_told_once_and_goes_with_its_zombie() {
    use crate::run::gauntlet::EliteTrait;
    let mut run = Run::new(1);
    let zombie = spawn_elite(&mut run, EliteTrait::Splitter, crate::maps::map::PLAYER_START + Vec3::new(8.0, 0.0, 4.0));
    run.step(40);
    assert_eq!(run.world(0).resource::<Mirror>().tags.len(), 1);
    let id = run.world(0).get::<crate::net::zombies::ZombieId>(zombie).unwrap().0;
    assert_eq!(run.world(1).resource::<crate::net::zombies::Crowd>().tag_of(id), Some(Tag::Elite(EliteTrait::Splitter.code())));
    run.world(0).entity_mut(zombie).despawn();
    run.step(60);
    assert!(run.world(0).resource::<Mirror>().tags.is_empty());
    assert!(elites_on(&mut run, 1).is_empty());
    assert!(!run.world(1).resource::<crate::net::zombies::Crowd>().has_tags());
}

#[test]
fn elites_killed_reaches_every_client_on_change() {
    let mut run = Run::with(2, &|app| {
        app.init_resource::<RunElitesKilled>();
    });
    run.step(10);
    for on in 0..3 {
        assert_eq!(run.world(on).resource::<RunElitesKilled>().0, 0);
    }
    run.world(0).resource_mut::<RunElitesKilled>().0 = 3;
    run.step(20);
    for on in 0..3 {
        assert_eq!(run.world(on).resource::<RunElitesKilled>().0, 3, "game {on}");
    }
}

#[test]
fn the_hosts_taint_reaches_every_client_and_never_goes_back() {
    use crate::storage::records::RunTainted;
    let mut run = Run::with(2, &|app| {
        app.init_resource::<RunTainted>();
    });
    run.step(10);
    for on in 0..3 {
        assert!(!run.world(on).resource::<RunTainted>().0);
    }
    run.world(0).resource_mut::<RunTainted>().0 = true;
    run.step(20);
    for on in 0..3 {
        assert!(run.world(on).resource::<RunTainted>().0, "game {on}");
    }
}
