//! Zones: which one the Player is in, and which are Active.

#[cfg(test)]
use crate::maps::map::zones;
use bevy::prelude::*;

use crate::debug::DebugView;
use crate::maps::door::Door;
use crate::maps::map::{Layout, MapId};
use crate::players::player::{LocalPlayer, Player};
use crate::players::respawn::AwaitingRespawn;
use crate::state::GameState;
use crate::tuning::*;

/// One of the current Map's Zones: its place in the Map's `Layout::zones`. The same number names
/// a different Zone on another Map, so whatever reads one has to know the Map (ADR 0011).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ZoneId(pub u8);

/// What a Map says about one of its Zones.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoneDef {
    pub name: &'static str,
    /// The height of the Zone's floor.
    pub floor: f32,
    /// The corners of the Zone's box, before it reaches down into any sunken floor (see `Layout::volume`).
    pub min: Vec3,
    pub max: Vec3,
    /// The rectangles (x, z) cut out of the Zone's box, where no point counts as in it.
    pub notches: &'static [(Vec2, Vec2)],
    /// Whether the box reaches down into the sunken floors cut in the Zone's floor.
    pub sinks: bool,
}

impl ZoneDef {
    /// A Zone with its floor at `floor` and the box `(x0, x1, y0, y1, z0, z1)`.
    pub const fn new(name: &'static str, floor: f32, (x0, x1, y0, y1, z0, z1): (f32, f32, f32, f32, f32, f32)) -> Self {
        Self { name, floor, min: Vec3::new(x0, y0, z0), max: Vec3::new(x1, y1, z1), notches: &[], sinks: true }
    }

    pub const fn notched(mut self, notches: &'static [(Vec2, Vec2)]) -> Self {
        self.notches = notches;
        self
    }

    /// A Zone stacked over another, whose box can't reach down into the stairwells cut in its floor.
    pub const fn unsunk(mut self) -> Self {
        self.sinks = false;
        self
    }
}

/// A Map's Zones: a `ZoneId` constant for each, numbered in the order listed, and `ZONES`, what
/// each is.
#[macro_export]
macro_rules! zones {
    ($($(#[$doc:meta])* $id:ident: $def:expr,)*) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        enum Index {
            $($id),*
        }
        $($(#[$doc])* pub const $id: $crate::maps::zone::ZoneId = $crate::maps::zone::ZoneId(Index::$id as u8);)*
        pub const ZONES: &[$crate::maps::zone::ZoneDef] = &[$($def),*];
    };
}

/// A set of the current Map's Zones, wide enough for every `ZoneId` there can be.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ZoneSet([u64; 4]);

impl ZoneSet {
    pub fn insert(&mut self, zone: ZoneId) {
        self.0[usize::from(zone.0) / 64] |= 1 << (zone.0 % 64);
    }

    /// Every Zone in either set.
    pub fn union(self, other: ZoneSet) -> ZoneSet {
        ZoneSet(std::array::from_fn(|i| self.0[i] | other.0[i]))
    }

    pub fn contains(self, zone: ZoneId) -> bool {
        self.0[usize::from(zone.0) / 64] & (1 << (zone.0 % 64)) != 0
    }

    pub fn iter(self) -> impl Iterator<Item = ZoneId> {
        (0..=u8::MAX).map(ZoneId).filter(move |&zone| self.contains(zone))
    }

    /// Every Zone any Map could have, for a test that wants nowhere to be Inactive.
    #[cfg(test)]
    pub fn everything() -> Self {
        ZoneSet([u64::MAX; 4])
    }
}

impl FromIterator<ZoneId> for ZoneSet {
    fn from_iter<I: IntoIterator<Item = ZoneId>>(iter: I) -> Self {
        let mut set = ZoneSet::default();
        for zone in iter {
            set.insert(zone);
        }
        set
    }
}

impl Layout {
    /// What the Map says about its Zone `zone`.
    pub fn zone(&self, zone: ZoneId) -> &'static ZoneDef {
        &self.zones[usize::from(zone.0)]
    }

    /// The Map's Zones, in order.
    pub fn zone_ids(&self) -> impl Iterator<Item = ZoneId> + Clone + use<> {
        (0..self.zones.len()).map(|zone| ZoneId(zone as u8))
    }

    /// `zone_ids` as a slice, for a test to search.
    #[cfg(test)]
    pub fn ids(&self) -> &'static [ZoneId] {
        const IDS: [ZoneId; 256] = {
            let mut ids = [ZoneId(0); 256];
            let mut i = 0;
            while i < ids.len() {
                ids[i] = ZoneId(i as u8);
                i += 1;
            }
            ids
        };
        &IDS[..self.zones.len()]
    }

    pub fn zone_name(&self, zone: ZoneId) -> &'static str {
        self.zone(zone).name
    }

    /// The height of the Zone's floor: the ground, a storey up for the Balcony, and a terrace's
    /// height in the Quarry. The Village is all on the ground. The Dam has three levels: the foot,
    /// the gallery a storey up and the crest two up. The Cove has four: the Shore, the Lower Town,
    /// the Upper Town and the Headland, a storey apart.
    pub fn floor(&self, zone: ZoneId) -> f32 {
        self.zone(zone).floor
    }

    /// The Zone's volume. Floors sit a little inside it, so a Player standing on one is inside.
    /// West Hall is two storeys tall because its ramp climbs to the Balcony, and a Zone with a
    /// sunken floor (the Yard's garden, the Tunnel's dip) reaches down into it. A Zone a ramp or
    /// stairs climb out of is tall enough to hold a Player on them, and a Zone with stairs up a
    /// storey (the Dam's) is two storeys tall. A Zone that owns the stairs up to it has a stairwell
    /// in its floor a storey deep, which reaches its volume down to the floor below; the
    /// Sanatorium's Upper Landing and Sun Roof are stacked over a ground Zone, so theirs can't, and
    /// those stairwells stand in bays outside every Zone, the path nodes there ending in `_out`.
    pub fn volume(&self, zone: ZoneId) -> (Vec3, Vec3) {
        let def = self.zone(zone);
        let sunk = if def.sinks { self.sunken.iter().filter(|sunken| sunken.zone == zone).map(|sunken| sunken.depth).fold(0.0, f32::max) } else { 0.0 };
        (def.min - Vec3::Y * sunk, def.max)
    }

    /// Whether the body `min`..`max` is wholly inside the Zone: inside its box and clear of its notches.
    pub fn holds(&self, zone: ZoneId, min: Vec3, max: Vec3) -> bool {
        let (lo, hi) = self.volume(zone);
        min.cmpge(lo).all() && max.cmple(hi).all() && !self.zone(zone).notches.iter().any(|&(a, b)| min.x < b.x && a.x < max.x && min.z < b.y && a.y < max.z)
    }

    /// Whether the point `at` is inside the Zone: inside its box and in none of its notches.
    pub fn has(&self, zone: ZoneId, at: Vec3) -> bool {
        let (lo, hi) = self.volume(zone);
        at.cmpge(lo).all() && at.cmple(hi).all() && !self.zone(zone).notches.iter().any(|&(a, b)| at.x > a.x && at.x < b.x && at.z > a.y && at.z < b.y)
    }
}

