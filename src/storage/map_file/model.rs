//! The `map.ron` model: everything about a Map, as data (ADR 0011).
//!
//! Every section is `#[serde(default)]`, so a file that leaves a section out has it empty, and a
//! later ticket that fills a section adds fields with defaults without a `format` bump. A change
//! that can't be read that way (a field renamed, removed or re-meant) bumps [`FORMAT`] and adds a
//! migration step (see `load::migrate`).
//!
//! Positions are `[x, z]` on the ground plane and heights are `y`, in the Map's own units, with the
//! Map built at the world origin (ADR 0009). Zones, windows and Barriers are numbered by their place
//! in their list: the game numbers them in file order (ADR 0011), so list order is meaningful.
//! Names of things in the game's own catalogue (a Perk, a material, a Prop) are strings the later
//! tickets resolve; this ticket only carries them.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub use super::mechanisms::{CanalSpec, GatedEdge, LeverSpec, NavGate};

/// The `format` this build writes and reads without migrating.
pub const FORMAT: u32 = 1;

/// A position on the ground plane.
pub type Xz = [f32; 2];
/// A position in the world.
pub type Xyz = [f32; 3];

/// A Map File's `map.ron`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct MapFile {
    /// Which `format` of `map.ron` this is. Read first, before anything else is trusted.
    pub format: u32,
    /// Made once when the Map is created; a Fork keeps it.
    pub id: Uuid,
    /// The Player's Name when the Map was made (or Forked), written here and never read from
    /// Settings again.
    pub creator: String,
    /// The Maps this one came from, oldest first, so every earlier creator stays credited.
    #[serde(default)]
    pub lineage: Vec<LineageEntry>,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// The hash of a PNG in `assets`, shown on the Map's card. `None` for no picture.
    #[serde(default)]
    pub thumbnail: Option<String>,
    /// The Map's own models, textures and sounds, each named by content hash.
    #[serde(default)]
    pub assets: Vec<AssetRef>,
    /// How each Material Set of the Map's own textures is tiled and sounds underfoot. A set with
    /// no entry here is tiled at 2 m and steps as Concrete.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub material_sets: Vec<MaterialSetDef>,

    /// The Zones, in the order the game numbers them. The first is where the Run starts.
    #[serde(default)]
    pub zones: Vec<Zone>,
    /// Floors outside every Zone: the ground where Zombies gather outside the windows, and wells
    /// that stand in bays outside every Zone. Solid, but never part of a Zone.
    #[serde(default)]
    pub ground: Vec<Ground>,
    #[serde(default)]
    pub walls: Vec<Wall>,
    /// Solid boxes laid by hand: decks, parapets, posts, a roof. Their tops can be walked.
    #[serde(default)]
    pub blocks: Vec<Block>,
    /// Unseen boxes that stop Players only, as a window's opening does: Zombies, bullets and
    /// path-node generation take no notice of them.
    #[serde(default)]
    pub player_walls: Vec<PlayerWall>,
    #[serde(default)]
    pub windows: Vec<Window>,
    #[serde(default)]
    pub doors: Vec<Door>,
    #[serde(default)]
    pub openings: Vec<Opening>,
    #[serde(default)]
    pub spawn_points: Vec<SpawnPoint>,
    /// Where each Player's Seat is.
    #[serde(default)]
    pub seats: Vec<Placement>,
    #[serde(default)]
    pub props: Vec<Prop>,
    #[serde(default)]
    pub lamps: Vec<Lamp>,
    /// Where each system's machines stand.
    #[serde(default)]
    pub machines: Machines,
    /// Hand edits to the generated path-node graph, reapplied after every regeneration.
    #[serde(default)]
    pub nav: NavEdits,
    #[serde(default)]
    pub look: Look,
    #[serde(default)]
    pub ambient: Ambient,
    /// Which built-in mechanics the Map uses, with their numbers and placed parts.
    #[serde(default)]
    pub mechanics: Mechanics,
    /// The corners `[x, z]` of the part of the world the Map takes up: everything playable is
    /// inside it, and past its edge is Out of Bounds. `None` works it out from the floors.
    #[serde(default)]
    pub plan: Option<(Xz, Xz)>,
}

impl MapFile {
    /// A new empty Map: no Zones yet (so it doesn't validate for play), saved as it stands.
    pub fn new(id: Uuid, creator: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            format: FORMAT,
            id,
            creator: creator.into(),
            lineage: Vec::new(),
            name: name.into(),
            description: String::new(),
            thumbnail: None,
            assets: Vec::new(),
            material_sets: Vec::new(),
            zones: Vec::new(),
            ground: Vec::new(),
            walls: Vec::new(),
            windows: Vec::new(),
            doors: Vec::new(),
            openings: Vec::new(),
            spawn_points: Vec::new(),
            seats: Vec::new(),
            props: Vec::new(),
            lamps: Vec::new(),
            machines: Machines::default(),
            nav: NavEdits::default(),
            look: Look::default(),
            ambient: Ambient::default(),
            mechanics: Mechanics::default(),
            blocks: Vec::new(),
            player_walls: Vec::new(),
            plan: None,
        }
    }
}

