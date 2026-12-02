//! The Maps: what each is made of, as data, and how the one a Run is played on is built.
//!
//! Every Map has a `Layout`: its Zones, windows, Spawn Points, Box Locations, Wall Weapons,
//! floors, Props and path nodes. Every Map is built centred on the world's origin, so two
//! Maps' Zones overlap in space and every lookup from a point to a Zone takes the Map (ADR 0009).

use bevy::light::{EnvironmentMapLight, LightProbe, NotShadowCaster};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::weapons::arsenal::WeaponId;
use crate::economy::buy::{Buyable, Offers};
use crate::enemies::nav::Gate;
use crate::state::{GameState, InRun};
use crate::tuning::*;
use crate::weapons::wall_weapon::{WallWeapon, priced_for, wall_price};
use crate::maps::zone::{ZoneDef, ZoneId};

mod build;
pub(crate) mod cove;
pub(crate) mod door_look;
pub mod decals;
pub(crate) mod dam;
pub(crate) mod archive;
pub(crate) mod refinery;
mod fitting;
mod garnish;
pub(crate) mod greybox;
pub(crate) mod polder;
pub(crate) mod quarry;
pub(crate) mod sanatorium;
pub mod textures;
pub(crate) mod village;

use build::{Builder, Gap};
#[cfg(test)]
pub(crate) use build::{Gap as BoxGap, porting};

/// Each Map's Zones, by Map, for the code that names one.
pub(crate) mod zones {
    pub(crate) use super::greybox::zones as greybox;
    pub(crate) use super::quarry::zones as quarry;
    pub(crate) use super::village::zones as village;
    pub(crate) use super::dam::zones as dam;
    pub(crate) use super::cove::zones as cove;
    pub(crate) use super::polder::zones as polder;
    pub(crate) use super::sanatorium::zones as sanatorium;
    pub(crate) use super::archive::zones as archive;
    pub(crate) use super::refinery::zones as refinery;
}

pub use greybox::CONTROL_PLATFORM;
#[cfg(test)]
pub use greybox::PLAYER_START;

use crate::maps::darkness::lamp_flicker::LampFlicker;
use crate::maps::darkness::{Chalk, Lamp};
use std::collections::HashMap;
use crate::maps::generator::{Generator, SectionId};
use crate::maps::jump_pad::JumpPad;
use crate::maps::zipline::Zipline;
pub use crate::maps::water::{Canal, Level, Pool, TideLevel, Wading, water_at};
use crate::enemies::sapper::SapperTiming;

/// One storey.
pub(crate) const STOREY: f32 = 4.0;

/// How far a street's gas lamp lights, where a room's lights 25 m: the Village has 86 lamps.
const OUTDOOR_LAMP_RANGE: f32 = 14.0;
pub(crate) const WALL_THICKNESS: f32 = 0.4;
pub(crate) const DOOR_WIDTH: f32 = 2.4;
pub(crate) const DOOR_HEIGHT: f32 = 3.0;
const RAIL_HEIGHT: f32 = 1.1;
/// How thick a roof's parapet is. It stands as high as a rail.
const PARAPET_THICKNESS: f32 = 0.3;

/// Which Map a Run is played on. As a resource, it's the Map of the current (or just-ended) Run.
#[derive(Resource, Serialize, Deserialize, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MapId {
    /// Five rooms ringing the Yard, the Balcony, and the south wing.
    #[default]
    Greybox,
    /// An open-cast quarry climbed terrace by terrace, from the pit floor to the Headframe.
    Quarry,
    /// A village strung along its High Street and the lanes behind it, the Power at one end and
    /// Pack-a-Punch at the other.
    Village,
    /// A dam in the dark: a road along its crest, galleries inside it and a turbine hall at its
    /// foot, Pack-a-Punch in the Control Room in its middle.
    Dam,
    /// A cliffside town on four levels, climbed by stairs from the beach to a clifftop
    /// lighthouse, the Power at the lighthouse's foot and Pack-a-Punch in a cave on the shore.
    Cove,
    /// A canal town behind a sea dyke: two Canals crossed by Swing Bridges, a twin lock with
    /// Pack-a-Punch on its island, and the Power in the pumping station on the dyke.
    Polder,
    /// A hospital on a fogbound hill: wards and corridors ringing a garden court, three Wings off
    /// the ring, the Power in the boiler house and Pack-a-Punch in the operating theatre.
    Sanatorium,
    /// A flooded library under a university: three levels going down from reading halls through a ring of stack
    /// halls to a flooded cellar, the Power in its pump room and Pack-a-Punch in its strong room.
    Archive,
    /// An oil refinery at night: a grid of yards and sheds under a web of catwalks, its lanes cut by burning Fuel Lines, the Power in its
    /// control house and Pack-a-Punch on the deck at the top of its column.
    Refinery,
}

impl MapId {
    pub const ALL: [MapId; 9] =
        [MapId::Greybox, MapId::Quarry, MapId::Village, MapId::Dam, MapId::Cove, MapId::Polder, MapId::Sanatorium, MapId::Archive, MapId::Refinery];

    pub fn name(self) -> &'static str {
        match self {
            MapId::Greybox => "Greybox",
            MapId::Quarry => "Quarry",
            MapId::Village => "Village",
            MapId::Dam => "Dam",
            MapId::Cove => "Cove",
            MapId::Polder => "Polder",
            MapId::Sanatorium => "Sanatorium",
            MapId::Archive => "Archive",
            MapId::Refinery => "Refinery",
        }
    }

    /// A line on what the Map is like, for choosing it.
    pub fn blurb(self) -> &'static str {
        match self {
            MapId::Greybox => "A house round a courtyard, and a wing across the field.",
            MapId::Quarry => "A pit and its works, climbed terrace by terrace.",
            MapId::Village => "A long village of streets and lanes, walked end to end.",
            MapId::Dam => "A dam's crest, its galleries and the turbine hall at its foot.",
            MapId::Cove => "A cliffside town, climbed by stairs from the beach to its lighthouse.",
            MapId::Polder => "A canal town behind a sea dyke, its bridges and its lock leading to the pumping station.",
            MapId::Sanatorium => "A hospital on a fogbound hill, its wards sealed in turn by the Quarantine.",
            MapId::Archive => "A flooded library under a university, its stacks rolling on rails at the Players' hand.",
            MapId::Refinery => "An oil refinery at night, its lanes cut by burning Fuel Lines.",
        }
    }

    /// What the Map is made of.
    pub const fn layout(self) -> &'static Layout {
        match self {
            MapId::Greybox => &greybox::GREYBOX,
            MapId::Quarry => &quarry::QUARRY,
            MapId::Village => &village::VILLAGE,
            MapId::Dam => &dam::DAM,
            MapId::Cove => &cove::COVE,
            MapId::Polder => &polder::POLDER,
            MapId::Sanatorium => &sanatorium::SANATORIUM,
            MapId::Archive => &archive::ARCHIVE,
            MapId::Refinery => &refinery::REFINERY,
        }
    }
}

/// What one Map is made of: everything placed in it that the rest of the game reads, as data.
/// Things a system owns, like the Perk machines, the Power Switch, Pack-a-Punch and the Traps,
/// keep their spots with that system, by `MapId`.
pub struct Layout {
    /// The Map's Zones. A `ZoneId` is a Zone's place in this list, and the first is where every Run
    /// starts.
    pub zones: &'static [ZoneDef],
    /// Where each Seat's Player starts, in Seat order, all in the first Zone.
    pub seats: [Vec3; 4],
    /// The chalk outlines: each Wall Weapon, the Zone it's in, where on a wall's face its centre
    /// sits, and which way that face looks (x, z).
    pub wall_weapons: &'static [(WeaponId, ZoneId, Vec3, Vec2)],
    /// The windows, each with the Zone it lets into, its centre on the wall line at the height of the
    /// floor it lets onto, and the way out. A `BarrierId` is a window's place in this list; each is
    /// planked up by its Barrier.
    pub windows: &'static [(ZoneId, Vec3, Vec2)],
    /// The Box Locations, as `BOX_LOCATIONS` has them: the first is where every Run starts the Box.
    pub box_locations: &'static [(ZoneId, Vec3, Vec2)],
    /// The Risers, where Zombies climb out of the ground, and the Zone each serves.
    pub risers: &'static [(ZoneId, Vec3)],
    /// The Wading Points, where Zombies stand up out of Shallow Water, and the Zone each serves:
    /// a spot on the bed, as `risers` is a spot on the ground. Empty on a Map without water.
    pub wading: &'static [(ZoneId, Vec3)],
    /// The Hellhound Spawn Points: the Zone each serves and where it stands on the floor.
    pub hellhound_spawns: &'static [(ZoneId, Vec3)],
    /// The Special Spawn Points, where a Napalm or a Shrieker rises.
    pub special_spawns: &'static [(ZoneId, Vec3)],
    /// The Vents Nova Crawlers drop from: the Zone each is in, and the spot on the floor below
    /// it. Each opens `NOVA_VENT_HEIGHT` up, at the top of a one-way path-node edge to that spot.
    pub vents: &'static [(ZoneId, Vec3)],
    pub raised_floors: &'static [RaisedFloor],
    /// The Infills: solid blocks of the building standing inside a Zone against its walls or in
    /// its corners (a chimney breast, a boxed-off corner, a pier between windows), so no room is a
    /// bare box. Empty on a Map that has had no pass of them yet.
    pub infills: &'static [Infill],
    /// The steps and ramps.
    pub slopes: &'static [Slope],
    pub sunken: &'static [Sunken],
    /// The pools of still water, empty on a Map without any (see `water`).
    pub water: &'static [Pool],
    /// The Canals that pools can follow the Tide with, empty on every Map until the Tide exists.
    pub canals: &'static [Canal],
    /// The Props. Low ones (up to about 0.8 m) can be jumped onto and anything up to about 1.2 m
    /// clambered onto with a running jump; nothing a Player gets on top of lifts them out of a
    /// Zombie's reach. Tall ones are walls to weave round.
    pub props: &'static [Prop],
    /// The lamps: the Zone whose tint each takes, and where it hangs.
    pub lamps: &'static [(ZoneId, Vec3)],
    /// Joins between Zones that never close: archways, ramps and drops. A drop is one-way to walk
    /// but counts both ways for activation.
    pub fixed_joins: &'static [(ZoneId, ZoneId)],
    /// The Pieces that Shift (turn about hinges between Rests): the Swing Bridges. Empty on every
    /// Map but the Polder. A Piece's `PieceId` is its place in this list.
    pub shifting: &'static [crate::maps::shifting::Piece],
    /// The Wings the Quarantine seals, in the order it takes them: groups of Zones joined to the
    /// rest of the Map only through Quarantine Doors. A `WingId` is its place in this list. Empty
    /// on every Map but the Sanatorium.
    pub wings: &'static [Wing],
    /// The Fuel Lines: groups of Blazes that the Valves Shut and relight, in order (a `FuelLineId` is its place in this list, at
    /// most 8). Empty on every Map but the Refinery.
    pub fuel_lines: &'static [crate::maps::fire::FuelLine],
    /// The floodlights: a lens on a mast, a spot aimed at `aim` that never casts shadows and comes on with the Power, one by one (the
    /// `darkness::flood` beat). Empty on every Map but the Refinery.
    pub floods: &'static [Flood],
    /// The path nodes: a name, then where a Zombie's feet stand there (x, y, z).
    pub nav_nodes: &'static [(&'static str, f32, f32, f32)],
    /// The path-node edges, by node name. Barrier and one-way edges run from the first node to
    /// the second. Every edge is a straight walk clear of walls and Props, and a two-way edge
    /// never climbs a Ledge.
    pub nav_edges: &'static [(&'static str, &'static str, Gate)],
    /// The Jump Pads.
    pub jump_pads: &'static [JumpPad],
    /// The Ziplines: a cable from a lookout down to a lower Zone.
    pub ziplines: &'static [Zipline],
    /// When the Sappers come.
    pub sapper: SapperTiming,
    /// The Sections, each with the Zones its Generator Powers. A Zone is in at most one, and many
    /// are in none. Empty on a Map without Generators.
    pub sections: &'static [(SectionId, &'static [ZoneId])],
    /// The Generators, one per Section. A Map with any never turns its `Power` on and has no
    /// Power Switch.
    pub generators: &'static [Generator],
    /// Whether the Map has Darkness: no ambient light, close black fog, and a Zone's lamps on
    /// only while its Section is Powered (see `darkness`).
    pub darkness: bool,
    /// The Zones out of doors: open to the sky, with no ceiling, light probe or dim fog. Every
    /// other Zone is indoors.
    pub outdoor: &'static [ZoneId],
    /// Whether the Map has ceilings over its indoor Zones, and lights them with spot lamps, light
    /// probes and fog that follows the eye's Zone. The Greybox so far.
    pub roofed: bool,
    /// What the outside wears: the ground round the buildings and the faces of walls that look
    /// into no Zone. `None` leaves them in paint.
    pub outside: Option<Outside>,
    /// The way the moonlight falls.
    pub sun: Vec3,
    /// How the Map is lit and graded.
    pub look: crate::maps::look::Look,
    /// What the Map's lamps look like (a roofed Map's): a bulb everywhere but the Sanatorium (tubes) and the Archive (pendants).
    pub lamp_style: LampStyle,
    /// What a catwalk's railing looks like: a plain solid block on every Map but the Refinery, whose are open steel (the collider is the same).
    pub rail_style: RailStyle,
    /// The Zones that keep a bulb lamp on a Map whose `lamp_style` is `Tube` or `Pendant` (the Sanatorium's
    /// caged Boiler House, the Archive's cellar, whose bulbs wear a wire cage). Out-of-doors Zones' lamps are always bulbs.
    pub bulb_zones: &'static [ZoneId],
    /// The corners (x, z) of the part of the world the Map takes up: everything playable is
    /// inside it, and past its edge is Out of Bounds.
    pub plan: (Vec2, Vec2),
    /// Builds the walls, the Doors and everything else the data above doesn't cover.
    build: fn(&mut Builder),
}

/// What a lamp looks like: a glowing bulb, a fluorescent tube in a housing (the Sanatorium's), a
/// brass-rod pendant with an opal-glass globe (the Archive's), or a sodium cobra head on a post (the Refinery's yards).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LampStyle {
    Bulb,
    Tube,
    Pendant,
    Sodium,
}

/// How a railing (a wall as tall as `Builder::rail`'s) is drawn. Either way it is the same solid block to a Player, a Zombie and a bullet:
/// `Open` draws posts, rails and a kick plate over that block's collider (the Refinery's catwalks).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RailStyle {
    Solid,
    Open,
}

/// A floodlight (#568): a metal-halide spot on a mast in `zone`, at `at`, aimed at `aim`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flood {
    pub zone: ZoneId,
    pub at: Vec3,
    pub aim: Vec3,
}

/// A group of Zones that the Quarantine seals together.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wing {
    pub name: &'static str,
    pub zones: &'static [ZoneId],
}

impl Layout {
    /// What a lamp looks like: the Map's style, except in its `bulb_zones` and the Zones
    /// out of doors, which keep bulbs.
    ///
    /// A `Sodium` Map (the Refinery) has sodium posts in its ground-level yards, caged bulbs on its catwalks and in its `bulb_zones`, and
    /// tubes in its other roofed Zones.
    pub fn lamp_style_in(&self, zone: ZoneId) -> LampStyle {
        if self.lamp_style == LampStyle::Sodium {
            return if self.indoor(zone) {
                if self.bulb_zones.contains(&zone) { LampStyle::Bulb } else { LampStyle::Tube }
            } else if self.floor(zone) > self.lowest_floor() + 1.0 {
                LampStyle::Bulb
            } else {
                LampStyle::Sodium
            };
        }
        if self.indoor(zone) && !self.bulb_zones.contains(&zone) { self.lamp_style } else { LampStyle::Bulb }
    }

    /// Whether `zone` is indoors: under a roof (once its Map builds ceilings), not open to the sky.
    pub fn indoor(&self, zone: ZoneId) -> bool {
        !self.outdoor.contains(&zone)
    }

    /// The Zone every Run starts in.
    pub fn start_zone(&self) -> ZoneId {
        ZoneId(0)
    }

    /// Where the Player in Seat `seat` starts.
    pub fn seat_start(&self, seat: u8) -> Vec3 {
        self.seats[usize::from(seat) % self.seats.len()]
    }

    /// The height of the Map's lowest floor: its lowest Zone's, or the bottom of its deepest
    /// sunken floor.
    pub fn lowest_floor(&self) -> f32 {
        let zones = self.zones.iter().map(|zone| zone.floor);
        let sunken = self.sunken.iter().map(|sunken| self.floor(sunken.zone) - sunken.depth);
        zones.chain(sunken).fold(f32::INFINITY, f32::min)
    }

    /// Whether `at` is Out of Bounds: outside the Map's plan, in Deep Water, or more than
    /// `OUT_OF_BOUNDS_DROP` below its lowest floor.
    pub fn out_of_bounds(&self, tide: TideLevel, at: Vec3) -> bool {
        self.off_the_map(at) || water_at(self, tide, at) == Some(Wading::Deep)
    }

    /// Whether `at` is off the Map itself: outside its plan, or more than `OUT_OF_BOUNDS_DROP`
    /// below its lowest floor. A Player there goes Down; one in Deep Water only is Washed Up.
    pub fn off_the_map(&self, at: Vec3) -> bool {
        let (min, max) = self.plan;
        at.x < min.x || at.x > max.x || at.z < min.y || at.z > max.y || at.y < self.lowest_floor() - OUT_OF_BOUNDS_DROP
    }
}

/// Two arrays end to end.
const fn concat<T: Copy, const A: usize, const B: usize, const N: usize>(a: [T; A], b: [T; B]) -> [T; N] {
    assert!(A + B == N && A > 0);
    let mut out = [a[0]; N];
    let mut i = 0;
    while i < A {
        out[i] = a[i];
        i += 1;
    }
    while i < N {
        out[i] = b[i - A];
        i += 1;
    }
    out
}

/// Every Map's Box Locations, each Map's in a run of its own, in order: the Zone, where the Box's
/// centre sits on the floor, and which way its front faces (where the Player stands). Every Run
/// starts the Box at its Map's first.
pub const BOX_LOCATIONS: [(ZoneId, Vec3, Vec2); BEFORE_THE_REFINERY_BOXES.len() + refinery::BOX_LOCATIONS.len()] = concat(BEFORE_THE_REFINERY_BOXES, refinery::BOX_LOCATIONS);
const BEFORE_THE_REFINERY_BOXES: [(ZoneId, Vec3, Vec2); BEFORE_THE_ARCHIVE_BOXES.len() + archive::BOX_LOCATIONS.len()] = concat(BEFORE_THE_ARCHIVE_BOXES, archive::BOX_LOCATIONS);
const BEFORE_THE_ARCHIVE_BOXES: [(ZoneId, Vec3, Vec2); BEFORE_THE_SANATORIUM_BOXES.len() + sanatorium::BOX_LOCATIONS.len()] = concat(BEFORE_THE_SANATORIUM_BOXES, sanatorium::BOX_LOCATIONS);
const BEFORE_THE_SANATORIUM_BOXES: [(ZoneId, Vec3, Vec2); BEFORE_THE_POLDER_BOXES.len() + polder::BOX_LOCATIONS.len()] = concat(BEFORE_THE_POLDER_BOXES, polder::BOX_LOCATIONS);
const BEFORE_THE_POLDER_BOXES: [(ZoneId, Vec3, Vec2); BEFORE_THE_COVE_BOXES.len() + cove::BOX_LOCATIONS.len()] = concat(BEFORE_THE_COVE_BOXES, cove::BOX_LOCATIONS);
const BEFORE_THE_COVE_BOXES: [(ZoneId, Vec3, Vec2); BEFORE_THE_DAM_BOXES.len() + dam::BOX_LOCATIONS.len()] = concat(BEFORE_THE_DAM_BOXES, dam::BOX_LOCATIONS);
const BEFORE_THE_DAM_BOXES: [(ZoneId, Vec3, Vec2); GREYBOX_AND_QUARRY_BOXES.len() + village::BOX_LOCATIONS.len()] =
    concat(GREYBOX_AND_QUARRY_BOXES, village::BOX_LOCATIONS);
const GREYBOX_AND_QUARRY_BOXES: [(ZoneId, Vec3, Vec2); greybox::BOX_LOCATIONS.len() + quarry::BOX_LOCATIONS.len()] =
    concat(greybox::BOX_LOCATIONS, quarry::BOX_LOCATIONS);

impl MapId {
    /// The Map's windows, as Barriers.
    pub fn barriers(self) -> impl Iterator<Item = BarrierId> + Clone {
        (0..self.layout().windows.len()).map(|i| BarrierId(i as u8))
    }

    /// Where the Map's pump engines run, each the middle of its box: the Archive's Pump Room's two Machines (#541), for `BoilerDrone` (`audio::ambience`)
    /// to play from. Every other Map has none. Built from the Layout, so every machine has the same.
    pub fn pump_engines(self) -> impl Iterator<Item = Vec3> {
        self.machines_in(MapId::Archive, zones::archive::PUMP_ROOM)
    }

    /// Where the Refinery's pump sets run, each the middle of its box: the Compressor House's Machines (#574), for the sound ticket's `PumpDrone` to play from
    /// while the Power is on. Every other Map has none. Built from the Layout, so every machine has the same.
    pub fn pump_sets(self) -> impl Iterator<Item = Vec3> {
        self.machines_in(MapId::Refinery, zones::refinery::COMPRESSOR_HOUSE)
    }

    /// The middles of the Machine Props in `zone` of `of`, if this is that Map.
    fn machines_in(self, of: MapId, zone: ZoneId) -> impl Iterator<Item = Vec3> {
        let props = if self == of { self.layout().props } else { &[] };
        props.iter().filter(move |prop| prop.zone == zone && prop.kind == PropKind::Machine).map(|prop| prop.at + Vec3::Y * prop.size.y / 2.0)
    }

    /// The Map's Box Locations, as indices into `BOX_LOCATIONS`; the first is where every Run
    /// starts the Box.
    pub fn box_locations(self) -> std::ops::Range<usize> {
        let first = Self::ALL.iter().take_while(|&&map| map != self).map(|map| map.layout().box_locations.len()).sum();
        first..first + self.layout().box_locations.len()
    }
}

/// Every window of every Map: its Map, its Barrier and the window.
#[cfg(test)]
pub fn every_window() -> impl Iterator<Item = (MapId, BarrierId, (ZoneId, Vec3, Vec2))> {
    MapId::ALL.into_iter().flat_map(|map| map.barriers().map(move |barrier| (map, barrier, map.layout().windows[usize::from(barrier.0)])))
}

/// The middle of a window of `map`'s on the wall line, at the height of the floor it lets onto.
pub fn window_centre(map: MapId, barrier: BarrierId) -> Vec3 {
    map.layout().windows[usize::from(barrier.0)].1
}

/// Where a window's Spawn Point stands: on the floor just outside it.
pub fn window_spawn(map: MapId, barrier: BarrierId) -> Vec3 {
    let (_, _, out) = map.layout().windows[usize::from(barrier.0)];
    window_centre(map, barrier) + Vec3::new(out.x, 0.0, out.y) * WINDOW_SPAWN_OUT
}

pub(crate) const WINDOW_WIDTH: f32 = 1.6;
/// How far outside its window a window Spawn Point sits.
pub(crate) const WINDOW_SPAWN_OUT: f32 = 2.0;

/// One of the current Map's windows, each the home of one Barrier: its place in `Layout::windows`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarrierId(pub u8);

impl BarrierId {
    /// How many windows a Map could have: one for every number a `BarrierId` can be.
    pub const COUNT: usize = u8::MAX as usize + 1;
}

/// A Zone's look: flat colours for its floor, its walls and the trim along their foot and top, and
/// the tint of its lamps. The outside has one too, for the outer walls' faces and the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub floor: Color,
    pub wall: Color,
    pub trim: Color,
    pub light: Color,
}

const fn paints(floor: (f32, f32, f32), wall: (f32, f32, f32), trim: (f32, f32, f32), light: (f32, f32, f32)) -> Palette {
    Palette {
        floor: Color::srgb(floor.0, floor.1, floor.2),
        wall: Color::srgb(wall.0, wall.1, wall.2),
        trim: Color::srgb(trim.0, trim.1, trim.2),
        light: Color::srgb(light.0, light.1, light.2),
    }
}

/// What a Map's outside wears (see `Layout::outside`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outside {
    pub floor: textures::Material,
    pub wall: textures::Material,
}

/// What a Zone's floor and walls wear in place of their palette colours, once the files have
/// loaded. Trim stays in paint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaterialSet {
    pub floor: textures::Material,
    pub wall: textures::Material,
    /// The decals its walls or floor wear, if any.
    pub decals: Option<decals::DecalFamily>,
    /// The Props it dresses differently from `default_variants`, each kind with its variants.
    pub props: &'static [(PropKind, &'static [PropVariant])],
}

/// One look of a Prop kind in a Zone: the unit model laid over the Prop's box if it has one and the
/// file is on disk and fits (see `fitting`), and the material the textured box wears otherwise.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PropVariant {
    /// A unit glTF under `assets/` and its size as modelled, if there's a model yet.
    pub model: Option<(&'static str, Vec3)>,
    pub material: textures::Material,
}

const fn boxed(material: textures::Material) -> PropVariant {
    PropVariant { model: None, material }
}

/// A kitbashed unit (`tools/props`) and its size as modelled, with the box material it falls back to.
const fn kitbash(path: &'static str, size: Vec3, material: textures::Material) -> PropVariant {
    PropVariant { model: Some((path, size)), material }
}

/// How a kind looks in a Zone whose set doesn't name it: a textured box (a Pillar's is its Zone's
/// wall, set by `prop_variant`).
fn default_variants(kind: PropKind) -> &'static [PropVariant] {
    use textures::Material::*;
    const PLANKS: &[PropVariant] = &[boxed(WeatheredPlanks)];
    const STONE: &[PropVariant] = &[boxed(RockWall08)];
    const PLASTER: &[PropVariant] = &[boxed(PlasteredStoneWall)];
    const BROKEN: &[PropVariant] = &[boxed(BrokenWall)];
    const STEEL: &[PropVariant] = &[boxed(RustyMetal02)];
    const BARK: &[PropVariant] = &[boxed(BarkBrown02)];
    const SHUTTER: &[PropVariant] = &[boxed(PaintedMetalShutter)];
    const TILE: &[PropVariant] = &[boxed(LongWhiteTiles)];
    const STACK: &[PropVariant] = &[boxed(WoodTableWorn)];
    // The kitbashes: stacks of crates (3 high for the tall Props, 2 for the others), courses of
    // burlap sandbags (5 high, then 3), and the Headstone's box until a scan has been baked.
    const CRATES: &[PropVariant] = &[
        kitbash("props/crates/crate_stack_3.gltf", Vec3::new(1.179, 1.59, 1.175), WeatheredPlanks),
        kitbash("props/crates/crate_stack_2.gltf", Vec3::new(1.179, 1.06, 1.175), WeatheredPlanks),
    ];
    // The scan is baked by `tools/props/build_props.py` when a Sketchfab token is at hand.
    const HEADSTONES: &[PropVariant] = &[kitbash("props/headstone/headstone.gltf", Vec3::new(0.8, 0.9, 0.25), RockWall08)];
    const SANDBAGS: &[PropVariant] = &[
        kitbash("props/sandbags/sandbags_5.gltf", Vec3::new(1.027, 1.051, 0.836), Hessian230),
        kitbash("props/sandbags/sandbags_3.gltf", Vec3::new(1.024, 0.632, 0.834), Hessian230),
    ];
    match kind {
        PropKind::Crate => CRATES,
        PropKind::Table | PropKind::Bench | PropKind::Counter | PropKind::Shelf => PLANKS,
        PropKind::Altar => STONE,
        PropKind::Pillar => PLASTER,
        PropKind::Rubble => BROKEN,
        PropKind::Barrel | PropKind::Machine => STEEL,
        PropKind::Tree => BARK,
        PropKind::Sandbags => SANDBAGS,
        PropKind::Headstone => HEADSTONES,
        PropKind::Bed | PropKind::Trolley => STEEL,
        PropKind::Locker | PropKind::Sign => SHUTTER,
        PropKind::Tub => TILE,
        // Built by `stacks_look`, not fitted; the wood is its carcass's.
        PropKind::Stack => STACK,
        PropKind::Catalogue | PropKind::Ladder | PropKind::Globe | PropKind::Case => PLANKS,
        PropKind::Safe => STEEL,
        PropKind::Pipe | PropKind::Vehicle => STEEL,
    }
}

/// The look of Prop number `nth` of `kind` in `zone`, whose model would cover `size`: the Zone's
/// set names its variants and `nth` picks between them (the next one along if its unit model
/// can't fit `size` and another's can), falling back to the kind's default. A Pillar wears its
/// Zone's wall. `None` for a kind that stays in paint.
pub fn prop_variant(map: MapId, zone: ZoneId, kind: PropKind, nth: usize, size: Vec3) -> Option<PropVariant> {
    let set = materials(map, Some(zone));
    let listed = set.and_then(|set| set.props.iter().find(|(k, _)| *k == kind).map(|(_, variants)| *variants));
    let variants = listed.unwrap_or_else(|| default_variants(kind));
    let count = variants.len().max(1);
    let fits = |variant: &PropVariant| variant.model.is_none_or(|(_, unit)| fitting::fit(unit, size).is_some());
    let pick = (0..count).map(|k| (nth + k) % count).find(|&k| variants.get(k).is_some_and(fits)).unwrap_or(nth % count);
    let mut variant = *variants.get(pick)?;
    if kind == PropKind::Pillar && listed.is_none()
        && let Some(set) = set {
            variant.material = set.wall;
        }
    Some(variant)
}

/// A unit model under `assets/models/<id>/model.gltf`: `length` along the Prop's long axis, then
/// `height` and `depth`, the size `tools/props/props.py` stands it at. The textured box wears
/// `fallback` until it loads, and for good if the file is missing or the Prop is no fit for it.
const fn model(path: &'static str, (length, height, depth): (f32, f32, f32), fallback: textures::Material) -> PropVariant {
    PropVariant { model: Some((path, Vec3::new(length, height, depth))), material: fallback }
}

// Poly Haven's unit models (CC0), decimated to about 2k triangles or fewer by `tools/props`.
const BARREL_03: PropVariant = model("models/barrel_03/model.gltf", (0.66, 0.95, 0.66), textures::Material::RustyMetal02);
const BARREL_01: PropVariant = model("models/Barrel_01/model.gltf", (0.66, 0.95, 0.66), textures::Material::RustyMetal02);
const WINE_BARREL: PropVariant = model("models/wine_barrel_01/model.gltf", (0.68, 0.95, 0.68), textures::Material::WeatheredPlanks);
const PAINTED_TABLE: PropVariant = model("models/painted_wooden_table/model.gltf", (2.5, 0.8, 1.1), textures::Material::WeatheredPlanks);
const OFFICE_DESK: PropVariant = model("models/metal_office_desk/model.gltf", (2.0, 0.8, 1.0), textures::Material::RustyMetal02);
const WOODEN_TABLE: PropVariant = model("models/wooden_table_02/model.gltf", (1.1, 0.8, 0.8), textures::Material::WeatheredPlanks);
const DRAWER: PropVariant = model("models/vintage_wooden_drawer_01/model.gltf", (1.4, 1.0, 0.85), textures::Material::WeatheredPlanks);
const BOOKSHELF: PropVariant = model("models/wooden_bookshelf_worn/model.gltf", (1.2, 2.3, 0.6), textures::Material::WeatheredPlanks);
const CABINET: PropVariant = model("models/painted_wooden_cabinet_02/model.gltf", (1.0, 2.3, 0.65), textures::Material::WeatheredPlanks);
const METAL_RACK: PropVariant = model("models/worn_metal_rack/model.gltf", (0.95, 2.0, 0.6), textures::Material::RustyMetal02);