/// The Zone the Player is in after moving on `map`. They change Zone only once their whole body
/// (`min`..`max`) is inside the new one; until then they stay in the old Zone.
pub fn track_zone(map: MapId, current: ZoneId, min: Vec3, max: Vec3) -> ZoneId {
    let layout = map.layout();
    if let Some(file) = layout.file {
        return file.geometry.zones.track(current, min, max);
    }
    let fully_inside = |zone: ZoneId| layout.holds(zone, min, max);
    if fully_inside(current) {
        return current;
    }
    layout.zone_ids().find(|&zone| fully_inside(zone)).unwrap_or(current)
}

/// The Active Zones: the Player's Zone, plus every Zone one open join away from it.
/// `open_joins` lists the joins that are passable now (open Doors, the ramp and the drop).
pub fn active_zones(player: ZoneId, open_joins: impl IntoIterator<Item = (ZoneId, ZoneId)>) -> ZoneSet {
    let mut active = ZoneSet::default();
    active.insert(player);
    for (a, b) in open_joins {
        if a == player {
            active.insert(b);
        } else if b == player {
            active.insert(a);
        }
    }
    active
}

/// The Zone a Player is standing in.
#[derive(Component)]
pub struct PlayerZone(pub ZoneId);

impl PlayerZone {
    /// Where every Player on `map` starts.
    pub fn start(map: MapId) -> Self {
        Self(map.layout().start_zone())
    }
}

/// Zones whose Spawn Points send in Zombies: every Player's Zone and its open neighbours.
#[derive(Resource)]
pub struct ActiveZones(pub ZoneSet);

#[derive(Default, Reflect, GizmoConfigGroup)]
struct ZoneGizmos;

#[derive(Component)]
struct ZoneDebugText;

pub struct ZonePlugin;

impl Plugin for ZonePlugin {
    fn build(&self, app: &mut App) {
        app.init_gizmo_group::<ZoneGizmos>()
            .insert_resource(ActiveZones(ZoneSet::default()))
            .add_systems(OnEnter(GameState::Playing), spawn_debug_text)
            .add_systems(
                Update,
                (
                    (track_player, update_active_zones).chain(),
                    (draw_zones, debug_text).run_if(|view: Res<DebugView>| view.0),
                    show_debug_text,
                )
                    .chain()
                    .run_if(in_state(GameState::Playing)),
            );
    }
}