/// One Map a Fork came from.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct LineageEntry {
    pub id: Uuid,
    pub creator: String,
    pub name: String,
}

/// The tile size and footstep family of one Material Set of custom textures.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct MaterialSetDef {
    /// The set as a Zone names it: its texture hashes, joined with `+`.
    pub name: String,
    /// How many metres one repeat of the texture covers. `None` is 2.
    #[serde(default)]
    pub tile: Option<f32>,
    /// What it sounds like underfoot: `wood`, `tile`, `brick`, `concrete`, `metal`, `cobble` or
    /// `dirt`. `None` is `concrete`.
    #[serde(default)]
    pub footsteps: Option<String>,
}

/// What kind of file a custom asset is. The one kind of code is a Map Script, which only the Host
/// runs, in a sandbox (ADR 0013).
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetKind {
    Model,
    Texture,
    Sound,
    /// A Map Script: Lua source, run in the order `assets` lists it (see `maps::script`).
    Script,
}

impl AssetKind {
    /// The file extensions each kind may have: glTF/GLB, PNG/KTX2, OGG, Lua.
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            AssetKind::Model => &["gltf", "glb"],
            AssetKind::Texture => &["png", "ktx2"],
            AssetKind::Sound => &["ogg"],
            AssetKind::Script => &["lua"],
        }
    }
}

/// A custom asset, stored at `assets/<hash>.<ext>` in the Map File. There is no free-form file
/// name: the name is made from the content hash and an allowed extension, so no name can point
/// outside `assets/`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct AssetRef {
    /// The SHA-256 of the file's bytes, 64 lowercase hex digits.
    pub hash: String,
    pub kind: AssetKind,
    /// `gltf`, `glb`, `png`, `ktx2`, `ogg` or `lua`, matching the kind.
    pub ext: String,
}

impl AssetRef {
    /// The file's name inside `assets/`.
    pub fn file_name(&self) -> String {
        format!("{}.{}", self.hash, self.ext)
    }
}

/// A mesh of triangles with shared vertices laid out on the ground plane, each vertex with its own
/// height. Zones, Infills, Raised Floors, Sunken areas, Pools and ramps are all Footprints.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Footprint {
    /// `[x, z, y]`: where on the ground plane and how high.
    #[serde(default)]
    pub vertices: Vec<Xyz>,
    /// Three indices into `vertices` each.
    #[serde(default)]
    pub triangles: Vec<[u32; 3]>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Zone {
    /// How the Zone reads in the editor and on the Map's own screens.
    pub name: String,
    /// The Zone's floor, less any Sunken areas cut in it. With `sunken`, the Zone's outline.
    #[serde(default)]
    pub floor: Footprint,
    /// Sunken areas: floors lower than the Zone's, in the holes its `floor` leaves. They are part
    /// of the Zone, whose volume reaches down to them.
    #[serde(default)]
    pub sunken: Vec<Footprint>,
    /// Stairwells and other holes in the floor that are still part of the Zone: its volume covers
    /// them from these heights up, and nothing is built.
    #[serde(default)]
    pub wells: Vec<Footprint>,
    /// Raised Floors standing on the floor, the vertex heights their tops.
    #[serde(default)]
    pub raised: Vec<Footprint>,
    /// Ramps and flights of steps between floors.
    #[serde(default)]
    pub ramps: Vec<Ramp>,
    /// Infills: solid from the vertex heights up to the Zone's ceiling.
    #[serde(default)]
    pub infills: Vec<Footprint>,
    /// Pools of water, the vertex heights their beds.
    #[serde(default)]
    pub pools: Vec<Pool>,
    /// The corners `[x, z]` of the Zone's box when that is larger than its floors cover: what they
    /// leave open in it are notches (a stair bay, the gap between catwalks). `None` for the box the
    /// floors make.
    #[serde(default)]
    pub bounds: Option<(Xz, Xz)>,
    /// The height its volume is pushed up to.
    #[serde(default)]
    pub top: f32,
    /// The height of its ceiling and of the tops of its Infills; `None` for `top`.
    #[serde(default)]
    pub ceiling: Option<f32>,
    /// An indoor Zone gets a ceiling from its Footprint.
    #[serde(default)]
    pub indoor: bool,
    /// The material set of its floor, a name in the catalogue or a custom asset's hash.
    #[serde(default)]
    pub material: Option<String>,
    /// Its paints, walls and the rest of how it is dressed.
    #[serde(default)]
    pub dressing: Option<ZoneDressing>,
}