// The Sanatorium's (#525): seven more Poly Haven models, and eight kitbashes (tools/props/kitbash.py) for the
// gurney, the trolley, the lockers and the rest that no CC0 model stands in for.
const OLD_BED: PropVariant = model("models/old_bed_frame/model.gltf", (2.0, 1.1, 0.9), textures::Material::RustyMetal02);
const WHEELCHAIR: PropVariant = model("models/wheelchair_01/model.gltf", (1.0, 1.0, 0.75), textures::Material::RustyMetal02);
const TOOL_CART: PropVariant = model("models/tool_cart/model.gltf", (1.2, 0.949, 0.749), textures::Material::RustyMetal02);
const STEEL_SHELVES: PropVariant = model("models/steel_frame_shelves_01/model.gltf", (1.1, 2.1, 0.5), textures::Material::RustyMetal02);
/// Laid three times by the fitting as the Mortuary's drawer bank.
const DRAWER_CABINET: PropVariant = model("models/drawer_cabinet/model.gltf", (1.076, 1.8, 0.5), textures::Material::PaintedMetalShutter);
const WET_FLOOR_SIGN: PropVariant = model("models/WetFloorSign_01/model.gltf", (0.36, 0.63, 0.3), textures::Material::PaintedMetalShutter);
const DAY_BED: PropVariant = model("models/vintage_day_bed/model.gltf", (2.0, 1.1, 0.85), textures::Material::FabricPattern07);
const GURNEY: PropVariant = kitbash("props/gurney/gurney.gltf", Vec3::new(2.016, 1.044, 0.58), textures::Material::RustyMetal02);
const DRESSING_TROLLEY: PropVariant = kitbash("props/dressing_trolley/dressing_trolley.gltf", Vec3::new(0.9, 0.968, 0.53), textures::Material::MetalPlate02);
const LOCKER_BANK: PropVariant = kitbash("props/locker_bank/locker_bank.gltf", Vec3::new(1.22, 1.8, 0.5), textures::Material::PaintedMetalShutter);
const COT: PropVariant = kitbash("props/cot/cot.gltf", Vec3::new(1.25, 0.85, 0.65), textures::Material::DarkWoodenPlanks);
const MORTUARY_SLAB: PropVariant = kitbash("props/mortuary_slab/mortuary_slab.gltf", Vec3::new(2.1, 0.98, 0.75), textures::Material::MetalPlate02);
const BATH_TUB: PropVariant = kitbash("props/bath_tub/bath_tub.gltf", Vec3::new(1.74, 0.72, 0.82), textures::Material::LongWhiteTiles);
const ROCKING_HORSE: PropVariant = kitbash("props/rocking_horse/rocking_horse.gltf", Vec3::new(1.192, 1.025, 0.38), textures::Material::DarkWoodenPlanks);
const AMBULANCE: PropVariant = kitbash("props/ambulance/ambulance.gltf", Vec3::new(5.12, 2.26, 2.14), textures::Material::GreenMetalRust);

// The Archive's reading level (#540): eight Poly Haven models and eight kitbashes (tools/props), for the card catalogues, the issue
// desk, the reading tables' lamps, the lecterns, the theatre's tiers, the projector, the display cases and the Map Room's globe.
const DINING_TABLE: PropVariant = model("models/dining_table/model.gltf", (2.25, 0.88, 1.39), textures::Material::DarkPaneledWood);
const WOODEN_LADDER: PropVariant = model("models/wooden_ladder/model.gltf", (0.96, 1.335, 0.5), textures::Material::WoodTableWorn);
const GRANDFATHER_CLOCK: PropVariant = model("models/vintage_grandfather_clock_01/model.gltf", (1.0, 2.19, 0.8), textures::Material::DarkPaneledWood);
const CHALKBOARD: PropVariant = model("models/standing_chalkboard_01/model.gltf", (0.92, 1.51, 0.76), textures::Material::BlackPaintedPlanks);
const GOTHIC_CABINET: PropVariant = model("models/GothicCabinet_01/model.gltf", (1.72, 2.36, 1.13), textures::Material::DarkPaneledWood);
/// The chairs, the busts and the encyclopedias dress other Props (`garnish`): no Prop of their own, so no variant.
pub(crate) const SCHOOL_CHAIR: (&str, Vec3) = ("models/SchoolChair_01/model.gltf", Vec3::new(0.68, 1.0, 0.57));
pub(crate) const MARBLE_BUST: (&str, Vec3) = ("models/marble_bust_01/model.gltf", Vec3::new(0.3, 0.515, 0.27));
pub(crate) const ENCYCLOPEDIAS: (&str, Vec3) = ("models/book_encyclopedia_set_01/model.gltf", Vec3::new(0.55, 0.24, 0.16));
pub(crate) const READING_LAMP: (&str, Vec3) = ("props/reading_lamp/reading_lamp.gltf", Vec3::new(0.3, 0.431, 0.25));
const CARD_CATALOGUE: PropVariant = kitbash("props/card_catalogue/card_catalogue.gltf", Vec3::new(2.0, 1.5, 1.2), textures::Material::WoodTableWorn);
const ISSUE_DESK: PropVariant = kitbash("props/issue_desk/issue_desk.gltf", Vec3::new(6.141, 1.6, 6.141), textures::Material::DarkPaneledWood);
const LECTERN: PropVariant = kitbash("props/lectern/lectern.gltf", Vec3::new(0.7, 1.24, 0.589), textures::Material::DarkPaneledWood);
const THEATRE_TIERS: PropVariant = kitbash("props/theatre_bench/theatre_bench.gltf", Vec3::new(10.0, 5.4, 13.9), textures::Material::DarkPaneledWood);
const PROJECTOR: PropVariant = kitbash("props/projector/projector.gltf", Vec3::new(0.9, 1.4, 0.58), textures::Material::WoodTableWorn);
const DISPLAY_CASE: PropVariant = kitbash("props/display_case/display_case.gltf", Vec3::new(1.2, 1.02, 0.7), textures::Material::DarkPaneledWood);
const GLOBE: PropVariant = kitbash("props/globe/globe.gltf", Vec3::new(0.708, 1.284, 0.604), textures::Material::WoodTableWorn);
const PANEL_BOX: PropVariant = boxed(textures::Material::DarkPaneledWood);

// The Archive's stacks and cellar (#541): nine more kitbashes, and the reading level's wooden ladder, drawers, shelves and drums reused.
const BOOK_TROLLEY: PropVariant = kitbash("props/book_trolley/book_trolley.gltf", Vec3::new(1.02, 1.2, 0.51), textures::Material::WoodTableWorn);
const BOOK_PILE: PropVariant = kitbash("props/book_pile/book_pile.gltf", Vec3::new(1.023, 0.84, 0.759), textures::Material::BrownLeather);
const BOOK_PRESS: PropVariant = kitbash("props/book_press/book_press.gltf", Vec3::new(1.4, 1.77, 0.8), textures::Material::WoodTableWorn);
const GUILLOTINE: PropVariant = kitbash("props/guillotine/guillotine.gltf", Vec3::new(1.21, 1.342, 0.8), textures::Material::WoodTableWorn);
const SAFE: PropVariant = kitbash("props/safe/safe.gltf", Vec3::new(0.92, 1.5, 0.89), textures::Material::RustyMetal02);
const DEED_BOXES: PropVariant = kitbash("props/deed_boxes/deed_boxes.gltf", Vec3::new(1.01, 1.025, 0.6), textures::Material::GreenMetalRust);
const PUMP_ENGINE: PropVariant = kitbash("props/pump_engine/pump_engine.gltf", Vec3::new(2.83, 1.86, 1.0), textures::Material::GreenMetalRust);
/// The bucket and the candles are dressing too (`garnish` stands the candles; the bucket is a Barrel the cellar's set names).
const BUCKET: PropVariant = kitbash("props/bucket/bucket.gltf", Vec3::new(0.414, 0.567, 0.41), textures::Material::MetalPlate02);
pub(crate) const CANDLES: (&str, Vec3) = ("props/candles/candles.gltf", Vec3::new(0.234, 0.214, 0.24));
const BRICK_PIER: PropVariant = boxed(textures::Material::CastleBrick02Red);
const BLOCK_COLUMN: PropVariant = boxed(textures::Material::MedievalBlocks05);

// The Refinery's (#574): Poly Haven models for the jersey barriers, the utility boxes, the welding cart, the compressor and the jerrycans; the
// pipes' two units and the caged ladder assembled from the pieces of two catalogue models (`tools/props/assemble.py`); and five kitbashes
// (`tools/props/kitbash.py`) for the tankers, the loading arms, the transformers and the pump sets.
const JERSEY_BARRIER: PropVariant = model("models/concrete_road_barrier/model.gltf", (1.5, 0.84, 0.64), textures::Material::RebarReinforcedConcrete);
const UTILITY_BOX: PropVariant = model("models/utility_box_01/model.gltf", (0.52, 1.12, 0.43), textures::Material::GreenMetalRust);
const WELDING_CART: PropVariant = model("models/portable_welding_cart/model.gltf", (0.84, 1.56, 0.65), textures::Material::RustyMetal02);
const COMPRESSOR: PropVariant = model("models/old_military_compressor/model.gltf", (1.68, 1.18, 0.6), textures::Material::GreenMetalRust);
const JERRYCAN: PropVariant = model("models/metal_jerrycan/model.gltf", (0.36, 0.47, 0.18), textures::Material::PaintedMetalShutter);
const PIPE_MANIFOLD: PropVariant = model("models/pipe_manifold/model.gltf", (2.5, 1.15, 0.4), textures::Material::RustyMetal02);
const PIPE_RUN: PropVariant = model("models/pipe_run/model.gltf", (2.3, 0.7, 0.5), textures::Material::RustyMetal02);
const CAGE_LADDER: PropVariant = model("models/fire_escape/model.gltf", (0.86, 3.0, 0.86), textures::Material::RustyMetal02);
const TANKER: PropVariant = kitbash("props/tanker/tanker.gltf", Vec3::new(11.825, 3.015, 3.88), textures::Material::ContainerSide);
const TRANSFORMER: PropVariant = kitbash("props/transformer/transformer.gltf", Vec3::new(4.6, 2.4, 10.0), textures::Material::GreenMetalRust);
const PUMP_SET: PropVariant = kitbash("props/pump_set/pump_set.gltf", Vec3::new(2.6, 1.25, 1.0), textures::Material::BlueMetalPlate);
const LOADING_ARM: PropVariant = kitbash("props/loading_arm/loading_arm.gltf", Vec3::new(1.933, 2.55, 0.8), textures::Material::RustyMetal02);
/// The floodlights' heads (a twin pair) and the lattice mast under each (`darkness::flood`): not Props, so no variant.
pub(crate) const FLOOD_HEADS: (&str, Vec3) = ("models/flood_lights/model.gltf", Vec3::new(1.68, 0.435, 0.672));
pub(crate) const FLOOD_MAST: (&str, Vec3) = ("props/flood_mast/flood_mast.gltf", Vec3::new(1.0, 8.92, 1.0));

// Textured boxes the Sanatorium's sets name (a call can't sit in a promoted constant).
const STONE_BOX: PropVariant = boxed(textures::Material::RockWall08);
const PLANK_BOX: PropVariant = boxed(textures::Material::WeatheredPlanks);
const BOILER_BOX: PropVariant = boxed(textures::Material::GreenMetalRust);
const COAL_BOX: PropVariant = boxed(textures::Material::DarkRock);
const FABRIC_BOX: PropVariant = boxed(textures::Material::FabricPattern07);
const PIANO_BOX: PropVariant = boxed(textures::Material::BlackPaintedPlanks);
const PLATE_BOX: PropVariant = boxed(textures::Material::MetalPlate02);

/// Workbenches, racks and counters are steel in the Workshop.
const WORKSHOP_PROPS: &[(PropKind, &[PropVariant])] = &[
    (PropKind::Table, &[boxed(textures::Material::RustyMetal02)]),
    (PropKind::Shelf, &[METAL_RACK]),
    (PropKind::Counter, &[boxed(textures::Material::RustyMetal02)]),
];

/// The Prop variants a Zone's set names beyond its default look: which Poly Haven Barrels, Tables,
/// Counters and Shelves its Props wear, `nth` picking between them. Each is one that fits some Prop
/// of its kind in the Zone (tested); the rest stay textured boxes.
fn zone_props(map: MapId, zone: ZoneId) -> &'static [(PropKind, &'static [PropVariant])] {
    match (map, zone) {
        // The house.
        (MapId::Greybox, zones::greybox::START_ROOM) => &[(PropKind::Counter, &[DRAWER])],
        (MapId::Greybox, zones::greybox::WEST_HALL) => &[(PropKind::Table, &[PAINTED_TABLE]), (PropKind::Shelf, &[BOOKSHELF, CABINET])],
        (MapId::Greybox, zones::greybox::DINING_ROOM) => &[(PropKind::Table, &[PAINTED_TABLE, WOODEN_TABLE])],
        (MapId::Greybox, zones::greybox::YARD) => &[(PropKind::Barrel, &[WINE_BARREL])],
        (MapId::Greybox, zones::greybox::POWER_ROOM) => &[(PropKind::Barrel, &[BARREL_03])],
        (MapId::Greybox, zones::greybox::STOREROOM) => &[(PropKind::Shelf, &[CABINET, METAL_RACK])],
        (MapId::Greybox, zones::greybox::GENERATOR_ROOM) => &[(PropKind::Table, &[OFFICE_DESK]), (PropKind::Barrel, &[BARREL_03, BARREL_01])],
        // The Dam.
        (MapId::Dam, zones::dam::CONTROL_ROOM) => &[(PropKind::Counter, &[DRAWER]), (PropKind::Shelf, &[BOOKSHELF, CABINET])],
        (MapId::Dam, zones::dam::SWITCHGEAR_ROOM) => &[(PropKind::Shelf, &[METAL_RACK, CABINET])],
        (MapId::Dam, zones::dam::SPILLWAY_GATEHOUSE) => &[(PropKind::Shelf, &[BOOKSHELF])],
        // The Quarry.
        (MapId::Quarry, zones::quarry::QUARRY_FLOOR) | (MapId::Quarry, zones::quarry::INCLINE) => &[(PropKind::Barrel, &[BARREL_03, BARREL_01])],
        (MapId::Quarry, zones::quarry::CRUSHER_SHED) => &[(PropKind::Barrel, &[BARREL_01, BARREL_03]), (PropKind::Shelf, &[METAL_RACK])],
        // The Village.
        (MapId::Village, zones::village::INN) => &[(PropKind::Counter, &[DRAWER])],
        (MapId::Village, zones::village::BAKERY) => &[(PropKind::Table, &[PAINTED_TABLE, WOODEN_TABLE])],
        (MapId::Village, zones::village::SCHOOLHOUSE) => &[(PropKind::Table, &[WOODEN_TABLE])],
        (MapId::Village, zones::village::WEST_END) | (MapId::Village, zones::village::EAST_END) => &[(PropKind::Barrel, &[BARREL_01, WINE_BARREL])],
        (MapId::Village, zones::village::BACK_LANE) | (MapId::Village, zones::village::CHURCH_LANE) => &[(PropKind::Barrel, &[WINE_BARREL])],
        // The Cove and the Polder.
        (MapId::Cove, zones::cove::FISH_MARKET) | (MapId::Polder, zones::polder::TOWN_SQUARE) => &[(PropKind::Counter, &[DRAWER])],
        (MapId::Cove, zones::cove::TAVERNA) | (MapId::Cove, zones::cove::KEEPERS_COTTAGE) => &[(PropKind::Table, &[WOODEN_TABLE])],
        (MapId::Polder, zones::polder::LOCK_YARD) => &[(PropKind::Barrel, &[WINE_BARREL])],
        // The Sanatorium (#505 §7): what each Zone's Props wear. The kinds it doesn't name stay planks,
        // steel or stone boxes. nth picks between variants, the one whose unit fits the Prop size first.
        (MapId::Sanatorium, zones::sanatorium::ENTRANCE_HALL) => &[(PropKind::Counter, &[DRAWER]), (PropKind::Trolley, &[WHEELCHAIR])],
        (MapId::Sanatorium, zones::sanatorium::FORECOURT) => &[(PropKind::Pillar, &[STONE_BOX]), (PropKind::Machine, &[AMBULANCE])],
        (MapId::Sanatorium, zones::sanatorium::WEST_CORRIDOR) | (MapId::Sanatorium, zones::sanatorium::EAST_CORRIDOR) => &[(PropKind::Trolley, &[WHEELCHAIR, DRESSING_TROLLEY]), (PropKind::Sign, &[WET_FLOOR_SIGN])],
        (MapId::Sanatorium, zones::sanatorium::GARDEN_COURT) => &[(PropKind::Pillar, &[PLANK_BOX])],
        (MapId::Sanatorium, zones::sanatorium::REFECTORY) => &[(PropKind::Table, &[PAINTED_TABLE])],
        (MapId::Sanatorium, zones::sanatorium::BOILER_HOUSE) => &[
            (PropKind::Machine, &[BOILER_BOX]),
            (PropKind::Rubble, &[COAL_BOX]),
            (PropKind::Barrel, &[BARREL_03, BARREL_01]),
            (PropKind::Trolley, &[TOOL_CART]),
        ],
        (MapId::Sanatorium, zones::sanatorium::MORTUARY) => &[(PropKind::Bed, &[MORTUARY_SLAB]), (PropKind::Locker, &[DRAWER_CABINET, LOCKER_BANK])],
        (MapId::Sanatorium, zones::sanatorium::LONG_WARD) | (MapId::Sanatorium, zones::sanatorium::ISOLATION_WARD) | (MapId::Sanatorium, zones::sanatorium::SUN_ROOF) => &[(PropKind::Bed, &[OLD_BED]), (PropKind::Shelf, &[FABRIC_BOX])],
        (MapId::Sanatorium, zones::sanatorium::DAY_ROOM) => &[
            (PropKind::Bed, &[DAY_BED]),
            (PropKind::Bench, &[FABRIC_BOX]),
            (PropKind::Counter, &[PIANO_BOX]),
        ],
        (MapId::Sanatorium, zones::sanatorium::BATH_HALL) => &[(PropKind::Tub, &[BATH_TUB])],
        (MapId::Sanatorium, zones::sanatorium::TREATMENT_ROOM) => &[(PropKind::Machine, &[PLATE_BOX]), (PropKind::Bed, &[GURNEY])],
        (MapId::Sanatorium, zones::sanatorium::CHILDRENS_WARD) => &[(PropKind::Bed, &[COT]), (PropKind::Bench, &[ROCKING_HORSE])],
        (MapId::Sanatorium, zones::sanatorium::UPPER_LANDING) => &[(PropKind::Shelf, &[STEEL_SHELVES]), (PropKind::Trolley, &[WHEELCHAIR])],
        (MapId::Sanatorium, zones::sanatorium::OPERATING_THEATRE) => &[(PropKind::Trolley, &[DRESSING_TROLLEY])],
        // The Archive's reading level (#540 section 9): what each Zone's Props wear. The Catalogue Hall's trolleys are book trolleys (#541);
        // a plinth (a Pillar) carries a bust (`garnish`).
        (MapId::Archive, zones::archive::CATALOGUE_HALL) => &[
            (PropKind::Catalogue, &[CARD_CATALOGUE]),
            (PropKind::Shelf, &[GRANDFATHER_CLOCK]),
            (PropKind::Trolley, &[BOOK_TROLLEY]),
            (PropKind::Pillar, &[PANEL_BOX]),
        ],
        (MapId::Archive, zones::archive::READING_ROOM) => &[
            (PropKind::Table, &[DINING_TABLE, ISSUE_DESK]),
            (PropKind::Pillar, &[PANEL_BOX]),
            (PropKind::Case, &[DISPLAY_CASE]),
            (PropKind::Shelf, &[GRANDFATHER_CLOCK]),
            (PropKind::Ladder, &[WOODEN_LADDER]),
        ],
        (MapId::Archive, zones::archive::MAP_ROOM) => &[
            (PropKind::Counter, &[DRAWER]),
            (PropKind::Globe, &[GLOBE]),
            (PropKind::Table, &[LECTERN]),
            (PropKind::Shelf, &[GOTHIC_CABINET, BOOKSHELF]),
        ],
        (MapId::Archive, zones::archive::LECTURE_THEATRE) => &[
            (PropKind::Bench, &[THEATRE_TIERS]),
            (PropKind::Table, &[LECTERN, PROJECTOR]),
            (PropKind::Sign, &[CHALKBOARD]),
        ],
        // The stacks level and the cellar (#541 section 9). A ring hall's ladder stands against a fixed stack, its trolley and its book pile (a
        // Crate) on a wall; the Bindery's presses and guillotine are Machines, its work benches the small table laid once and its drying rack a
        // metal rack; the cellar's piers are castle brick and the Undercroft's columns medieval blocks (the Zone's wall, named so the Pillar
        // keeps them); the deed boxes are Crates (a rack laid twice, a stack once); the Pump Room's engines are Machines.
        (MapId::Archive, zones::archive::OLD_STACKS) | (MapId::Archive, zones::archive::FOLIO_STACKS) | (MapId::Archive, zones::archive::PERIODICAL_STACKS) | (MapId::Archive, zones::archive::NEW_STACKS) => &[
            (PropKind::Ladder, &[WOODEN_LADDER]),
            (PropKind::Trolley, &[BOOK_TROLLEY]),
            (PropKind::Crate, &[BOOK_PILE]),
        ],
        (MapId::Archive, zones::archive::BINDERY) => &[(PropKind::Machine, &[BOOK_PRESS, GUILLOTINE]), (PropKind::Bench, &[WOODEN_TABLE]), (PropKind::Shelf, &[METAL_RACK])],
        (MapId::Archive, zones::archive::WELL_STAIR) => &[(PropKind::Crate, &[BOOK_PILE])],
        (MapId::Archive, zones::archive::FLOODED_CELLAR) => &[(PropKind::Pillar, &[BRICK_PIER]), (PropKind::Barrel, &[BUCKET])],
        (MapId::Archive, zones::archive::UNDERCROFT) => &[(PropKind::Pillar, &[BLOCK_COLUMN]), (PropKind::Crate, &[DEED_BOXES])],
        (MapId::Archive, zones::archive::STRONG_ROOM) => &[(PropKind::Safe, &[SAFE]), (PropKind::Crate, &[DEED_BOXES]), (PropKind::Case, &[DISPLAY_CASE])],
        (MapId::Archive, zones::archive::PUMP_ROOM) => &[(PropKind::Machine, &[PUMP_ENGINE]), (PropKind::Barrel, &[BARREL_01, BARREL_03]), (PropKind::Shelf, &[METAL_RACK])],
        // The Refinery's (#574, #510 section 8). Jersey barriers are Sandbags, drums Barrels, jerrycans Crates, racks Shelves, desks Tables; a Machine
        // is whichever of its Zone's units fits it (the sizes tell the welding cart from the compressor, the transformers from the cabinets);
        // the tanks, the column and the sleepers are the plant's own look (`refinery::plant`), not these.
        (MapId::Refinery, zones::refinery::GATEHOUSE) => &[(PropKind::Sandbags, &[JERSEY_BARRIER]), (PropKind::Machine, &[UTILITY_BOX]), (PropKind::Barrel, &[BARREL_03, BARREL_01])],
        (MapId::Refinery, zones::refinery::TANKER_DOCK) => &[(PropKind::Vehicle, &[TANKER]), (PropKind::Machine, &[LOADING_ARM]), (PropKind::Barrel, &[BARREL_01, BARREL_03]), (PropKind::Crate, &[JERRYCAN])],
        (MapId::Refinery, zones::refinery::FITTING_SHOP) => &[(PropKind::Machine, &[WELDING_CART, COMPRESSOR]), (PropKind::Shelf, &[METAL_RACK]), (PropKind::Table, &[OFFICE_DESK]), (PropKind::Crate, &[JERRYCAN])],
        (MapId::Refinery, zones::refinery::TANK_FARM) => &[(PropKind::Barrel, &[BARREL_03, BARREL_01]), (PropKind::Ladder, &[CAGE_LADDER]), (PropKind::Machine, &[UTILITY_BOX])],
        (MapId::Refinery, zones::refinery::RACK_ROAD) => &[(PropKind::Pipe, &[PIPE_MANIFOLD, PIPE_RUN]), (PropKind::Barrel, &[BARREL_03, BARREL_01]), (PropKind::Machine, &[UTILITY_BOX])],
        (MapId::Refinery, zones::refinery::COMPRESSOR_HOUSE) => &[(PropKind::Machine, &[PUMP_SET]), (PropKind::Pipe, &[PIPE_MANIFOLD]), (PropKind::Shelf, &[METAL_RACK])],
        (MapId::Refinery, zones::refinery::FLARE_YARD) => &[(PropKind::Barrel, &[BARREL_01, BARREL_03]), (PropKind::Sandbags, &[JERSEY_BARRIER]), (PropKind::Pipe, &[PIPE_MANIFOLD])],
        (MapId::Refinery, zones::refinery::COLUMN_YARD) => &[(PropKind::Pipe, &[PIPE_MANIFOLD]), (PropKind::Machine, &[UTILITY_BOX, COMPRESSOR]), (PropKind::Barrel, &[BARREL_03, BARREL_01])],
        (MapId::Refinery, zones::refinery::SUBSTATION) => &[(PropKind::Machine, &[TRANSFORMER, UTILITY_BOX])],
        (MapId::Refinery, zones::refinery::CONTROL_HOUSE) => &[(PropKind::Table, &[OFFICE_DESK]), (PropKind::Machine, &[UTILITY_BOX])],
        (MapId::Refinery, zones::refinery::COLUMN_PLATFORM) => &[(PropKind::Machine, &[UTILITY_BOX])],
        _ => &[],
    }
}