fn track_player(mut players: Query<(&Transform, &mut PlayerZone), With<Player>>, map: Res<MapId>) {
    let half = Vec3::new(PLAYER_RADIUS, PLAYER_RADIUS + PLAYER_CAPSULE_LENGTH / 2.0, PLAYER_RADIUS);
    for (transform, mut zone) in &mut players {
        let at = transform.translation;
        let tracked = track_zone(*map, zone.0, at - half, at + half);
        if tracked != zone.0 {
            zone.0 = tracked;
        }
    }
}

pub(crate) fn update_active_zones(
    players: Query<&PlayerZone, (With<Player>, Without<AwaitingRespawn>)>,
    doors: Query<&Door>,
    pieces: Query<&crate::maps::shifting::PieceState>,
    map: Res<MapId>,
    mut active: ResMut<ActiveZones>,
) {
    let layout = map.layout();
    let rests = crate::maps::shifting::standing_rests(pieces.iter().map(|state| (state.id(), state.phase())), layout.shifting.len());
    let joins: Vec<_> = layout
        .fixed_joins
        .iter()
        .copied()
        .chain(doors.iter().filter(|door| door.open).filter_map(|door| door.joins))
        .chain(crate::maps::shifting::open_joins(layout, &rests, &doors))
        .collect();
    let set = players
        .iter()
        .fold(ZoneSet::default(), |set, zone| set.union(active_zones(zone.0, joins.iter().copied())));
    if set != active.0 {
        active.0 = set;
    }
}

fn draw_zones(mut gizmos: Gizmos<ZoneGizmos>, zone: Single<&PlayerZone, With<LocalPlayer>>, active: Res<ActiveZones>, map: Res<MapId>) {
    for id in map.layout().zone_ids() {
        let (lo, hi) = map.layout().volume(id);
        let colour = if id == zone.0 {
            Color::WHITE
        } else if active.0.contains(id) {
            Color::srgb(0.2, 1.0, 0.3)
        } else {
            Color::srgb(0.6, 0.2, 0.2)
        };
        let centre = (lo + hi) / 2.0;
        gizmos.cube(Transform::from_translation(centre).with_scale(hi - lo), colour);
    }
}

fn spawn_debug_text(mut commands: Commands) {
    commands.spawn((
        crate::state::InRun,
        ZoneDebugText,
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(18.0),
            ..default()
        },
        TextColor(Color::WHITE),
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)),
        Node {
            position_type: PositionType::Absolute,
            left: px(16.0),
            top: px(12.0),
            ..default()
        },
        Visibility::Hidden,
    ));
}

fn debug_text(
    zone: Single<&PlayerZone, With<LocalPlayer>>,
    active: Res<ActiveZones>,
    mut text: Single<&mut Text, With<ZoneDebugText>>,
    map: Res<MapId>,
) {
    let layout = map.layout();
    let names: Vec<_> = active.0.iter().map(|zone| layout.zone_name(zone)).collect();
    text.0 = format!("Zone: {}\nActive: {}", layout.zone_name(zone.0), names.join(", "));
}