/// An sRGB colour.
pub type Rgb = [f32; 3];

/// The flat colours of a floor, its walls and the trim along their foot and top, and the tint of
/// its lamps.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Paint {
    pub floor: Rgb,
    pub wall: Rgb,
    pub trim: Rgb,
    pub light: Rgb,
}

/// How a Zone is dressed, beyond its floor's material.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct ZoneDressing {
    pub paint: Paint,
    /// The material its walls wear, a name in the catalogue.
    #[serde(default)]
    pub wall_material: Option<String>,
    /// The family of decals its walls or floor wear, by name.
    #[serde(default)]
    pub decals: Option<String>,
    /// The Prop kinds it dresses its own way, each with the names of their variants: a model in
    /// the catalogue, or a material for a textured box.
    #[serde(default)]
    pub props: Vec<(String, Vec<String>)>,
    /// The paint of each of its Raised Floors, in their order, until their material has loaded.
    #[serde(default)]
    pub raised: Vec<Rgb>,
    /// Its Blazes burn under a grating (a Fuel Line's, under a platform's floor).
    #[serde(default)]
    pub grated_fires: bool,
    /// Which of its Sunken areas (by index) have a stone coping round their rim.
    #[serde(default)]
    pub rims: Vec<u32>,
    /// Its lamps keep a bulb, whatever the Map's `lamp_style` says of the rest.
    #[serde(default)]
    pub bulb_lamps: bool,
    /// Its lamps never give the flicker's bursts.
    #[serde(default)]
    pub steady_lamps: bool,
    /// Its windows are culvert grates, with iron bars behind their boards (needs the Map's
    /// `iron_windows`).
    #[serde(default)]
    pub grated_windows: bool,
    /// The material its Raised Floors are made of, a name in the catalogue, if not the Zone
    /// floor's own.
    #[serde(default)]
    pub raised_material: Option<String>,
    /// How far under its ceiling its pendants' globes hang, if lower than just under it.
    #[serde(default)]
    pub pendant_drop: Option<f32>,
    /// Which of the Map's `ground` floors (by index) are Sunken areas of this Zone whose bed
    /// stands outside its volume: a canal's bed, a stairwell's. They are the Zone's in what the
    /// Map keeps of them, and are built as its Sunken areas, not as ground.
    #[serde(default)]
    pub beds: Vec<u32>,
}

/// A solid box laid by hand.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Block {
    /// Its middle.
    pub at: Xyz,
    /// Its width (x), height and depth (z).
    pub size: Xyz,
    /// What it is painted until its material has loaded.
    #[serde(default)]
    pub paint: Rgb,
    #[serde(default)]
    pub material: Option<String>,
}

/// An unseen box that stops Players only.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct PlayerWall {
    /// Its middle.
    pub at: Xyz,
    /// Its width (x), height and depth (z).
    pub size: Xyz,
}

impl Zone {
    /// Every Footprint the Zone has.
    pub fn footprints(&self) -> impl Iterator<Item = &Footprint> {
        std::iter::once(&self.floor)
            .chain(&self.sunken)
            .chain(&self.wells)
            .chain(&self.raised)
            .chain(self.ramps.iter().map(|ramp| &ramp.footprint))
            .chain(&self.infills)
            .chain(self.pools.iter().map(|pool| &pool.footprint))
    }
}

/// A sloped floor between two others, solid and smooth to walk.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Ramp {
    pub footprint: Footprint,
    /// Drawn as steps rather than a plain ramp.
    #[serde(default)]
    pub steps: bool,
    #[serde(default)]
    pub material: Option<String>,
    /// What it is painted until its material has loaded.
    #[serde(default)]
    pub paint: Option<Rgb>,
}

/// Still water over a bed.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Pool {
    pub footprint: Footprint,
    /// The height of its surface, or with a `canal` its height at Low Tide.
    #[serde(default)]
    pub surface: f32,
    /// Which of the Tide's `canals` its surface follows; `None` for still water at `surface`.
    #[serde(default)]
    pub canal: Option<u8>,
}

/// A floor outside every Zone.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Ground {
    pub footprint: Footprint,
    #[serde(default)]
    pub material: Option<String>,
}

/// A hand-drawn straight segment with its own base height at each end.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Wall {
    pub from: Xz,
    pub to: Xz,
    /// The base height at each end.
    #[serde(default)]
    pub base: [f32; 2],
    #[serde(default)]
    pub height: f32,
    #[serde(default)]
    pub thickness: f32,
    #[serde(default)]
    pub material: Option<String>,
    #[serde(default)]
    pub look: Option<String>,
    /// Painted this way on both faces, in place of the paints of the Zones they look into; its
    /// `material`, if any, is then what both faces wear.
    #[serde(default)]
    pub paint: Option<Paint>,
}