/// The material set of a Zone, or of the outside for `None`. Neighbouring Zones differ by family
/// (plaster, tile, brick, tin, stone) more than by colour. Zones without one stay in their palette.
pub fn materials(map: MapId, zone: Option<ZoneId>) -> Option<MaterialSet> {
    use decals::DecalFamily::*;
    use textures::Material::*;
    let zone = (map, zone?);
    let (floor, wall, decals, props): (_, _, _, &'static [(PropKind, &'static [PropVariant])]) = match zone {
        // Ruined: bare dark boards and plaster coming off the lath, streaked with damp.
        (MapId::Greybox, zones::greybox::START_ROOM) => (DarkWoodenPlanks, DamagedPlaster, Some(Leaks), &[]),
        // Tiled: chequered tiles under damp, mossy plaster.
        (MapId::Greybox, zones::greybox::WEST_HALL) => (FloorTiles06, WornMossyPlasterwall, Some(Leaks), &[]),
        // Peeling: diagonal parquet, cracked red paint.
        (MapId::Greybox, zones::greybox::DINING_ROOM) => (DiagonalParquet, PeelingPaintedWall, Some(Leaks), &[]),
        // Brick underfoot and either side.
        (MapId::Greybox, zones::greybox::PASSAGE) => (WornBrickFloor, BrickWall001, None, &[]),
        // Rusty tin: concrete with oil on it, and corrugated iron.
        (MapId::Greybox, zones::greybox::WORKSHOP) => (ConcreteFloor02, RustyCorrugatedIron, Some(OilStains), WORKSHOP_PROPS),
        // Cobbled: mossy cobbles (the sunken garden too), and the house's plastered stone outer faces.
        (MapId::Greybox, zones::greybox::YARD) => (MossyCobblestone, PlasteredStoneWall, None, &[]),
        // The Dam, in families that change from Zone to Zone: asphalt and precast slab on the crest,
        // poured concrete in the galleries (ribbed, layered, mossy), painted steel in the Control
        // Room and Switchgear Room, oily slab and tile in the Turbine Hall, rough-cast in the rest.
        (MapId::Dam, zones::dam::CREST_ROAD) => (AsphaltFloor, ConcreteSlabWall02, None, &[]),
        (MapId::Dam, zones::dam::TOWER_HEAD) => (ConcreteFloor02, ConcreteWall006, None, &[]),
        (MapId::Dam, zones::dam::SPILLWAY_GATEHOUSE) => (PaintedConcrete, ConcreteWall007, None, &[]),
        (MapId::Dam, zones::dam::GATE_SHAFT) => (DamagedConcreteFloor03, RibbedConcreteWall, Some(Leaks), &[]),
        (MapId::Dam, zones::dam::INTAKE_GALLERY) => (SmoothConcreteFloor, ConcreteLayers02, Some(Leaks), &[]),
        (MapId::Dam, zones::dam::SPILLWAY_GALLERY) => (BrushedConcrete04, ConcreteWall008, Some(Leaks), &[]),
        (MapId::Dam, zones::dam::CONTROL_ROOM) => (OldMosaicFloor, BlueMetalPlate, None, &[]),
        (MapId::Dam, zones::dam::SWITCHGEAR_ROOM) => (MetalPlate02, GreenMetalRust, None, &[]),
        (MapId::Dam, zones::dam::PENSTOCK_TUNNEL) => (GranularConcrete, RockEmbeddedConcreteWall, None, &[]),
        (MapId::Dam, zones::dam::TURBINE_HALL) => (HangarConcreteFloor, ConcreteTileFacade, Some(OilStains), &[]),
        (MapId::Dam, zones::dam::SPILLWAY_STAIR) => (WornConcreteFloor, ConcreteBlockWall02, None, &[]),
        (MapId::Dam, zones::dam::DRAINAGE_GALLERY) => (CrackedConcrete, ConcreteMoss, Some(Leaks), &[]),
        // The Greybox's far side. East Hall is a chapel: mosaic under pale sandstone blocks, damp
        // coming through. The Power Room is steel plate over oily hangar concrete, to set it off
        // from the chapel and the Dining Room beside it. The Tunnel is wet, mossy poured concrete.
        (MapId::Greybox, zones::greybox::EAST_HALL) => (OldMosaicFloor, WhiteSandstoneBricks03, Some(Leaks), &[]),
        (MapId::Greybox, zones::greybox::POWER_ROOM) => (HangarConcreteFloor, BlueMetalPlate, Some(OilStains), &[]),
        (MapId::Greybox, zones::greybox::TUNNEL) => (WornConcreteFloor, ConcreteMoss, Some(Leaks), &[]),
        // The south wing, Workshop (tin) to Storeroom (whitewash on boards) to Generator Room (steel
        // plate under rusted green panels).
        (MapId::Greybox, zones::greybox::STOREROOM) => (WeatheredPlanks, WhitePlasterRough01, None, &[]),
        (MapId::Greybox, zones::greybox::GENERATOR_ROOM) => (MetalPlate02, GreenMetalRust, None, &[]),
        // The Balcony: boards under broken render, open to the night.
        (MapId::Greybox, zones::greybox::BALCONY) => (WeatheredPlanks, BrokenWall, None, &[]),
        // The Village, in families that change from street to street: cobbles in the Market,
        // rutted mud in the Ends (between rendered fronts, the beams being trim), grass and flint
        // in the Back Lane, brick along the Mill Lane, hedges along the Church Lane; dark boards in
        // the Inn, flags in the Church, grass over the Orchard and the Graveyard.
        (MapId::Village, zones::village::INN) => (DarkWoodenPlanks, WeatheredPlanks, None, &[]),
        (MapId::Village, zones::village::MARKET) => (MossyCobblestone, PlasteredStoneWall, None, &[]),
        (MapId::Village, zones::village::WEST_END) => (MuddyTracks, DamagedPlaster, None, &[]),
        (MapId::Village, zones::village::EAST_END) => (MuddyTracks, PeelingPaintedWall, None, &[]),
        (MapId::Village, zones::village::BACK_LANE) => (LeafyGrass, RockWall05, None, &[]),
        (MapId::Village, zones::village::MILL_LANE) => (MuddyTracks, BrickWall001, None, &[]),
        (MapId::Village, zones::village::CHURCH_LANE) => (MossyCobblestone, LeafyGrass, None, &[]),
        (MapId::Village, zones::village::MILL) => (ConcreteFloor02, WornMossyPlasterwall, Some(Leaks), &[]),
        (MapId::Village, zones::village::SMITHY) => (DamagedConcreteFloor03, RockWall08, None, &[]),
        (MapId::Village, zones::village::BAKERY) => (WornBrickFloor, PlasteredStoneWall, None, &[]),
        (MapId::Village, zones::village::SCHOOLHOUSE) => (DiagonalParquet, DamagedPlaster, None, &[]),
        (MapId::Village, zones::village::CHURCH) => (SlateFloor02, RockWall08, Some(Leaks), &[]),
        (MapId::Village, zones::village::ORCHARD) => (LeafyGrass, RockWall05, None, &[]),
        (MapId::Village, zones::village::GRAVEYARD) => (GrassGround, RockWall08, None, &[]),
        // The Cove, a Mediterranean fishing town, in families that change from Zone to Zone: sand,
        // shingle and cave rock on the Shore; weathered timber in the Boathouse; whitewash and ochre
        // render over cobbles and terracotta in the town; whitewashed towers and grey headland stone.
        (MapId::Cove, zones::cove::STRAND) => (CoastSand04, PlasteredStoneWall, None, &[]),
        (MapId::Cove, zones::cove::SEA_CAVE) => (RockWall08, RockWall08, Some(Leaks), &[]),
        (MapId::Cove, zones::cove::SHINGLE) => (SandyGravel02, WornMossyPlasterwall, None, &[]),
        (MapId::Cove, zones::cove::BOATHOUSE) => (WeatheredPlanks, WeatheredPlanks, None, &[]),
        (MapId::Cove, zones::cove::WASHHOUSE) => (MossyCobblestone, WhiteStucco, Some(Leaks), &[]),
        (MapId::Cove, zones::cove::LOWER_LANE) => (CobblestoneFloor02, WhiteStucco, None, &[]),
        (MapId::Cove, zones::cove::FISH_MARKET) => (WornBrickFloor, PlasteredStoneWall, None, &[]),
        (MapId::Cove, zones::cove::TAVERNA) => (TerracottaFloorTiles, YellowStoneWall, None, &[]),
        (MapId::Cove, zones::cove::CHAPEL) => (FloorTiles06, RockWall08, Some(Leaks), &[]),
        (MapId::Cove, zones::cove::PIAZZA) => (MossyCobblestone, YellowStoneWall, None, &[]),
        (MapId::Cove, zones::cove::UPPER_LANE) => (CobblestoneFloor02, PlasteredStoneWall, None, &[]),
        (MapId::Cove, zones::cove::PENSIONE) => (DiagonalParquet, YellowStoneWall, None, &[]),
        (MapId::Cove, zones::cove::LIGHTHOUSE) => (OldMosaicFloor, WhiteStucco, Some(Leaks), &[]),
        (MapId::Cove, zones::cove::LIGHTHOUSE_YARD) => (SandyGravel02, RockWall08, None, &[]),
        (MapId::Cove, zones::cove::KEEPERS_COTTAGE) => (DarkWoodenPlanks, WhiteStucco, None, &[]),
        (MapId::Cove, zones::cove::BATTERY) => (CobblestoneFloor02, RockWall08, None, &[]),
        // The Quarry, pit to headframe: raw rock over pale grit, ballast under soot-black timber,
        // corrugated iron and brass tile in the sheds, the offices' parquet, clay-grey rock cutting.
        (MapId::Quarry, zones::quarry::PUMP_HOUSE) => (CrackedConcrete, BrickWall001, Some(Leaks), &[]),
        (MapId::Quarry, zones::quarry::QUARRY_FLOOR) => (GravelGround01, DarkRock, None, &[]),
        (MapId::Quarry, zones::quarry::RAIL_YARD) => (GrayRocks, BlackPaintedPlanks, None, &[]),
        (MapId::Quarry, zones::quarry::CRUSHER_SHED) => (HangarConcreteFloor, RustyCorrugatedIron, Some(OilStains), &[]),
        (MapId::Quarry, zones::quarry::WINDING_HOUSE) => (CheckeredPavementTiles, ConcreteTileFacade, None, &[]),
        (MapId::Quarry, zones::quarry::OFFICES) => (DiagonalParquet, PeelingPaintedWall, Some(Leaks), &[]),
        (MapId::Quarry, zones::quarry::HEADFRAME) => (MetalPlate02, BlueMetalPlate, None, &[]),
        (MapId::Quarry, zones::quarry::INCLINE) => (WeatheredPlanks, RockWall08, None, &[]),
        (MapId::Quarry, zones::quarry::LOADING_DOCK) => (WornConcreteFloor, GreenMetalRust, Some(OilStains), &[]),
        // The Polder: stone setts, grey and red brick, tarred timber and whitewash, each Zone
        // differing from its neighbours by family.
        (MapId::Polder, zones::polder::TOWN_SQUARE) => (CobblestoneFloor06, DarkBrickWall, None, &[]),
        (MapId::Polder, zones::polder::WEIGH_HOUSE) => (DarkWoodenPlanks, BeigeWall001, None, &[]),
        (MapId::Polder, zones::polder::BREWERY) => (WornBrickFloor, CastleBrick02Red, None, &[]),
        (MapId::Polder, zones::polder::CHEESE_MARKET) => (MossyCobblestone, BeigeWall001, None, &[]),
        (MapId::Polder, zones::polder::ALMSHOUSE_COURT) => (MossyCobblestone, BrickWall001, None, &[]),
        (MapId::Polder, zones::polder::WINDMILL) => (WornBrickFloor, PlasteredStoneWall, None, &[]),
        (MapId::Polder, zones::polder::WAREHOUSE) => (WeatheredPlanks, BlackPaintedPlanks, Some(Leaks), &[]),
        (MapId::Polder, zones::polder::LOCK_YARD) => (WornConcreteFloor, BlackPaintedPlanks, None, &[]),
        (MapId::Polder, zones::polder::SLUICE_HOUSE) => (MetalPlate02, FloorTiles06, None, &[]),
        (MapId::Polder, zones::polder::TOLL_QUAY) => (DarkWoodenPlanks, BlackPaintedPlanks, None, &[]),
        (MapId::Polder, zones::polder::SHIPYARD) => (WeatheredPlanks, CastleBrick02Red, None, &[]),
        (MapId::Polder, zones::polder::COAL_YARD) => (AsphaltFloor, DarkBrickWall, None, &[]),
        (MapId::Polder, zones::polder::HERRING_QUAY) => (BlackPaintedPlanks, WeatheredPlanks, None, &[]),
        (MapId::Polder, zones::polder::CUSTOMS_HOUSE) => (DiagonalParquet, BrickWall001, None, &[]),
        (MapId::Polder, zones::polder::DYKE_ROAD) => (WornConcreteFloor, ConcreteBlockWall02, None, &[]),
        (MapId::Polder, zones::polder::PUMPING_STATION) => (HangarConcreteFloor, ConcreteTileFacade, Some(OilStains), &[]),
        // The Sanatorium: the west half ward green (green gloss paint, linoleum, wood), the east half
        // white tile gone green-grey, each Zone differing from its joined neighbours in the family of
        // its floor or wall.
        (MapId::Sanatorium, zones::sanatorium::ENTRANCE_HALL) => (OldMosaicFloor, WhiteSandstoneBricks03, Some(Leaks), &[]),
        (MapId::Sanatorium, zones::sanatorium::FORECOURT) => (GravelGround01, PlasteredStoneWall, None, &[]),
        (MapId::Sanatorium, zones::sanatorium::WEST_CORRIDOR) => (OldLinoleumFlooring01, PaintedPlaster003, None, &[]),
        (MapId::Sanatorium, zones::sanatorium::EAST_CORRIDOR) => (DirtyTiles, LongWhiteTiles, None, &[]),
        (MapId::Sanatorium, zones::sanatorium::GARDEN_COURT) => (LeafyGrass, WornMossyPlasterwall, None, &[]),
        (MapId::Sanatorium, zones::sanatorium::REFECTORY) => (FloorTiles06, DamagedPlaster, Some(Leaks), &[]),
        (MapId::Sanatorium, zones::sanatorium::BOILER_HOUSE) => (HangarConcreteFloor, BrickWall001, Some(OilStains), &[]),
        (MapId::Sanatorium, zones::sanatorium::MORTUARY) => (SmoothConcreteFloor, Tiles133D, Some(Leaks), &[]),
        (MapId::Sanatorium, zones::sanatorium::LONG_WARD) => (SmoothConcreteFloor, WornMossyPlasterwall, Some(Leaks), &[]),
        (MapId::Sanatorium, zones::sanatorium::DAY_ROOM) => (DarkWoodenPlanks, DecrepitWallpaper, Some(Leaks), &[]),
        (MapId::Sanatorium, zones::sanatorium::BATH_HALL) => (WornConcreteFloor, Tiles132D, Some(Leaks), &[]),
        (MapId::Sanatorium, zones::sanatorium::TREATMENT_ROOM) => (WornTileFloor, LongWhiteTiles, None, &[]),
        (MapId::Sanatorium, zones::sanatorium::UPPER_LANDING) => (DiagonalParquet, PeelingPaintedWall, None, &[]),
        (MapId::Sanatorium, zones::sanatorium::OPERATING_THEATRE) => (OldMosaicFloor, Tiles133D, None, &[]),
        (MapId::Sanatorium, zones::sanatorium::SUN_ROOF) => (AsphaltFloor, ConcreteMoss, None, &[]),
        (MapId::Sanatorium, zones::sanatorium::ISOLATION_WARD) => (SmoothConcreteFloor, Tiles053, Some(Leaks), &[]),
        (MapId::Sanatorium, zones::sanatorium::CHILDRENS_WARD) => (WeatheredPlanks, DecrepitWallpaper, Some(Leaks), &[]),
        // The Archive (#515 §1): old wood, stone and plaster, each Zone differing from its joined neighbours in the family of its
        // floor or wall. Pages (loose sheets of Paper006) lie on the reading halls' and stack halls' floors, ink spills in the Bindery,
        // damp runs down the cellar's walls.
        (MapId::Archive, zones::archive::CATALOGUE_HALL) => (MonasteryStoneFloor, DarkPaneledWood, Some(Pages), &[]),
        (MapId::Archive, zones::archive::READING_ROOM) => (HerringboneParquet, DarkPaneledWood, Some(Pages), &[]),
        (MapId::Archive, zones::archive::MAP_ROOM) => (OldWoodenFloor02, WornPlasterWall, Some(Pages), &[]),
        (MapId::Archive, zones::archive::LECTURE_THEATRE) => (DarkWoodenPlanks, PlasteredStoneWall, Some(Pages), &[]),
        (MapId::Archive, zones::archive::OLD_STACKS) => (OldWoodenFloor02, CastleBrick02Red, Some(Pages), &[]),
        // Slate, not the plan's diagonal parquet: the Map Room above has wood over the same plaster, and D3 joins them.
        (MapId::Archive, zones::archive::FOLIO_STACKS) => (SlateFloor02, WornPlasterWall, Some(Pages), &[]),
        (MapId::Archive, zones::archive::PERIODICAL_STACKS) => (OldWoodenFloor02, CastleBrick02Red, Some(Pages), &[]),
        (MapId::Archive, zones::archive::NEW_STACKS) => (SmoothConcreteFloor, WhitePlasterRough01, Some(Pages), &[]),
        (MapId::Archive, zones::archive::BINDERY) => (WornBrickFloor, DamagedPlaster, Some(OilStains), &[]),
        (MapId::Archive, zones::archive::WELL_STAIR) => (MonasteryStoneFloor, MedievalBlocks05, Some(Leaks), &[]),
        (MapId::Archive, zones::archive::FLOODED_CELLAR) => (WornBrickFloor, DarkBrickWall, Some(Leaks), &[]),
        (MapId::Archive, zones::archive::UNDERCROFT) => (SlateFloor02, MedievalBlocks05, Some(Leaks), &[]),
        (MapId::Archive, zones::archive::STRONG_ROOM) => (SmoothConcreteFloor, MetalPlate02, None, &[]),
        (MapId::Archive, zones::archive::PUMP_ROOM) => (HangarConcreteFloor, BrickWall001, Some(OilStains), &[]),
        // The Refinery (#510 §1): the blast wall is one rebar concrete all round, so the nine yards and sheds checkerboard across their Doors
        // by their floors (Concrete over Dirt over Concrete...) and the sheds by their walls (steel). The catwalk web is all steel, so there
        // joined Zones differ by material, not family. Oil on the yards' and Compressor House's floors, damp in the Tank Farm, soot where the
        // flare and the furnace burn.
        (MapId::Refinery, zones::refinery::GATEHOUSE) => (AsphaltFloor, RebarReinforcedConcrete, Some(OilStains), &[]),
        (MapId::Refinery, zones::refinery::TANKER_DOCK) => (TarredGravel, RebarReinforcedConcrete, Some(OilStains), &[]),
        (MapId::Refinery, zones::refinery::FITTING_SHOP) => (ConcreteFloor02, CorrugatedIron03, Some(OilStains), &[]),
        (MapId::Refinery, zones::refinery::TANK_FARM) => (CrackedConcrete, RebarReinforcedConcrete, Some(Leaks), &[]),
        (MapId::Refinery, zones::refinery::RACK_ROAD) => (TarredGravel, RebarReinforcedConcrete, Some(OilStains), &[]),
        (MapId::Refinery, zones::refinery::COMPRESSOR_HOUSE) => (MetalPlate, RustyCorrugatedIron, Some(OilStains), &[]),
        (MapId::Refinery, zones::refinery::FLARE_YARD) => (BurnedGround01, RebarReinforcedConcrete, Some(Soot), &[]),
        (MapId::Refinery, zones::refinery::COLUMN_YARD) => (WornConcreteFloor, RebarReinforcedConcrete, Some(Soot), &[]),
        (MapId::Refinery, zones::refinery::SUBSTATION) => (GravelGround01, RebarReinforcedConcrete, None, &[]),
        (MapId::Refinery, zones::refinery::RACK_WALK) => (MetalPlate, RustyMetal04, None, &[]),
        (MapId::Refinery, zones::refinery::TANK_WALK) => (MetalGrateRusty, RustyMetal02, None, &[]),
        (MapId::Refinery, zones::refinery::PIPE_BRIDGE) => (MetalGrateRusty, GreenMetalRust, None, &[]),
        (MapId::Refinery, zones::refinery::COLUMN_PLATFORM) => (MetalGrateRusty, RustyMetal04, None, &[]),
        (MapId::Refinery, zones::refinery::TOWER_DECK) => (MetalPlate, BlueMetalPlate, None, &[]),
        (MapId::Refinery, zones::refinery::CONTROL_HOUSE) => (PaintedConcrete, ContainerSide, None, &[]),
        (map, zone) => unreachable!("the {} has no Zone {}", map.name(), zone.0),
    };
    let props = if props.is_empty() { zone_props(map, zone.1) } else { props };
    Some(MaterialSet { floor, wall, decals, props })
}

/// What the floor under `feet` on `map` is made of, for footsteps: the floor of the Zone they're in,
/// or of the Map's outside when they're in none. `None` if neither has a material.
pub fn floor_family(map: MapId, feet: Vec3) -> Option<crate::audio::cues::FloorFamily> {
    let floor = match crate::enemies::nav::zone_at(map, feet + Vec3::Y * 0.1) {
        Some(zone) => materials(map, Some(zone))?.floor,
        None => map.layout().outside?.floor,
    };
    Some(floor.family())
}