fn show_debug_text(view: Res<DebugView>, mut visibility: Single<&mut Visibility, With<ZoneDebugText>>) {
    let wanted = if view.0 { Visibility::Inherited } else { Visibility::Hidden };
    visibility.set_if_neq(wanted);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Greybox's joins that never close.
    fn joins() -> &'static [(ZoneId, ZoneId)] {
        MapId::Greybox.layout().fixed_joins
    }

    /// A Player-sized box with its feet at `(x, y, z)`.
    fn body(x: f32, y: f32, z: f32) -> (Vec3, Vec3) {
        (Vec3::new(x - 0.35, y, z - 0.35), Vec3::new(x + 0.35, y + 1.8, z + 0.35))
    }

    fn track(current: ZoneId, feet: (f32, f32, f32)) -> ZoneId {
        let (min, max) = body(feet.0, feet.1, feet.2);
        track_zone(MapId::Greybox, current, min, max)
    }

    #[test]
    fn a_zone_set_holds_every_zone_id() {
        for zone in (0..=u8::MAX).map(ZoneId) {
            let set = ZoneSet::from_iter([zone]);
            assert!(set.contains(zone));
            assert_eq!(set.iter().collect::<Vec<_>>(), [zone]);
        }
    }

    #[test]
    fn zone_volumes_of_one_map_do_not_overlap() {
        for map in MapId::ALL {
            let layout = map.layout();
            for a in layout.zone_ids() {
                for b in layout.zone_ids().filter(|&b| b != a) {
                    let ((alo, ahi), (blo, bhi)) = (layout.volume(a), layout.volume(b));
                    let overlap = alo.cmplt(bhi).all() && blo.cmplt(ahi).all();
                    assert!(!overlap, "{} overlaps {} on the {}", layout.zone_name(a), layout.zone_name(b), map.name());
                }
            }
        }
    }

    #[test]
    fn standing_in_a_room_puts_the_player_in_it() {
        assert_eq!(track(zones::greybox::START_ROOM, (0.0, 0.0, 20.0)), zones::greybox::START_ROOM);
        assert_eq!(track(zones::greybox::START_ROOM, (-20.0, 0.0, 0.0)), zones::greybox::WEST_HALL);
        assert_eq!(track(zones::greybox::START_ROOM, (0.0, 0.0, 0.0)), zones::greybox::YARD);
        assert_eq!(track(zones::greybox::START_ROOM, (-12.0, 4.0, 0.0)), zones::greybox::BALCONY);
        assert_eq!(track(zones::greybox::START_ROOM, (-10.0, 0.0, -20.0)), zones::greybox::DINING_ROOM);
        assert_eq!(track(zones::greybox::START_ROOM, (10.0, 0.0, -20.0)), zones::greybox::POWER_ROOM);
        assert_eq!(track(zones::greybox::START_ROOM, (20.0, 0.0, 0.0)), zones::greybox::EAST_HALL);
    }

    #[test]
    fn a_player_straddling_a_doorway_stays_in_the_old_zone() {
        // The Start–Yard Door is in the wall at z = 14.
        assert_eq!(track(zones::greybox::START_ROOM, (0.0, 0.0, 14.0)), zones::greybox::START_ROOM);
        assert_eq!(track(zones::greybox::YARD, (0.0, 0.0, 14.0)), zones::greybox::YARD);
    }

    #[test]
    fn a_player_changes_zone_once_fully_inside_the_new_one() {
        assert_eq!(track(zones::greybox::START_ROOM, (0.0, 0.0, 13.7)), zones::greybox::START_ROOM);
        assert_eq!(track(zones::greybox::START_ROOM, (0.0, 0.0, 13.6)), zones::greybox::YARD);
    }

    #[test]
    fn falling_from_the_balcony_moves_the_player_into_the_yard_only_once_below_it() {
        assert_eq!(track(zones::greybox::BALCONY, (-11.0, 3.0, 4.0)), zones::greybox::BALCONY);
        assert_eq!(track(zones::greybox::BALCONY, (-9.0, 1.0, 4.0)), zones::greybox::YARD);
    }

    #[test]
    fn climbing_the_ramp_keeps_the_player_in_west_hall() {
        assert_eq!(track(zones::greybox::WEST_HALL, (-15.7, 2.0, 4.0)), zones::greybox::WEST_HALL);
        assert_eq!(track(zones::greybox::WEST_HALL, (-15.7, 4.0, -2.0)), zones::greybox::WEST_HALL);
    }

    #[test]
    fn the_start_room_alone_is_active_with_every_door_shut() {
        let active = active_zones(zones::greybox::START_ROOM, joins().iter().copied());
        assert_eq!(active.iter().collect::<Vec<_>>(), vec![zones::greybox::START_ROOM]);
    }

    #[test]
    fn open_doors_activate_the_zone_on_the_other_side() {
        let active = active_zones(zones::greybox::START_ROOM, joins().iter().copied().chain([(zones::greybox::START_ROOM, zones::greybox::WEST_HALL)]));
        assert!(active.contains(zones::greybox::WEST_HALL));
        assert!(!active.contains(zones::greybox::BALCONY), "only one join away counts");
    }

    #[test]
    fn west_hall_activates_the_balcony_but_not_the_yard() {
        let active = active_zones(zones::greybox::WEST_HALL, joins().iter().copied());
        assert!(active.contains(zones::greybox::BALCONY));
        assert!(!active.contains(zones::greybox::YARD));
    }

    #[test]
    fn the_balcony_activates_west_hall_and_the_yard() {
        let active = active_zones(zones::greybox::BALCONY, joins().iter().copied());
        assert_eq!(active, ZoneSet::from_iter([zones::greybox::BALCONY, zones::greybox::WEST_HALL, zones::greybox::YARD]));
    }

    #[test]
    fn the_drop_counts_both_ways_for_activation() {
        assert!(active_zones(zones::greybox::YARD, joins().iter().copied()).contains(zones::greybox::BALCONY));
    }

    #[test]
    fn a_far_open_door_activates_nothing() {
        let active = active_zones(zones::greybox::START_ROOM, joins().iter().copied().chain([(zones::greybox::DINING_ROOM, zones::greybox::POWER_ROOM)]));
        assert_eq!(active, ZoneSet::from_iter([zones::greybox::START_ROOM]));
    }
}