/// Where along a Wall a window, Door, Opening or wall-mounted machine is placed.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct OnWall {
    /// Index into `walls`.
    pub wall: u32,
    /// Distance along the Wall from its `from` end.
    pub at: f32,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Window {
    pub on: OnWall,
    /// The Riser outside it, where its Zombies come up; `None` takes the default one. One with
    /// no floor to come up on fails validation.
    #[serde(default)]
    pub riser: Option<Footprint>,
    #[serde(default)]
    pub boards: u8,
    /// Which face of the Wall looks out, `true` for the back (see [`Mount::back`]). `None` works
    /// it out: the face with no Zone. Only a window with Zones on both faces, such as one in a
    /// partition across a Zone's corner, has to say.
    #[serde(default)]
    pub out_back: Option<bool>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Door {
    pub on: OnWall,
    /// What it costs to open, in Points.
    #[serde(default)]
    pub cost: u32,
    #[serde(default)]
    pub kind: DoorKind,
    /// The Zones (indices into `zones`) it joins. `None` works them out: the ones on its two
    /// faces. Only a Door onto stairs that stand outside every Zone has to say.
    #[serde(default)]
    pub joins: Option<(u8, u8)>,
    /// A gate: a Door that joins nothing itself, standing guard over the Zones in `joins`, which a
    /// Piece (a Range's Aisle, a Swing Bridge) joins once the gate is open. `joins` is then
    /// required.
    #[serde(default)]
    pub gate: bool,
}

/// What opens a Door.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DoorKind {
    /// Bought with Points.
    #[default]
    Bought,
    /// A Power Door, which opens when the Power comes on.
    Power,
    /// Opens once every Teleporter Pad is Linked.
    Linked,
}

/// An archway: a gap in a Wall with no Door.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Opening {
    pub on: OnWall,
    #[serde(default)]
    pub width: f32,
    /// `None` for a Door's height.
    #[serde(default)]
    pub height: Option<f32>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Placement {
    pub at: Xyz,
    /// Which way it faces, in radians about the vertical.
    #[serde(default)]
    pub yaw: f32,
}

/// Where Zombies come in.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct SpawnPoint {
    pub at: Placement,
    /// Index into `zones`.
    #[serde(default)]
    pub zone: u8,
    #[serde(default)]
    pub kind: SpawnKind,
}

/// What comes up at a Spawn Point. (A window's own Spawn Point comes with the window.)
#[derive(Serialize, Deserialize, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SpawnKind {
    /// In open ground: a Zombie climbs out of the dirt.
    #[default]
    Riser,
    /// On the bed under Shallow Water.
    Wading,
    /// Where a Hellhound arrives.
    Hellhound,
    /// Where a Special rises.
    Special,
    /// On the floor under a Vent.
    Vent,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Prop {
    /// A name in the Prop catalogue, or a custom model's hash.
    pub model: String,
    pub at: Placement,
    #[serde(default)]
    pub scale: f32,
    /// `box`, `hull` or none.
    #[serde(default)]
    pub collider: Option<String>,
    /// How big the box round its collider is before `scale`, standing on `at`, for what has to
    /// know without loading the model: path-node generation steers round it. For a catalogue Prop
    /// it is square to the world; for a custom model it is the model's own box, before `at.yaw`.
    #[serde(default)]
    pub size: Option<Xyz>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Lamp {
    pub at: Xyz,
    #[serde(default)]
    pub color: [f32; 3],
    #[serde(default)]
    pub intensity: f32,
    #[serde(default)]
    pub range: f32,
    #[serde(default)]
    pub shadows: bool,
    /// The Zone (index into `zones`) whose tint it takes, for one that hangs above its Zone's
    /// volume; `None` for the Zone it hangs in.
    #[serde(default)]
    pub zone: Option<u8>,
}

/// A placed machine or Buyable with its own settings.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Machine {
    pub at: Placement,
    /// Which one: the Perk of a Perk Machine, the weapon of an Equipment wall, and so on.
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub cost: u32,
    /// Its settings beyond that, as `key = value` text the owning system reads.
    #[serde(default)]
    pub settings: Vec<(String, String)>,
    /// For a Wall Weapon or an Equipment wall: where on a Wall it sits, in place of `at`.
    #[serde(default)]
    pub mount: Option<Mount>,
}