/// The palette of a Zone, or of the outside for `None`.
pub fn palette(map: MapId, zone: Option<ZoneId>) -> Palette {
    match zone.map(|zone| (map, zone)) {
        // An entrance hall: dark oak, ochre plaster, oxblood skirting, warm lamps.
        Some((MapId::Greybox, zones::greybox::START_ROOM)) => paints((0.3, 0.19, 0.12), (0.62, 0.5, 0.3), (0.42, 0.11, 0.09), (1.0, 0.78, 0.5)),
        // A library: slate floor, sage-green walls, cream trim.
        Some((MapId::Greybox, zones::greybox::WEST_HALL)) => paints((0.2, 0.22, 0.26), (0.34, 0.45, 0.34), (0.76, 0.71, 0.56), (1.0, 0.86, 0.62)),
        // A timber walkway with iron rails, under the moon.
        Some((MapId::Greybox, zones::greybox::BALCONY)) => paints((0.42, 0.32, 0.21), (0.27, 0.3, 0.27), (0.12, 0.13, 0.14), (0.75, 0.82, 1.0)),
        // A chapel: blue-grey flags, pale stone, deep blue trim, candlelight.
        Some((MapId::Greybox, zones::greybox::EAST_HALL)) => paints((0.29, 0.31, 0.36), (0.63, 0.61, 0.55), (0.15, 0.21, 0.42), (1.0, 0.72, 0.42)),
        // Parquet, burgundy walls and gilt.
        Some((MapId::Greybox, zones::greybox::DINING_ROOM)) => paints((0.37, 0.24, 0.14), (0.47, 0.16, 0.18), (0.74, 0.57, 0.22), (1.0, 0.8, 0.52)),
        // Oil-stained concrete, battleship grey, hazard yellow, cold light.
        Some((MapId::Greybox, zones::greybox::POWER_ROOM)) => paints((0.16, 0.16, 0.17), (0.38, 0.42, 0.48), (0.86, 0.68, 0.1), (0.78, 0.9, 1.0)),
        // Grass and dirt between brick walls with stone copings, under the moon.
        Some((MapId::Greybox, zones::greybox::YARD)) => paints((0.19, 0.24, 0.13), (0.45, 0.27, 0.19), (0.56, 0.54, 0.48), (0.7, 0.8, 1.0)),
        // Flagstones and sooty brick.
        Some((MapId::Greybox, zones::greybox::PASSAGE)) => paints((0.31, 0.29, 0.26), (0.33, 0.2, 0.15), (0.14, 0.12, 0.11), (1.0, 0.64, 0.34)),
        // Bare concrete, tan board walls, safety orange.
        Some((MapId::Greybox, zones::greybox::WORKSHOP)) => paints((0.33, 0.32, 0.3), (0.55, 0.45, 0.31), (0.82, 0.4, 0.1), (1.0, 0.84, 0.58)),
        // Dusty boards, whitewash, olive drab.
        Some((MapId::Greybox, zones::greybox::STOREROOM)) => paints((0.29, 0.25, 0.19), (0.66, 0.66, 0.6), (0.31, 0.35, 0.19), (0.95, 0.9, 0.76)),
        // Steel plate, teal walls, red trim, sodium light.
        Some((MapId::Greybox, zones::greybox::GENERATOR_ROOM)) => paints((0.24, 0.26, 0.28), (0.17, 0.35, 0.33), (0.62, 0.13, 0.11), (1.0, 0.6, 0.26)),
        // Wet concrete, blue-grey walls, green pipework, a sickly light.
        Some((MapId::Greybox, zones::greybox::TUNNEL)) => paints((0.17, 0.18, 0.19), (0.29, 0.33, 0.38), (0.25, 0.55, 0.3), (0.82, 0.92, 1.0)),
        // Red brick, slate flags, pale stone dressings.
        Some((MapId::Quarry, zones::quarry::PUMP_HOUSE)) => paints((0.25, 0.27, 0.3), (0.55, 0.3, 0.24), (0.82, 0.78, 0.66), (1.0, 0.82, 0.55)),
        // Pale grit under raw grey rock faces.
        Some((MapId::Quarry, zones::quarry::QUARRY_FLOOR)) => paints((0.48, 0.44, 0.36), (0.42, 0.41, 0.4), (0.3, 0.26, 0.22), (0.72, 0.8, 1.0)),
        // Rusty ballast and soot-black timber.
        Some((MapId::Quarry, zones::quarry::RAIL_YARD)) => paints((0.3, 0.22, 0.16), (0.16, 0.14, 0.13), (0.55, 0.3, 0.14), (0.75, 0.82, 1.0)),
        // Corrugated iron, rust-red, with stone dust on everything.
        Some((MapId::Quarry, zones::quarry::CRUSHER_SHED)) => paints((0.55, 0.53, 0.5), (0.5, 0.24, 0.16), (0.86, 0.84, 0.78), (1.0, 0.86, 0.6)),
        // Polished brass and black-and-cream tiles in an engine house.
        Some((MapId::Quarry, zones::quarry::WINDING_HOUSE)) => paints((0.16, 0.15, 0.14), (0.76, 0.7, 0.55), (0.62, 0.47, 0.16), (1.0, 0.75, 0.45)),
        // Brown linoleum, duck-egg blue walls, dark varnished wood.
        Some((MapId::Quarry, zones::quarry::OFFICES)) => paints((0.33, 0.24, 0.17), (0.48, 0.64, 0.66), (0.22, 0.13, 0.08), (0.95, 0.92, 0.78)),
        // Black steel deck and red-oxide girders against the sky.
        Some((MapId::Quarry, zones::quarry::HEADFRAME)) => paints((0.09, 0.09, 0.1), (0.5, 0.16, 0.12), (0.84, 0.82, 0.76), (0.7, 0.78, 1.0)),
        // Trodden clay between ochre rock walls shored with pale timber, by lantern light.
        Some((MapId::Quarry, zones::quarry::INCLINE)) => paints((0.28, 0.2, 0.14), (0.58, 0.42, 0.22), (0.86, 0.74, 0.52), (1.0, 0.68, 0.38)),
        // Oily concrete, green-painted corrugated sheeting, hazard yellow, cold floodlight.
        Some((MapId::Quarry, zones::quarry::LOADING_DOCK)) => paints((0.4, 0.4, 0.38), (0.2, 0.36, 0.26), (0.9, 0.76, 0.12), (0.82, 0.92, 1.0)),
        // Wide dark boards, plaster gone the colour of pipe smoke, oak beams, a fire's glow.
        Some((MapId::Village, zones::village::INN)) => paints((0.24, 0.16, 0.1), (0.7, 0.56, 0.4), (0.2, 0.12, 0.07), (1.0, 0.7, 0.4)),
        // Cobbles between cream-rendered, black-beamed house fronts, under gas lamps.
        Some((MapId::Village, zones::village::MARKET)) => paints((0.36, 0.34, 0.32), (0.82, 0.74, 0.56), (0.14, 0.11, 0.09), (1.0, 0.78, 0.5)),
        // A rutted road between ochre house fronts with brick dressings.
        Some((MapId::Village, zones::village::WEST_END)) => paints((0.27, 0.22, 0.16), (0.72, 0.58, 0.26), (0.5, 0.2, 0.14), (1.0, 0.9, 0.74)),
        // A rutted road between dusty pink house fronts with white dressings.
        Some((MapId::Village, zones::village::EAST_END)) => paints((0.3, 0.27, 0.22), (0.72, 0.5, 0.5), (0.92, 0.9, 0.84), (1.0, 0.9, 0.76)),
        // A grassy track between flint walls with pale copings, under the moon.
        Some((MapId::Village, zones::village::BACK_LANE)) => paints((0.24, 0.3, 0.14), (0.3, 0.31, 0.36), (0.62, 0.6, 0.52), (1.0, 0.78, 0.5)),
        // A cart track between old brick walls.
        Some((MapId::Village, zones::village::MILL_LANE)) => paints((0.32, 0.26, 0.18), (0.42, 0.3, 0.22), (0.7, 0.68, 0.6), (1.0, 0.88, 0.7)),
        // Gravel between clipped yew hedges.
        Some((MapId::Village, zones::village::CHURCH_LANE)) => paints((0.42, 0.4, 0.36), (0.14, 0.24, 0.15), (0.6, 0.58, 0.5), (1.0, 0.78, 0.5)),
        // Worn flags, limewashed boards, tarred timber, by lantern.
        Some((MapId::Village, zones::village::MILL)) => paints((0.4, 0.38, 0.33), (0.6, 0.55, 0.44), (0.36, 0.24, 0.13), (1.0, 0.8, 0.55)),
        // Beaten earth and soot-black stone, lit orange by the forge.
        Some((MapId::Village, zones::village::SMITHY)) => paints((0.1, 0.09, 0.09), (0.24, 0.24, 0.27), (0.85, 0.38, 0.08), (1.0, 0.55, 0.25)),
        // Terracotta tiles, flour-white walls, blue-grey woodwork.
        Some((MapId::Village, zones::village::BAKERY)) => paints((0.5, 0.28, 0.18), (0.85, 0.82, 0.74), (0.3, 0.36, 0.46), (1.0, 0.85, 0.6)),
        // Pine boards, pale green walls, a blackboard-dark dado.
        Some((MapId::Village, zones::village::SCHOOLHOUSE)) => paints((0.52, 0.4, 0.26), (0.6, 0.7, 0.58), (0.12, 0.18, 0.14), (0.95, 0.95, 0.85)),
        // Stone flags, pale limestone, altar-cloth red, candlelight.
        Some((MapId::Village, zones::village::CHURCH)) => paints((0.45, 0.45, 0.48), (0.78, 0.76, 0.7), (0.5, 0.08, 0.1), (0.96, 0.88, 0.78)),
        // Long grass inside dry-stone walls, under the moon.
        Some((MapId::Village, zones::village::ORCHARD)) => paints((0.16, 0.22, 0.1), (0.5, 0.47, 0.4), (0.3, 0.22, 0.14), (1.0, 0.78, 0.5)),
        // Dark churchyard grass inside lichened grey walls, under a cold moon.
        Some((MapId::Village, zones::village::GRAVEYARD)) => paints((0.12, 0.17, 0.11), (0.52, 0.5, 0.56), (0.2, 0.2, 0.24), (1.0, 0.78, 0.5)),
        // Asphalt between pale concrete parapets with hazard-yellow kerbs, under the moon.
        Some((MapId::Dam, zones::dam::CREST_ROAD)) => paints((0.08, 0.08, 0.1), (0.66, 0.64, 0.58), (0.85, 0.75, 0.1), (0.75, 0.82, 1.0)),
        // Chequer plate and steel-blue panelling, white trim.
        Some((MapId::Dam, zones::dam::TOWER_HEAD)) => paints((0.35, 0.33, 0.3), (0.45, 0.52, 0.6), (0.9, 0.9, 0.88), (1.0, 0.85, 0.6)),
        // Grimy concrete steps between green-grey walls, black handrail paint.
        Some((MapId::Dam, zones::dam::GATE_SHAFT)) => paints((0.25, 0.25, 0.22), (0.55, 0.62, 0.45), (0.2, 0.2, 0.2), (0.9, 1.0, 0.8)),
        // Wet concrete and teal-blue walls, a pale stripe at waist height.
        Some((MapId::Dam, zones::dam::INTAKE_GALLERY)) => paints((0.2, 0.24, 0.26), (0.3, 0.42, 0.48), (0.75, 0.7, 0.6), (0.7, 0.9, 1.0)),
        // Worn boards and terracotta render, dark timber.
        Some((MapId::Dam, zones::dam::SPILLWAY_GATEHOUSE)) => paints((0.38, 0.3, 0.24), (0.68, 0.45, 0.37), (0.2, 0.15, 0.1), (1.0, 0.8, 0.55)),
        // Stained concrete and faded mauve walls, cream trim.
        Some((MapId::Dam, zones::dam::SPILLWAY_GALLERY)) => paints((0.26, 0.22, 0.2), (0.5, 0.38, 0.5), (0.85, 0.85, 0.8), (1.0, 0.85, 0.75)),
        // Ochre safety paint over bare concrete, black edging.
        Some((MapId::Dam, zones::dam::SPILLWAY_STAIR)) => paints((0.4, 0.38, 0.34), (0.7, 0.68, 0.45), (0.15, 0.15, 0.18), (1.0, 0.95, 0.8)),
        // Green linoleum and off-white walls, a dark green dado.
        Some((MapId::Dam, zones::dam::CONTROL_ROOM)) => paints((0.15, 0.25, 0.2), (0.8, 0.82, 0.78), (0.1, 0.3, 0.25), (0.9, 0.95, 1.0)),
        // Black mud on the floor and walls stained a rusty maroon.
        Some((MapId::Dam, zones::dam::PENSTOCK_TUNNEL)) => paints((0.18, 0.15, 0.13), (0.38, 0.21, 0.3), (0.7, 0.55, 0.3), (0.92, 0.9, 0.85)),
        // Grey floor paint, machine-blue walls, safety orange.
        Some((MapId::Dam, zones::dam::TURBINE_HALL)) => paints((0.3, 0.32, 0.36), (0.3, 0.36, 0.5), (0.9, 0.45, 0.1), (0.85, 0.9, 1.0)),
        // Rubber matting and switchgear green, yellow warning trim.
        Some((MapId::Dam, zones::dam::SWITCHGEAR_ROOM)) => paints((0.12, 0.12, 0.14), (0.25, 0.42, 0.28), (0.9, 0.8, 0.2), (0.8, 1.0, 0.85)),
        // Silt on the floor and damp, pale blue-grey walls, a teal tide line.
        Some((MapId::Dam, zones::dam::DRAINAGE_GALLERY)) => paints((0.22, 0.2, 0.16), (0.6, 0.72, 0.72), (0.15, 0.4, 0.45), (0.75, 1.0, 0.9)),
        // Sun-bleached sand and shell under the cave's wet grey rock, a green tide line.
        Some((MapId::Cove, zones::cove::SEA_CAVE)) => paints((0.52, 0.47, 0.38), (0.24, 0.27, 0.3), (0.15, 0.42, 0.4), (0.55, 0.85, 0.95)),
        // Grey pebbles against the tarred planks of the fishermen's huts.
        Some((MapId::Cove, zones::cove::SHINGLE)) => paints((0.4, 0.4, 0.4), (0.3, 0.22, 0.16), (0.8, 0.78, 0.7), (0.7, 0.82, 1.0)),
        // Pale sand under a whitewashed sea wall, with a blue band.
        Some((MapId::Cove, zones::cove::STRAND)) => paints((0.75, 0.67, 0.5), (0.9, 0.88, 0.82), (0.16, 0.38, 0.62), (0.8, 0.88, 1.0)),
        // Weathered boards, red-ochre planking, rope-pale trim.
        Some((MapId::Cove, zones::cove::BOATHOUSE)) => paints((0.28, 0.33, 0.4), (0.74, 0.8, 0.82), (0.78, 0.45, 0.2), (1.0, 0.82, 0.55)),
        // Wet flags, sea-green plaster and white limewash.
        Some((MapId::Cove, zones::cove::WASHHOUSE)) => paints((0.34, 0.4, 0.4), (0.5, 0.66, 0.55), (0.88, 0.9, 0.86), (0.9, 1.0, 0.9)),
        // Worn cobbles between rose-pink house fronts.
        Some((MapId::Cove, zones::cove::LOWER_LANE)) => paints((0.43, 0.38, 0.34), (0.82, 0.55, 0.5), (0.35, 0.2, 0.18), (1.0, 0.78, 0.55)),
        // Marble slabs and ice-wet stone under a slate-blue loggia.
        Some((MapId::Cove, zones::cove::FISH_MARKET)) => paints((0.6, 0.62, 0.64), (0.4, 0.5, 0.64), (0.85, 0.85, 0.8), (0.85, 0.92, 1.0)),
        // Terracotta tiles, mustard walls, dark vine-green trim.
        Some((MapId::Cove, zones::cove::TAVERNA)) => paints((0.6, 0.35, 0.22), (0.86, 0.68, 0.28), (0.2, 0.3, 0.16), (1.0, 0.72, 0.4)),
        // Cold stone flags, honey limestone, oxblood trim, candles.
        Some((MapId::Cove, zones::cove::CHAPEL)) => paints((0.4, 0.4, 0.42), (0.62, 0.6, 0.7), (0.4, 0.1, 0.12), (1.0, 0.75, 0.45)),
        // Pale paving round the fountain, sun-baked ochre frontages.
        Some((MapId::Cove, zones::cove::PIAZZA)) => paints((0.7, 0.66, 0.58), (0.84, 0.64, 0.38), (0.5, 0.25, 0.15), (1.0, 0.82, 0.55)),
        // Packed earth between lilac-grey house fronts.
        Some((MapId::Cove, zones::cove::UPPER_LANE)) => paints((0.5, 0.42, 0.34), (0.62, 0.58, 0.7), (0.9, 0.88, 0.8), (1.0, 0.8, 0.55)),
        // Polished boards, apricot plaster, teal shutters.
        Some((MapId::Cove, zones::cove::PENSIONE)) => paints((0.46, 0.32, 0.2), (0.92, 0.72, 0.55), (0.14, 0.46, 0.46), (1.0, 0.85, 0.6)),
        // White-painted concrete tower with a red band, a cold lamp.
        Some((MapId::Cove, zones::cove::LIGHTHOUSE)) => paints((0.38, 0.38, 0.4), (0.94, 0.94, 0.92), (0.8, 0.12, 0.1), (0.9, 0.95, 1.0)),
        // Short wind-flattened grass and grey flags between pale stone walls.
        Some((MapId::Cove, zones::cove::LIGHTHOUSE_YARD)) => paints((0.26, 0.32, 0.2), (0.7, 0.72, 0.7), (0.35, 0.35, 0.38), (0.75, 0.85, 1.0)),
        // Scrubbed boards and slate-green walls, brass trim.
        Some((MapId::Cove, zones::cove::KEEPERS_COTTAGE)) => paints((0.4, 0.3, 0.2), (0.34, 0.5, 0.48), (0.7, 0.55, 0.2), (1.0, 0.78, 0.5)),
        // Dark flags, pale sandstone ramparts and black iron.
        Some((MapId::Cove, zones::cove::BATTERY)) => paints((0.3, 0.3, 0.33), (0.28, 0.26, 0.42), (0.86, 0.82, 0.7), (0.8, 0.88, 1.0)),
        // Wet setts round the pump, between grey-brick frontages with white-painted sills.
        Some((MapId::Polder, zones::polder::TOWN_SQUARE)) => paints((0.34, 0.34, 0.36), (0.42, 0.4, 0.42), (0.85, 0.84, 0.78), (1.0, 0.8, 0.52)),
        // Scrubbed boards, whitewash, black beams, lamp-yellow light.
        Some((MapId::Polder, zones::polder::WEIGH_HOUSE)) => paints((0.38, 0.3, 0.22), (0.78, 0.76, 0.68), (0.12, 0.1, 0.09), (1.0, 0.82, 0.55)),
        // Tarred floorboards, dark red brick, copper-green trim.
        Some((MapId::Polder, zones::polder::BREWERY)) => paints((0.1, 0.08, 0.14), (0.52, 0.14, 0.3), (0.3, 0.5, 0.42), (1.0, 0.72, 0.4)),
        // Flags under pale-blue shutters on cream render.
        Some((MapId::Polder, zones::polder::CHEESE_MARKET)) => paints((0.45, 0.43, 0.4), (0.78, 0.74, 0.58), (0.3, 0.45, 0.6), (1.0, 0.82, 0.55)),
        // Moss between the setts, almshouse brick the colour of weak tea.
        Some((MapId::Polder, zones::polder::ALMSHOUSE_COURT)) => paints((0.3, 0.34, 0.26), (0.5, 0.7, 0.34), (0.82, 0.8, 0.72), (1.0, 0.8, 0.5)),
        // Trodden clay round a limewashed mill, tarred timber sails.
        Some((MapId::Polder, zones::polder::WINDMILL)) => paints((0.3, 0.2, 0.3), (0.72, 0.5, 0.78), (0.16, 0.12, 0.09), (1.0, 0.78, 0.5)),
        // Plank floor, sooty tiles and grey brick, hoist beams.
        Some((MapId::Polder, zones::polder::WAREHOUSE)) => paints((0.3, 0.24, 0.18), (0.4, 0.38, 0.38), (0.2, 0.15, 0.1), (1.0, 0.78, 0.5)),
        // Wet quay stone and the keeper's tarred hut.
        Some((MapId::Polder, zones::polder::LOCK_YARD)) => paints((0.22, 0.27, 0.32), (0.3, 0.36, 0.22), (0.7, 0.68, 0.6), (0.85, 0.9, 1.0)),
        // Black iron plate and green-painted sluice brick.
        Some((MapId::Polder, zones::polder::SLUICE_HOUSE)) => paints((0.1, 0.13, 0.13), (0.16, 0.44, 0.4), (0.8, 0.7, 0.3), (0.8, 0.95, 1.0)),
        // Wet cobbles and tarred planking, a blue-grey tollhouse.
        Some((MapId::Polder, zones::polder::TOLL_QUAY)) => paints((0.42, 0.3, 0.22), (0.7, 0.3, 0.5), (0.85, 0.82, 0.7), (1.0, 0.82, 0.58)),
        // Tarred timber stocks, rough brick sheds, wood shavings.
        Some((MapId::Polder, zones::polder::SHIPYARD)) => paints((0.2, 0.2, 0.17), (0.58, 0.32, 0.12), (0.12, 0.1, 0.09), (1.0, 0.75, 0.45)),
        // Black coal dust and soot-dark brick.
        Some((MapId::Polder, zones::polder::COAL_YARD)) => paints((0.17, 0.16, 0.12), (0.22, 0.42, 0.62), (0.62, 0.3, 0.14), (1.0, 0.68, 0.38)),
        // Fish-scaled quay stones against tarred smokehouse boards.
        Some((MapId::Polder, zones::polder::HERRING_QUAY)) => paints((0.28, 0.33, 0.4), (0.27, 0.2, 0.14), (0.75, 0.74, 0.7), (1.0, 0.8, 0.52)),
        // Polished boards, bonded-store brick, brass.
        Some((MapId::Polder, zones::polder::CUSTOMS_HOUSE)) => paints((0.4, 0.3, 0.2), (0.6, 0.32, 0.26), (0.78, 0.6, 0.22), (1.0, 0.85, 0.6)),
        // Dyke-top gravel between sandbag-grey parapets.
        Some((MapId::Polder, zones::polder::DYKE_ROAD)) => paints((0.4, 0.36, 0.3), (0.72, 0.64, 0.76), (0.2, 0.2, 0.2), (0.85, 0.9, 1.0)),
        // Engine-room plate, white-glazed brick, brass and red.
        Some((MapId::Polder, zones::polder::PUMPING_STATION)) => paints((0.2, 0.2, 0.25), (0.62, 0.84, 0.9), (0.62, 0.16, 0.12), (1.0, 0.88, 0.7)),
        // The Sanatorium: ward green in the west half, tile gone green-grey in the east, strip-lit.
        // Buff mosaic, plaster, dark wood trim, a warm-white lamp.
        Some((MapId::Sanatorium, zones::sanatorium::ENTRANCE_HALL)) => paints((0.46, 0.4, 0.3), (0.9, 0.86, 0.74), (0.3, 0.2, 0.12), (0.95, 0.93, 0.85)),
        // Gravel and weathered render under the fog.
        Some((MapId::Sanatorium, zones::sanatorium::FORECOURT)) => paints((0.5, 0.46, 0.36), (0.5, 0.6, 0.8), (0.2, 0.22, 0.2), (0.75, 0.85, 0.8)),
        // Green linoleum and hospital-green gloss paint.
        Some((MapId::Sanatorium, zones::sanatorium::WEST_CORRIDOR)) => paints((0.4, 0.5, 0.34), (0.4, 0.66, 0.5), (0.9, 0.92, 0.85), (0.82, 0.95, 0.88)),
        // Dirty tile and stained white wall tile.
        Some((MapId::Sanatorium, zones::sanatorium::EAST_CORRIDOR)) => paints((0.55, 0.58, 0.54), (0.78, 0.84, 0.8), (0.2, 0.35, 0.3), (0.82, 0.95, 0.88)),
        // Lawn, and the pale mossy render of the wards round it.
        Some((MapId::Sanatorium, zones::sanatorium::GARDEN_COURT)) => paints((0.2, 0.32, 0.1), (0.45, 0.62, 0.45), (0.85, 0.85, 0.8), (0.8, 0.9, 0.8)),
        // Dining tiles under tan plaster.
        Some((MapId::Sanatorium, zones::sanatorium::REFECTORY)) => paints((0.5, 0.52, 0.45), (0.6, 0.52, 0.4), (0.25, 0.3, 0.22), (0.88, 0.95, 0.85)),
        // Black iron floor, sooty red brick, caged amber light.
        Some((MapId::Sanatorium, zones::sanatorium::BOILER_HOUSE)) => paints((0.1, 0.08, 0.12), (0.62, 0.22, 0.12), (0.8, 0.45, 0.1), (1.0, 0.66, 0.34)),
        // Cold slab and broken white tile.
        Some((MapId::Sanatorium, zones::sanatorium::MORTUARY)) => paints((0.45, 0.5, 0.52), (0.86, 0.9, 0.92), (0.15, 0.25, 0.3), (0.75, 0.9, 1.0)),
        // Parquet and mossy green plaster.
        Some((MapId::Sanatorium, zones::sanatorium::LONG_WARD)) => paints((0.42, 0.3, 0.18), (0.3, 0.64, 0.34), (0.85, 0.85, 0.78), (0.82, 0.95, 0.88)),
        // Dark boards and faded wallpaper.
        Some((MapId::Sanatorium, zones::sanatorium::DAY_ROOM)) => paints((0.25, 0.18, 0.34), (0.6, 0.46, 0.64), (0.88, 0.82, 0.6), (0.82, 0.95, 0.88)),
        // Blue mosaic and blue broken tile.
        Some((MapId::Sanatorium, zones::sanatorium::BATH_HALL)) => paints((0.2, 0.4, 0.5), (0.46, 0.62, 0.78), (0.9, 0.92, 0.95), (0.82, 0.95, 0.88)),
        // Pale worn tile under long white wall tiles.
        Some((MapId::Sanatorium, zones::sanatorium::TREATMENT_ROOM)) => paints((0.62, 0.66, 0.6), (0.9, 0.92, 0.88), (0.45, 0.15, 0.12), (0.82, 0.95, 0.88)),
        // Linoleum and peeling cream paint.
        Some((MapId::Sanatorium, zones::sanatorium::UPPER_LANDING)) => paints((0.3, 0.46, 0.4), (0.76, 0.82, 0.62), (0.2, 0.25, 0.22), (0.82, 0.95, 0.88)),
        // Slate floor, white tile, blood-red trim, a cold lamp.
        Some((MapId::Sanatorium, zones::sanatorium::OPERATING_THEATRE)) => paints((0.25, 0.3, 0.34), (0.92, 0.94, 0.96), (0.6, 0.1, 0.1), (0.9, 0.97, 1.0)),
        // Asphalt and moss-streaked concrete.
        Some((MapId::Sanatorium, zones::sanatorium::SUN_ROOF)) => paints((0.12, 0.13, 0.16), (0.36, 0.54, 0.4), (0.9, 0.9, 0.86), (0.8, 0.9, 0.8)),
        // Grey concrete and small green tile.
        Some((MapId::Sanatorium, zones::sanatorium::ISOLATION_WARD)) => paints((0.5, 0.5, 0.52), (0.3, 0.55, 0.5), (0.85, 0.88, 0.85), (0.82, 0.95, 0.88)),
        // Pine boards and warm nursery wallpaper.
        Some((MapId::Sanatorium, zones::sanatorium::CHILDRENS_WARD)) => paints((0.6, 0.45, 0.28), (0.9, 0.72, 0.5), (0.3, 0.4, 0.6), (0.95, 0.9, 0.75)),
        // The Archive: a warm, dusty library going down to a flooded cellar.
        // Worn flagstone, oak card-catalogue drawers and brass pulls, a warm lamp.
        Some((MapId::Archive, zones::archive::CATALOGUE_HALL)) => paints((0.35, 0.38, 0.23), (0.62, 0.43, 0.11), (0.82, 0.66, 0.30), (1.00, 0.80, 0.55)),
        // Herringbone parquet under sage-green panelling, brass and green-shaded lamps.
        Some((MapId::Archive, zones::archive::READING_ROOM)) => paints((0.41, 0.20, 0.09), (0.23, 0.33, 0.22), (0.80, 0.72, 0.40), (1.00, 0.84, 0.60)),
        // Boards, parchment plaster and dark oak plan chests.
        Some((MapId::Archive, zones::archive::MAP_ROOM)) => paints((0.54, 0.35, 0.27), (0.70, 0.64, 0.37), (0.30, 0.16, 0.10), (1.00, 0.82, 0.55)),
        // Dark raked boards, oak panelling and brass rails.
        Some((MapId::Archive, zones::archive::LECTURE_THEATRE)) => paints((0.37, 0.11, 0.24), (0.39, 0.20, 0.11), (0.72, 0.62, 0.45), (1.00, 0.78, 0.50)),
        // Oak boards, oxblood brick and a lamp at the end of each lane.
        Some((MapId::Archive, zones::archive::OLD_STACKS)) => paints((0.44, 0.20, 0.13), (0.34, 0.11, 0.07), (0.78, 0.70, 0.50), (1.00, 0.76, 0.50)),
        // Dark boards under pale plaster, cooled by the book-lift core.
        Some((MapId::Archive, zones::archive::FOLIO_STACKS)) => paints((0.34, 0.18, 0.10), (0.55, 0.58, 0.46), (0.28, 0.20, 0.16), (1.00, 0.76, 0.50)),
        // Olive linoleum under claret brick.
        Some((MapId::Archive, zones::archive::PERIODICAL_STACKS)) => paints((0.32, 0.40, 0.14), (0.47, 0.12, 0.21), (0.80, 0.72, 0.50), (1.00, 0.76, 0.50)),
        // The 1930s wing: pale concrete under cream plaster, a whiter lamp.
        Some((MapId::Archive, zones::archive::NEW_STACKS)) => paints((0.51, 0.50, 0.51), (0.91, 0.87, 0.69), (0.28, 0.30, 0.32), (0.95, 0.88, 0.72)),
        // Brown boards, glue-stained plaster, black iron presses.
        Some((MapId::Archive, zones::archive::BINDERY)) => paints((0.47, 0.25, 0.12), (0.61, 0.52, 0.32), (0.10, 0.10, 0.12), (1.00, 0.78, 0.50)),
        // Cold stone and damp stone, lit from below.
        Some((MapId::Archive, zones::archive::WELL_STAIR)) => paints((0.37, 0.42, 0.41), (0.36, 0.30, 0.29), (0.68, 0.64, 0.56), (1.00, 0.66, 0.38)),
        // Black water over a teal bed, dark brick, a low amber bulb.
        Some((MapId::Archive, zones::archive::FLOODED_CELLAR)) => paints((0.09, 0.21, 0.22), (0.15, 0.22, 0.34), (0.55, 0.52, 0.40), (1.00, 0.66, 0.38)),
        // Olive flags under sooty vault stone.
        Some((MapId::Archive, zones::archive::UNDERCROFT)) => paints((0.30, 0.28, 0.14), (0.45, 0.51, 0.29), (0.15, 0.12, 0.10), (1.00, 0.66, 0.38)),
        // Steel-green floor, violet-grey vault steel and brass.
        Some((MapId::Archive, zones::archive::STRONG_ROOM)) => paints((0.37, 0.37, 0.21), (0.32, 0.20, 0.40), (0.78, 0.62, 0.30), (1.00, 0.72, 0.45)),
        // Greasy plate under bottle-green brick and brass.
        Some((MapId::Archive, zones::archive::PUMP_ROOM)) => paints((0.25, 0.26, 0.11), (0.27, 0.38, 0.21), (0.72, 0.50, 0.20), (1.00, 0.62, 0.32)),
        // The Refinery, at night under sodium and flare light: dark ground, assorted steel and paint, hazard trim, a cold control house.
        Some((MapId::Refinery, zones::refinery::GATEHOUSE)) => paints((0.11, 0.08, 0.17), (0.13, 0.31, 0.25), (0.85, 0.5, 0.1), (1.0, 0.62, 0.28)),
        Some((MapId::Refinery, zones::refinery::TANKER_DOCK)) => paints((0.17, 0.12, 0.15), (0.13, 0.12, 0.18), (0.85, 0.5, 0.1), (1.0, 0.62, 0.28)),
        Some((MapId::Refinery, zones::refinery::FITTING_SHOP)) => paints((0.08, 0.14, 0.06), (0.37, 0.41, 0.33), (0.85, 0.5, 0.1), (1.0, 0.8, 0.55)),
        Some((MapId::Refinery, zones::refinery::TANK_FARM)) => paints((0.12, 0.22, 0.23), (0.16, 0.17, 0.19), (0.85, 0.5, 0.1), (1.0, 0.62, 0.28)),
        Some((MapId::Refinery, zones::refinery::RACK_ROAD)) => paints((0.15, 0.06, 0.15), (0.49, 0.45, 0.38), (0.85, 0.5, 0.1), (1.0, 0.62, 0.28)),
        Some((MapId::Refinery, zones::refinery::COMPRESSOR_HOUSE)) => paints((0.1, 0.12, 0.08), (0.41, 0.31, 0.41), (0.85, 0.5, 0.1), (1.0, 0.8, 0.55)),
        Some((MapId::Refinery, zones::refinery::FLARE_YARD)) => paints((0.16, 0.22, 0.13), (0.47, 0.3, 0.31), (0.85, 0.5, 0.1), (1.0, 0.58, 0.25)),
        Some((MapId::Refinery, zones::refinery::COLUMN_YARD)) => paints((0.19, 0.05, 0.16), (0.28, 0.11, 0.23), (0.85, 0.5, 0.1), (1.0, 0.62, 0.28)),
        Some((MapId::Refinery, zones::refinery::SUBSTATION)) => paints((0.06, 0.1, 0.18), (0.38, 0.37, 0.22), (0.85, 0.5, 0.1), (1.0, 0.62, 0.28)),
        Some((MapId::Refinery, zones::refinery::RACK_WALK)) => paints((0.24, 0.1, 0.17), (0.22, 0.32, 0.26), (0.85, 0.5, 0.1), (1.0, 0.72, 0.4)),
        Some((MapId::Refinery, zones::refinery::TANK_WALK)) => paints((0.18, 0.23, 0.09), (0.11, 0.24, 0.27), (0.85, 0.5, 0.1), (1.0, 0.72, 0.4)),
        Some((MapId::Refinery, zones::refinery::PIPE_BRIDGE)) => paints((0.23, 0.11, 0.21), (0.19, 0.19, 0.4), (0.85, 0.5, 0.1), (1.0, 0.72, 0.4)),
        Some((MapId::Refinery, zones::refinery::CONTROL_HOUSE)) => paints((0.23, 0.09, 0.12), (0.43, 0.43, 0.27), (0.85, 0.5, 0.1), (0.85, 0.95, 1.0)),
        Some((MapId::Refinery, zones::refinery::COLUMN_PLATFORM)) => paints((0.11, 0.1, 0.23), (0.35, 0.2, 0.39), (0.85, 0.5, 0.1), (1.0, 0.72, 0.4)),
        Some((MapId::Refinery, zones::refinery::TOWER_DECK)) => paints((0.22, 0.1, 0.09), (0.22, 0.38, 0.44), (0.85, 0.5, 0.1), (1.0, 0.72, 0.4)),
        // Bare ground round weathered brick.
        None => paints((0.15, 0.17, 0.12), (0.3, 0.21, 0.17), (0.42, 0.4, 0.36), (1.0, 0.75, 0.45)),
        Some((map, zone)) => unreachable!("the {} has no Zone {}", map.name(), zone.0),
    }
}

/// A Raised Floor standing on its Zone's floor: a stage, a dais, a dock. It covers `min`..`max`
/// (x, z), its top at `height`, solid down to its Zone's floor. Its edges are Ledges the Player can hop down from; Slopes lead up
/// onto it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RaisedFloor {
    pub zone: ZoneId,
    pub min: Vec2,
    pub max: Vec2,
    pub height: f32,
    pub colour: Color,
}

/// An Infill: a solid block of the building inside `zone`, covering `min`..`max` (x, z) from the
/// Zone's floor to the top of its walls. It stands against the Zone's walls or in a corner, out to
/// a wall's middle line where it meets one, and wears the Zone's walls, skirting and cornice, so
/// it reads as part of the room and not as a Prop. The Zone itself stays a box (`Layout::volume`):
/// an Infill only makes part of it solid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Infill {
    pub zone: ZoneId,
    pub min: Vec2,
    pub max: Vec2,
}

impl Infill {
    /// Its foot, on its Zone's floor, and its top, at the top of the Zone's walls (where an
    /// indoor Zone's ceiling is).
    pub fn span(&self, map: MapId) -> (f32, f32) {
        let layout = map.layout();
        let ((_, hi), floor) = (layout.volume(self.zone), layout.floor(self.zone));
        // The Refinery's sheds' walls and roofs are 3.6 m, not a storey.
        let top = if map == MapId::Refinery && floor == 0.0 { refinery::FIRE_WALL } else { (hi.y / STOREY).ceil() * STOREY };
        (floor, top)
    }
}

const fn infill(zone: ZoneId, min: (f32, f32), max: (f32, f32)) -> Infill {
    Infill { zone, min: Vec2::new(min.0, min.1), max: Vec2::new(max.0, max.1) }
}

/// A flight of steps or a ramp between two floors. The middle of its foot is `foot`, on the lower
/// floor, and it climbs `rise` over `run` towards `up` (along x or z), `width` across. Either way
/// it's solid as a smooth ramp, so nothing trips on a step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slope {
    pub zone: ZoneId,
    pub foot: Vec3,
    pub up: Vec2,
    pub run: f32,
    pub rise: f32,
    pub width: f32,
    /// Drawn as steps rather than a plain ramp.
    pub steps: bool,
    pub colour: Color,
}

/// A sunken floor, `depth` below its Zone's floor across `min`..`max` (x, z). Its edges are
/// Ledges the Player can hop down, and jump back up; Slopes lead down into it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sunken {
    pub zone: ZoneId,
    pub min: Vec2,
    pub max: Vec2,
    pub depth: f32,
    /// A stone coping round its rim.
    pub rim: bool,
}

/// What a Prop is, which sets how it looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropKind {
    /// A wooden crate, or a stack of them.
    Crate,
    /// A table or a workbench: a top on legs, though solid all the way down.
    Table,
    /// A bench or a pew.
    Bench,
    /// A counter.
    Counter,
    /// East Hall's altar, under a cloth.
    Altar,
    /// A square column, floor to ceiling.
    Pillar,
    /// A tall shelf or cabinet.
    Shelf,
    /// A heap of broken masonry.
    Rubble,
    /// A wall of sandbags.
    Sandbags,
    /// An oil drum, round.
    Barrel,
    /// A big machine: a transformer, the generator.
    Machine,
    /// A tree: its trunk is solid, its crown is drawn overhead, out of reach.
    Tree,
    /// A headstone.
    Headstone,
    /// A bed, a cot, a gurney, a mortuary slab: a low sleeping surface on a frame.
    Bed,
    /// A wheelchair, a dressing trolley, a tool cart: a thing on castors.
    Trolley,
    /// A bank of lockers or drawers, floor to chest or head.
    Locker,
    /// A bath tub.
    Tub,
    /// A sign standing on the floor.
    Sign,
    /// One of the Archive's fixed stacks: a tall double-sided shelf block bolted to a stone plinth on no rail, which
    /// shares its books with the Bookcases of a Range but not their foot, ends or plate (`stacks_look`).
    Stack,
    /// One of the Archive's card-catalogue banks: runs of shallow drawers, laid end to end.
    Catalogue,
    /// A library ladder, or a step ladder, standing against a wall or a fixed stack.
    Ladder,
    /// The Map Room's globe on its stand.
    Globe,
    /// A glass-topped display case.
    Case,
    /// One of the Strong Room's iron safes.
    Safe,
    /// A pipe manifold or a run of pipes laid on saddles: the Refinery's, from `modular_industrial_pipes_01`.
    Pipe,
    /// A road tanker, the Refinery's Tanker Dock's.
    Vehicle,
}

/// Something standing on a floor, for the Player to weave round or jump onto and for Zombies to
/// path round. `at` is the middle of its foot, on the floor it stands on; `size` is how wide (x),
/// tall and deep (z) it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Prop {
    pub kind: PropKind,
    pub zone: ZoneId,
    pub at: Vec3,
    pub size: Vec3,
    /// How many quarter turns about Y (counter-clockwise from above) its unit model is turned past the way the fitting lays it,
    /// so a model faces the room from a wall: a Prop long along x has its model's front (+z) to the south unturned and to the
    /// north at 2, one long along z has it to the east unturned and to the west at 2.
    pub turn: u8,
}

const fn prop(kind: PropKind, zone: ZoneId, at: (f32, f32, f32), size: (f32, f32, f32)) -> Prop {
    Prop {
        kind,
        zone,
        at: Vec3::new(at.0, at.1, at.2),
        size: Vec3::new(size.0, size.1, size.2),
        turn: 0,
    }
}

impl Prop {
    /// This Prop with its model turned `quarters` quarter turns (see `turn`).
    const fn turned(mut self, quarters: u8) -> Self {
        self.turn = quarters;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpawnKind {
    /// Outside a window. The Zombie has to get in through that window's Barrier.
    Window(BarrierId),
    /// In open ground: the Zombie climbs up out of the dirt.
    Riser,
    /// On the bed under Shallow Water: the Zombie stands up out of the surf and wades ashore.
    Wading,
    /// Inside a Zone, where a Hellhound arrives in a lightning strike. Only hounds use these.
    Hellhound,
    /// Inside a Zone, where a Napalm or a Shrieker rises. Only they use these.
    Special,
    /// On the floor under a Vent, which a Nova Crawler drops from. Only Nova Crawlers use these.
    Vent,
}

/// A fixed place in the Map where Zombies enter play, in the Zone it serves.
#[derive(Component)]
pub struct SpawnPoint {
    pub zone: ZoneId,
    pub kind: SpawnKind,
}

pub struct MapPlugin;

impl Plugin for MapPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(GlobalAmbientLight {
            color: Color::srgb(0.6, 0.65, 0.8),
            brightness: AMBIENT_BRIGHTNESS,
            ..default()
        })
        .insert_resource(ClearColor(Color::srgb(0.02, 0.02, 0.04)))
        .init_resource::<MapId>()
        .add_systems(OnEnter(GameState::Playing), spawn_map);
    }
}

const fn v(x: f32, z: f32) -> Vec2 {
    Vec2::new(x, z)
}

fn door(a: ZoneId, b: ZoneId, price: u64) -> Gap {
    Gap::Door(Some((a, b)), Some(price))
}

/// How far under the ceiling a pendant's globe hangs: 2.5 m in the Archive's 6 m Reading Room, else just 0.15.
fn pendant_drop(map: MapId, zone: ZoneId) -> f32 {
    if map == MapId::Archive && zone == zones::archive::READING_ROOM { 2.5 } else { 0.15 }
}

/// A light probe: a box from `lo` to `hi`, lit `colour` at `brightness`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ProbeSpec {
    pub zone: Option<ZoneId>,
    pub lo: Vec3,
    pub hi: Vec3,
    pub colour: Color,
    pub brightness: f32,
}

/// The light probes of `map`: one over each indoor Zone's volume (to the top of its storeys), its
/// colour mixed towards the Zone's lamps by the Look's `probe_tint`; and the Archive's small cool
/// one under the Reading Room's lantern.
pub(crate) fn probes(map: MapId) -> Vec<ProbeSpec> {
    let layout = map.layout();
    let mut out: Vec<ProbeSpec> = layout
        .zone_ids()
        .filter(|&zone| layout.indoor(zone))
        .map(|zone| {
            let (lo, hi) = layout.volume(zone);
            let top = (hi.y / STOREY).ceil() * STOREY;
            ProbeSpec {
                zone: Some(zone),
                // The Archive's stairwells run below their Zone's floor (the Map Room's, the Theatre's), so its probes reach the volume's foot.
                lo: Vec3::new(lo.x, if map == MapId::Archive { (layout.floor(zone) - 0.25).min(lo.y - 0.05) } else { layout.floor(zone) - 0.25 }, lo.z),
                hi: Vec3::new(hi.x, top + 0.3, hi.z),
                colour: layout.look.probe_colour(palette(map, Some(zone)).light),
                brightness: INDOOR_PROBE_BRIGHTNESS,
            }
        })
        .collect();
    if map == MapId::Archive {
        let (lo, hi, colour) = archive::daylight::lantern_probe();
        out.push(ProbeSpec { zone: None, lo, hi, colour, brightness: INDOOR_PROBE_BRIGHTNESS * archive::daylight::LANTERN_PROBE_FACTOR });
    }
    out
}

/// The horizontal vector, 1 m long, from a sodium post out to its lamp at `at` in `zone`: away from the Zone's middle.
fn sodium_arm(map: MapId, zone: ZoneId, at: Vec3) -> Vec3 {
    let (lo, hi) = map.layout().volume(zone);
    let away = Vec3::new(at.x - (lo.x + hi.x) / 2.0, 0.0, at.z - (lo.z + hi.z) / 2.0);
    away.try_normalize().unwrap_or(Vec3::X)
}

