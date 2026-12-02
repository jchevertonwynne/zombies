//! What validating a Map says: each thing wrong, how bad it is and where.

use std::fmt;

use bevy::prelude::*;

use crate::maps::map::BarrierId;
use crate::storage::records::SHIPPED_CREATOR;
use crate::tuning::*;

/// Whether a finding blocks play.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// Blocks playing and sharing, never saving.
    Error,
    /// Blocks nothing.
    Warning,
}

/// A list of machines in a Map File.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineList {
    PerkMachine,
    PackAPunch,
    PowerSwitch,
    BoxLocation,
    WallWeapon,
    EquipmentWall,
    Trap,
    Teleporter,
    Zipline,
    JumpPad,
    Generator,
}

/// What a finding is about, by its place in its list in the Map File.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The Map as a whole.
    Map,
    Zone(usize),
    Ground(usize),
    Wall(usize),
    Window(usize),
    Door(usize),
    Opening(usize),
    Seat(usize),
    SpawnPoint(usize),
    Prop(usize),
    Lamp(usize),
    /// The Power Switch is `(PowerSwitch, 0)`.
    Machine(MachineList, usize),
    /// A hand edit to the path-node graph, of any kind.
    NavEdit,
    /// A part placed for a mechanic.
    Mechanic,
    Asset(usize),
    /// Only a spot in the world.
    Spot,
}

/// Which of an asset's caps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cap {
    /// All the Map's assets together, in bytes.
    TotalBytes,
    /// A model's triangles.
    ModelTriangles,
    /// A texture's longer side, in pixels.
    TextureSide,
}

/// What is wrong.
#[derive(Debug, Clone, PartialEq)]
pub enum Check {
    // Errors.
    /// There is no first Zone, or it has no floor.
    NoStartZone,
    /// Fewer Seats than a Co-op Run has.
    TooFewSeats(usize),
    /// A Seat that isn't in the first Zone.
    SeatOutsideStart,
    /// A Zone nothing can get to from the first Zone, with every Door that can open open, or one
    /// there's no way back from.
    ZoneUnreachable,
    /// A path node a Zombie can't get from to the first Zone.
    StrandedNode,
    /// A window with no Riser, or one that stands on no floor.
    WindowWithoutRiser,
    /// A window whose Riser is in a Zone other than the one it lets into.
    RiserInAnotherZone,
    /// A window with something solid across it, or nowhere to stand inside it.
    WindowBlocked,
    /// Something outside the world bounds, or not a number.
    OutOfBounds,
    TooManyZones(usize),
    TooManyWindows(usize),
    /// A floor steeper than the movement step climbs.
    SteepFloor,
    /// A Wall with no length or height.
    BadWall,
    /// A window, Door or Opening on no Wall, off the end of its Wall, or over another.
    DoesNotFit,
    /// A window or Door without the Zones it needs on its faces, or an Opening with no Zone on
    /// either face or no floor to come to beyond it.
    NoZonesBeside,
    /// A wall mount on no Wall, or on a face with no Zone.
    BadMount,
    GeneratorsAndPowerSwitch,
    /// A Teleporter Pad whose pair isn't two Pads.
    UnpairedTeleporter,
    /// A second Teleporter: a Map has at most one pair.
    ExtraTeleporterPair,
    /// A Spawn Point that isn't in the Zone it names.
    SpawnPointOutsideZone,
    /// Too much ground to make a path-node graph over.
    TooBigForPaths,
    /// An asset, or all of them together (at [`Place::Map`]), over a cap.
    AssetOverCap { what: Cap, size: u64, cap: u64 },
    /// An asset that is missing or can't be read as what it says it is.
    BadAsset(String),
    /// A Player's own or a received Map claiming to be one of ours.
    ClaimsShippedCreator,

    // Warnings.
    /// An Opening from a Zone to a floor outside every Zone, such as a stair's bay.
    OpeningOutOfZones,
    ZoneWithoutLamps,
    /// Something to buy or use that can't be got to.
    UnreachableBuyable,
    PerkMachineTwice(String),
    /// A Door no Zombie can walk through, even open.
    BlockedDoor,
    /// A solid Prop that doesn't say how big it is, so Zombies may plan through it.
    UnsizedProp,
    /// A hand-added path edge no Zombie could walk. It is kept as drawn.
    BlockedEdit,
    /// The Map isn't centred on the world origin along x (ADR 0009): where its middle is.
    OffCentre(f32),
    OverTriangleBudget { triangles: u64, budget: u64 },
    OverPropBudget { props: usize, budget: usize },
    TooManyShadowedLamps { lamps: usize, cap: usize },
    /// Too many lamps seen from one spot.
    TooManyLampsInSight { lamps: usize, budget: usize },
    /// So many lamps that how many are seen from one spot isn't counted.
    OverLampBudget { lamps: usize, budget: usize },
}

impl Check {
    pub fn severity(&self) -> Severity {
        use Check::*;
        match self {
            NoStartZone | TooFewSeats(_) | SeatOutsideStart | ZoneUnreachable | StrandedNode | WindowWithoutRiser | RiserInAnotherZone
            | WindowBlocked | OutOfBounds | TooManyZones(_) | TooManyWindows(_) | SteepFloor | BadWall | DoesNotFit | NoZonesBeside
            | BadMount | GeneratorsAndPowerSwitch | UnpairedTeleporter | ExtraTeleporterPair | SpawnPointOutsideZone | TooBigForPaths
            | AssetOverCap { .. } | BadAsset(_) | ClaimsShippedCreator => Severity::Error,
            OpeningOutOfZones | ZoneWithoutLamps | UnreachableBuyable | PerkMachineTwice(_) | BlockedDoor | UnsizedProp | BlockedEdit | OffCentre(_)
            | OverTriangleBudget { .. } | OverPropBudget { .. } | TooManyShadowedLamps { .. } | TooManyLampsInSight { .. }
            | OverLampBudget { .. } => Severity::Warning,
        }
    }
}