/// Where on a Wall's face something hangs.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Mount {
    pub on: OnWall,
    /// Which face: the one to the left walking from the Wall's `from` to its `to`, as seen from
    /// above with x east and z south, or with this the other.
    #[serde(default)]
    pub back: bool,
    /// How high above the Wall's base its centre is; `None` for the height of a chalk outline.
    #[serde(default)]
    pub height: Option<f32>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Machines {
    #[serde(default)]
    pub perk_machines: Vec<Machine>,
    #[serde(default)]
    pub pack_a_punch: Vec<Machine>,
    #[serde(default)]
    pub power_switch: Option<Machine>,
    #[serde(default)]
    pub box_locations: Vec<Machine>,
    #[serde(default)]
    pub wall_weapons: Vec<Machine>,
    #[serde(default)]
    pub equipment_walls: Vec<Machine>,
    #[serde(default)]
    pub traps: Vec<Machine>,
    /// Teleporters come in pairs: `settings` names the pair.
    #[serde(default)]
    pub teleporters: Vec<Machine>,
    #[serde(default)]
    pub ziplines: Vec<Machine>,
    #[serde(default)]
    pub jump_pads: Vec<Machine>,
    #[serde(default)]
    pub generators: Vec<Machine>,
    /// The Teleporter's Mainframe, and the spots a trip uses.
    #[serde(default)]
    pub mainframe: Option<Mainframe>,
}

/// The Teleporter's Mainframe and the spots that go with it.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Mainframe {
    /// Its middle on the floor, and the way it faces.
    pub at: Placement,
    /// Where a Player lands after a trip, in front of it.
    pub arrival: Xyz,
    /// The point a ring of Teleporter hounds lands round.
    pub hounds: Xyz,
    /// The floor of the holding space a trip waits in, outside the Map.
    pub holding: Xyz,
}

/// The path-node graph is generated; these are the hand edits to it.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct NavEdits {
    #[serde(default)]
    pub pinned_nodes: Vec<Xyz>,
    #[serde(default)]
    pub added_nodes: Vec<Xyz>,
    #[serde(default)]
    pub removed_nodes: Vec<Xyz>,
    #[serde(default)]
    pub added_edges: Vec<(Xyz, Xyz)>,
    #[serde(default)]
    pub removed_edges: Vec<(Xyz, Xyz)>,
    /// Edges that are walkable only while a Shifting Piece stands at a Rest: an Aisle's two ends.
    #[serde(default)]
    pub rest_edges: Vec<RestEdge>,
    /// Edges with a gate of their own, for what the generator can't see: a Swing Bridge's deck, a
    /// Ford, a drop that waits for a Door.
    #[serde(default)]
    pub gated_edges: Vec<GatedEdge>,
}

/// An edge between two spots that is open only while `piece` (its place in `mechanics.pieces`)
/// stands at `rest`.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct RestEdge {
    pub a: Xyz,
    pub b: Xyz,
    pub piece: u8,
    pub rest: u8,
}

/// How the Map looks: its sky, light and fog.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Look {
    #[serde(default)]
    pub sky: Option<String>,
    #[serde(default)]
    pub ambient_light: [f32; 3],
    #[serde(default)]
    pub fog_color: [f32; 3],
    #[serde(default)]
    pub fog_density: f32,
    /// A Look in the game's catalogue, by name; the fields above are for one made from scratch.
    #[serde(default)]
    pub preset: Option<String>,
    /// The way the sun's (or moon's) light falls.
    #[serde(default)]
    pub sun: Option<Xyz>,
    /// Whether indoor Zones are under ceilings, lit by spot lamps and light probes.
    #[serde(default)]
    pub roofed: bool,
    /// What the ground and the walls' faces outside every Zone wear.
    #[serde(default)]
    pub outside: Option<Outside>,
    /// What the lamps of a roofed Map look like: `tube` for fluorescent tubes; `None` for bulbs.
    #[serde(default)]
    pub lamp_style: Option<String>,
    /// Window frames are iron, painted dark, not weathered boards in the Zone's trim.
    #[serde(default)]
    pub iron_windows: bool,
    /// How a Door that is a gate looks: `grille` for a brass one; `None` for boards.
    #[serde(default)]
    pub gate_doors: Option<String>,
    /// Whether the indoor light probes reach down into the stairwells below their Zones' floors.
    #[serde(default)]
    pub probes_reach_stairwells: bool,
    /// A built-in skyline drawn past the Map's walls, by name: `flare_stack` for the Refinery's
    /// flare, its plume and the plant standing beyond the wall. `None` for none.
    #[serde(default)]
    pub skyline: Option<String>,
    /// The rects (min x, min z, max x, max z) of the fires that soot the walls round them.
    #[serde(default)]
    pub soot: Vec<[f32; 4]>,
    /// The Props the Map dresses by hand, so only their colliders are built from them.
    #[serde(default)]
    pub structures: Vec<Structure>,
    /// Pipes lying over the Map, drawn alone (no collider).
    #[serde(default)]
    pub pipe_runs: Vec<PipeRun>,
    /// Its trees are dead: bare branches, no crown.
    #[serde(default)]
    pub bare_trees: bool,
    /// Where the walls and roofs of the indoor Zones on the ground floor stop, if not at a storey.
    #[serde(default)]
    pub ground_roof: Option<f32>,
    /// What dresses a Prop without being one: the first rule that fits a Prop lays its parts on it.
    #[serde(default)]
    pub garnish: Vec<GarnishRule>,
    /// Daylight let in through lanterns and gratings: glowing panels, cool spots, additive shafts
    /// and drifting dust motes. Drawn only.
    #[serde(default)]
    pub daylight: Option<Daylight>,
    /// Light probes beside the indoor Zones' own.
    #[serde(default)]
    pub probes: Vec<ProbeDef>,
    /// Every Piece that slides along a rail gets its iron rail in the floor and its brass letter
    /// on both faces of the wall over its open Aisle.
    #[serde(default)]
    pub rail_lettering: bool,
    /// Rects (min x, min z, max x, max z): every Infill inside one wears an iron lattice on its
    /// faces that stand free of its Zone's walls.
    #[serde(default)]
    pub lattices: Vec<[f32; 4]>,
    /// A darker band of wall at the water line.
    #[serde(default)]
    pub tide_mark: Option<TideMark>,
    /// How many loose pages float on the first Pool, off its keep-out.
    #[serde(default)]
    pub floating_pages: u32,
    /// Water that spills out of the first Pool's doorways onto the dry floor beyond. Only drawn.
    #[serde(default)]
    pub flood_spill: Option<FloodSpill>,
    /// Boxes and drums drawn past or over the walls (a hill, a chimney, a lamp housing). Only drawn:
    /// none has a collider.
    #[serde(default)]
    pub shapes: Vec<DrawnShape>,
    /// Emergency bulkheads: small glowing boxes on a wall's face that turn red while the Zone's
    /// Wing is Sealed.
    #[serde(default)]
    pub bulkheads: Vec<Bulkhead>,
}