/// Builds the Map the Run is played on.
pub fn spawn_map(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    map: Res<MapId>,
    images: Option<ResMut<Assets<Image>>>,
    asset_server: Option<Res<AssetServer>>,
) {
    let layout = map.layout();
    // A headless app has an asset server but no Image assets to load sprites into.
    let can_load_images = images.is_some();
    let mut b = Builder::new(&mut commands, &mut meshes, &mut materials, layout.windows, *map);
    b.outside_floor = layout.outside.map(|outside| outside.floor);
    b.outside_wall = layout.outside.map(|outside| outside.wall);

    // Floors: one per Zone, round any sunken floor in it.
    for zone in layout.zone_ids() {
        let holes: Vec<Sunken> = layout.sunken.iter().copied().filter(|sunken| sunken.zone == zone).collect();
        b.floor(zone, &holes);
    }
    (layout.build)(&mut b);

    // Raised and sunken floors, and the steps and ramps between floors.
    for raised in layout.raised_floors {
        b.raised_floor(raised);
    }
    for infill in layout.infills {
        b.infill(infill);
    }
    for sunken in layout.sunken {
        b.sunken(sunken);
    }
    for slope in layout.slopes {
        b.slope(slope);
    }
    for jump_pad in layout.jump_pads {
        b.jump_pad(jump_pad);
    }
    for line in layout.ziplines {
        b.zipline(line);
    }
    for (index, generator) in layout.generators.iter().enumerate() {
        b.generator(index, generator);
    }

    // The Props.
    for (nth, prop) in layout.props.iter().enumerate() {
        // The Refinery's plant is dressed by hand (`refinery::plant`): its Props are colliders here.
        if *map == MapId::Refinery && refinery::plant::dressed(prop) {
            b.solid_prop(prop);
        } else {
            b.prop(prop, nth);
        }
    }

    // Ceilings over the indoor Zones.
    // (A Map with Darkness builds its own, solid ones.)
    if layout.roofed && !layout.darkness {
        for zone in layout.zone_ids().filter(|&zone| layout.indoor(zone)) {
            b.ceiling(zone, layout.sunken);
        }
    }

    // Water: the surfaces, and the walls round Deep Water.
    crate::maps::water::spawn_water(&mut commands, &mut meshes, &mut materials, layout);
    crate::maps::shifting::spawn_pieces(&mut commands, &mut meshes, &mut materials, layout);
    crate::maps::fire::spawn_fire(&mut commands, &mut meshes, &mut materials, *map);

    // Chalk outlines: a pale gun shape drawn on the wall, its Buyable just in front.
    let chalk_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.9, 0.9, 0.85),
        perceptual_roughness: 1.0,
        emissive: LinearRgba::rgb(CHALK_FAINT_GLOW, CHALK_FAINT_GLOW, CHALK_FAINT_GLOW),
        ..default()
    });
    let barrel = meshes.add(Cuboid::new(1.2, 0.12, 0.02));
    let grip = meshes.add(Cuboid::new(0.12, 0.3, 0.02));
    for &(weapon, zone, centre, facing) in layout.wall_weapons {
        let price = wall_price(weapon).expect("only Wall Weapons go on walls");
        let normal = Vec3::new(facing.x, 0.0, facing.y);
        // Lay the outline flat against the wall, its length along the wall.
        let rotation = Quat::from_rotation_arc(Vec3::Z, normal);
        commands
            .spawn((
                InRun,
                WallWeapon(weapon),
                priced_for(weapon),
                Offers::default(),
                Buyable {
                    use_point: centre + normal * 0.05,
                    prompt: String::new(),
                    price: Some(price),
                    range: USE_RANGE,
                },
                Chalk(zone),
                Mesh3d(barrel.clone()),
                MeshMaterial3d(chalk_mat.clone()),
                Transform::from_translation(centre + normal * 0.01).with_rotation(rotation),
            ))
            .with_child((
                Chalk(zone),
                Mesh3d(grip.clone()),
                MeshMaterial3d(chalk_mat.clone()),
                Transform::from_xyz(0.3, -0.2, 0.0),
            ));
    }

    // Spawn Points: one outside each window, the Yard's Risers, the Hellhound and Special Spawn
    // Points, and under each Vent, with the Vent itself: a dark duct opening up near the top of the room.
    for barrier in map.barriers() {
        let zone = &layout.windows[usize::from(barrier.0)].0;
        commands.spawn((
            InRun,
            SpawnPoint {
                zone: *zone,
                kind: SpawnKind::Window(barrier),
            },
            Transform::from_translation(window_spawn(*map, barrier)),
        ));
    }
    for &(zone, at) in layout.risers {
        commands.spawn((
            InRun,
            SpawnPoint {
                zone,
                kind: SpawnKind::Riser,
            },
            Transform::from_translation(at),
        ));
    }
    for &(zone, at) in layout.wading {
        commands.spawn((
            InRun,
            SpawnPoint {
                zone,
                kind: SpawnKind::Wading,
            },
            Transform::from_translation(at),
        ));
    }
    for &(zone, at) in layout.hellhound_spawns {
        commands.spawn((
            InRun,
            SpawnPoint {
                zone,
                kind: SpawnKind::Hellhound,
            },
            Transform::from_translation(at),
        ));
    }
    for &(zone, at) in layout.special_spawns {
        commands.spawn((
            InRun,
            SpawnPoint {
                zone,
                kind: SpawnKind::Special,
            },
            Transform::from_translation(at),
        ));
    }
    let vent_mesh = meshes.add(Cuboid::new(1.2, 0.3, 1.2));
    let vent_mat = materials.add(Color::srgb(0.08, 0.08, 0.09));
    for &(zone, at) in layout.vents {
        commands.spawn((
            InRun,
            SpawnPoint {
                zone,
                kind: SpawnKind::Vent,
            },
            Transform::from_translation(at),
        ));
        commands.spawn((
            InRun,
            Mesh3d(vent_mesh.clone()),
            MeshMaterial3d(vent_mat.clone()),
            Transform::from_translation(at + Vec3::Y * (NOVA_VENT_HEIGHT + 0.15)),
        ));
    }

    // Lighting: the Look's sun, and a lamp in each room.
    let look = layout.look;
    commands.spawn((
        InRun,
        DirectionalLight {
            illuminance: look.sun_lux,
            shadow_maps_enabled: look.casts_sun_shadows(),
            color: look.sun_colour,
            ..default()
        },
        look.cascade_config(),
        Transform::default().looking_at(look.sun_direction(layout.sun), Vec3::Y),
    ));
    if layout.roofed {
        // Warm downward spots, each with a glowing bulb, that light every indoor floor.
        let bulb = meshes.add(Sphere::new(0.12));
        // A Tube's housing, 1.2 x 0.06 x 0.2 m, and the emissive tube box under it.
        let tube_housing = meshes.add(Cuboid::new(1.2, 0.06, 0.2));
        let tube_glass = meshes.add(Cuboid::new(1.1, 0.04, 0.1));
        let mut housings: HashMap<ZoneId, Handle<StandardMaterial>> = HashMap::new();
        // A street's gas lamp stands on a thin iron post, and lights less far than a room's.
        let post_mesh = meshes.add(Cuboid::new(0.12, 1.0, 0.12));
        let post_mat = materials.add(Color::srgb(0.05, 0.05, 0.055));
        // The Archive's pendants: a unit brass rod (scaled to its drop) and a 0.32 m globe; and the cellar bulbs' cage.
        let globe = meshes.add(Sphere::new(0.16));
        let rod_mesh = meshes.add(Cylinder::new(0.012, 1.0));
        let brass = materials.add(StandardMaterial { base_color: Color::srgb(0.75, 0.55, 0.25), metallic: 0.9, perceptual_roughness: 0.35, ..default() });
        let cage_post = meshes.add(Cuboid::new(0.012, 0.3, 0.012));
        let cage_iron = materials.add(Color::srgb(0.06, 0.06, 0.065));
        // The Refinery's sodium cobra head (housing, lens) and its 1 m arm.
        let cobra_head = meshes.add(Cuboid::new(0.7, 0.12, 0.3));
        let cobra_lens = meshes.add(Cuboid::new(0.5, 0.05, 0.22));
        let arm_mesh = meshes.add(Cuboid::new(0.08, 0.08, 1.0));
        for &(zone, at) in layout.lamps {
            let out_of_doors = !layout.indoor(zone);
            let colour = palette(*map, Some(zone)).light;
            let style = layout.lamp_style_in(zone);
            let tube = style == LampStyle::Tube;
            // The Archive's cellar bulbs wear a wire cage and run at half until the Power.
            let sodium_map = layout.lamp_style == LampStyle::Sodium;
            let caged = style == LampStyle::Bulb && (sodium_map || layout.lamp_style == LampStyle::Pendant && !out_of_doors);
            let glow = materials.add(StandardMaterial {
                base_color: colour,
                emissive: LinearRgba::from(colour) * 12.0,
                ..default()
            });
            let light = (
                InRun,
                Lamp::in_zone(zone),
                SpotLight {
                    color: colour,
                    intensity: SPOT_LAMP_INTENSITY * look.lamps,
                    range: if out_of_doors { OUTDOOR_LAMP_RANGE } else { 25.0 },
                    outer_angle: SPOT_LAMP_CONE,
                    inner_angle: SPOT_LAMP_CONE * 0.6,
                    ..default()
                },
                Transform::from_translation(at).looking_to(Vec3::NEG_Y, Vec3::X),
            );
            if tube {
                // A fluorescent tube: a housing in the Zone's trim paint against the ceiling, and
                // the glowing tube under it. The spot hangs beneath both. The lamp follows its
                // `LampFlicker`, and the tube's glow follows the lamp.
                let housing = housings.entry(zone).or_insert_with(|| materials.add(palette(*map, Some(zone)).trim)).clone();
                let full = LinearRgba::from(colour) * 12.0;
                commands
                    .spawn((light, if sodium_map { LampFlicker::steady(*map, zone, at, Some((glow.clone(), full))) } else { LampFlicker::new(*map, zone, at, Some((glow.clone(), full))) }))
                    .with_child((Mesh3d(tube_housing.clone()), MeshMaterial3d(housing), Transform::from_xyz(0.0, 0.1, 0.0), NotShadowCaster))
                    .with_child((Mesh3d(tube_glass.clone()), MeshMaterial3d(glow), Transform::from_xyz(0.0, 0.05, 0.0), NotShadowCaster));
            } else if style == LampStyle::Sodium {
                // A cobra head: a dark housing over the glowing lens, on an arm 1 m out from the post (built below), pointing away from the Zone's middle.
                let away = sodium_arm(*map, zone, at);
                commands
                    .spawn(light)
                    .with_child((Mesh3d(cobra_head.clone()), MeshMaterial3d(post_mat.clone()), Transform::from_xyz(0.0, 0.1, 0.0), NotShadowCaster))
                    .with_child((Mesh3d(cobra_lens.clone()), MeshMaterial3d(glow), Transform::from_xyz(0.0, 0.03, 0.0), NotShadowCaster));
                let post = at - away;
                commands.spawn((
                    InRun,
                    Mesh3d(arm_mesh.clone()),
                    MeshMaterial3d(post_mat.clone()),
                    Transform::from_translation(Vec3::new(at.x - away.x / 2.0, at.y + 0.05, at.z - away.z / 2.0)).looking_to(away, Vec3::Y),
                    NotShadowCaster,
                ));
                let height = at.y - layout.floor(zone);
                commands.spawn((
                    InRun,
                    Mesh3d(post_mesh.clone()),
                    MeshMaterial3d(post_mat.clone()),
                    Transform::from_translation(Vec3::new(post.x, layout.floor(zone) + height / 2.0, post.z)).with_scale(Vec3::new(1.5, height, 1.5)),
                    NotShadowCaster,
                ));
            } else if style == LampStyle::Pendant {
                // A brass rod from the ceiling to an opal-glass globe, which is the lamp's own glow.
                let drop = pendant_drop(*map, zone);
                commands.spawn(light);
                commands.spawn((InRun, Mesh3d(globe.clone()), MeshMaterial3d(glow), Transform::from_translation(at), NotShadowCaster));
                commands.spawn((
                    InRun,
                    Mesh3d(rod_mesh.clone()),
                    MeshMaterial3d(brass.clone()),
                    Transform::from_translation(at + Vec3::Y * drop / 2.0).with_scale(Vec3::new(1.0, drop, 1.0)),
                    NotShadowCaster,
                ));
            } else if caged {
                let full = LinearRgba::from(colour) * 12.0;
                let mut lamp = commands.spawn(light);
                // The Archive's cellar bulbs keep their bursts; the Refinery's caged bulbs are steady (no idle flicker anywhere on that Map).
                if !sodium_map {
                    lamp.insert(LampFlicker::cellar(*map, zone, at, Some((glow.clone(), full))));
                }
                lamp.with_child((Mesh3d(bulb.clone()), MeshMaterial3d(glow), NotShadowCaster));
                // Four thin boxes round the bulb.
                for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    commands.spawn((
                        InRun,
                        Mesh3d(cage_post.clone()),
                        MeshMaterial3d(cage_iron.clone()),
                        Transform::from_translation(at + Vec3::new(dx * 0.1, 0.0, dz * 0.1)),
                        NotShadowCaster,
                    ));
                }
            } else {
                commands.spawn(light).with_child((Mesh3d(bulb.clone()), MeshMaterial3d(glow), NotShadowCaster));
            }
            if out_of_doors && !layout.darkness && style != LampStyle::Sodium {
                let height = at.y - layout.floor(zone) - 0.15;
                commands.spawn((
                    InRun,
                    Mesh3d(post_mesh.clone()),
                    MeshMaterial3d(post_mat.clone()),
                    Transform::from_translation(Vec3::new(at.x, layout.floor(zone) + height / 2.0, at.z)).with_scale(Vec3::new(1.0, height, 1.0)),
                    NotShadowCaster,
                ));
            }
        }
        // A light probe in each indoor Zone, so the room is lit by its own dim constant colour and
        // not the sky's, however bright the Yard through its Door.
        // (None under Darkness, whose ambient light is zero.)
        if let (Some(mut images), false) = (images, layout.darkness) {
            for spec in probes(*map) {
                let probe = EnvironmentMapLight::solid_color(&mut images, spec.colour).with_intensity(spec.brightness);
                commands.spawn((
                    InRun,
                    LightProbe::default(),
                    probe,
                    Transform::from_translation((spec.lo + spec.hi) / 2.0).with_scale(spec.hi - spec.lo),
                ));
            }
        }
        if *map == MapId::Archive {
            archive::daylight::spawn(&mut commands, &mut meshes, &mut materials);
            archive::flood::spawn(&mut commands, &mut meshes, &mut materials, layout);
        }
    } else {
        for &(zone, at) in layout.lamps {
            commands.spawn((
                InRun,
                Lamp::in_zone(zone),
                PointLight {
                    color: palette(*map, Some(zone)).light,
                    intensity: LAMP_INTENSITY * look.lamps,
                    range: 25.0,
                    ..default()
                },
                Transform::from_translation(at),
            ));
        }
    }
    crate::maps::darkness::flood::spawn(&mut commands, &mut meshes, &mut materials, layout);
    // The Refinery's sky: the flare stack, its flame and plume, and the plant past the wall.
    if *map == MapId::Refinery {
        let sprites = refinery::sky::load_sprites(asset_server.as_deref().filter(|_| can_load_images));
        refinery::sky::spawn(&mut commands, &mut meshes, &mut materials, sprites);
    }
}

#[cfg(test)]
mod plan;