impl fmt::Display for Check {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use Check::*;
        match self {
            NoStartZone => write!(f, "there is no first Zone with a floor"),
            TooFewSeats(seats) => write!(f, "the Map has {seats} Seats and needs {ROOM_SEATS}"),
            SeatOutsideStart => write!(f, "the Seat isn't in the first Zone"),
            ZoneUnreachable => write!(f, "the Zone can't be got to from the first Zone and back"),
            StrandedNode => write!(f, "a Zombie here has no way to the first Zone"),
            WindowWithoutRiser => write!(f, "the window has no Riser standing on a floor"),
            RiserInAnotherZone => write!(f, "the window's Riser is in another Zone"),
            WindowBlocked => write!(f, "the window is blocked"),
            OutOfBounds => write!(f, "outside the world bounds"),
            TooManyZones(zones) => write!(f, "{zones} Zones, over the limit of {MAP_MOST_ZONES}"),
            TooManyWindows(windows) => write!(f, "{windows} windows, over the limit of {}", BarrierId::COUNT),
            SteepFloor => write!(f, "a floor is too steep to walk"),
            BadWall => write!(f, "the Wall has no length or no height"),
            DoesNotFit => write!(f, "it doesn't fit on its Wall"),
            NoZonesBeside => write!(f, "the Zones either side of it don't suit it"),
            BadMount => write!(f, "it isn't on a Wall's face with a Zone"),
            GeneratorsAndPowerSwitch => write!(f, "a Map with Generators can't have a Power Switch"),
            UnpairedTeleporter => write!(f, "the Teleporter Pad has no pair"),
            ExtraTeleporterPair => write!(f, "a Map has at most one pair of Teleporter Pads"),
            SpawnPointOutsideZone => write!(f, "the Spawn Point isn't in its Zone"),
            TooBigForPaths => write!(f, "the Map covers too much ground for path nodes"),
            AssetOverCap { what: Cap::TotalBytes, size, cap } => write!(f, "the assets are {size} bytes, over the cap of {cap}"),
            AssetOverCap { what: Cap::ModelTriangles, size, cap } => write!(f, "the model has {size} triangles, over the cap of {cap}"),
            AssetOverCap { what: Cap::TextureSide, size, cap } => write!(f, "a texture is {size} pixels across, over the cap of {cap}"),
            BadAsset(why) => write!(f, "{why}"),
            ClaimsShippedCreator => write!(f, "only the game's own Maps are made by {SHIPPED_CREATOR}"),
            OpeningOutOfZones => write!(f, "the Opening leads outside every Zone"),
            ZoneWithoutLamps => write!(f, "the Zone has no lamps"),
            UnreachableBuyable => write!(f, "no Player can get to it"),
            PerkMachineTwice(perk) => write!(f, "a second {perk} machine"),
            BlockedDoor => write!(f, "no Zombie can walk through the Door"),
            UnsizedProp => write!(f, "the solid Prop doesn't say how big it is"),
            BlockedEdit => write!(f, "no Zombie could walk the hand-added path edge"),
            OffCentre(x) => write!(f, "the Map's middle is at x = {x:.1}, not centred on the world origin"),
            OverTriangleBudget { triangles, budget } => write!(f, "{triangles} triangles, over the budget of {budget}"),
            OverPropBudget { props, budget } => write!(f, "{props} Props, over the budget of {budget}"),
            TooManyShadowedLamps { lamps, cap } => write!(f, "{lamps} shadowed lamps in the Zone, and only {cap} cast shadows at once"),
            TooManyLampsInSight { lamps, budget } => write!(f, "{lamps} lamps seen from one spot, over the budget of {budget}"),
            OverLampBudget { lamps, budget } => write!(f, "{lamps} lamps, over the budget of {budget}"),
        }
    }
}

/// One thing wrong with a Map, and where.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub check: Check,
    pub place: Place,
    /// A spot in the world to look at, where there is one.
    pub at: Option<Vec3>,
}

impl Finding {
    pub fn severity(&self) -> Severity {
        self.check.severity()
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.place)?;
        if let Some(at) = self.at {
            write!(f, " at ({:.1}, {:.1}, {:.1})", at.x, at.y, at.z)?;
        }
        write!(f, ": {}", self.check)
    }
}

/// What validating a Map found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    pub findings: Vec<Finding>,
}

impl Report {
    pub fn errors(&self) -> impl Iterator<Item = &Finding> {
        self.findings.iter().filter(|finding| finding.severity() == Severity::Error)
    }

    pub fn warnings(&self) -> impl Iterator<Item = &Finding> {
        self.findings.iter().filter(|finding| finding.severity() == Severity::Warning)
    }

    /// Whether the Map can be played and shared.
    pub fn playable(&self) -> bool {
        self.errors().next().is_none()
    }

    pub(super) fn add(&mut self, check: Check, place: Place, at: Option<Vec3>) {
        self.findings.push(Finding { check, place, at });
    }
}