/// A box or drum drawn, not solid: `size` across before `turn`, centred on `at`.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct DrawnShape {
    #[serde(default)]
    pub kind: ShapeKind,
    pub size: Xyz,
    pub at: Xyz,
    /// Radians about the x, y and z axes, applied about z first, then x, then y.
    #[serde(default)]
    pub turn: Xyz,
    pub paint: ShapePaint,
    /// A material it wears once loaded (a box only).
    #[serde(default)]
    pub material: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ShapeKind {
    #[default]
    Cuboid,
    /// An upright cylinder `size.x` across and `size.y` tall.
    Drum,
}

/// What a drawn shape is painted: a colour, or one of a Zone's paints.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
pub enum ShapePaint {
    Rgb(Xyz),
    Floor(u8),
    Wall(u8),
    Trim(u8),
}

impl Default for ShapePaint {
    fn default() -> Self {
        Self::Rgb([0.5; 3])
    }
}

/// An emergency bulkhead in `zone`: the centre of its box on a wall's face, and whether that wall
/// runs along z.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Bulkhead {
    pub zone: u8,
    pub at: Xyz,
    #[serde(default)]
    pub along_z: bool,
}

/// A rule of `look.garnish`: it fits a Prop of `kind` in one of `zones` (any Zone if none is
/// named), no wider than `narrower_than` if that is given.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct GarnishRule {
    #[serde(default)]
    pub zones: Vec<u8>,
    /// A Prop's name in the catalogue (`Table`, `Pillar`, `Crate`, `Case`...).
    pub kind: String,
    #[serde(default)]
    pub narrower_than: Option<f32>,
    pub parts: Vec<GarnishPart>,
}

/// What a Garnish rule lays: its place is the Prop's foot (or, `on_top`, the middle of its top),
/// moved by `size * frac + abs`.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct GarnishPart {
    pub item: GarnishItem,
    #[serde(default)]
    pub frac: Xyz,
    #[serde(default)]
    pub abs: Xyz,
    #[serde(default)]
    pub on_top: bool,
    /// The Prop's quarter turns turn the offset and are added to `yaw`.
    #[serde(default)]
    pub turned: bool,
    /// How it is turned about Y, in radians.
    #[serde(default)]
    pub yaw: f32,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub enum GarnishItem {
    /// A unit model, by its path under `assets/models` or `assets/props` (a glTF).
    Model(String),
    /// A warm pool of light on a table top.
    Pool,
    /// A candle cluster and its three flames.
    #[default]
    Candles,
}

/// Daylight: cool pale light through `lanterns` in the ceiling and `gratings` in the walls.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Daylight {
    pub color: [f32; 3],
    #[serde(default)]
    pub lanterns: Vec<Lantern>,
    #[serde(default)]
    pub gratings: Vec<Grating>,
    /// How many dust motes drift in each shaft.
    #[serde(default)]
    pub motes: u32,
}