#[cfg(test)]
mod rail_tests;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::enemies::nav::{Gate, zone_at};
    use crate::enemies::zombie::headless::Sim;

    /// How far apart two colours are, as straight-line distance between their sRGB values.
    fn apart(a: Color, b: Color) -> f32 {
        let (a, b) = (a.to_srgba(), b.to_srgba());
        Vec3::new(a.red - b.red, a.green - b.green, a.blue - b.blue).length()
    }

    /// Every Zone of every Map, with the Map it's on.
    fn all_zones() -> impl Iterator<Item = (MapId, ZoneId)> {
        MapId::ALL.into_iter().flat_map(|map| map.layout().zone_ids().map(move |zone| (map, zone)))
    }

    /// Whether `at` is inside `zone`'s volume on `map`.
    fn inside(map: MapId, zone: ZoneId, at: Vec3) -> bool {
        let (lo, hi) = map.layout().volume(zone);
        at.cmpge(lo).all() && at.cmple(hi).all()
    }

    #[test]
    fn a_zones_set_names_its_prop_variants_and_nth_picks_between_them() {
        use textures::Material::*;
        // The Workshop's tables are steel; elsewhere in the house they are planks.
        assert_eq!(prop_variant(MapId::Greybox, zones::greybox::WORKSHOP, PropKind::Table, 0, Vec3::ONE).unwrap().material, RustyMetal02);
        assert_eq!(prop_variant(MapId::Greybox, zones::greybox::START_ROOM, PropKind::Table, 0, Vec3::ONE).unwrap().material, WeatheredPlanks);
        // A Pillar wears its Zone's wall.
        assert_eq!(prop_variant(MapId::Greybox, zones::greybox::PASSAGE, PropKind::Pillar, 3, Vec3::ONE).unwrap().material, BrickWall001);
        // Every kind but none still in paint has a look in every Zone, and nth wraps round.
        for kind in [PropKind::Crate, PropKind::Sandbags, PropKind::Headstone, PropKind::Table, PropKind::Bench, PropKind::Counter, PropKind::Altar, PropKind::Pillar, PropKind::Shelf, PropKind::Rubble, PropKind::Barrel, PropKind::Machine, PropKind::Tree, PropKind::Bed, PropKind::Trolley, PropKind::Locker, PropKind::Tub, PropKind::Sign, PropKind::Stack, PropKind::Pipe, PropKind::Vehicle] {
            assert!(prop_variant(MapId::Greybox, zones::greybox::START_ROOM, kind, 7, Vec3::ONE).is_some(), "{kind:?}");
        }
        // With two variants named, nth alternates.
        const TWO: &[PropVariant] = &[boxed(WeatheredPlanks), boxed(RustyMetal02)];
        let pick = |nth: usize| TWO[nth % TWO.len()].material;
        assert_eq!((pick(0), pick(1), pick(2)), (WeatheredPlanks, RustyMetal02, WeatheredPlanks));
    }

    /// Every Poly Haven variant a Zone's set names (a model under `models/`) is some Prop's look:
    /// its unit fits at least one Prop of its kind in that Zone, on some Map. And when its file is
    /// there, it holds at most about 2k triangles.
    #[test]
    fn every_named_prop_model_fits_a_prop_of_its_kind_in_its_zone() {
        let mut checked = 0;
        for (map, zone) in all_zones() {
            let Some(set) = materials(map, Some(zone)) else { continue };
            for (kind, variants) in set.props {
                for (path, unit) in variants.iter().filter_map(|variant| variant.model) {
                    assert!((path.starts_with("models/") && path.ends_with("/model.gltf")) || (path.starts_with("props/") && path.ends_with(".gltf")), "{path}");
                    let mut props = map.layout().props.iter().filter(|prop| prop.zone == zone && prop.kind == *kind);
                    let covered = |prop: &Prop| if *kind == PropKind::Counter { Vec3::new(prop.size.x, prop.size.y - 0.05, prop.size.z) } else { prop.size };
                    assert!(props.any(|prop| fitting::fit(unit, covered(prop)).is_some()), "{path} fits no {kind:?} in {zone:?}");
                    checked += 1;
                    if let Ok(text) = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join(path)) {
                        let gltf: serde_json::Value = serde_json::from_str(&text).unwrap();
                        let indices = gltf["meshes"][0]["primitives"][0]["indices"].as_u64().unwrap() as usize;
                        let triangles = gltf["accessors"][indices]["count"].as_u64().unwrap() / 3;
                        assert!(triangles <= 2100, "{path}: {triangles} triangles");
                    }
                }
            }
        }
        assert!(checked >= 20, "only {checked} model variants named");
    }

    /// Each of the Poly Haven models of the Props (the first ten, the Sanatorium's seven and the Refinery's eight units) is named by some Zone's set.
    #[test]
    fn every_poly_haven_prop_model_belongs_to_a_zone() {
        let mut named = Vec::new();
        for (map, zone) in all_zones() {
            if let Some(set) = materials(map, Some(zone)) {
                for (_, variants) in set.props {
                    named.extend(variants.iter().filter_map(|variant| variant.model.map(|(path, _)| path)));
                }
            }
        }
        for id in ["barrel_03", "Barrel_01", "wine_barrel_01", "painted_wooden_table", "metal_office_desk", "wooden_table_02", "vintage_wooden_drawer_01", "wooden_bookshelf_worn", "painted_wooden_cabinet_02", "worn_metal_rack",
            "old_bed_frame", "wheelchair_01", "tool_cart", "steel_frame_shelves_01", "drawer_cabinet", "WetFloorSign_01", "vintage_day_bed",
            // The Refinery's (#574): the flood heads are the masts', not a Prop's, so no Zone's set names them.
            "concrete_road_barrier", "utility_box_01", "portable_welding_cart", "old_military_compressor", "metal_jerrycan", "pipe_manifold", "pipe_run", "fire_escape"] {
            assert!(named.contains(&format!("models/{id}/model.gltf").as_str()), "{id} is in no Zone's set");
        }
    }

    #[test]
    fn a_prop_takes_the_next_variant_whose_model_fits_it() {
        // The West Hall lists a bookshelf and a cabinet: a 1 m x 2.3 m x 0.65 m Prop fits the cabinet
        // whichever `nth` asks.
        let size = Vec3::new(1.0, 2.3, 0.65);
        for nth in 0..4 {
            assert_eq!(prop_variant(MapId::Greybox, zones::greybox::WEST_HALL, PropKind::Shelf, nth, size).unwrap(), CABINET, "{nth}");
        }
        // Nothing fits a tiny Shelf, so `nth` picks as before and the box stays.
        assert_eq!(prop_variant(MapId::Greybox, zones::greybox::WEST_HALL, PropKind::Shelf, 1, Vec3::splat(0.3)).unwrap(), CABINET);
    }

    /// The Sanatorium's 68 Props (#505 §7's table): so many in each Zone, and every one either fits a variant
    /// its Zone's set names, scaled within 15% on every axis, or has none and stays a textured box.
    #[test]
    fn the_sanatorium_has_68_props_each_fitting_a_variant_within_15_percent_or_staying_a_textured_box() {
        let layout = MapId::Sanatorium.layout();
        assert_eq!(layout.props.len(), 68);
        let table = [
            (zones::sanatorium::FORECOURT, 6), (zones::sanatorium::ENTRANCE_HALL, 4), (zones::sanatorium::WEST_CORRIDOR, 3), (zones::sanatorium::EAST_CORRIDOR, 3), (zones::sanatorium::GARDEN_COURT, 7), (zones::sanatorium::REFECTORY, 5), (zones::sanatorium::BOILER_HOUSE, 6), (zones::sanatorium::MORTUARY, 4), (zones::sanatorium::LONG_WARD, 7),
            (zones::sanatorium::DAY_ROOM, 3), (zones::sanatorium::BATH_HALL, 4), (zones::sanatorium::TREATMENT_ROOM, 2), (zones::sanatorium::ISOLATION_WARD, 4), (zones::sanatorium::CHILDRENS_WARD, 4), (zones::sanatorium::UPPER_LANDING, 2), (zones::sanatorium::OPERATING_THEATRE, 1), (zones::sanatorium::SUN_ROOF, 3),
        ];
        for (zone, count) in table {
            assert_eq!(layout.props.iter().filter(|prop| prop.zone == zone).count(), count, "{}", crate::maps::map::MapId::Sanatorium.layout().zone_name(zone));
        }
        let (mut fitted, mut boxes) = (0, 0);
        for (nth, prop) in layout.props.iter().enumerate() {
            let covered = if prop.kind == PropKind::Counter { Vec3::new(prop.size.x, prop.size.y - 0.05, prop.size.z) } else { prop.size };
            let variant = prop_variant(crate::maps::map::MapId::Sanatorium, prop.zone, prop.kind, nth, covered).unwrap_or_else(|| panic!("the {:?} at {} has no look", prop.kind, prop.at));
            let named = materials(crate::maps::map::MapId::Sanatorium, Some(prop.zone)).unwrap().props.iter().find(|(kind, _)| *kind == prop.kind).is_some_and(|(_, variants)| variants.iter().any(|v| v.model.is_some()));
            match variant.model.and_then(|(_, unit)| fitting::fit(unit, covered)) {
                Some(fit) => {
                    assert!(fit.scale.to_array().into_iter().all(|s| (1.0 - fitting::MAX_STRETCH..=1.0 + fitting::MAX_STRETCH).contains(&s)), "{:?} at {}: {fit:?}", prop.kind, prop.at);
                    fitted += 1;
                }
                None => {
                    // A Prop with no model to fit stays its textured box: only the ones its set gave no model, on purpose.
                    assert!(!named, "the {:?} at {} in the {} names a model that doesn't fit it", prop.kind, prop.at, crate::maps::map::MapId::Sanatorium.layout().zone_name(prop.zone));
                    boxes += 1;
                }
            }
        }
        assert_eq!(fitted + boxes, 68);
        assert!(fitted >= 44, "only {fitted} of the Sanatorium's Props are fitted ({boxes} boxes)");
    }

    /// The Mortuary's drawer bank lays three drawer cabinets; the Long Ward's beds and the Children's Ward's cots are what #505 names.
    #[test]
    fn the_sanatorium_props_wear_the_variants_the_look_decision_names() {
        let layout = MapId::Sanatorium.layout();
        let wearing = |zone: ZoneId, kind: PropKind| -> Vec<&'static str> {
            layout.props.iter().enumerate().filter(|(_, prop)| prop.zone == zone && prop.kind == kind).map(|(nth, prop)| {
                let covered = if prop.kind == PropKind::Counter { Vec3::new(prop.size.x, prop.size.y - 0.05, prop.size.z) } else { prop.size };
                prop_variant(crate::maps::map::MapId::Sanatorium, zone, kind, nth, covered).unwrap().model.map_or("box", |(path, _)| path)
            }).collect()
        };
        assert_eq!(wearing(zones::sanatorium::LONG_WARD, PropKind::Bed), ["models/old_bed_frame/model.gltf"; 6]);
        assert_eq!(wearing(zones::sanatorium::CHILDRENS_WARD, PropKind::Bed), ["props/cot/cot.gltf"; 3]);
        assert_eq!(wearing(zones::sanatorium::BATH_HALL, PropKind::Tub), ["props/bath_tub/bath_tub.gltf"; 4]);
        assert_eq!(wearing(zones::sanatorium::MORTUARY, PropKind::Bed), ["props/mortuary_slab/mortuary_slab.gltf"; 3]);
        assert_eq!(wearing(zones::sanatorium::MORTUARY, PropKind::Locker), ["models/drawer_cabinet/model.gltf"]);
        assert_eq!(wearing(zones::sanatorium::FORECOURT, PropKind::Machine), ["props/ambulance/ambulance.gltf"]);
        assert_eq!(wearing(zones::sanatorium::CHILDRENS_WARD, PropKind::Bench), ["props/rocking_horse/rocking_horse.gltf"]);
        assert_eq!(wearing(zones::sanatorium::TREATMENT_ROOM, PropKind::Bed), ["props/gurney/gurney.gltf"]);
        assert_eq!(wearing(zones::sanatorium::BOILER_HOUSE, PropKind::Trolley), ["models/tool_cart/model.gltf"]);
        // The drawer bank is three cabinets laid along its long axis.
        let bank = layout.props.iter().find(|prop| prop.kind == PropKind::Locker).unwrap();
        assert_eq!(fitting::fit(Vec3::new(1.076, 1.8, 0.5), bank.size).unwrap().copies, 3);
        // The corridors' wheelchair and dressing trolley each get the model that fits them.
        for zone in [zones::sanatorium::WEST_CORRIDOR, zones::sanatorium::EAST_CORRIDOR] {
            let mut seen = wearing(zone, PropKind::Trolley);
            seen.sort_unstable();
            assert_eq!(seen, ["models/wheelchair_01/model.gltf", "props/dressing_trolley/dressing_trolley.gltf"], "{}", crate::maps::map::MapId::Sanatorium.layout().zone_name(zone));
            assert_eq!(wearing(zone, PropKind::Sign), ["models/WetFloorSign_01/model.gltf"]);
        }
    }

    /// The Archive's reading level's Props (#515 section 9's table for the Catalogue Hall, Reading Room, Map Room and Lecture Theatre): so many of each
    /// kind in each Zone, and every one either fits a variant its Zone's set names, scaled within 15% on every axis, or has none and stays a textured
    /// box (only the three bust plinths, whose bust is dressing).
    #[test]
    fn the_archives_reading_level_props_each_fit_a_variant_within_15_percent_or_stay_a_textured_box() {
        use PropKind::*;
        let layout = MapId::Archive.layout();
        let table: [(ZoneId, &[(PropKind, usize)]); 4] = [
            (zones::archive::CATALOGUE_HALL, &[(Catalogue, 2), (Shelf, 1), (Trolley, 2), (Pillar, 1)]),
            (zones::archive::READING_ROOM, &[(Table, 7), (Shelf, 1), (Pillar, 2), (Case, 2), (Ladder, 2)]),
            (zones::archive::MAP_ROOM, &[(Counter, 4), (Globe, 1), (Table, 1), (Shelf, 3)]),
            (zones::archive::LECTURE_THEATRE, &[(Bench, 1), (Table, 2), (Sign, 1)]),
        ];
        for (zone, kinds) in table {
            for &(kind, count) in kinds {
                assert_eq!(layout.props.iter().filter(|prop| prop.zone == zone && prop.kind == kind).count(), count, "{kind:?} in the {}", crate::maps::map::MapId::Archive.layout().zone_name(zone));
            }
            assert_eq!(layout.props.iter().filter(|prop| prop.zone == zone).count(), kinds.iter().map(|(_, n)| n).sum::<usize>(), "the {}'s Props", crate::maps::map::MapId::Archive.layout().zone_name(zone));
        }
        let (mut fitted, mut boxes) = (0, 0);
        for (nth, prop) in layout.props.iter().enumerate().filter(|(_, prop)| table.iter().any(|(zone, _)| *zone == prop.zone)) {
            let covered = if prop.kind == PropKind::Counter { Vec3::new(prop.size.x, prop.size.y - 0.05, prop.size.z) } else { prop.size };
            let variant = prop_variant(crate::maps::map::MapId::Archive, prop.zone, prop.kind, nth, covered).unwrap_or_else(|| panic!("the {:?} at {} has no look", prop.kind, prop.at));
            match variant.model.and_then(|(_, unit)| fitting::fit(unit, covered)) {
                Some(fit) => {
                    assert!(fit.scale.to_array().into_iter().all(|s| (1.0 - fitting::MAX_STRETCH..=1.0 + fitting::MAX_STRETCH).contains(&s)), "{:?} at {}: {fit:?}", prop.kind, prop.at);
                    fitted += 1;
                }
                None => {
                    assert!(prop.kind == PropKind::Pillar, "the {:?} at {} in the {} stays a box, and it is no plinth", prop.kind, prop.at, crate::maps::map::MapId::Archive.layout().zone_name(prop.zone));
                    boxes += 1;
                }
            }
        }
        assert_eq!((fitted, boxes), (30, 3));
    }

    /// What each of the reading level's Props wears: the card catalogue banks laid four to a bank, the issue desk, the reading tables laid twice, and
    /// the rest.
    #[test]
    fn the_archives_reading_level_props_wear_the_variants_the_look_decision_names() {
        let layout = MapId::Archive.layout();
        let wearing = |zone: ZoneId, kind: PropKind| -> Vec<&'static str> {
            layout.props.iter().enumerate().filter(|(_, prop)| prop.zone == zone && prop.kind == kind).map(|(nth, prop)| {
                let covered = if prop.kind == PropKind::Counter { Vec3::new(prop.size.x, prop.size.y - 0.05, prop.size.z) } else { prop.size };
                prop_variant(crate::maps::map::MapId::Archive, zone, kind, nth, covered).unwrap().model.map_or("box", |(path, _)| path)
            }).collect()
        };
        assert_eq!(wearing(zones::archive::CATALOGUE_HALL, PropKind::Catalogue), ["props/card_catalogue/card_catalogue.gltf"; 2]);
        assert_eq!(wearing(zones::archive::CATALOGUE_HALL, PropKind::Shelf), ["models/vintage_grandfather_clock_01/model.gltf"]);
        assert_eq!(wearing(zones::archive::CATALOGUE_HALL, PropKind::Trolley), ["props/book_trolley/book_trolley.gltf"; 2]);
        let mut tables = wearing(zones::archive::READING_ROOM, PropKind::Table);
        tables.sort_unstable();
        assert_eq!(tables, ["models/dining_table/model.gltf"; 6].into_iter().chain(["props/issue_desk/issue_desk.gltf"]).collect::<Vec<_>>());
        assert_eq!(wearing(zones::archive::READING_ROOM, PropKind::Case), ["props/display_case/display_case.gltf"; 2]);
        assert_eq!(wearing(zones::archive::READING_ROOM, PropKind::Ladder), ["models/wooden_ladder/model.gltf"; 2]);
        assert_eq!(wearing(zones::archive::MAP_ROOM, PropKind::Counter), ["models/vintage_wooden_drawer_01/model.gltf"; 4]);
        assert_eq!(wearing(zones::archive::MAP_ROOM, PropKind::Globe), ["props/globe/globe.gltf"]);
        assert_eq!(wearing(zones::archive::MAP_ROOM, PropKind::Table), ["props/lectern/lectern.gltf"]);
        let mut shelves = wearing(zones::archive::MAP_ROOM, PropKind::Shelf);
        shelves.sort_unstable();
        assert_eq!(shelves, ["models/GothicCabinet_01/model.gltf", "models/wooden_bookshelf_worn/model.gltf", "models/wooden_bookshelf_worn/model.gltf"]);
        assert_eq!(wearing(zones::archive::LECTURE_THEATRE, PropKind::Bench), ["props/theatre_bench/theatre_bench.gltf"]);
        let mut theatre_tables = wearing(zones::archive::LECTURE_THEATRE, PropKind::Table);
        theatre_tables.sort_unstable();
        assert_eq!(theatre_tables, ["props/lectern/lectern.gltf", "props/projector/projector.gltf"]);
        assert_eq!(wearing(zones::archive::LECTURE_THEATRE, PropKind::Sign), ["models/standing_chalkboard_01/model.gltf"]);
        // Two copies of the dining table make a 4.5 m reading table; four card drawers' runs make a bank.
        let bank = layout.props.iter().find(|prop| prop.kind == PropKind::Catalogue).unwrap();
        assert_eq!(fitting::fit(CARD_CATALOGUE.model.unwrap().1, bank.size).unwrap().copies, 4);
        let reading = layout.props.iter().find(|prop| prop.zone == zones::archive::READING_ROOM && prop.kind == PropKind::Table && prop.size.x < 5.0).unwrap();
        assert_eq!(fitting::fit(DINING_TABLE.model.unwrap().1, reading.size).unwrap().copies, 2);
    }

    /// The Archive's stacks level and cellar Props (#515 section 9's rows for the ring halls, the Bindery, the Well Stair and the four cellar Zones):
    /// so many of each kind in each Zone, and every one fits a variant its Zone's set names, scaled within 15% on every axis (none stays a box).
    #[test]
    fn the_archives_stacks_and_cellar_props_each_fit_a_variant_within_15_percent() {
        use PropKind::*;
        let layout = MapId::Archive.layout();
        let ring: &[(PropKind, usize)] = &[(Ladder, 1), (Trolley, 1), (Crate, 1)];
        let table: [(ZoneId, &[(PropKind, usize)]); 10] = [
            (zones::archive::OLD_STACKS, ring),
            (zones::archive::FOLIO_STACKS, ring),
            (zones::archive::PERIODICAL_STACKS, ring),
            (zones::archive::NEW_STACKS, ring),
            (zones::archive::BINDERY, &[(Machine, 3), (Bench, 2), (Shelf, 1)]),
            (zones::archive::WELL_STAIR, &[(Crate, 1)]),
            (zones::archive::FLOODED_CELLAR, &[(Crate, 3), (Barrel, 1)]),
            (zones::archive::UNDERCROFT, &[(Crate, 2)]),
            (zones::archive::STRONG_ROOM, &[(Safe, 4), (Case, 1), (Crate, 3)]),
            (zones::archive::PUMP_ROOM, &[(Machine, 2), (Barrel, 3), (Shelf, 1)]),
        ];
        let mut fitted = 0;
        for (zone, kinds) in table {
            let mine = |kind: PropKind| layout.props.iter().filter(move |prop| prop.zone == zone && prop.kind == kind && !prop_is_loop_or_stack(prop)).count();
            for &(kind, count) in kinds {
                assert_eq!(mine(kind), count, "{kind:?} in the {}", crate::maps::map::MapId::Archive.layout().zone_name(zone));
            }
            let (all, listed) = (layout.props.iter().filter(|prop| prop.zone == zone && !prop_is_loop_or_stack(prop)).count(), kinds.iter().map(|(_, n)| n).sum::<usize>());
            assert_eq!(all, listed, "the {}'s Props", crate::maps::map::MapId::Archive.layout().zone_name(zone));
        }
        for (nth, prop) in layout.props.iter().enumerate().filter(|(_, prop)| table.iter().any(|(zone, _)| *zone == prop.zone) && !prop_is_loop_or_stack(prop)) {
            let variant = prop_variant(crate::maps::map::MapId::Archive, prop.zone, prop.kind, nth, prop.size).unwrap_or_else(|| panic!("the {:?} at {} has no look", prop.kind, prop.at));
            let Some(fit) = variant.model.and_then(|(_, unit)| fitting::fit(unit, prop.size)) else {
                panic!("the {:?} at {} in the {} fits none of its Zone's variants and would stay a box", prop.kind, prop.at, crate::maps::map::MapId::Archive.layout().zone_name(prop.zone));
            };
            assert!(fit.scale.to_array().into_iter().all(|s| (1.0 - fitting::MAX_STRETCH..=1.0 + fitting::MAX_STRETCH).contains(&s)), "{:?} at {}: {fit:?}", prop.kind, prop.at);
            fitted += 1;
        }
        assert_eq!(fitted, 39);
        // The cellar's 8 piers are castle brick and the Undercroft's 9 columns medieval blocks, even though the Pillar's own look names none.
        let wall = |zone: ZoneId, material: textures::Material| {
            let piers: Vec<_> = layout.props.iter().enumerate().filter(|(_, prop)| prop.zone == zone && prop.kind == Pillar).collect();
            assert!(piers.iter().all(|(nth, prop)| prop_variant(crate::maps::map::MapId::Archive, zone, Pillar, *nth, prop.size).unwrap().material == material), "{}", crate::maps::map::MapId::Archive.layout().zone_name(zone));
            piers.len()
        };
        assert_eq!((wall(zones::archive::FLOODED_CELLAR, textures::Material::CastleBrick02Red), wall(zones::archive::UNDERCROFT, textures::Material::MedievalBlocks05)), (8, 9));
    }

    /// The Archive's loop centres (the piers and columns) and fixed stacks, which have their own tests and looks.
    fn prop_is_loop_or_stack(prop: &Prop) -> bool {
        prop.kind == PropKind::Stack || (prop.kind == PropKind::Pillar && matches!(prop.zone, zones::archive::FLOODED_CELLAR | zones::archive::UNDERCROFT))
    }

    /// What the stacks level's and cellar's Props wear: the ring halls' ladders, trolleys and book piles, the Bindery's presses and guillotine, the
    /// deed boxes (a rack laid twice, a stack laid once), the safes and the pump engines.
    #[test]
    fn the_archives_stacks_and_cellar_props_wear_the_variants_the_look_decision_names() {
        let layout = MapId::Archive.layout();
        let wearing = |zone: ZoneId, kind: PropKind| -> Vec<&'static str> {
            let mut out: Vec<_> = layout.props.iter().enumerate().filter(|(_, prop)| prop.zone == zone && prop.kind == kind).map(|(nth, prop)| prop_variant(crate::maps::map::MapId::Archive, zone, kind, nth, prop.size).unwrap().model.map_or("box", |(path, _)| path)).collect();
            out.sort_unstable();
            out
        };
        for zone in [zones::archive::OLD_STACKS, zones::archive::FOLIO_STACKS, zones::archive::PERIODICAL_STACKS, zones::archive::NEW_STACKS] {
            assert_eq!(wearing(zone, PropKind::Ladder), ["models/wooden_ladder/model.gltf"]);
            assert_eq!(wearing(zone, PropKind::Trolley), ["props/book_trolley/book_trolley.gltf"]);
            assert_eq!(wearing(zone, PropKind::Crate), ["props/book_pile/book_pile.gltf"]);
        }
        assert_eq!(wearing(zones::archive::CATALOGUE_HALL, PropKind::Trolley), ["props/book_trolley/book_trolley.gltf"; 2]);
        assert_eq!(wearing(zones::archive::BINDERY, PropKind::Machine), ["props/book_press/book_press.gltf"; 2].into_iter().chain(["props/guillotine/guillotine.gltf"]).collect::<Vec<_>>());
        assert_eq!(wearing(zones::archive::BINDERY, PropKind::Bench), ["models/wooden_table_02/model.gltf"; 2]);
        assert_eq!(wearing(zones::archive::BINDERY, PropKind::Shelf), ["models/worn_metal_rack/model.gltf"]);
        assert_eq!(wearing(zones::archive::WELL_STAIR, PropKind::Crate), ["props/book_pile/book_pile.gltf"]);
        assert_eq!(wearing(zones::archive::FLOODED_CELLAR, PropKind::Barrel), ["props/bucket/bucket.gltf"]);
        assert_eq!(wearing(zones::archive::UNDERCROFT, PropKind::Crate), ["props/deed_boxes/deed_boxes.gltf"; 2]);
        assert_eq!(wearing(zones::archive::STRONG_ROOM, PropKind::Safe), ["props/safe/safe.gltf"; 4]);
        assert_eq!(wearing(zones::archive::STRONG_ROOM, PropKind::Crate), ["props/deed_boxes/deed_boxes.gltf"; 3]);
        assert_eq!(wearing(zones::archive::STRONG_ROOM, PropKind::Case), ["props/display_case/display_case.gltf"]);
        assert_eq!(wearing(zones::archive::PUMP_ROOM, PropKind::Machine), ["props/pump_engine/pump_engine.gltf"; 2]);
        assert_eq!(wearing(zones::archive::PUMP_ROOM, PropKind::Barrel).len(), 3);
        assert_eq!(wearing(zones::archive::PUMP_ROOM, PropKind::Shelf), ["models/worn_metal_rack/model.gltf"]);
        // The Undercroft's racks are the deed-box stack laid twice (2.02 m); the pump engines, the Pump Room's two, are exposed for the sound ticket.
        let rack = layout.props.iter().find(|prop| prop.zone == zones::archive::UNDERCROFT && prop.kind == PropKind::Crate).unwrap();
        assert_eq!(fitting::fit(DEED_BOXES.model.unwrap().1, rack.size).unwrap().copies, 2);
        let engines: Vec<Vec3> = MapId::Archive.pump_engines().collect();
        assert_eq!(engines.len(), 2);
        assert!(engines.iter().all(|at| crate::maps::map::MapId::Archive.layout().volume(zones::archive::PUMP_ROOM).0.cmple(*at).all() && at.cmple(crate::maps::map::MapId::Archive.layout().volume(zones::archive::PUMP_ROOM).1).all()));
        assert_eq!(MapId::Sanatorium.pump_engines().count(), 0);
    }

    /// A Prop's `turn` swings its model's front (the unit's +z) half a turn, so a model against a north or east wall can face the room: a Prop long
    /// along x faces north unturned and south at 2; one long along z faces east unturned and west at 2.
    #[test]
    fn a_turned_prop_faces_its_models_front_the_other_way() {
        let size = Vec3::new(1.0, 2.0, 0.5);
        let unturned = fitting::fit(size, size).unwrap().placements(Vec3::ZERO, size, 0)[0];
        let turned = fitting::fit(size, size).unwrap().placements(Vec3::ZERO, size, 2)[0];
        // The unit's front is +z: unturned, a Prop long along x faces north; at 2 it faces south.
        assert!((unturned.rotation * Vec3::Z).abs_diff_eq(Vec3::Z, 1e-5));
        assert!((turned.rotation * Vec3::Z).abs_diff_eq(Vec3::NEG_Z, 1e-5));
        // Along z the model faces east unturned and west at 2.
        let tall = Vec3::new(0.5, 2.0, 1.0);
        let east = fitting::fit(Vec3::new(1.0, 2.0, 0.5), tall).unwrap().placements(Vec3::ZERO, tall, 0)[0];
        let west = fitting::fit(Vec3::new(1.0, 2.0, 0.5), tall).unwrap().placements(Vec3::ZERO, tall, 2)[0];
        assert!((east.rotation * Vec3::Z).abs_diff_eq(Vec3::X, 1e-5));
        assert!((west.rotation * Vec3::Z).abs_diff_eq(Vec3::NEG_X, 1e-5));
    }

    #[test]
    fn footsteps_follow_the_floor_family_of_the_zone_under_the_feet() {
        use crate::audio::cues::FloorFamily::*;
        let underfoot = |map: MapId, zone: ZoneId| {
            let (lo, hi) = map.layout().volume(zone);
            let centre = (lo + hi) / 2.0;
            floor_family(map, Vec3::new(centre.x, map.layout().floor(zone), centre.z))
        };
        assert_eq!(underfoot(MapId::Greybox, zones::greybox::START_ROOM), Some(Wood));
        assert_eq!(underfoot(MapId::Greybox, zones::greybox::WEST_HALL), Some(Tile));
        assert_eq!(underfoot(MapId::Greybox, zones::greybox::PASSAGE), Some(Brick));
        assert_eq!(underfoot(MapId::Greybox, zones::greybox::WORKSHOP), Some(Concrete));
        assert_eq!(underfoot(MapId::Greybox, zones::greybox::YARD), Some(Cobble));
        assert_eq!(underfoot(MapId::Greybox, zones::greybox::GENERATOR_ROOM), Some(Metal));
        assert_eq!(underfoot(MapId::Village, zones::village::MARKET), Some(Cobble));
        assert_eq!(underfoot(MapId::Village, zones::village::WEST_END), Some(Dirt));
        // Off the Map's Zones, the ground it calls its outside, if it has one.
        let away = Vec3::new(500.0, 0.0, 500.0);
        assert_eq!(floor_family(MapId::Greybox, away), MapId::Greybox.layout().outside.map(|outside| outside.floor.family()));
    }

    #[test]
    fn every_zone_on_every_map_has_a_floor_family_underfoot() {
        for map in MapId::ALL {
            for &zone in map.layout().ids() {
                assert!(materials(map, Some(zone)).is_some(), "{zone:?} has no material set");
            }
        }
    }

    #[test]
    fn crates_and_sandbags_pick_the_stack_that_fits_and_headstones_stay_boxes_without_a_scan() {
        // Every Crate or Sandbags a Map places that any kitbash fits is given one that fits it.
        let (mut crates, mut bags) = (0, 0);
        for map in MapId::ALL {
            for prop in map.layout().props {
                if !matches!(prop.kind, PropKind::Crate | PropKind::Sandbags) {
                    continue;
                }
                let pool = default_variants(prop.kind);
                let fitting = pool.iter().filter(|v| v.model.is_some_and(|(_, unit)| fitting::fit(unit, prop.size).is_some())).count();
                for nth in 0..3 {
                    let variant = prop_variant(map, prop.zone, prop.kind, nth, prop.size).unwrap();
                    let (_, unit) = variant.model.expect("a kitbash");
                    if fitting > 0 {
                        assert!(fitting::fit(unit, prop.size).is_some(), "{map:?} {:?} {:?}", prop.kind, prop.size);
                    }
                }
                if fitting > 0 {
                    if prop.kind == PropKind::Crate {
                        crates += 1;
                    } else {
                        bags += 1;
                    }
                }
            }
        }
        assert!(crates >= 10, "{crates} crates are fitted");
        assert!(bags >= 3, "{bags} sandbag walls are fitted");
        // A Headstone's look is its stone box, with its scan's glTF named for when it is baked.
        let stone = prop_variant(MapId::Greybox, zones::greybox::START_ROOM, PropKind::Headstone, 0, Vec3::ONE).unwrap();
        assert_eq!(stone.material, textures::Material::RockWall08);
    }

    /// The `POSITION` bounds and triangle count of a glTF under `assets/`, and the images it names.
    fn read_unit(path: &str) -> Option<(Vec3, Vec3, usize, Vec<String>)> {
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let text = std::fs::read_to_string(base.join(path)).ok()?;
        let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
        let accessor = |i: &serde_json::Value| doc["accessors"][i.as_u64().unwrap() as usize].clone();
        let vec = |v: &serde_json::Value| Vec3::new(v[0].as_f64().unwrap() as f32, v[1].as_f64().unwrap() as f32, v[2].as_f64().unwrap() as f32);
        // A kitbash with several materials has a primitive for each: the bounds and triangles are over all of them.
        let (mut lo, mut hi, mut tris) = (Vec3::MAX, Vec3::MIN, 0);
        for primitive in doc["meshes"][0]["primitives"].as_array().unwrap() {
            let position = accessor(&primitive["attributes"]["POSITION"]);
            lo = lo.min(vec(&position["min"]));
            hi = hi.max(vec(&position["max"]));
            tris += accessor(&primitive["indices"])["count"].as_u64().unwrap() as usize / 3;
        }
        let images = doc["images"].as_array().unwrap().iter().map(|i| i["uri"].as_str().unwrap().to_string()).collect();
        Some((lo, hi, tris, images))
    }

    #[test]
    fn every_kitbashed_unit_on_disk_matches_its_declared_size_stands_on_its_foot_and_stays_within_budget() {
        // Headless runs have no asset files and skip this; with them, the constants in
        // `default_variants` must be the unit's real size, since the fit relies on them.
        let mut seen = 0;
        // The Crates, Sandbags and Headstone, the Sanatorium's eight and the Archive's reading level's (named by their Zones' sets), and the
        // reading lamp, which dresses the reading tables.
        let kitbashes_of = |map: MapId| -> Vec<PropVariant> {
            map.layout()
                .zone_ids()
                .filter_map(|zone| materials(map, Some(zone)))
                .flat_map(|set| set.props.iter().flat_map(|(_, variants)| variants.iter().copied()).collect::<Vec<_>>())
                .filter(|variant| variant.model.is_some_and(|(path, _)| path.starts_with("props/")))
                .collect()
        };
        let named = |variants: &[PropVariant]| variants.iter().map(|variant| variant.model.unwrap().0).collect::<std::collections::BTreeSet<_>>();
        let (sanatorium, archive) = (kitbashes_of(MapId::Sanatorium), kitbashes_of(MapId::Archive));
        assert_eq!(named(&sanatorium).len(), 8, "the Sanatorium names eight kitbashes");
        // The reading level's card catalogue, issue desk, lectern, theatre tiers, projector, display case and globe, and the stacks half's book trolley,
        // book pile, book press, guillotine, safe, deed boxes, pump engine and bucket.
        assert_eq!(named(&archive).len(), 15, "the Archive's two Props tickets name fifteen kitbashes (and the lamp and candles dress other Props)");
        let lamp = [kitbash(READING_LAMP.0, READING_LAMP.1, textures::Material::MetalPlate02), kitbash(CANDLES.0, CANDLES.1, textures::Material::MetalPlate02)];
        let others: Vec<PropVariant> = [PropKind::Crate, PropKind::Sandbags, PropKind::Headstone].into_iter().flat_map(|kind| default_variants(kind).iter().copied()).collect();
        for variant in others.iter().chain(&sanatorium).chain(&archive).chain(&lamp) {
            {
                let Some((path, unit)) = variant.model else { continue };
                let Some((lo, hi, tris, images)) = read_unit(path) else { continue };
                seen += 1;
                assert!((hi - lo).abs_diff_eq(unit, 0.002), "{path}: modelled {} not declared {unit}", hi - lo);
                assert!(lo.y.abs() < 1e-3 && (lo.x + hi.x).abs() < 2e-3 && (lo.z + hi.z).abs() < 2e-3, "{path}: not centred on its foot ({lo}, {hi})");
                assert!(tris <= 2000, "{path}: {tris} triangles");
                let dir = std::path::Path::new(path).parent().unwrap();
                for image in images {
                    assert!(image.ends_with(".ktx2"), "{path}: {image}");
                    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join(dir).join(&image);
                    assert!(file.is_file(), "{path}: {image} is missing");
                }
            }
        }
        eprintln!("{seen} kitbashed units checked");
    }

    #[test]
    fn every_map_marks_its_outdoor_zones_from_its_own_and_the_greybox_has_two() {
        for map in MapId::ALL {
            let layout = map.layout();
            for zone in layout.outdoor {
                assert!(layout.ids().contains(zone), "{map:?}'s outdoor {zone:?} isn't one of its Zones");
            }
            assert!(layout.outdoor.len() < layout.ids().len(), "{map:?} has an indoor Zone");
        }
        assert_eq!(MapId::Greybox.layout().outdoor, &[zones::greybox::YARD, zones::greybox::BALCONY]);
        assert!(MapId::Greybox.layout().roofed);
    }

    #[test]
    fn every_point_of_every_village_zone_is_within_reach_of_a_lamp_in_its_zone() {
        // The streets, lanes and fields too: the Village is lit by gas lamps all over.
        let layout = MapId::Village.layout();
        for &zone in layout.ids() {
            let (lo, hi) = crate::maps::map::MapId::Village.layout().volume(zone);
            let (lo, hi) = (Vec2::new(lo.x + 1.0, lo.z + 1.0), Vec2::new(hi.x - 1.0, hi.z - 1.0));
            let lamps: Vec<Vec2> = layout.lamps.iter().filter(|(lamp, _)| *lamp == zone).map(|(_, at)| Vec2::new(at.x, at.z)).collect();
            assert!(!lamps.is_empty(), "{zone:?} has no lamps");
            let (nx, nz) = (((hi.x - lo.x) / 0.25).ceil().max(1.0) as u32, ((hi.y - lo.y) / 0.25).ceil().max(1.0) as u32);
            for i in 0..=nx {
                for j in 0..=nz {
                    let at = Vec2::new(lo.x + (hi.x - lo.x) * i as f32 / nx as f32, lo.y + (hi.y - lo.y) * j as f32 / nz as f32);
                    let nearest = lamps.iter().map(|lamp| lamp.distance(at)).fold(f32::MAX, f32::min);
                    assert!(nearest <= LAMP_REACH, "{at} in {zone:?} is {nearest} m from its nearest lamp");
                }
            }
        }
    }

    #[test]
    fn every_point_of_an_indoor_floor_of_a_roofed_map_is_within_reach_of_a_lamp_in_its_zone() {
        for map in [MapId::Greybox, MapId::Quarry, MapId::Archive, MapId::Refinery] {
        let layout = map.layout();
        assert!(layout.roofed, "{map:?}");
        for zone in layout.zone_ids().filter(|&zone| layout.indoor(zone)) {
            let (lo, hi) = map.layout().volume(zone);
            // Clear of the walls, where a Player can't stand.
            let (lo, hi) = (Vec2::new(lo.x + 1.0, lo.z + 1.0), Vec2::new(hi.x - 1.0, hi.z - 1.0));
            let lamps: Vec<Vec2> = layout.lamps.iter().filter(|(lamp, _)| *lamp == zone).map(|(_, at)| Vec2::new(at.x, at.z)).collect();
            assert!(!lamps.is_empty(), "{zone:?} has no lamps");
            let (nx, nz) = (((hi.x - lo.x) / 0.25).ceil().max(1.0) as u32, ((hi.y - lo.y) / 0.25).ceil().max(1.0) as u32);
            for i in 0..=nx {
                for j in 0..=nz {
                    let at = Vec2::new(lo.x + (hi.x - lo.x) * i as f32 / nx as f32, lo.y + (hi.y - lo.y) * j as f32 / nz as f32);
                    let nearest = lamps.iter().map(|lamp| lamp.distance(at)).fold(f32::MAX, f32::min);
                    assert!(nearest <= LAMP_REACH, "{at} in {zone:?} is {nearest} m from its nearest lamp");
                }
            }
        }
        }
    }

    #[test]
    fn every_zone_has_a_palette_of_its_own() {
        let zones: Vec<(MapId, Option<ZoneId>)> = all_zones().map(|(map, zone)| (map, Some(zone))).chain([(MapId::Greybox, None)]).collect();
        for (i, &a) in zones.iter().enumerate() {
            for &b in &zones[i + 1..] {
                let (pa, pb) = (palette(a.0, a.1), palette(b.0, b.1));
                let unlike = apart(pa.wall, pb.wall).max(apart(pa.floor, pb.floor));
                assert!(unlike >= 0.12, "{a:?} and {b:?} look alike ({unlike:.2} apart)");
            }
            // The trim stands out against its own walls.
            let own = palette(a.0, a.1);
            assert!(apart(own.trim, own.wall) >= 0.2, "{a:?}'s trim is lost against its walls");
        }
    }

    #[test]
    fn every_map_numbers_its_zones_from_its_own_list() {
        for map in MapId::ALL {
            let layout = map.layout();
            assert!(layout.zones.len() <= 255, "the {} has more Zones than a ZoneId can number", map.name());
            let names: std::collections::HashSet<_> = layout.zones.iter().map(|zone| zone.name).collect();
            assert_eq!(names.len(), layout.zones.len(), "two of the {}'s Zones share a name", map.name());
        }
    }

    /// Out of Bounds is past the edge of the plan, or `OUT_OF_BOUNDS_DROP` below the lowest
    /// floor: the Quarry's sump, 0.6 m down, is its lowest.
    #[test]
    fn out_of_bounds_is_past_the_plan_or_well_below_the_lowest_floor() {
        assert_eq!(MapId::Quarry.layout().lowest_floor(), -0.6);
        assert_eq!(MapId::Village.layout().lowest_floor(), 0.0);
        for map in MapId::ALL {
            let layout = map.layout();
            let (min, max) = layout.plan;
            let middle = (min + max) / 2.0;
            let floor = layout.lowest_floor();
            assert!(!layout.out_of_bounds(crate::maps::water::TideLevel::Low, Vec3::new(middle.x, floor, middle.y)));
            assert!(!layout.out_of_bounds(crate::maps::water::TideLevel::Low, Vec3::new(middle.x, floor - OUT_OF_BOUNDS_DROP + 0.1, middle.y)));
            assert!(layout.out_of_bounds(crate::maps::water::TideLevel::Low, Vec3::new(middle.x, floor - OUT_OF_BOUNDS_DROP - 0.1, middle.y)), "{}", map.name());
            for past in [Vec2::new(min.x - 0.1, middle.y), Vec2::new(max.x + 0.1, middle.y), Vec2::new(middle.x, min.y - 0.1), Vec2::new(middle.x, max.y + 0.1)] {
                assert!(layout.out_of_bounds(crate::maps::water::TideLevel::Low, Vec3::new(past.x, 0.0, past.y)), "{} at {past}", map.name());
                assert!(layout.out_of_bounds(crate::maps::water::TideLevel::Low, Vec3::new(past.x, 50.0, past.y)), "{} high over {past}", map.name());
            }
        }
    }

    /// A `BarrierId` is a `u8`: every Map's windows share its 256 values (the Archive's 28 took it to 198, and the Refinery's 29 take it to
    /// 227, leaving 29).
    #[test]
    fn barrier_ids_fit_a_u8() {
        for map in MapId::ALL {
            let windows = map.layout().windows.len();
            assert!(windows <= BarrierId::COUNT, "the {}'s {windows} windows are more than a BarrierId can number", map.name());
        }
        // The nine Maps' 227.
        assert_eq!(MapId::ALL.iter().map(|map| map.layout().windows.len()).sum::<usize>(), 227);
        assert_eq!(MapId::Refinery.barriers().count(), 29);
    }

    /// Nothing a Map places is Out of Bounds: its path nodes, Seats, Spawn Points, Vents, Box
    /// Locations, windows and Jump Pads.
    #[test]
    fn nothing_a_map_places_is_out_of_bounds() {
        for map in MapId::ALL {
            let layout = map.layout();
            let mut spots: Vec<(String, Vec3)> = Vec::new();
            spots.extend(layout.nav_nodes.iter().map(|&(name, x, y, z)| (format!("path node {name}"), Vec3::new(x, y, z))));
            spots.extend(layout.seats.iter().map(|&at| ("a Seat".to_string(), at)));
            spots.extend(layout.risers.iter().map(|&(zone, at)| (format!("a Riser in {}", map.layout().zone_name(zone)), at)));
            spots.extend(layout.wading.iter().map(|&(zone, at)| (format!("a Wading Point in {}", map.layout().zone_name(zone)), at)));
            spots.extend(layout.hellhound_spawns.iter().map(|&(zone, at)| (format!("a Hellhound Spawn Point in {}", map.layout().zone_name(zone)), at)));
            spots.extend(layout.special_spawns.iter().map(|&(zone, at)| (format!("a Special Spawn Point in {}", map.layout().zone_name(zone)), at)));
            spots.extend(layout.vents.iter().flat_map(|&(zone, at)| [(format!("a Vent in {}", map.layout().zone_name(zone)), at), (format!("a Vent's opening in {}", map.layout().zone_name(zone)), at + Vec3::Y * NOVA_VENT_HEIGHT)]));
            spots.extend(map.barriers().flat_map(|barrier| [("a window".to_string(), window_centre(map, barrier)), ("a window's Spawn Point".to_string(), window_spawn(map, barrier))]));
            spots.extend(map.box_locations().map(|i| ("a Box Location".to_string(), BOX_LOCATIONS[i].1)));
            spots.extend(layout.jump_pads.iter().flat_map(|pad| [("a Jump Pad".to_string(), pad.at), ("a Jump Pad's landing".to_string(), pad.to)]));
            spots.extend(layout.ziplines.iter().flat_map(|line| [("a Zipline's top".to_string(), line.from), ("a Zipline's landing".to_string(), line.to)]));
            for (what, at) in spots {
                assert!(!layout.out_of_bounds(crate::maps::water::TideLevel::Low, at), "{what} on the {} at {at} is Out of Bounds", map.name());
            }
        }
    }

    /// The height of the floor built under (x, z) in `zone`: its sunken floor's, a Raised Floor's,
    /// or the Zone's own.
    fn built_floor(layout: &Layout, zone: ZoneId, at: Vec2) -> f32 {
        if let Some(sunken) = layout.sunken.iter().find(|sunken| sunken.zone == zone && at.cmpgt(sunken.min).all() && at.cmplt(sunken.max).all()) {
            return layout.floor(zone) - sunken.depth;
        }
        if let Some(raised) = layout.raised_floors.iter().find(|raised| raised.zone == zone && at.cmpgt(raised.min).all() && at.cmplt(raised.max).all()) {
            return raised.height;
        }
        layout.floor(zone)
    }

    /// Each pool's bed lies on the floor that's built there (a sunken floor, where the pool is
    /// recessed), over its whole extent, and no stairs or ramps cross it.
    #[test]
    fn every_pools_bed_matches_the_floor_built_under_it() {
        for map in MapId::ALL {
            let layout = map.layout();
            for pool in layout.water {
                assert!(usize::from(pool.zone.0) < layout.zones.len(), "a pool in a Zone the {} hasn't", map.name());
                for fx in [0.02, 0.25, 0.5, 0.75, 0.98] {
                    for fz in [0.02, 0.25, 0.5, 0.75, 0.98] {
                        let at = pool.min + (pool.max - pool.min) * Vec2::new(fx, fz);
                        let floor = built_floor(layout, pool.zone, at);
                        assert!((floor - pool.bed).abs() < 1e-4, "{}'s pool at {at} has its bed at {} over a floor at {floor}", map.layout().zone_name(pool.zone), pool.bed);
                    }
                }
                for slope in layout.slopes.iter().filter(|slope| slope.zone == pool.zone) {
                    let side = Vec2::new(-slope.up.y, slope.up.x) * slope.width / 2.0;
                    let foot = Vec2::new(slope.foot.x, slope.foot.z);
                    let (a, b) = (foot - side, foot + slope.up * slope.run + side);
                    let (lo, hi) = (a.min(b), a.max(b));
                    let apart = lo.x >= pool.max.x || hi.x <= pool.min.x || lo.y >= pool.max.y || hi.y <= pool.min.y;
                    assert!(apart, "a flight in {} runs through a pool", map.layout().zone_name(pool.zone));
                }
            }
        }
    }

    /// No pool's surface is above a floor it touches, at any Tide level: not the floor of its own
    /// Zone, and not the dry floor just past any of its edges. Exact, not within a tolerance, so a
    /// pool is recessed into its floor rather than standing on it. A Canal's surface rises and
    /// falls with the Tide by design, so only Still pools (the Cove's) are held to it.
    #[test]
    fn no_pools_surface_is_above_a_floor_it_touches() {
        for map in MapId::ALL {
            let layout = map.layout();
            for pool in layout.water.iter().filter(|pool| matches!(pool.level, Level::Still(_))) {
                let (lo, hi) = map.layout().volume(pool.zone);
                let surface = pool.surface(layout.canals, TideLevel::Low);
                assert!(surface <= map.layout().floor(pool.zone), "{}'s pool at {} stands {surface} over a floor at {}", map.layout().zone_name(pool.zone), pool.min, map.layout().floor(pool.zone));
                let (mid, half) = ((pool.min + pool.max) / 2.0, (pool.max - pool.min) / 2.0);
                for i in 0..=8 {
                    let t = i as f32 / 8.0 * 2.0 - 1.0;
                    for out in [
                        Vec2::new(mid.x + t * half.x, pool.min.y - 0.1),
                        Vec2::new(mid.x + t * half.x, pool.max.y + 0.1),
                        Vec2::new(pool.min.x - 0.1, mid.y + t * half.y),
                        Vec2::new(pool.max.x + 0.1, mid.y + t * half.y),
                    ] {
                        let inside_zone = out.x > lo.x && out.x < hi.x && out.y > lo.z && out.y < hi.z;
                        let in_a_pool = layout.water.iter().any(|other| other.zone == pool.zone && out.cmpgt(other.min).all() && out.cmplt(other.max).all());
                        if inside_zone && !in_a_pool {
                            let floor = built_floor(layout, pool.zone, out);
                            assert!(surface <= floor, "{}'s pool at {} stands {surface} over the floor at {floor} beside it, at {out}", map.layout().zone_name(pool.zone), pool.min);
                        }
                    }
                }
            }
        }
    }

    /// Seats, Props, perk machines and Box Locations stand at their Zone's floor, so none of them
    /// is inside a Still pool's plan, where the floor is recessed under the water.
    #[test]
    fn nothing_that_stands_at_the_floor_stands_in_a_pool() {
        use crate::economy::perk::Perk;
        for map in MapId::ALL {
            let layout = map.layout();
            let in_a_pool = |zone: ZoneId, min: Vec2, max: Vec2| {
                layout.water.iter().any(|pool| pool.zone == zone && matches!(pool.level, Level::Still(_)) && min.x < pool.max.x && max.x > pool.min.x && min.y < pool.max.y && max.y > pool.min.y)
            };
            let start_zone = layout.start_zone();
            for (i, seat) in layout.seats.iter().enumerate() {
                let spot = Vec2::new(seat.x, seat.z);
                assert!(!in_a_pool(start_zone, spot - Vec2::splat(0.4), spot + Vec2::splat(0.4)), "Seat {i} stands in a pool on the {}", map.name());
            }
            for prop in layout.props {
                let (min, max) = (Vec2::new(prop.at.x - prop.size.x / 2.0, prop.at.z - prop.size.z / 2.0), Vec2::new(prop.at.x + prop.size.x / 2.0, prop.at.z + prop.size.z / 2.0));
                // Unless it stands on the pool's bed, in the water (the Archive's piers).
                let on_the_bed = layout.water.iter().any(|pool| pool.zone == prop.zone && (prop.at.y - pool.bed).abs() < 1e-3);
                assert!(!in_a_pool(prop.zone, min, max) || on_the_bed, "a {:?} at {} stands in a pool on the {}", prop.kind, prop.at, map.name());
            }
            for perk in Perk::ALL {
                let at = perk.machine_spot(map).0;
                let spot = Vec2::new(at.x, at.z);
                // In its own Zone (a pool on another storey is nowhere near it).
                for zone in layout.ids().iter().copied().filter(|&zone| crate::enemies::nav::zone_at(map, at + Vec3::Y * 0.1) == Some(zone)) {
                    assert!(!in_a_pool(zone, spot - Vec2::splat(0.7), spot + Vec2::splat(0.7)), "{perk:?} stands in a pool in {} on the {}", map.layout().zone_name(zone), map.name());
                }
            }
            for i in map.box_locations() {
                let (zone, at, _) = BOX_LOCATIONS[i];
                let spot = Vec2::new(at.x, at.z);
                // Unless it stands on a Raised Floor above the water (the Archive's Causeway).
                let on_a_raised_floor = layout.raised_floors.iter().any(|raised| raised.zone == zone && spot.cmpge(raised.min).all() && spot.cmple(raised.max).all() && (at.y - raised.height).abs() < 1e-3);
                assert!(!in_a_pool(zone, spot - Vec2::splat(0.5), spot + Vec2::splat(0.5)) || on_a_raised_floor, "Box Location {i} stands in a pool on the {}", map.name());
            }
        }
    }

    /// Pools that touch share a level (so the surface never steps), and the Cove's are all
    /// a film deep but for the sea, 3 m.
    #[test]
    fn pools_that_touch_share_a_level_and_the_coves_depths_are_as_authored() {
        for map in MapId::ALL {
            let layout = map.layout();
            for (i, a) in layout.water.iter().enumerate() {
                for b in &layout.water[i + 1..] {
                    let touch = a.min.x <= b.max.x && b.min.x <= a.max.x && a.min.y <= b.max.y && b.min.y <= a.max.y;
                    if touch && a.bed == b.bed {
                        assert_eq!(a.surface(layout.canals, TideLevel::Low), b.surface(layout.canals, TideLevel::Low), "{} and {} touch", map.layout().zone_name(a.zone), map.layout().zone_name(b.zone));
                    }
                }
            }
        }
        let cove = MapId::Cove.layout();
        let (mut sea, mut shallow) = (0, 0);
        for pool in cove.water {
            let depth = pool.depth(cove.canals, TideLevel::Low);
            match pool.kind(cove.canals, TideLevel::Low) {
                Some(Wading::Shallow) => {
                    shallow += 1;
                    assert!((depth - cove::FILM).abs() < 1e-4, "a pool in {} is {depth} m deep", crate::maps::map::MapId::Cove.layout().zone_name(pool.zone));
                }
                Some(Wading::Deep) => {
                    sea += 1;
                    assert!((depth - 3.0).abs() < 1e-4, "the sea in {} is {depth} m deep", crate::maps::map::MapId::Cove.layout().zone_name(pool.zone));
                }
                None => panic!("a pool in {} has no depth", crate::maps::map::MapId::Cove.layout().zone_name(pool.zone)),
            }
        }
        assert!(sea > 0 && shallow > 0);
    }

    /// Deep Water has no path nodes and no path-node edge crosses it, and nothing the Map places
    /// (a Seat, a Spawn Point, a Buyable, a Box Location) is in it.
    #[test]
    fn nothing_a_zombie_walks_or_a_map_places_is_in_deep_water() {
        for map in MapId::ALL {
            let layout = map.layout();
            let deep = |at: Vec3| water_at(layout, TideLevel::Low, at) == Some(Wading::Deep);
            let nodes: std::collections::HashMap<_, _> = layout.nav_nodes.iter().map(|&(name, x, y, z)| (name, Vec3::new(x, y, z))).collect();
            // A node is clear at every level, but at those a Tide edge into it is shut.
            for level in TideLevel::ALL {
                for &(a, b, gate) in layout.nav_edges {
                    if matches!(gate, crate::enemies::nav::Gate::Tide(mask) if !mask.contains(level)) {
                        continue;
                    }
                    for name in [a, b] {
                        assert!(water_at(layout, level, nodes[name]) != Some(Wading::Deep), "path node {name} on the {} is in Deep Water at {level:?}", map.name());
                    }
                }
            }
            for &(a, b, _) in layout.nav_edges {
                let (from, to) = (nodes[a], nodes[b]);
                for k in 0..=40 {
                    let at = from.lerp(to, k as f32 / 40.0);
                    if matches!(map, MapId::Polder) {
                        continue;
                    }
                    assert!(!deep(at), "the edge {a} - {b} on the {} crosses Deep Water at {at}", map.name());
                }
            }
            for (name, at, _) in fixtures(map) {
                assert!(!deep(at), "{name} on the {} is in Deep Water", map.name());
            }
            for seat in layout.seats {
                assert!(!deep(seat), "a Seat on the {} is in Deep Water", map.name());
            }
            for &(zone, at) in layout.wading.iter().chain(layout.risers).chain(layout.hellhound_spawns).chain(layout.special_spawns) {
                assert!(!deep(at), "a Spawn Point in {} on the {} is in Deep Water", map.layout().zone_name(zone), map.name());
            }
        }
    }

    /// Every Wading Point is on the bed of Shallow Water of its own Zone's pool, at least
    /// `WADING_DEEP_CLEARANCE` from Deep Water and from dry ground, and has a path node within
    /// reach on its own storey, joined by edges to every other node of its Zone. Only the Cove has
    /// any.
    #[test]
    fn every_wading_point_is_well_inside_shallow_water_and_on_the_path_graph() {
        for map in MapId::ALL {
            let layout = map.layout();
            if !matches!(map, MapId::Cove | MapId::Polder | MapId::Archive) {
                assert!(layout.wading.is_empty(), "the {} has Wading Points", map.name());
            }
            let nodes: Vec<_> = layout.nav_nodes.iter().map(|&(name, x, y, z)| (name, Vec3::new(x, y, z))).collect();
            for &(zone, at) in layout.wading {
                let what = format!("the Wading Point at {at} in {}", map.layout().zone_name(zone));
                let Some(tide) = TideLevel::ALL.into_iter().find(|&level| water_at(layout, level, at) == Some(Wading::Shallow)) else {
                    panic!("{what} is never in Shallow Water");
                };
                assert_eq!(water_at(layout, tide, at), Some(Wading::Shallow), "{what} is not in Shallow Water");
                assert_eq!(crate::maps::water::shallow_zone_at(layout, tide, at), Some(zone), "{what} is not over its own Zone's pool");
                assert!(crate::maps::water::wading_point_active(layout, tide, at), "{what} is not active");
                // A hair under the full clearance, as Deep Water and the shallows share an edge.
                assert!(
                    crate::maps::water::shallow_all_round(layout, tide, at, WADING_DEEP_CLEARANCE - 0.01),
                    "{what} has Deep Water or dry ground within {WADING_DEEP_CLEARANCE} m"
                );
                let near = nodes
                    .iter()
                    .filter(|(_, node)| (node.y - at.y).abs() < 1.0)
                    .map(|&(name, node)| (name, Vec2::new(node.x - at.x, node.z - at.z).length()))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .unwrap_or_else(|| panic!("{what} has no path node"));
                assert!(near.1 <= WADING_NAV_REACH, "{what} is {:.1} m from its nearest path node {}", near.1, near.0);
                // The Zone's own nodes, and those the nearest one reaches along edges between them.
                let own: Vec<&str> = nodes.iter().filter(|(_, node)| zone_at(map, *node + Vec3::Y * 0.5) == Some(zone)).map(|(name, _)| *name).collect();
                let mut reached = vec![near.0];
                let mut frontier = vec![near.0];
                while let Some(here) = frontier.pop() {
                    for &(a, b, _) in layout.nav_edges {
                        let there = if a == here { b } else if b == here { a } else { continue };
                        if own.contains(&there) && !reached.contains(&there) {
                            reached.push(there);
                            frontier.push(there);
                        }
                    }
                }
                for node in &own {
                    assert!(reached.contains(node), "{what}: path node {node} of {} is not joined to {}", map.layout().zone_name(zone), near.0);
                }
            }
        }
    }

    /// Feet in Deep Water are Out of Bounds, and feet in Shallow Water or a pool's air aren't.
    #[test]
    fn feet_in_deep_water_are_out_of_bounds() {
        // The Polder's channel is Deep from Mid up, and the berms from High.
        let channel = Vec3::new(-47.0, -2.2, -6.0);
        let polder = MapId::Polder.layout();
        assert!(!polder.out_of_bounds(TideLevel::Low, channel));
        assert!(polder.out_of_bounds(TideLevel::Mid, channel) && polder.out_of_bounds(TideLevel::High, channel));
        assert!(polder.out_of_bounds(TideLevel::High, Vec3::new(-47.0, -1.6, -10.25)));
        assert!(!polder.out_of_bounds(TideLevel::Mid, Vec3::new(-47.0, -1.6, -10.25)));
        let cove = MapId::Cove.layout();
        let sea = Vec3::new(-30.0, -0.1, -20.0);
        assert!(cove.out_of_bounds(crate::maps::water::TideLevel::Low, sea));
        assert!(cove.out_of_bounds(crate::maps::water::TideLevel::Low, sea - Vec3::Y * 1.5));
        assert!(!cove.out_of_bounds(crate::maps::water::TideLevel::Low, Vec3::new(0.0, -0.1, -10.0)), "the surf");
        assert!(!cove.out_of_bounds(crate::maps::water::TideLevel::Low, sea + Vec3::Y * 1.0), "over the sea, on a parapet say");
    }

    /// Every Map is built centred on the world's origin along x (ADR 0009), with its Zones
    /// inside its plan.
    #[test]
    fn every_map_is_centred_on_the_world_origin() {
        for map in MapId::ALL {
            let (min, max) = map.layout().plan;
            assert!(((min.x + max.x) / 2.0).abs() <= 1.0, "the {}'s plan is centred on x = {}", map.name(), (min.x + max.x) / 2.0);
            for &zone in map.layout().ids() {
                let (lo, hi) = map.layout().volume(zone);
                assert!(lo.x >= min.x && lo.z >= min.y && hi.x <= max.x && hi.z <= max.y, "{} sticks out of the {}'s plan", map.layout().zone_name(zone), map.name());
            }
        }
    }

    /// Maps share the same space, so a point is in a Zone only of the Map it's asked about.
    #[test]
    fn two_maps_zones_overlap_in_space_and_each_resolves_to_its_own() {
        let mut overlaps = 0;
        for (map, a) in all_zones() {
            for (other, b) in all_zones().filter(|&(other, _)| other != map) {
                let ((alo, ahi), (blo, bhi)) = (map.layout().volume(a), other.layout().volume(b));
                if !(alo.cmplt(bhi).all() && blo.cmplt(ahi).all()) {
                    continue;
                }
                overlaps += 1;
                let at = (alo.max(blo) + ahi.min(bhi)) / 2.0;
                // (Unless the point is in one of the Zone's notches, where the Refinery's stair bays and catwalk gaps are no one's.)
                if map.layout().has(a, at) {
                    assert_eq!(zone_at(map, at), Some(a));
                }
                if other.layout().has(b, at) {
                    assert_eq!(zone_at(other, at), Some(b));
                }
            }
        }
        assert!(overlaps > 0, "no two Maps' Zones overlap");
    }

    #[test]
    fn every_chalk_outline_sits_in_its_zone() {
        for map in MapId::ALL {
            for &(weapon, zone, at, _) in map.layout().wall_weapons {
                assert!(inside(map, zone, at), "{weapon:?} is outside {}", map.layout().zone_name(zone));
                assert!(wall_price(weapon).is_some(), "{weapon:?} is not a Wall Weapon");
            }
        }
    }

    /// What spoils each of `map`'s loops to lead a Train round: each loop is a name and its
    /// corners (x, z) on the floor at `floor`, and every leg must be a level lane at least 1.6 m
    /// wide with nothing in it. Empty when every loop is clear.
    pub(crate) fn spoilt_loops(map: MapId, floor: f32, loops: &'static [(&'static str, &'static [Vec2])]) -> Vec<String> {
        use avian3d::prelude::*;
        use bevy::ecs::system::RunSystemOnce;

        use crate::layers::GameLayer;

        let mut sim = Sim::on(map, 60.0, |_| {});
        sim.world_mut()
            .run_system_once(move |spatial: SpatialQuery| {
                let solid = SpatialQueryFilter::from_mask(GameLayer::World);
                let lane = Collider::sphere(0.8);
                let mut spoilt = Vec::new();
                for &(name, corners) in loops {
                    for i in 0..corners.len() {
                        let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
                        let (from, to) = (Vec3::new(a.x, floor + 1.0, a.y), Vec3::new(b.x, floor + 1.0, b.y));
                        let config = ShapeCastConfig::from_max_distance(from.distance(to));
                        if spatial.cast_shape(&lane, from, Quat::IDENTITY, Dir3::new(to - from).unwrap(), &config, &solid).is_some() {
                            spoilt.push(format!("round {name}: {a} to {b} is cluttered"));
                        }
                        let level = (0..=20).all(|k| {
                            let at = from.lerp(to, k as f32 / 20.0);
                            spatial.cast_ray(at, Dir3::NEG_Y, 1.5, true, &solid).is_some_and(|hit| (hit.distance - 1.0).abs() < 0.05)
                        });
                        if !level {
                            spoilt.push(format!("round {name}: {a} to {b} isn't level"));
                        }
                    }
                }
                spoilt
            })
            .unwrap()
    }

    /// The headings (degrees) a Zombie could leave the ledge or roof outside a raised window by:
    /// from `barrier`'s Spawn Point, every way out at knee height that meets no wall or parapet
    /// within 4 m. Empty when it's walled in all round, so nothing knocked about out there falls.
    pub(crate) fn ways_off_outside(map: MapId, barrier: BarrierId) -> Vec<f32> {
        use avian3d::prelude::*;
        use bevy::ecs::system::RunSystemOnce;

        use crate::layers::GameLayer;

        let spawn = window_spawn(map, barrier);
        let (_, _, out) = map.layout().windows[barrier.0 as usize];
        let inward = -Vec3::new(out.x, 0.0, out.y);
        let mut sim = Sim::on(map, 60.0, |_| {});
        sim.world_mut()
            .run_system_once(move |spatial: SpatialQuery| {
                // The window's opening lets Zombies through; only the World layer walls them in.
                let filter = SpatialQueryFilter::from_mask(GameLayer::World);
                (0..32)
                    .map(|k| k as f32 / 32.0 * std::f32::consts::TAU)
                    .filter(|&angle| {
                        let dir = Dir3::new(Vec3::new(angle.cos(), 0.0, angle.sin())).unwrap();
                        // Under the window's opening, its Sill.
                        let toward_window = dir.dot(inward) > 0.5;
                        let from = spawn + Vec3::Y * if toward_window { 0.45 } else { 0.5 };
                        spatial.cast_ray(from, dir, 4.0, true, &filter).is_none()
                    })
                    .map(f32::to_degrees)
                    .collect::<Vec<_>>()
            })
            .unwrap()
    }

    /// Everything fixed to `map`'s walls and floors, besides the walls and Doors themselves:
    /// a name, where it stands (x, y, z), and how far round it must stay clear.
    pub(crate) fn fixtures(map: MapId) -> Vec<(String, Vec3, f32)> {
        use crate::weapons::equipment::equipment_walls;
        use crate::economy::perk::Perk;
        use crate::maps::teleporter::{MAINFRAME_AT, PadId};

        let layout = map.layout();
        let mut fixtures = Vec::new();
        for &(weapon, _, at, _) in layout.wall_weapons {
            fixtures.push((format!("{weapon:?} chalk"), at, 0.8));
        }
        for i in map.box_locations() {
            let (zone, at, _) = BOX_LOCATIONS[i];
            fixtures.push((format!("Box Location {i} ({})", map.layout().zone_name(zone)), at, 1.0));
        }
        for barrier in map.barriers() {
            let at = window_centre(map, barrier) + Vec3::Y * 1.1;
            fixtures.push((format!("window {}", barrier.0), at, WINDOW_WIDTH / 2.0));
        }
        for perk in Perk::ALL {
            fixtures.push((format!("{perk:?}"), perk.machine_spot(map).0, 0.7));
        }
        for &(wall, _, at, _) in equipment_walls(map) {
            fixtures.push((format!("{wall:?} chalk"), at, 0.6));
        }
        if crate::maps::teleporter::stands_on(map) {
            for pad in PadId::ALL {
                fixtures.push((format!("{pad:?} Pad"), pad.at(), TELEPORTER_PAD_RADIUS));
            }
            fixtures.push(("Mainframe".into(), MAINFRAME_AT, 0.8));
        }
        for (i, pad) in layout.jump_pads.iter().enumerate() {
            fixtures.push((format!("Jump Pad {i}"), pad.at, JUMP_PAD_RADIUS));
        }
        for generator in layout.generators {
            let (console, size) = generator.console();
            fixtures.push((format!("{} Generator's console", generator.section.name()), console, size.x.max(size.z) / 2.0));
            fixtures.push((format!("{} Generator's plate", generator.section.name()), generator.at, GENERATOR_PLATE_RADIUS));
        }
        if let Some((at, _)) = crate::maps::power::switch_spot(map) {
            fixtures.push(("Power Switch".into(), at, 0.5));
        }
        fixtures.push(("Pack-a-Punch".into(), crate::weapons::pack_a_punch::machine_at(map), 0.8));
        fixtures
    }

    #[test]
    fn every_fixture_stands_in_its_map() {
        for map in MapId::ALL {
            for (name, at, _) in fixtures(map) {
                let zone = zone_at(map, at.with_y(at.y.min(at.y.floor() + 0.5)) + Vec3::Y * 0.1);
                assert!(zone.is_some(), "{name} on the {} stands at {at}", map.name());
            }
        }
    }

    #[test]
    fn every_jump_pad_stands_in_its_zone_and_throws_up_into_another_floor() {
        for map in MapId::ALL {
            for pad in map.layout().jump_pads {
                assert_eq!(zone_at(map, pad.at + Vec3::Y * 0.1), Some(pad.zone), "the Jump Pad at {}", pad.at);
                assert!(pad.to.y >= pad.at.y + STOREY - 0.01, "the Jump Pad at {} doesn't throw a storey up", pad.at);
            }
        }
    }

    /// What stands on the floor (the Box Locations, the Perk machines, Pack-a-Punch, the Jump
    /// Pads) has floor just under its middle on the built Map, not a drop.
    #[test]
    fn everything_standing_on_the_floor_has_floor_under_it() {
        use avian3d::prelude::*;
        use bevy::ecs::system::RunSystemOnce;

        use crate::layers::GameLayer;
        for map in MapId::ALL {
            let mut standing: Vec<(String, Vec3)> = map.box_locations().map(|i| (format!("Box Location {i}"), BOX_LOCATIONS[i].1)).collect();
            standing.extend(crate::economy::perk::Perk::ALL.map(|perk| (format!("{perk:?}"), perk.machine_spot(map).0)));
            standing.push(("Pack-a-Punch".into(), crate::weapons::pack_a_punch::machine_at(map)));
            standing.extend(map.layout().jump_pads.iter().map(|pad| ("a Jump Pad".to_string(), pad.at)));
            standing.extend(map.layout().generators.iter().map(|generator| (format!("the {} Generator's plate", generator.section.name()), generator.at)));
            let mut sim = Sim::on(map, 60.0, |_| {});
            let floating: Vec<String> = sim
                .world_mut()
                .run_system_once(move |spatial: SpatialQuery| {
                    let filter = SpatialQueryFilter::from_mask(GameLayer::World);
                    standing
                        .iter()
                        .filter(|(_, at)| {
                            // From just above the floor; a Jump Pad's own plate counts as floor.
                            let hit = spatial.cast_ray(*at + Vec3::Y * 0.3, Dir3::NEG_Y, 0.5, true, &filter);
                            hit.is_none_or(|hit| hit.distance < 0.2)
                        })
                        .map(|(name, at)| format!("{name} at {at}"))
                        .collect::<Vec<String>>()
                })
                .unwrap();
            assert!(floating.is_empty(), "with no floor under them on the {}: {floating:?}", map.name());
        }
    }

    /// Every Generator's whole plate is floor, with no wall or Prop inside it.
    #[test]
    fn every_generator_plate_fits_its_floor_clear_of_walls_and_props() {
        use avian3d::prelude::*;
        use bevy::ecs::system::RunSystemOnce;

        use crate::layers::GameLayer;
        for map in MapId::ALL {
            let plates: Vec<(String, Vec3)> =
                map.layout().generators.iter().map(|generator| (generator.section.name().to_string(), generator.at)).collect();
            let mut sim = Sim::on(map, 60.0, |_| {});
            let bad: Vec<String> = sim
                .world_mut()
                .run_system_once(move |spatial: SpatialQuery| {
                    let filter = SpatialQueryFilter::from_mask(GameLayer::World);
                    let mut bad = Vec::new();
                    for (name, at) in &plates {
                        for k in 0..32 {
                            let angle = k as f32 / 32.0 * std::f32::consts::TAU;
                            let out = Vec3::new(angle.cos(), 0.0, angle.sin());
                            let dir = Dir3::new(out).unwrap();
                            // Nothing between the middle and the rim, at knee and at waist.
                            for height in [0.3, 1.0] {
                                let from = *at + Vec3::Y * height;
                                if let Some(hit) = spatial.cast_ray(from, dir, GENERATOR_PLATE_RADIUS - 0.02, true, &filter) {
                                    bad.push(format!("{name}: blocked {:.2} m out at {angle:.2} rad, {height} m up", hit.distance));
                                }
                            }
                            // Floor under the rim, level with the middle.
                            let rim = *at + out * (GENERATOR_PLATE_RADIUS - 0.05) + Vec3::Y * 0.3;
                            let level = spatial
                                .cast_ray(rim, Dir3::NEG_Y, 0.6, true, &filter)
                                .is_some_and(|hit| (hit.distance - 0.3).abs() < 0.1);
                            if !level {
                                bad.push(format!("{name}: no level floor under the rim at {angle:.2} rad"));
                            }
                        }
                    }
                    bad
                })
                .unwrap();
            assert!(bad.is_empty(), "on the {}: {bad:?}", map.name());
        }
    }

    #[test]
    fn nothing_on_the_map_stands_in_anything_else() {
        for map in MapId::ALL {
            let fixtures = fixtures(map);
            for (i, (a, at_a, clear_a)) in fixtures.iter().enumerate() {
                for (b, at_b, clear_b) in &fixtures[i + 1..] {
                    // A storey apart is apart.
                    if (at_a.y - at_b.y).abs() > 2.5 {
                        continue;
                    }
                    // A Generator's console stands at the back of its own plate.
                    if let (Some(console), Some(plate)) = (a.strip_suffix("'s console"), b.strip_suffix("'s plate"))
                        && console == plate
                    {
                        continue;
                    }
                    let gap = Vec2::new(at_a.x - at_b.x, at_a.z - at_b.z).length();
                    assert!(gap >= clear_a + clear_b + 0.3, "{a} and {b} are only {gap:.2} m apart");
                }
            }
        }
    }

    /// How far `at` is from the footprint `min`..`max`, across the floor; 0 inside it.
    fn off(min: Vec2, max: Vec2, at: Vec3) -> f32 {
        let at = Vec2::new(at.x, at.z);
        (min - at).max(at - max).max(Vec2::ZERO).length()
    }

    /// A Prop's footprint.
    fn footprint(prop: &Prop) -> (Vec2, Vec2) {
        let (middle, half) = (Vec2::new(prop.at.x, prop.at.z), Vec2::new(prop.size.x, prop.size.z) / 2.0);
        (middle - half, middle + half)
    }

    /// How far `at` is from a Prop's footprint, across the floor; 0 inside it.
    fn off_prop(prop: &Prop, at: Vec3) -> f32 {
        let (min, max) = footprint(prop);
        off(min, max, at)
    }

    /// Whether `at` is on the same storey as a Prop, near enough to stand in its way.
    fn beside(prop: &Prop, at: Vec3) -> bool {
        at.y > prop.at.y - 2.5 && at.y < prop.at.y + prop.size.y + 2.5
    }

    type Footprint = (String, ZoneId, (Vec2, Vec2), (f32, f32), Box<dyn Fn(Vec3) -> bool>);

    /// Everything that takes up floor on `layout`: a name, its Zone, its footprint, its bottom and
    /// top, and what may stand within it all the same: things up on or over a Raised Floor, or
    /// down on a sunken one's floor.
    fn footprints(map: MapId) -> Vec<Footprint> {
        let layout = map.layout();
        let mut all: Vec<Footprint> = Vec::new();
        for prop in layout.props {
            let name = format!("the {:?} at {}", prop.kind, prop.at);
            all.push((name, prop.zone, footprint(prop), (prop.at.y, prop.at.y + prop.size.y), Box::new(|_| false)));
        }
        for raised in layout.raised_floors {
            let top = raised.height;
            let name = format!("the Raised Floor in {}", layout.zone_name(raised.zone));
            all.push((name, raised.zone, (raised.min, raised.max), (layout.floor(raised.zone), top), Box::new(move |at: Vec3| at.y >= top - 0.05)));
        }
        for slope in layout.slopes {
            let end = Vec2::new(slope.foot.x, slope.foot.z) + slope.up * slope.run;
            let across = Vec2::new(slope.up.y.abs(), slope.up.x.abs()) * slope.width / 2.0;
            let (a, b) = (Vec2::new(slope.foot.x, slope.foot.z), end);
            let name = format!("the steps or ramp at {}", slope.foot);
            all.push((name, slope.zone, (a.min(b) - across, a.max(b) + across), (slope.foot.y, slope.foot.y + slope.rise), Box::new(|_| false)));
        }
        for infill in layout.infills {
            let name = format!("the Infill at {}..{} in {}", infill.min, infill.max, layout.zone_name(infill.zone));
            all.push((name, infill.zone, (infill.min, infill.max), infill.span(map), Box::new(|_| false)));
        }
        for sunken in layout.sunken {
            // A sea bed lies beyond its Zone, under the sea, not in the way of anything in it.
            if sunken.max.y <= layout.volume(sunken.zone).0.z || sunken.min.y >= layout.volume(sunken.zone).1.z {
                continue;
            }
            let floor = layout.floor(sunken.zone) - sunken.depth;
            let name = format!("the sunken floor in {}", layout.zone_name(sunken.zone));
            all.push((name, sunken.zone, (sunken.min, sunken.max), (floor, layout.floor(sunken.zone)), Box::new(move |at: Vec3| at.y >= floor - 0.05 && at.y <= floor + 2.0)));
        }
        all
    }

    #[test]
    fn nothing_on_the_floor_crowds_anything_fixed_to_the_map() {
        for map in MapId::ALL {
            nothing_on_the_floor_crowds_anything_fixed_to(map);
        }
    }

    fn nothing_on_the_floor_crowds_anything_fixed_to(map: MapId) {
        use crate::maps::teleporter::{ARRIVAL_AT, HOUNDS_AROUND};
        let layout = map.layout();
        // What must stay clear, the Zone it's in, and how much room round it: what's on the walls
        // and floors with space to stand at it, where Zombies land climbing in at the windows,
        // where Nova Crawlers drop, where the Players start, Teleport to and land off a Jump Pad,
        // where the Teleporter's hounds land, and every Spawn Point. A wall between is room
        // enough.
        let mut keep: Vec<(String, Option<ZoneId>, Vec3, f32)> = fixtures(map)
            .into_iter()
            .map(|(name, at, clear)| (name, zone_at(map, at.with_y(at.y.min(at.y.floor() + 0.5))), at, clear + 0.6))
            .collect();
        for barrier in map.barriers() {
            let (zone, ..) = map.layout().windows[barrier.0 as usize];
            keep.push((format!("window {}'s landing", barrier.0), Some(zone), window_centre(map, barrier), 2.6));
        }
        for &(zone, at) in layout.vents {
            keep.push((format!("{}'s Vent drop", map.layout().zone_name(zone)), Some(zone), at, 1.0));
        }
        for at in crate::maps::trap::switch_spots(map) {
            keep.push(("a Trap switch".into(), zone_at(map, at), at, 1.0));
        }
        for (i, at) in layout.seats.iter().enumerate() {
            keep.push((format!("Seat {i}"), Some(layout.start_zone()), *at, PLAYER_RADIUS + 0.8));
        }
        for (i, pad) in layout.jump_pads.iter().enumerate() {
            keep.push((format!("Jump Pad {i}'s landing"), zone_at(map, pad.to + Vec3::Y * 0.1), pad.to, PLAYER_RADIUS + 0.8));
        }
        for (i, line) in layout.ziplines.iter().enumerate() {
            keep.push((format!("Zipline {i}'s top"), Some(line.zone), line.from, PLAYER_RADIUS + 0.8));
            keep.push((format!("Zipline {i}'s landing"), Some(line.lands_in), line.to, PLAYER_RADIUS + 0.8));
        }
        if crate::maps::teleporter::stands_on(map) {
            keep.push(("the Teleporter's landing".into(), Some(layout.start_zone()), ARRIVAL_AT, PLAYER_RADIUS + 0.8));
            let ring = HELLHOUND_AROUND_MAX_DIST + HELLHOUND_RADIUS + 0.1;
            keep.push(("the Teleporter's hounds".into(), Some(layout.start_zone()), HOUNDS_AROUND, ring));
        }
        for &(zone, at) in layout.risers {
            keep.push((format!("the Riser at {at}"), Some(zone), at, 1.0));
        }
        for &(zone, at) in layout.wading {
            keep.push((format!("the Wading Point at {at}"), Some(zone), at, 1.0));
        }
        for (zone, at) in layout.hellhound_spawns.iter().chain(layout.special_spawns) {
            keep.push((format!("the {} Spawn Point at {at}", map.layout().zone_name(*zone)), Some(*zone), *at, 0.9));
        }
        let mut crowded = Vec::new();
        for (what, its_zone, (min, max), (bottom, top), may_stand) in footprints(map) {
            for (name, zone, at, clear) in &keep {
                let gap = off(min, max, *at);
                let same_storey = at.y > bottom - 2.5 && at.y < top + 2.5;
                if *zone == Some(its_zone) && same_storey && gap < *clear && !may_stand(*at) {
                    crowded.push(format!("{what} is {gap:.2} m from {name}"));
                }
            }
        }
        assert!(crowded.is_empty(), "on the {}: {crowded:#?}", map.name());
    }

    /// The floor `prop` stands on in `layout`: its Zone's own, or a Raised Floor's top.
    fn floor_under(layout: &Layout, prop: &Prop) -> Option<f32> {
        let (min, max) = footprint(prop);
        let raised = layout
            .raised_floors
            .iter()
            .find(|raised| raised.zone == prop.zone && min.cmpge(raised.min).all() && max.cmple(raised.max).all())
            .map(|raised| raised.height);
        // Or the bed of a sunken floor it stands in (the Archive's piers in its pool).
        let bed = layout.sunken.iter().find(|sunken| sunken.zone == prop.zone && min.cmpge(sunken.min).all() && max.cmple(sunken.max).all()).map(|sunken| layout.floor(sunken.zone) - sunken.depth);
        [raised, bed, Some(layout.floor(prop.zone))].into_iter().flatten().find(|&floor| (floor - prop.at.y).abs() < 1e-3)
    }

    #[test]
    fn every_prop_stands_on_a_floor_in_its_zone_clear_of_the_doors() {
        use bevy::ecs::system::RunSystemOnce;
        for map in MapId::ALL {
            let layout = map.layout();
            let mut sim = Sim::on(map, 60.0, |_| {});
            let doors: Vec<Vec3> = sim
                .world_mut()
                .run_system_once(|doors: Query<&Transform, With<crate::maps::door::Door>>| doors.iter().map(|t| t.translation).collect::<Vec<_>>())
                .unwrap();
            assert!(!doors.is_empty());
            for prop in layout.props {
                let (lo, hi) = map.layout().volume(prop.zone);
                let half = Vec3::new(prop.size.x, 0.0, prop.size.z) / 2.0;
                let (min, max) = (prop.at - half, prop.at + half);
                assert!(min.x >= lo.x && max.x <= hi.x && min.z >= lo.z && max.z <= hi.z, "the {:?} at {} sticks out of {}", prop.kind, prop.at, map.layout().zone_name(prop.zone));
                assert!(floor_under(layout, prop).is_some(), "the {:?} at {} stands on no floor", prop.kind, prop.at);
                for door in &doors {
                    let gap = off_prop(prop, *door);
                    assert!(!beside(prop, *door) || gap >= 1.8, "the {:?} at {} is {gap:.2} m from the Door at {door}", prop.kind, prop.at);
                }
            }
        }
    }

    /// Every Infill on every Map stands inside its Zone, clear of every Door and lamp, and no
    /// path-node edge crosses it or passes within a Zombie's width of it. (What's fixed to the
    /// walls and floors, and every Spawn Point, is kept clear of it with the Props, in
    /// `nothing_on_the_floor_crowds_anything_fixed_to_the_map`.)
    #[test]
    fn every_infill_stands_in_its_zone_clear_of_the_doors_lamps_and_path_edges() {
        use bevy::ecs::system::RunSystemOnce;
        for map in MapId::ALL {
            let layout = map.layout();
            if layout.infills.is_empty() {
                continue;
            }
            let mut sim = Sim::on(map, 60.0, |_| {});
            let doors: Vec<Vec3> = sim
                .world_mut()
                .run_system_once(|doors: Query<&Transform, With<crate::maps::door::Door>>| doors.iter().map(|t| t.translation).collect::<Vec<_>>())
                .unwrap();
            let node = |name: &str| {
                let &(_, x, y, z) = layout.nav_nodes.iter().find(|(n, ..)| *n == name).unwrap();
                Vec3::new(x, y, z)
            };
            let mut bad = Vec::new();
            for infill in layout.infills {
                let what = format!("the Infill at {}..{} in {}", infill.min, infill.max, map.layout().zone_name(infill.zone));
                let (lo, hi) = map.layout().volume(infill.zone);
                let (min, max) = (infill.min, infill.max);
                if !min.cmplt(max).all() || min.x < lo.x || min.y < lo.z || max.x > hi.x || max.y > hi.z {
                    bad.push(format!("{what} isn't inside its Zone"));
                }
                let (bottom, top) = infill.span(map);
                let level = |y: f32| y > bottom - 0.5 && y < top;
                for door in doors.iter().filter(|door| level(door.y)) {
                    let gap = off(min, max, *door);
                    if gap < 1.8 {
                        bad.push(format!("{what} is {gap:.2} m from the Door at {door}"));
                    }
                }
                for (_, lamp) in layout.lamps.iter().filter(|(_, lamp)| level(lamp.y)) {
                    if off(min, max, *lamp) < 0.3 {
                        bad.push(format!("{what} swallows the lamp at {lamp}"));
                    }
                }
                // Nor does it stand in water or over a recessed bed or well, unless it stands wholly in a Still pool over its
                // bed (the Archive's lift pits and sump in the Flooded Cellar), where `Builder::infill` runs it down to the bed.
                let overlaps = |zone: ZoneId, lo: Vec2, hi: Vec2| zone == infill.zone && lo.x < max.x && min.x < hi.x && lo.y < max.y && min.y < hi.y;
                let within = |lo: Vec2, hi: Vec2| min.cmpge(lo).all() && max.cmple(hi).all();
                let in_a_still_bed = layout.water.iter().any(|pool| pool.zone == infill.zone && matches!(pool.level, Level::Still(_)) && within(pool.min, pool.max))
                    && layout.sunken.iter().any(|sunken| sunken.zone == infill.zone && within(sunken.min, sunken.max));
                for pool in layout.water.iter().filter(|pool| overlaps(pool.zone, pool.min, pool.max) && !in_a_still_bed) {
                    bad.push(format!("{what} stands in the pool at {}..{}", pool.min, pool.max));
                }
                for sunken in layout.sunken.iter().filter(|sunken| overlaps(sunken.zone, sunken.min, sunken.max) && !in_a_still_bed) {
                    bad.push(format!("{what} stands over the sunken floor at {}..{}", sunken.min, sunken.max));
                }
                for &(zone, wading) in layout.wading {
                    if zone == infill.zone && off(min, max, wading) < WADING_DEEP_CLEARANCE {
                        bad.push(format!("{what} crowds the Wading Point at {wading}"));
                    }
                }
                for &(a, b, _) in layout.nav_edges {
                    let (from, to) = (node(a), node(b));
                    let crossed = (0..=40).map(|k| from.lerp(to, k as f32 / 40.0)).any(|at| level(at.y) && off(min, max, at) < ZOMBIE_RADIUS);
                    if crossed {
                        bad.push(format!("{what} stands on the edge {a} -> {b}"));
                    }
                }
            }
            assert!(bad.is_empty(), "on the {}: {bad:#?}", map.name());
        }
    }

    /// No Infill on the Sanatorium stands in a Quarantine Door's sweep (either way it swings, a
    /// Zombie's width round it), on its outside or inside landing, or against its doorway where a
    /// Crash Bar and its Leaves stand: each stays clear of the doorway's centre and its path nodes.
    #[test]
    fn no_sanatorium_infill_stands_in_a_quarantine_sweep_or_on_a_landing() {
        use crate::maps::shifting::door_centre;
        let layout = MapId::Sanatorium.layout();
        let node = |name: &str| {
            let &(_, x, y, z) = layout.nav_nodes.iter().find(|(n, ..)| *n == name).unwrap_or_else(|| panic!("no node {name}"));
            Vec3::new(x, y, z)
        };
        let mut bad = Vec::new();
        for (i, piece) in layout.shifting.iter().enumerate() {
            let centre = door_centre(piece);
            let landings = ["o", "d", "i"].map(|end| node(&format!("q{}_{end}", i + 1)));
            for infill in layout.infills {
                let what = format!("the Infill at {}..{} in {}", infill.min, infill.max, crate::maps::map::MapId::Sanatorium.layout().zone_name(infill.zone));
                let (bottom, top) = infill.span(crate::maps::map::MapId::Sanatorium);
                if centre.y <= bottom - 0.5 || centre.y >= top {
                    continue;
                }
                let (min, max) = (infill.min - Vec2::splat(ZOMBIE_RADIUS), infill.max + Vec2::splat(ZOMBIE_RADIUS));
                let floor = centre.y - 1.2;
                let steps = |lo: f32, hi: f32| ((hi - lo) / 0.1).ceil() as i32;
                'sweep: for xi in 0..=steps(min.x, max.x) {
                    for zi in 0..=steps(min.y, max.y) {
                        let at = Vec3::new((min.x + xi as f32 * 0.1).min(max.x), floor + 0.1, (min.y + zi as f32 * 0.1).min(max.y));
                        if piece.in_way(at, 0, 1) || piece.in_way(at, 1, 0) {
                            bad.push(format!("{what} is in Quarantine Door {}'s sweep at {at}", i + 1));
                            break 'sweep;
                        }
                    }
                }
                if off(infill.min, infill.max, centre) < 1.8 {
                    bad.push(format!("{what} crowds Quarantine Door {}'s doorway", i + 1));
                }
                for landing in landings {
                    if off(infill.min, infill.max, landing) < 1.0 {
                        bad.push(format!("{what} is on Quarantine Door {}'s landing at {landing}", i + 1));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// Every indoor Zone of the Greybox, the Quarry, the Cove, the Polder, the Sanatorium, the Archive and the Refinery has one to three Infills, and no two rooms
    /// of a Map come out the same shape: no two have the same set of Infill sizes.
    #[test]
    fn every_indoor_greybox_zone_has_one_to_three_infills_and_no_two_share_a_shape() {
        for map in [MapId::Greybox, MapId::Quarry, MapId::Cove, MapId::Polder, MapId::Sanatorium, MapId::Archive, MapId::Refinery] {
            every_indoor_zone_has_one_to_three_infills_and_no_two_share_a_shape(map);
        }
    }

    fn every_indoor_zone_has_one_to_three_infills_and_no_two_share_a_shape(map: MapId) {
        let layout = map.layout();
        let mut shapes: Vec<(ZoneId, Vec<(i32, i32)>)> = Vec::new();
        for zone in layout.zone_ids().filter(|&zone| layout.indoor(zone)) {
            let mut sizes: Vec<(i32, i32)> = layout
                .infills
                .iter()
                .filter(|infill| infill.zone == zone)
                .map(|infill| {
                    let size = ((infill.max - infill.min) * 10.0).round();
                    (size.x as i32, size.y as i32)
                })
                .collect();
            assert!((1..=3).contains(&sizes.len()), "{} has {} Infills", map.layout().zone_name(zone), sizes.len());
            sizes.sort();
            // The Archive and the Refinery also keep each Zone's own Infills apart: no two of a Zone's share a size.
            if matches!(map, MapId::Archive | MapId::Refinery) {
                assert!(sizes.windows(2).all(|pair| pair[0] != pair[1]), "{} has two Infills of one size", map.layout().zone_name(zone));
            }
            if let Some((other, _)) = shapes.iter().find(|(_, other)| *other == sizes) {
                panic!("{} and {} share a shape", map.layout().zone_name(zone), map.layout().zone_name(*other));
            }
            shapes.push((zone, sizes));
        }
    }

    /// The same for the Village: every building has one to three Infills, no two the same shape.
    #[test]
    fn every_indoor_village_zone_has_one_to_three_infills_and_no_two_share_a_shape() {
        let layout = MapId::Village.layout();
        let mut shapes: Vec<(ZoneId, Vec<(i32, i32)>)> = Vec::new();
        for zone in layout.zone_ids().filter(|&zone| layout.indoor(zone)) {
            let mut sizes: Vec<(i32, i32)> = layout
                .infills
                .iter()
                .filter(|infill| infill.zone == zone)
                .map(|infill| {
                    let size = ((infill.max - infill.min) * 10.0).round();
                    (size.x as i32, size.y as i32)
                })
                .collect();
            assert!((1..=3).contains(&sizes.len()), "{} has {} Infills", crate::maps::map::MapId::Village.layout().zone_name(zone), sizes.len());
            sizes.sort();
            if let Some((other, _)) = shapes.iter().find(|(_, other)| *other == sizes) {
                panic!("{} and {} share a shape", crate::maps::map::MapId::Village.layout().zone_name(zone), crate::maps::map::MapId::Village.layout().zone_name(*other));
            }
            shapes.push((zone, sizes));
        }
    }

    /// Every indoor Zone of the Dam has one to three Infills, and no two rooms come out the same
    /// shape.
    #[test]
    fn every_indoor_dam_zone_has_one_to_three_infills_and_no_two_share_a_shape() {
        let layout = MapId::Dam.layout();
        let mut shapes: Vec<(ZoneId, Vec<(i32, i32)>)> = Vec::new();
        for zone in layout.zone_ids().filter(|&zone| layout.indoor(zone)) {
            let mut sizes: Vec<(i32, i32)> = layout
                .infills
                .iter()
                .filter(|infill| infill.zone == zone)
                .map(|infill| {
                    let size = ((infill.max - infill.min) * 10.0).round();
                    (size.x as i32, size.y as i32)
                })
                .collect();
            assert!((1..=3).contains(&sizes.len()), "{} has {} Infills", crate::maps::map::MapId::Dam.layout().zone_name(zone), sizes.len());
            sizes.sort();
            if let Some((other, _)) = shapes.iter().find(|(_, other)| *other == sizes) {
                panic!("{} and {} share a shape", crate::maps::map::MapId::Dam.layout().zone_name(zone), crate::maps::map::MapId::Dam.layout().zone_name(*other));
            }
            shapes.push((zone, sizes));
        }
    }

    /// Nothing a Player can get on top of lifts them out of a Zombie's reach. A Prop is climbed
    /// onto from the floor it stands on if it's no taller than a running jump clambers, or from
    /// another such Prop close beside it; every one that can be must be low enough over its floor,
    /// and narrow enough, for a Zombie at its side to swipe a Player anywhere on it.
    #[test]
    fn no_prop_lifts_a_player_out_of_reach() {
        for map in MapId::ALL {
            let layout = map.layout();
            let props = layout.props;
            let clamber = PLAYER_JUMP_SPEED * PLAYER_JUMP_SPEED / (2.0 * GRAVITY) + PLAYER_RADIUS;
            let top = |prop: &Prop| prop.at.y + prop.size.y;
            let gap = |a: &Prop, b: &Prop| {
                let ((amin, amax), (bmin, bmax)) = (footprint(a), footprint(b));
                (amin - bmax).max(bmin - amax).max(Vec2::ZERO).length()
            };
            let mut climbable: Vec<bool> = props.iter().map(|prop| prop.size.y <= clamber).collect();
            loop {
                let more: Vec<bool> = props
                    .iter()
                    .enumerate()
                    .map(|(i, prop)| {
                        climbable[i]
                            || props.iter().enumerate().any(|(j, from)| {
                                // Close beside is on the same floor: a Prop on the storey above isn't a step up from one below it.
                                climbable[j] && j != i && gap(prop, from) <= 1.0 && (prop.at.y - from.at.y).abs() < 1.0 && top(prop) - top(from) <= clamber
                            })
                    })
                    .collect();
                if more == climbable {
                    break;
                }
                climbable = more;
            }
            // A Zombie's middle stands its body's half-height over the floor; a Player's on top, theirs.
            let zombie_half = ZOMBIE_RADIUS + ZOMBIE_CAPSULE_LENGTH / 2.0;
            let player_half = PLAYER_RADIUS + PLAYER_CAPSULE_LENGTH / 2.0;
            for (prop, _) in props.iter().zip(&climbable).filter(|(_, up)| **up) {
                let floor = floor_under(layout, prop).unwrap();
                let above = top(prop) + player_half - (floor + zombie_half);
                assert!(above < 1.5, "a Player on the {:?} at {} stands {above:.2} m over a Zombie's middle", prop.kind, prop.at);
                let narrow = prop.size.x.min(prop.size.z);
                assert!(narrow / 2.0 + ZOMBIE_RADIUS <= ZOMBIE_REACH, "the {:?} at {} is too wide to swipe across", prop.kind, prop.at);
            }
        }
    }

    /// Hellhounds, specials, Risers and Nova Crawlers arrive standing on the floor at their Spawn
    /// Points: there's floor just under each, and room for a Zombie's body over it, clear of the
    /// walls and everything on the floor.
    #[test]
    fn every_spawn_point_inside_stands_on_open_floor() {
        use avian3d::prelude::*;
        use bevy::ecs::system::RunSystemOnce;

        use crate::layers::GameLayer;
        for map in MapId::ALL {
            let here = map.layout();
            let mut sim = Sim::on(map, 60.0, |_| {});
            let blocked: Vec<String> = sim
                .world_mut()
                .run_system_once(move |spatial: SpatialQuery, spawns: Query<(&SpawnPoint, &Transform)>| {
                    let map = SpatialQueryFilter::from_mask(GameLayer::World);
                    let body = Collider::capsule(ZOMBIE_RADIUS, ZOMBIE_CAPSULE_LENGTH);
                    let half = ZOMBIE_RADIUS + ZOMBIE_CAPSULE_LENGTH / 2.0;
                    spawns
                        .iter()
                        .filter(|(spawn, _)| !matches!(spawn.kind, SpawnKind::Window(_)))
                        .filter_map(|(spawn, transform)| {
                            let feet = transform.translation;
                            let floor = spatial.cast_ray(feet + Vec3::Y * 0.3, Dir3::NEG_Y, 0.6, true, &map);
                            let on_floor = floor.is_some_and(|hit| (hit.distance - 0.3).abs() < 0.05);
                            let room = spatial.shape_intersections(&body, feet + Vec3::Y * (half + 0.05), Quat::IDENTITY, &map).is_empty();
                            (!on_floor || !room).then(|| format!("{:?} in {} at {feet}", spawn.kind, here.zone_name(spawn.zone)))
                        })
                        .collect::<Vec<String>>()
                })
                .unwrap();
            assert!(blocked.is_empty(), "not on open floor on the {}: {blocked:#?}", map.name());
        }
    }

    #[test]
    fn every_seat_starts_in_the_first_zone_on_open_floor_and_can_walk_out() {
        use crate::enemies::nav::NavGraph;
        use crate::enemies::target::path_distance;
        assert_eq!(MapId::Greybox.layout().seats[0], PLAYER_START, "solo starts where it always did");
        for map in MapId::ALL {
            let layout = map.layout();
            let graph = NavGraph::new(map);
            let all_open: Vec<_> = layout.ids().iter().flat_map(|&a| layout.ids().iter().map(move |&b| (a, b))).collect();
            // Somewhere past the start's Doors.
            // (Not a Range's Aisle at a Rest it doesn't stand at: that is shut in its Bookcases.)
            let out = graph.nodes.iter().enumerate().find(|(i, node)| node.zone.is_some_and(|zone| zone != layout.start_zone()) && !graph.only_by_rests(*i)).unwrap().1.at;
            let start = layout.start_zone();
            // Each Piece stands at its start Rest.
            let rests: Vec<Option<u8>> = layout.shifting.iter().map(|piece| Some(piece.start)).collect();
            for (i, &seat) in layout.seats.iter().enumerate() {
                let (lo, hi) = map.layout().volume(start);
                assert!((lo.x + 2.0..=hi.x - 2.0).contains(&seat.x) && (lo.z + 2.0..=hi.z - 2.0).contains(&seat.z), "Seat {i} is by a wall");
                assert!((seat.y - map.layout().floor(start)).abs() < 1e-3, "Seat {i} isn't on the floor");
                for (name, at, clear) in fixtures(map) {
                    let gap = Vec2::new(at.x - seat.x, at.z - seat.z).length();
                    assert!((at.y - seat.y).abs() > 2.5 || gap >= clear + PLAYER_RADIUS + 0.5, "Seat {i} is only {gap:.2} m from {name}");
                }
                for &other in &layout.seats[i + 1..] {
                    assert!(seat.distance(other) >= 2.5, "Seats are only {:.2} m apart", seat.distance(other));
                }
                assert!(path_distance(&graph, seat, out, crate::enemies::nav::NavState::new(&all_open, &|_| true).with_rests(&rests)).is_some(), "Seat {i} can't walk out on the {}", map.name());
            }
        }
    }

    #[test]
    fn every_box_location_sits_in_its_zone() {
        for map in MapId::ALL {
            for i in map.box_locations() {
                let (zone, at, _) = BOX_LOCATIONS[i];
                assert!(inside(map, zone, at + Vec3::Y * 0.1), "a Box Location is outside {}", map.layout().zone_name(zone));
            }
            // Never in the first Zone: every Run starts the Box two or three Doors out of it, so
            // the first Points go on opening the way to it.
            let start = map.layout().start_zone();
            for i in map.box_locations() {
                assert_ne!(BOX_LOCATIONS[i].0, start, "Box Location {i} is in {}", map.layout().zone_name(start));
            }
            let (first, ..) = BOX_LOCATIONS[map.box_locations().start];
            let doors = doors_between(map, start, first);
            assert!((2..=3).contains(&doors), "the {}'s Box starts {doors} Doors out of {}", map.name(), map.layout().zone_name(start));
        }
    }

    /// The fewest Doors bought on the way from Zone `from` to Zone `to`: a fixed join, like a drop,
    /// costs none.
    fn doors_between(map: MapId, from: ZoneId, to: ZoneId) -> usize {
        let layout = map.layout();
        let mut joins: Vec<(ZoneId, ZoneId, usize)> = layout.fixed_joins.iter().map(|&(a, b)| (a, b, 0)).collect();
        joins.extend(layout.nav_edges.iter().filter_map(|&(.., gate)| match gate {
            Gate::Door(a, b) if a != b => Some((a, b, 1)),
            _ => None,
        }));
        let mut best = vec![(from, 0)];
        // Few enough Zones that relaxing every join once per Zone settles it.
        for _ in layout.ids() {
            for &(a, b, cost) in &joins {
                for (here, there) in [(a, b), (b, a)] {
                    let Some(&(_, d)) = best.iter().find(|(zone, _)| *zone == here) else { continue };
                    match best.iter_mut().find(|(zone, _)| *zone == there) {
                        Some(known) if known.1 <= d + cost => {}
                        Some(known) => known.1 = d + cost,
                        None => best.push((there, d + cost)),
                    }
                }
            }
        }
        best.iter().find(|(zone, _)| *zone == to).map_or(usize::MAX, |&(_, d)| d)
    }

    #[test]
    fn every_zone_has_a_hellhound_spawn_point_standing_in_it() {
        for map in MapId::ALL {
            let layout = map.layout();
            for &(zone, at) in layout.hellhound_spawns.iter().chain(layout.special_spawns).chain(layout.risers).chain(layout.wading) {
                // Just above the floor, which sits a little inside the Zone.
                assert_eq!(zone_at(map, at + Vec3::Y * 0.5), Some(zone), "{at} is outside {}", map.layout().zone_name(zone));
            }
            for &zone in layout.ids() {
                assert!(layout.hellhound_spawns.iter().any(|(z, _)| *z == zone), "{} has no Hellhound Spawn Point", map.layout().zone_name(zone));
            }
        }
    }

    #[test]
    fn vents_open_over_the_floor_of_their_zones() {
        for map in MapId::ALL {
            for &(zone, at) in map.layout().vents {
                assert_eq!(zone_at(map, at + Vec3::Y * 0.1), Some(zone), "under the Vent");
                assert_eq!(zone_at(map, at + Vec3::Y * NOVA_VENT_HEIGHT), Some(zone), "the Vent");
            }
        }
    }

    /// Rays straight out through every window of `map` on the World layer, from 1 m inside to 1 m
    /// outside: what solid wall stands in the way at `height` above the window's floor.
    fn window_walls_at(map: MapId, height: f32) -> Vec<(u8, bool)> {
        use avian3d::prelude::*;
        use bevy::ecs::system::RunSystemOnce;

        use crate::layers::GameLayer;

        let mut sim = Sim::on(map, 60.0, |_| {});
        sim.world_mut()
            .run_system_once(move |spatial: SpatialQuery| {
                let filter = SpatialQueryFilter::from_mask(GameLayer::World);
                map.barriers()
                    .map(|barrier| {
                        let (_, _, out) = map.layout().windows[barrier.0 as usize];
                        let from = window_centre(map, barrier) + Vec3::Y * height - Vec3::new(out.x, 0.0, out.y);
                        let dir = Dir3::new(Vec3::new(out.x, 0.0, out.y)).unwrap();
                        (barrier.0, spatial.cast_ray(from, dir, 2.0, true, &filter).is_some())
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap()
    }

    /// Every window's Spawn Point stands on a floor outside it.
    #[test]
    fn every_window_spawn_point_stands_on_a_floor() {
        use avian3d::prelude::*;
        use bevy::ecs::system::RunSystemOnce;

        use crate::layers::GameLayer;

        for map in MapId::ALL {
            let mut sim = Sim::on(map, 60.0, |_| {});
            let floating: Vec<u8> = sim
                .world_mut()
                .run_system_once(move |spatial: SpatialQuery| {
                    let filter = SpatialQueryFilter::from_mask(GameLayer::World);
                    map.barriers()
                        .filter(|&barrier| {
                            let spawn = window_spawn(map, barrier);
                            let hit = spatial.cast_ray(spawn + Vec3::Y * 0.5, Dir3::NEG_Y, 0.7, true, &filter);
                            hit.is_none()
                        })
                        .map(|barrier| barrier.0)
                        .collect::<Vec<_>>()
                })
                .unwrap();
            assert!(floating.is_empty(), "window Spawn Points with no floor under them: {floating:?}");
            for barrier in map.barriers() {
                // Outside every Zone, or (the Polder's, in a partition's walled strip) in its own.
                let (own, ..) = map.layout().windows[barrier.0 as usize];
                let there = zone_at(map, window_spawn(map, barrier) + Vec3::Y * 0.1);
                assert!(there.is_none() || (matches!(map, MapId::Polder | MapId::Archive | MapId::Refinery) && there == Some(own)), "window {}'s Spawn Point is indoors", barrier.0);
            }
        }
    }

    #[test]
    fn every_window_has_a_solid_sill_below_its_opening() {
        for map in MapId::ALL {
            let open: Vec<u8> = window_walls_at(map, 0.45).into_iter().filter(|(_, hit)| !hit).map(|(i, _)| i).collect();
            assert!(open.is_empty(), "windows with no Sill at knee height: {open:?}");
        }
    }

    #[test]
    fn a_window_opening_is_open_to_everything_but_the_player() {
        for map in MapId::ALL {
            let shut: Vec<u8> = window_walls_at(map, 1.5).into_iter().filter(|(_, hit)| *hit).map(|(i, _)| i).collect();
            assert!(shut.is_empty(), "windows with solid wall across the opening: {shut:?}");
        }
    }

    /// What a Standing body, swept along `line`'s feet line from 1 m past `from` to 1 m short of
    /// `to`, runs into on the built `map`: a description of each World collider hit, nearest first.
    pub(crate) fn zipline_blockers(map: MapId, line: crate::maps::zipline::Zipline) -> Vec<String> {
        use avian3d::prelude::*;
        use bevy::ecs::system::RunSystemOnce;

        use crate::layers::GameLayer;
        use crate::players::player::Stance;

        let mut sim = Sim::on(map, 60.0, |_| {});
        sim.world_mut()
            .run_system_once(move |spatial: SpatialQuery, solids: Query<(&Transform, &Collider)>| {
                let filter = SpatialQueryFilter::from_mask(GameLayer::World);
                let body = Stance::Standing.collider();
                let lift = Vec3::Y * Stance::Standing.half_height();
                let (dir, length) = (line.direction(), line.length());
                let mut hits = Vec::new();
                let mut travelled = 1.0;
                while travelled < length - 1.0 && hits.len() < 12 {
                    let Ok(heading) = Dir3::new(dir) else { break };
                    let config = ShapeCastConfig::from_max_distance(length - 1.0 - travelled);
                    let Some(hit) = spatial.cast_shape(&body, line.at(travelled) + lift, Quat::IDENTITY, heading, &config, &filter) else {
                        break;
                    };
                    let at = line.at(travelled + hit.distance);
                    let what = solids.get(hit.entity).map_or(String::new(), |(transform, collider)| {
                        let aabb = collider.aabb(transform.translation, transform.rotation, 0.0);
                        format!("{:.1},{:.1},{:.1} to {:.1},{:.1},{:.1}", aabb.min.x, aabb.min.y, aabb.min.z, aabb.max.x, aabb.max.y, aabb.max.z)
                    });
                    hits.push(format!("{:.1} m along, feet at {at:.2}: {what}", travelled + hit.distance));
                    travelled += hit.distance.max(0.0) + 0.5;
                }
                hits
            })
            .unwrap()
    }

    /// Every Zipline: `from` stands on a floor of its Zone and `to` on a floor of the Zone it
    /// lands in, neither in Deep Water, the line drops at least a storey between two Zones, and
    /// every point of it is in the plan and not Out of Bounds.
    #[test]
    fn every_zipline_runs_from_a_floor_of_its_zone_down_to_a_floor_of_another() {
        use crate::maps::zipline::Zipline;
        for map in MapId::ALL {
            let layout = map.layout();
            for line in layout.ziplines {
                let Zipline { zone, from, to, lands_in } = *line;
                assert_eq!(zone_at(map, from + Vec3::Y * 0.1), Some(zone), "the top at {from}");
                assert_eq!(zone_at(map, to + Vec3::Y * 0.1), Some(lands_in), "the landing at {to}");
                assert_ne!(zone, lands_in);
                assert!(layout.ids().contains(&zone) && layout.ids().contains(&lands_in));
                assert!(from.y - to.y >= STOREY - 0.01, "the line from {from} drops only {}", from.y - to.y);
                for level in TideLevel::ALL {
                    for k in 0..=40 {
                        let at = from.lerp(to, k as f32 / 40.0);
                        assert!(!layout.out_of_bounds(level, at), "the line from {from} goes Out of Bounds at {at}, {level:?}");
                    }
                    assert!(!layout.out_of_bounds(level, from) && !layout.out_of_bounds(level, to));
                }
                assert!(line.length() > 5.0);
            }
        }
    }

    /// A Standing body swept along each feet line, from 1 m past `from` to 1 m short of `to`, runs
    /// into no World collider.
    #[test]
    fn nothing_solid_stands_on_any_zipline() {
        for map in MapId::ALL {
            for line in map.layout().ziplines {
                let blocked = zipline_blockers(map, *line);
                assert!(blocked.is_empty(), "the line from {} on the {}: {blocked:#?}", line.from, map.name());
            }
        }
    }

    /// There is floor under both ends: a Zipline top is stood on and its landing is walked off.
    #[test]
    fn both_ends_of_every_zipline_have_floor_under_them() {
        use avian3d::prelude::*;
        use bevy::ecs::system::RunSystemOnce;

        use crate::layers::GameLayer;
        for map in MapId::ALL {
            let ends: Vec<Vec3> = map.layout().ziplines.iter().flat_map(|line| [line.from, line.to]).collect();
            if ends.is_empty() {
                continue;
            }
            let mut sim = Sim::on(map, 60.0, |_| {});
            let floating: Vec<Vec3> = sim
                .world_mut()
                .run_system_once(move |spatial: SpatialQuery| {
                    let filter = SpatialQueryFilter::from_mask(GameLayer::World);
                    ends.iter().copied().filter(|at| {
                        spatial.cast_ray(*at + Vec3::Y * 0.3, Dir3::NEG_Y, 0.6, true, &filter).is_none_or(|hit| hit.distance < 0.2)
                    }).collect::<Vec<Vec3>>()
                })
                .unwrap();
            assert!(floating.is_empty(), "no floor under Zipline ends on the {}: {floating:?}", map.name());
        }
    }

    /// A Zipline joins no Zones: no path-node edge runs from its top to its landing.
    #[test]
    fn no_nav_edge_follows_a_zipline() {
        for map in MapId::ALL {
            let layout = map.layout();
            let node = |name: &str| layout.nav_nodes.iter().find(|n| n.0 == name).map(|&(_, x, y, z)| Vec3::new(x, y, z)).unwrap();
            for line in layout.ziplines {
                for &(a, b, _) in layout.nav_edges {
                    let (a, b) = (node(a), node(b));
                    let follows = |from: Vec3, to: Vec3| a.distance(from) < 2.0 && b.distance(to) < 2.0;
                    assert!(!follows(line.from, line.to) && !follows(line.to, line.from), "a nav edge {a} to {b} follows the line from {}", line.from);
                }
            }
            assert!(layout.fixed_joins.iter().all(|&(a, b)| layout.ziplines.iter().all(|line| (a, b) != (line.zone, line.lands_in))), "a fixed join follows a Zipline");
        }
    }

    #[test]
    fn only_the_cove_has_ziplines_and_it_has_three() {
        for map in MapId::ALL {
            assert_eq!(map.layout().ziplines.len(), if map == MapId::Cove { 3 } else { 0 }, "{}", map.name());
        }
    }
}