/// A square glazing in the ceiling, its middle at `at` and `size` wide, with a spot and a
/// shaft under it.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Lantern {
    pub at: Xyz,
    pub size: f32,
}

/// A grating in a wall: where its spot hangs (in front of its window's middle), and the unit
/// direction `[x, z]` the light falls into the room.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Grating {
    pub at: Xyz,
    pub into: Xz,
}

/// A light probe over a box, by its low and high corners, as bright as a Zone's own times
/// `strength`, in `zone` (or everywhere for `None`).
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct ProbeDef {
    pub lo: Xyz,
    pub hi: Xyz,
    pub color: [f32; 3],
    pub strength: f32,
    #[serde(default)]
    pub zone: Option<u8>,
}

/// The tide mark's look: its band's height range, the tint of the wall material it is cut from
/// and the boxes of it.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct TideMark {
    /// The Zone whose wall paint (darkened by `tint`) the band wears.
    pub zone: u8,
    pub low: f32,
    pub high: f32,
    pub thickness: f32,
    pub tint: f32,
    pub bands: Vec<TideBand>,
}

/// One band of it: a thin box standing on `from` to `to` (one of the two axes the same), from
/// `low` to `high` unless it says its own top.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct TideBand {
    pub from: Xz,
    pub to: Xz,
    #[serde(default)]
    pub high: Option<f32>,
}

/// Water drawn past a Pool's edge where it would flow on: through a doorway, or down a stair. Only
/// drawn (no collider, and `water_at` doesn't see it), so how a Player or Zombie walks is unchanged.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct FloodSpill {
    /// The Zone of the Pool whose surface it carries on.
    pub zone: u8,
    pub patches: Vec<SpillPatch>,
}

/// One sheet of spill, a rectangle on the ground plane. Level at the Pool's surface, or with a
/// `fall` it runs down from the surface at the side away from `fall` to `floor` at the far side.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct SpillPatch {
    pub min: Xz,
    pub max: Xz,
    /// A unit direction along an axis, which way the sheet slopes down; `None` for level.
    #[serde(default)]
    pub fall: Option<Xz>,
    /// The height of the floor the sheet settles on (used with a `fall`).
    #[serde(default)]
    pub floor: f32,
}

/// A place the ceiling drips: a ripple spreads from `at` and a drip sounds there.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Drip {
    pub zone: u8,
    pub at: Xyz,
}

/// A Prop the Map dresses by hand: the Prop standing at `at` is drawn as the built-in structure
/// `kind` (`tank`, `column`, `drum`, `flare_base`, `heater`, `heater_stack`, `weighbridge`,
/// `booth`, `sleeper`, `bent_post` or `stilt`) over its collider.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Structure {
    pub kind: String,
    pub at: Xyz,
}

/// A cylinder lying along z (or x), `across` wide and `long`, its middle at `at`.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct PipeRun {
    pub at: Xyz,
    pub across: f32,
    pub long: f32,
    #[serde(default)]
    pub along_z: bool,
}

/// The materials of the outside, by name.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Outside {
    pub floor: String,
    pub wall: String,
}

/// The Map's ambient sound slots: a name in the sound catalogue or a custom sound's hash.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Ambient {
    #[serde(default)]
    pub bed: Option<String>,
    #[serde(default)]
    pub stings: Vec<String>,
    /// The Map's soundscape, one line for each sound (see `maps::map::file::ambience`): a flat
    /// loop and where it plays (`bed RoomTone Indoors`), or a source in some Zones
    /// (`boilers 6`, `squeaks 2 3 8`).
    #[serde(default)]
    pub scape: Vec<String>,
    /// Where water drips from the ceiling.
    #[serde(default)]
    pub drips: Vec<Drip>,
}

/// One built-in mechanic: whether it's on, its numbers and its placed parts.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Mechanic {
    #[serde(default)]
    pub numbers: Vec<(String, f32)>,
    #[serde(default)]
    pub parts: Vec<Placement>,
    /// The names of what it groups, such as the Quarantine's Wings.
    #[serde(default)]
    pub names: Vec<String>,
    /// The Tide's Canals, in order.
    #[serde(default)]
    pub canals: Vec<CanalSpec>,
}

/// Each is `None` when the Map doesn't use that mechanic.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Mechanics {
    #[serde(default)]
    pub darkness: Option<Mechanic>,
    #[serde(default)]
    pub tide: Option<Mechanic>,
    #[serde(default)]
    pub shifting: Option<Mechanic>,
    #[serde(default)]
    pub sections: Option<Mechanic>,
    #[serde(default)]
    pub sapper: Option<Mechanic>,
    #[serde(default)]
    pub quarantine: Option<Mechanic>,
    #[serde(default)]
    pub surge: Option<Mechanic>,
    /// The Pieces `shifting` turns or slides, in the order the game numbers them.
    #[serde(default)]
    pub pieces: Vec<Piece>,
    /// Fire: the Fuel Lines, each a group of Blazes that light and go out together and the Valves
    /// that Shut them (see `maps::map::file::fire`).
    #[serde(default)]
    pub fuel_lines: Vec<FuelLine>,
    /// Floodlights on masts, which come on with the Power.
    #[serde(default)]
    pub floods: Vec<Flood>,
}

/// A Shifting Piece: solid Leaves that slide along a rail between Rests, rolled by Wheels.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Piece {
    /// The Zone it is in (index into `zones`).
    #[serde(default)]
    pub zone: u8,
    #[serde(default)]
    pub leaves: Vec<Leaf>,
    /// Where it can stand still, each a place for every Leaf and the Zones it then joins.
    #[serde(default)]
    pub rests: Vec<Rest>,
    /// The Rest a Run starts at.
    #[serde(default)]
    pub start: u8,
    /// What rolls it: a Player turns a Wheel to bring the Piece to the Wheel's Rest.
    #[serde(default)]
    pub wheels: Vec<Wheel>,
    /// The two Zones whose gate Door must be open for the Piece to join them.
    #[serde(default)]
    pub door: Option<(u8, u8)>,
    /// Levers, each of which steps the Piece to its next Rest.
    #[serde(default)]
    pub levers: Vec<LeverSpec>,
    /// The Rest it stands at in each phase of the Tide (Low, Rising, High, Falling), if the Tide
    /// drives it.
    #[serde(default)]
    pub tide: Option<[u8; 4]>,
}

/// One solid box of a Piece, sliding along a rail.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Leaf {
    /// Where it is at pose 0: the rail's datum.
    pub hinge: Xyz,
    /// The box's full size.
    pub size: Xyz,
    /// The box's centre from the hinge, at pose 0.
    pub offset: Xyz,
    /// The unit direction `[x, z]` of its rail.
    pub rail: Xz,
    /// It turns about its hinge (a Rest's `at` is its yaw) instead of sliding along `rail`.
    #[serde(default)]
    pub hinged: bool,
}

impl Piece {
    /// The box (centre and size) each Leaf sweeps in rolling between the furthest Rests: where it
    /// is solid at some Rest or other.
    pub fn sweeps(&self) -> Vec<([f32; 3], [f32; 3])> {
        self.leaves
            .iter()
            .enumerate()
            .filter(|(_, leaf)| !leaf.hinged)
            .filter_map(|(n, leaf)| {
                let poses = self.rests.iter().filter_map(|rest| rest.at.get(n).copied());
                let (lo, hi) = poses.fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), pose| (lo.min(pose), hi.max(pose)));
                (lo <= hi).then(|| {
                    let middle = (lo + hi) / 2.0;
                    let at: [f32; 3] = std::array::from_fn(|i| leaf.hinge[i] + leaf.offset[i]);
                    let centre = [at[0] + leaf.rail[0] * middle, at[1], at[2] + leaf.rail[1] * middle];
                    let size = [leaf.size[0] + leaf.rail[0].abs() * (hi - lo), leaf.size[1], leaf.size[2] + leaf.rail[1].abs() * (hi - lo)];
                    (centre, size)
                })
            })
            .collect()
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Rest {
    /// How far along its rail each Leaf is from its hinge.
    #[serde(default)]
    pub at: Vec<f32>,
    /// The Zones (indices into `zones`) the Piece joins at this Rest.
    #[serde(default)]
    pub joins: Vec<(u8, u8)>,
}

/// A Wheel at a mouth of an Aisle.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Wheel {
    pub zone: u8,
    pub at: Xyz,
    /// Which way it faces `[x, z]`.
    pub facing: Xz,
    /// The Rest it rolls the Piece to.
    pub rest: u8,
}

/// A Fuel Line: Blazes that are Lit and Shut together, and the Valves that do it.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct FuelLine {
    pub name: String,
    #[serde(default)]
    pub blazes: Vec<Blaze>,
    #[serde(default)]
    pub valves: Vec<Valve>,
}

/// A patch of fire: a level rectangle on a floor of a Zone.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Blaze {
    /// The Zone (index into `zones`) it burns in.
    pub zone: u8,
    pub min: Xz,
    pub max: Xz,
    /// The height of the floor it burns on.
    pub floor: f32,
}

/// Where a Valve stands, and the way its face looks.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Valve {
    pub zone: u8,
    pub at: Placement,
}

/// A floodlight on a mast in a Zone, and the spot it is aimed at.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Flood {
    pub zone: u8,
    pub at: Xyz,
    pub aim: Xyz,
}
