//! Playing a Map File (ADR 0011): a loaded, validated `map.ron` resolved into the `Layout` the rest
//! of the game reads, with the walls, ground and blocks it is built from.
//!
//! Everything a Run needs comes from the file: the Zones and what is in them, the windows, Doors
//! and Openings cut in the Walls (built through the same `Builder` as every Map, so its Barriers
//! and Doors are the synced ones), the Spawn Points, Props, lamps, machines and Buyables, and the
//! path-node graph generated from its geometry. Every machine in a Co-op Run resolves the same
//! file, so Zones, windows and path nodes are numbered alike.
//!
//! What the game can't play yet is refused with its reason, never skipped: floors that aren't
//! boxes, Walls that slant, climb or are off the usual thickness, the Tide
//! and the Quarantine and a window's own Riser. The later ports and the editor add them.
//!
//! A Map's custom assets (`maps::custom_assets`) are played from here: a custom model is a Prop
//! of the Layout's `custom` with the collider its Map File chose, a texture is a Material Set a
//! Zone wears, and a sound fills an ambient slot.

pub(crate) mod contested;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use bevy::prelude::*;

use crate::economy::perk::Perk;
use crate::enemies::nav::Gate;
use crate::maps::geometry::paths::PathGraph;
use crate::storage::map_file::model::AssetKind;
use crate::maps::custom_assets::{self, Choice, CustomAssets, CustomProp, CustomSound, ModelShape};
use crate::maps::geometry::Geometry;
use crate::maps::teleporter::TeleporterPlacement;
use crate::maps::trap::TrapSpot;
use crate::maps::zone::{ZoneDef, ZoneId};
use crate::storage::map_file::MapHash;
use crate::storage::map_file::load::{self, LoadedMap, MapSource};
use crate::storage::map_file::model::{
    AssetRef, DoorKind, Footprint, Machine, MapFile, Paint, Prop as FileProp, SpawnKind as FileSpawn, Xyz, Zone,
};
use crate::tuning::*;
use crate::weapons::arsenal::WeaponId;
use crate::weapons::equipment::{EquipmentSpot, EquipmentWall};

mod ambience;
mod chalk;
mod dressing;
mod pieces;
mod pools;
mod tide;
pub(crate) mod ziplines;

use super::build::{Builder, Gap};
mod fire;
mod jump_pads;
mod lighting;
mod notches;
mod quarantine;
pub(crate) mod refinery;
mod scenery;
pub(crate) mod shapes;
pub mod sky;
mod sources;
pub(crate) mod variants;
mod wells;

use super::textures::Material;
use super::decals::DecalFamily;
use super::door_look::DoorLook;
use super::refinery::plant as refinery_plant;
use super::{
    BarrierId, DOOR_HEIGHT, Dressing, Infill, Layout, Machines, MaterialSet, Outside, Palette,
    Pool, Prop, PropKind, PropVariant, RailStyle, RaisedFloor, Slope, STOREY, Sunken, WALL_THICKNESS, boxed, named_variant,
};

/// What a Zone that names no material wears.
const PLAIN_FLOOR: Material = Material::ConcreteFloor02;
const PLAIN_WALL: Material = Material::PlasteredStoneWall;
/// The `look` of a Wall drawn as an open railing.
const OPEN_LOOK: &str = "open";
/// How far two numbers that should be the same may differ.
const SAME: f32 = 1e-3;
/// How far in from the edge of its floors the Map's plan reaches, when the file doesn't say.
const PLAN_MARGIN: f32 = 6.0;

/// What a `Layout` that came from a Map File keeps of it.
pub struct FileMap {
    /// The file as loaded, and its hash: what names this version of the Map.
    pub map: MapFile,
    pub hash: MapHash,
    pub source: MapSource,
    /// The file's geometry worked out; its Zone index answers which Zone a point is in.
    pub geometry: Geometry,
    walls: Vec<WallBuild>,
    ground: Vec<SolidBuild>,
    blocks: Vec<SolidBuild>,
    /// The unseen boxes that stop Players only, as (size, centre).
    player_walls: Vec<(Vec3, Vec3)>,
    /// The Props the file dresses by hand (`look.structures`): only their colliders are built from them.
    pub(super) structures: Vec<(Prop, refinery_plant::Part)>,
    /// The pipes lying over the Map (`look.pipe_runs`), as (middle, across, long, along z).
    pipe_runs: Vec<(Vec3, f32, f32, bool)>,
}

/// One Wall and what is cut in it, as the `Builder` takes it.
struct WallBuild {
    a: Vec2,
    b: Vec2,
    y0: f32,
    height: f32,
    gaps: Vec<(f32, Gap)>,
    open: bool,
    paint: Option<Palette>,
    material: Option<Material>,
}

/// A solid box. Without a `colour` it is ground of the outside.
struct SolidBuild {
    size: Vec3,
    at: Vec3,
    colour: Option<Color>,
    material: Option<Material>,
}

impl FileMap {
    /// The Walls, ground and blocks of the Map.
    pub(super) fn build(&self, b: &mut Builder) {
        refinery_plant::dress(b, &self.structures, &self.pipe_runs);
        super::archive::dress::draw(b, &self.map.look);
        shapes::draw(b, &self.map.look);
        for solid in &self.ground {
            match (solid.colour, solid.material) {
                (None, None) => b.ground(solid.size, solid.at),
                (colour, material) => b.block_in(solid.size, solid.at, colour.unwrap_or(super::OUTSIDE_PALETTE.floor), material),
            };
        }
        for wall in &self.walls {
            b.repaint = wall.paint;
            b.repaint_wall = wall.paint.and(wall.material);
            if wall.open {
                // The Map's `rail_style` is Open when any of its Walls is (see `layout_of`).
                b.rail(wall.a, wall.b, wall.y0, wall.height);
            } else {
                b.wall(wall.a, wall.b, wall.y0, wall.height, &wall.gaps);
            }
        }
        b.repaint = None;
        b.repaint_wall = None;
        for solid in &self.blocks {
            b.block_in(solid.size, solid.at, solid.colour.unwrap_or(super::OUTSIDE_PALETTE.floor), solid.material);
        }
        for &(size, at) in &self.player_walls {
            b.player_wall(size, at);
        }
    }
}

/// Why a Map File can't be played, each reason said.
#[derive(Debug, thiserror::Error)]
#[error("{}", .0.join("; "))]
pub struct Unplayable(pub Vec<String>);

fn leak_str(text: &str) -> &'static str {
    Box::leak(text.to_owned().into_boxed_str())
}

fn leak<T>(list: Vec<T>) -> &'static [T] {
    Box::leak(list.into_boxed_slice())
}

fn colour(rgb: [f32; 3]) -> Color {
    Color::srgb(rgb[0], rgb[1], rgb[2])
}

fn palette(paint: &Paint) -> Palette {
    Palette { floor: colour(paint.floor), wall: colour(paint.wall), trim: colour(paint.trim), light: colour(paint.light) }
}

/// A coordinate with the rounding error of working it out from an angle taken off.
fn snap(value: f32) -> f32 {
    [-1.0_f32, 0.0, 1.0].into_iter().find(|near| (value - near).abs() < 1e-6).unwrap_or(value)
}

/// A built-in Prop's `yaw` as the quarter turns the fitting lays its model past (`Prop::turn`, 0 to 3) and the few degrees
/// more it is turned by (`Prop::skew`, within an eighth of a turn either way, and exactly 0 on a quarter turn, so a Map
/// File that turns Props in quarters loads just as it always did). A non-finite `yaw` is no turn at all.
/// Plain arithmetic, so every machine splits it alike.
pub fn prop_turn(yaw: f32) -> (u8, f32) {
    if !yaw.is_finite() {
        return (0, 0.0);
    }
    let quarters = yaw / std::f32::consts::FRAC_PI_2;
    let nearest = quarters.round();
    let skew = if (quarters - nearest).abs() <= SAME { 0.0 } else { yaw - nearest * std::f32::consts::FRAC_PI_2 };
    ((nearest as i64).rem_euclid(4) as u8, skew)
}

/// The way a placed thing faces: `yaw` radians about the vertical from +z.
pub fn facing(yaw: f32) -> Vec3 {
    let (sin, cos) = libm::sincosf(yaw);
    Vec3::new(snap(sin), 0.0, snap(cos))
}

/// The rectangle a Footprint covers (x, z) and its height, if it is a level rectangle.
fn rect(footprint: &Footprint) -> Option<(Vec2, Vec2, f32)> {
    let (min, max) = bounds(std::iter::once(footprint))?;
    let height = footprint.vertices.first()?[2];
    let level = footprint.vertices.iter().all(|v| (v[2] - height).abs() < SAME);
    let area = (max.x - min.x) * (max.y - min.y);
    (level && (ground_covered(footprint) - area).abs() < SAME * area.max(1.0)).then_some((min, max, height))
}

fn ground_covered(footprint: &Footprint) -> f32 {
    footprint.solid_triangles().map(|triangle| crate::maps::geometry::footprint::ground_area(&triangle.0)).sum()
}

fn bounds<'a>(footprints: impl Iterator<Item = &'a Footprint>) -> Option<(Vec2, Vec2)> {
    let corners = footprints.flat_map(Footprint::solid_triangles).flat_map(|triangle| triangle.0);
    let (min, max) = corners.fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(lo, hi), c| (lo.min(Vec2::new(c.x, c.z)), hi.max(Vec2::new(c.x, c.z))));
    (min.x < max.x && min.y < max.y).then_some((min, max))
}

/// The Slope a ramp's Footprint makes: a rectangle climbing along x or z.
fn slope(zone: ZoneId, footprint: &Footprint, steps: bool, paint: Color) -> Option<Slope> {
    let (min, max) = bounds(std::iter::once(footprint))?;
    let corners: Vec<Vec3> = footprint.solid_triangles().flat_map(|triangle| triangle.0).collect();
    let low = corners.iter().map(|c| c.y).fold(f32::INFINITY, f32::min);
    let high = corners.iter().map(|c| c.y).fold(f32::NEG_INFINITY, f32::max);
    if high - low < SAME || corners.iter().any(|c| (c.y - low).abs() > SAME && (c.y - high).abs() > SAME) {
        return None;
    }
    // The middle of its low edge and of its high one.
    let middle = |y: f32| {
        let (lo, hi) = corners.iter().filter(|c| (c.y - y).abs() <= SAME).fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(lo, hi), c| (lo.min(Vec2::new(c.x, c.z)), hi.max(Vec2::new(c.x, c.z))));
        (lo + hi) / 2.0
    };
    let (foot, top) = (middle(low), middle(high));
    let along = top - foot;
    let (up, run, width) = if along.x.abs() < SAME {
        (Vec2::new(0.0, along.y.signum()), along.y.abs(), max.x - min.x)
    } else if along.y.abs() < SAME {
        (Vec2::new(along.x.signum(), 0.0), along.x.abs(), max.y - min.y)
    } else {
        return None;
    };
    let whole = (max.x - min.x) * (max.y - min.y);
    ((ground_covered(footprint) - whole).abs() < SAME * whole.max(1.0)).then_some(Slope { zone, foot: Vec3::new(foot.x, low, foot.y), up, run, rise: high - low, width, steps, colour: paint })
}

struct Resolve<'a> {
    map: &'a MapFile,
    wrong: Vec<String>,
}

impl Resolve<'_> {
    fn refuse(&mut self, why: impl Into<String>) {
        self.wrong.push(why.into());
    }

    fn material(&mut self, name: &str) -> Option<Material> {
        let found = Material::named(name);
        if found.is_none() {
            // Or a Material Set of the Map's own textures, which a name of hashes makes.
            match crate::maps::custom_assets::material_set(self.map, name) {
                Some(Ok(set)) => return Some(Material::Custom(set)),
                Some(Err(why)) => self.refuse(why),
                None => self.refuse(format!("there is no material called {name:?}")),
            }
        }
        found
    }

    fn optional_material(&mut self, name: Option<&String>) -> Option<Material> {
        name.and_then(|name| self.material(name))
    }

    fn zones(&mut self) -> Zones {
        let mut out = Zones::default();
        for (i, zone) in self.map.zones.iter().enumerate().take(usize::from(u8::MAX) + 1) {
            let id = ZoneId(i as u8);
            let Some(def) = self.zone_def(zone) else {
                self.refuse(format!("Zone {:?} isn't a box with a level floor, which the game can't play yet", zone.name));
                continue;
            };
            out.defs.push(def);
            if !zone.indoor {
                out.outdoor.push(id);
            }
            out.water.extend(self.pools(id, zone));
            let roof = self.map.look.ground_roof.filter(|_| zone.indoor && def.floor == 0.0);
            if zone.ceiling.is_some_and(|ceiling| (ceiling - roof.unwrap_or((zone.top / STOREY).ceil() * STOREY)).abs() > SAME) {
                self.refuse(format!("Zone {:?} has a ceiling of its own height, which the game can't play yet", zone.name));
            }
            self.parts(id, zone, def, &mut out);
        }
        out
    }

    /// The box `zone` is: all of it floor and Sunken areas, at one height each.
    fn zone_def(&self, zone: &Zone) -> Option<ZoneDef> {
        // A Zone floored wholly by its sunken bed (the Archive's Flooded Cellar) stands at its pool's surface.
        let height = zone.floor.vertices.first().map(|v| v[2]).or_else(|| zone.pools.first().map(|pool| pool.surface))?;
        if zone.floor.vertices.iter().any(|v| (v[2] - height).abs() > SAME) {
            return None;
        }
        let parts: Vec<&Footprint> = std::iter::once(&zone.floor).chain(&zone.sunken).chain(&zone.wells).collect();
        let (min, max) = match zone.bounds {
            Some((min, max)) => (Vec2::from(min), Vec2::from(max)),
            None => bounds(parts.iter().copied())?,
        };
        let covered: f32 = parts.iter().map(|part| ground_covered(part)).sum();
        // What the floors leave open in its box are its notches: the Refinery's stair bays and the
        // gaps in a catwalk.
        let notches = notches::uncovered(&parts, min, max);
        let open: f32 = notches.iter().map(|(lo, hi)| (hi.x - lo.x) * (hi.y - lo.y)).sum();
        let area = (max.x - min.x) * (max.y - min.y);
        let def = ZoneDef::new(leak_str(&zone.name), height, (min.x, max.x, height - crate::maps::geometry::zones::FLOOR_SLACK, zone.top, min.y, max.y));
        let def = if notches.is_empty() { def } else { def.notched(leak(notches)) };
        // A Zone stacked over another can't reach down into the stairwells in its floor.
        ((covered + open - area).abs() < SAME * area).then(|| if zone.wells.is_empty() { def } else { def.unsunk() })
    }

    /// What is in a Zone and what it wears.
    fn parts(&mut self, id: ZoneId, zone: &Zone, def: ZoneDef, out: &mut Zones) {
        let dressing = zone.dressing.clone().unwrap_or_default();
        let paints = zone.dressing.as_ref().map_or(super::OUTSIDE_PALETTE, |dressing| palette(&dressing.paint));
        out.palettes.push((id, paints));
        if dressing.bulb_lamps {
            out.bulb.push(id);
        }
        if dressing.steady_lamps {
            out.steady.push(id);
        }
        if dressing.grated_fires {
            out.grated_fires.push(id);
        }
        if dressing.grated_windows {
            out.grated.push(id);
        }
        if let Some(drop) = dressing.pendant_drop {
            out.pendant_drops.push((id, drop));
        }
        if let Some(material) = self.optional_material(dressing.raised_material.as_ref()) {
            out.raised_materials.push((id, material));
        }
        let floor = self.optional_material(zone.material.as_ref());
        let wall = self.optional_material(dressing.wall_material.as_ref());
        let decals = dressing.decals.as_ref().and_then(|name| {
            let family = [DecalFamily::Leaks, DecalFamily::OilStains, DecalFamily::Pages, DecalFamily::Soot].into_iter().find(|family| format!("{family:?}") == *name);
            if family.is_none() {
                self.refuse(format!("there is no decal family called {name:?}"));
            }
            family
        });
        let props = dressing.props.iter().filter_map(|(kind, variants)| {
            let kind = self.prop_kind(kind)?;
            let variants: Vec<PropVariant> = variants
                .iter()
                .filter_map(|name| {
                    let variant = named_variant(name).or_else(|| variants::named(name)).or_else(|| refinery::named(name)).or_else(|| Material::named(name).map(boxed));
                    if variant.is_none() {
                        self.refuse(format!("there is no Prop variant or material called {name:?}"));
                    }
                    variant
                })
                .collect();
            Some((kind, leak(variants)))
        });
        let props = leak(props.collect());
        out.materials.push((id, MaterialSet { floor: floor.unwrap_or(PLAIN_FLOOR), wall: wall.unwrap_or(PLAIN_WALL), decals, props }));
        for (n, sunken) in zone.sunken.iter().enumerate() {
            match rect(sunken) {
                Some((min, max, y)) if y < def.floor => out.sunken.push(Sunken { zone: id, min, max, depth: def.floor - y, rim: dressing.rims.contains(&(n as u32)) }),
                _ => self.refuse(format!("a Sunken area of Zone {:?} isn't a level box under its floor", zone.name)),
            }
        }
        self.wells(id, zone, def, out);
        for &n in &dressing.beds {
            match self.map.ground.get(n as usize).and_then(|ground| rect(&ground.footprint)) {
                Some((min, max, y)) if y < def.floor => {
                    // A bed takes in the Zone's own Sunken area it runs on from.
                    let depth = def.floor - y;
                    out.sunken.retain(|s| !(s.zone == id && (s.depth - depth).abs() < SAME && s.min.cmpge(min).all() && s.max.cmple(max).all()));
                    out.sunken.push(Sunken { zone: id, min, max, depth, rim: false });
                    out.beds.push(n as usize);
                }
                _ => self.refuse(format!("a bed of Zone {:?} isn't a level box of ground under its floor", zone.name)),
            }
        }
        for (n, raised) in zone.raised.iter().enumerate() {
            let paint = dressing.raised.get(n).map_or(paints.floor, |&rgb| colour(rgb));
            match rect(raised) {
                Some((min, max, height)) => out.raised.push(RaisedFloor { zone: id, min, max, height, colour: paint }),
                None => self.refuse(format!("a Raised Floor of Zone {:?} isn't a level box", zone.name)),
            }
        }
        for infill in &zone.infills {
            match rect(infill) {
                Some((min, max, _)) => out.infills.push(Infill { zone: id, min, max }),
                None => self.refuse(format!("an Infill of Zone {:?} isn't a level box", zone.name)),
            }
        }
        for ramp in &zone.ramps {
            if ramp.material.is_some() {
                self.refuse(format!("a ramp of Zone {:?} has a material of its own, which the game can't play yet", zone.name));
            }
            let paint = ramp.paint.map_or(paints.floor, colour);
            match slope(id, &ramp.footprint, ramp.steps, paint) {
                Some(slope) => out.slopes.push(slope),
                None => self.refuse(format!("a ramp of Zone {:?} doesn't climb a box along x or z", zone.name)),
            }
        }
    }

    /// A Prop that is one of the Map's own models, solid as its Map File chose. The model is read
    /// once, however many times it is placed.
    fn custom_prop(&mut self, dir: &Path, shapes: &mut HashMap<String, Option<ModelShape>>, prop: &FileProp, asset: &AssetRef, zone: ZoneId) -> Option<CustomProp> {
        let Some(choice) = Choice::of(prop.collider.as_deref()) else {
            self.refuse(format!("the model at {:?} has a collider that is {:?}, not a box, a hull or none", prop.at.at, prop.collider));
            return None;
        };
        let shape = shapes.entry(asset.hash.clone()).or_insert_with(|| match custom_assets::read(dir, asset).and_then(|bytes| custom_assets::model_shape(&bytes)) {
            Ok(shape) => Some(shape),
            Err(why) => {
                self.wrong.push(format!("the model {}: {why}", asset.file_name()));
                None
            }
        });
        let shape = shape.as_ref()?;
        let scale = if prop.scale > 0.0 { prop.scale } else { 1.0 };
        let yaw = prop.at.yaw;
        if !yaw.is_finite() || !scale.is_finite() || scale > 100.0 {
            self.refuse(format!("the model at {:?} has a turn or a scale that isn't a number in range", prop.at.at));
            return None;
        }
        let model = leak_str(&custom_assets::path_of(asset));
        Some(CustomProp { zone, at: Vec3::from(prop.at.at), yaw, scale, model, solid: custom_assets::solid(shape, choice, scale, yaw) })
    }

    fn prop_kind(&mut self, name: &str) -> Option<PropKind> {
        let found = PropKind::ALL.into_iter().find(|kind| format!("{kind:?}") == name);
        if found.is_none() {
            self.refuse(format!("there is no Prop called {name:?}"));
        }
        found
    }

    fn walls(&mut self, geometry: &Geometry) -> Vec<WallBuild> {
        let mut out = Vec::new();
        for built in &geometry.walls {
            let source = &self.map.walls[built.index];
            let (a, b) = (Vec2::from(source.from), Vec2::from(source.to));
            if (a.x != b.x && a.y != b.y) || source.base[0] != source.base[1] || (source.thickness - WALL_THICKNESS).abs() > SAME {
                self.refuse(format!("Wall {} slants, climbs or isn't {WALL_THICKNESS} m thick, which the game can't play yet", built.index));
                continue;
            }
            let open = match source.look.as_deref() {
                None => false,
                Some(OPEN_LOOK) => true,
                Some(other) => {
                    self.refuse(format!("there is no Wall look called {other:?}"));
                    false
                }
            };
            let here = |wall: u32| wall as usize == built.index;
            let mut gaps: Vec<(f32, Gap)> = Vec::new();
            gaps.extend(geometry.windows.iter().filter(|window| here(self.map.windows[usize::from(window.barrier.0)].on.wall)).map(|window| (self.map.windows[usize::from(window.barrier.0)].on.at, Gap::Window)));
            for door in geometry.doors.iter().filter(|door| here(self.map.doors[door.index].on.wall)) {
                let gap = match door.kind {
                    DoorKind::Bought => match door.joins.filter(|_| self.map.doors[door.index].gate || self.is_gate(door)) {
                        Some(joins) => Gap::Gate(joins, u64::from(door.cost)),
                        None => Gap::Door(door.joins, Some(u64::from(door.cost))),
                    },
                    DoorKind::Power => match door.joins.filter(|_| self.map.doors[door.index].gate) {
                        Some(guards) => Gap::PowerGate(guards),
                        None => Gap::Door(door.joins, None),
                    },
                    DoorKind::Linked => Gap::LinkedDoor(door.joins),
                };
                gaps.push((self.map.doors[door.index].on.at, gap));
            }
            for opening in self.map.openings.iter().filter(|opening| here(opening.on.wall)) {
                gaps.push((opening.on.at, Gap::Open { width: opening.width, height: opening.height.unwrap_or(DOOR_HEIGHT) }));
            }
            if open && !gaps.is_empty() {
                self.refuse(format!("Wall {} is an open railing with gaps in it, which the game can't play yet", built.index));
            }
            gaps.sort_by(|x, y| x.0.total_cmp(&y.0));
            let paint = source.paint.as_ref().map(palette);
            let material = self.optional_material(source.material.as_ref());
            if material.is_some() && paint.is_none() {
                self.refuse(format!("Wall {} has a material and no paint, which the game can't play yet", built.index));
            }
            out.push(WallBuild { a, b, y0: source.base[0], height: source.height, gaps, open, paint, material });
        }
        out
    }

    fn solids(&mut self, beds: &[usize]) -> (Vec<SolidBuild>, Vec<SolidBuild>) {
        let mut ground = Vec::new();
        let bays: Vec<usize> = wells::bay_floors(self.map).into_iter().chain(notches::bay_floors(self.map)).collect();
        for (i, floor) in self.map.ground.iter().enumerate().filter(|(i, _)| !bays.contains(i) && !beds.contains(i)) {
            let Some((min, max, y)) = rect(&floor.footprint) else {
                self.refuse(format!("ground {i} isn't a level box, which the game can't play yet"));
                continue;
            };
            let (size, middle) = (max - min, (min + max) / 2.0);
            let material = self.optional_material(floor.material.as_ref());
            const THICK: f32 = 0.2;
            ground.push(SolidBuild { size: Vec3::new(size.x, THICK, size.y), at: Vec3::new(middle.x, y - THICK / 2.0, middle.y), colour: None, material });
        }
        let mut blocks = Vec::new();
        for block in &self.map.blocks {
            let material = self.optional_material(block.material.as_ref());
            blocks.push(SolidBuild { size: Vec3::from(block.size), at: Vec3::from(block.at), colour: Some(colour(block.paint)), material });
        }
        (ground, blocks)
    }

    /// The Zone a thing at `at`, standing on a floor, is in.
    fn zone_of(&mut self, geometry: &Geometry, at: Xyz, what: &str) -> ZoneId {
        let at = Vec3::from(at);
        geometry.zone_at(at + Vec3::Y * 0.1).unwrap_or_else(|| {
            self.refuse(format!("{what} at {at} is in no Zone"));
            ZoneId(0)
        })
    }

    fn trap(&mut self, machine: &Machine) -> Option<TrapSpot> {
        let value = |key: &str| machine.settings.iter().find(|(name, _)| name == key).and_then(|(_, value)| value.parse::<f32>().ok());
        let zone = |key: &str| value(key).map(|zone| ZoneId(zone as u8)).filter(|zone| usize::from(zone.0) < self.map.zones.len());
        let spot = zone("from").zip(zone("to")).zip(value("switch"));
        if spot.is_none() {
            self.refuse("a Trap needs `from`, `to` and `switch` settings");
        }
        spot.map(|(joins, switch)| (joins, Vec3::from(machine.at.at), switch))
    }

    fn teleporter(&mut self, geometry: &Geometry) -> Option<&'static TeleporterPlacement> {
        let pads = &self.map.machines.teleporters;
        let Some(mainframe) = &self.map.machines.mainframe else {
            if !pads.is_empty() {
                self.refuse("the Teleporter has no Mainframe");
            }
            return None;
        };
        let [a, b] = pads.as_slice() else {
            self.refuse("the Teleporter needs exactly two Pads");
            return None;
        };
        let arrival_zone = self.zone_of(geometry, mainframe.arrival, "the Teleporter's arrival");
        Some(Box::leak(Box::new(TeleporterPlacement {
            pads: [Vec3::from(a.at.at), Vec3::from(b.at.at)],
            mainframe_at: Vec3::from(mainframe.at.at),
            mainframe_facing: facing(mainframe.at.yaw),
            arrival_at: Vec3::from(mainframe.arrival),
            arrival_zone,
            hounds_around: Vec3::from(mainframe.hounds),
            holding_at: Vec3::from(mainframe.holding),
        })))
    }

    fn wall_weapons(&mut self, geometry: &Geometry) -> Vec<(WeaponId, ZoneId, Vec3, Vec2)> {
        let map = self.map;
        self.chalk(geometry, &map.machines.wall_weapons, &geometry.wall_weapons, "Wall Weapon")
            .into_iter()
            .filter_map(|chalk| {
                let weapon = WeaponId::ALL.into_iter().find(|weapon| format!("{weapon:?}") == chalk.kind);
                let Some(weapon) = weapon.filter(|&weapon| crate::weapons::wall_weapon::wall_price(weapon).is_some()) else {
                    self.refuse(format!("there is no Wall Weapon called {:?}", chalk.kind));
                    return None;
                };
                Some((weapon, chalk.zone, chalk.centre, chalk.facing))
            })
            .collect()
    }

    fn equipment(&mut self, geometry: &Geometry) -> Vec<EquipmentSpot> {
        let map = self.map;
        self.chalk(geometry, &map.machines.equipment_walls, &geometry.equipment_walls, "Equipment wall")
            .into_iter()
            .filter_map(|chalk| {
                let wall = [EquipmentWall::Frags, EquipmentWall::Claymore, EquipmentWall::BowieKnife].into_iter().find(|wall| format!("{wall:?}") == chalk.kind);
                let Some(wall) = wall else {
                    self.refuse(format!("there is no Equipment wall called {:?}", chalk.kind));
                    return None;
                };
                Some((wall, chalk.zone, chalk.centre, Vec3::new(chalk.facing.x, 0.0, chalk.facing.y)))
            })
            .collect()
    }

    fn unsupported(&mut self) {
        let map = self.map;
        let machines = &map.machines;
        let priced = [&machines.perk_machines, &machines.pack_a_punch, &machines.box_locations, &machines.wall_weapons, &machines.equipment_walls, &machines.traps, &machines.teleporters, &machines.jump_pads];
        if priced.into_iter().flatten().chain(machines.power_switch.as_ref()).any(|machine| machine.cost != 0) {
            self.refuse("it prices a machine other than a Door, which the game can't do yet");
        }
        if map.lamps.iter().any(|lamp| lamp.shadows || lamp.intensity != 0.0 || lamp.range != 0.0 || lamp.color != [0.0; 3]) {
            self.refuse("it sets a lamp's light, which the game can't do yet");
        }
        if map.windows.iter().any(|window| window.riser.is_some() || (window.boards != 0 && window.boards != BARRIER_PLANKS)) {
            self.refuse("a window has its own Riser or number of boards, which the game can't play yet");
        }
    }
}

/// What the file's Zones come to.
#[derive(Default)]
struct Zones {
    defs: Vec<ZoneDef>,
    outdoor: Vec<ZoneId>,
    palettes: Vec<(ZoneId, Palette)>,
    materials: Vec<(ZoneId, MaterialSet)>,
    sunken: Vec<Sunken>,
    raised: Vec<RaisedFloor>,
    infills: Vec<Infill>,
    slopes: Vec<Slope>,
    /// The Zones that keep a bulb lamp, and those whose lamps burn steadily.
    bulb: Vec<ZoneId>,
    steady: Vec<ZoneId>,
    /// The Zones whose Blazes burn under a grating.
    grated_fires: Vec<ZoneId>,
    /// The Zones whose windows are grated, whose Raised Floors are of their own material, and whose
    /// pendants hang low.
    grated: Vec<ZoneId>,
    raised_materials: Vec<(ZoneId, Material)>,
    pendant_drops: Vec<(ZoneId, f32)>,
    water: Vec<Pool>,
    /// The `ground` floors that are Sunken areas, not ground.
    beds: Vec<usize>,
}

/// The generated graph's nodes and edges named, as a `Layout` lists them: a window's two nodes
/// `w<n>_out` and `w<n>_in`, a Vent's opening `vent_<n>`, the rest `p<n>`.
type Named = (Vec<(&'static str, f32, f32, f32)>, Vec<(&'static str, &'static str, Gate)>);

fn name_graph(graph: &PathGraph) -> Named {
    let mut names: Vec<Option<String>> = vec![None; graph.nodes.len()];
    for edge in &graph.edges {
        if let Gate::Barrier(BarrierId(n)) = edge.gate {
            names[edge.from] = Some(format!("w{n}_out"));
            names[edge.to] = Some(format!("w{n}_in"));
        }
    }
    let mut vents = 0;
    let names: Vec<&'static str> = names
        .into_iter()
        .zip(&graph.nodes)
        .enumerate()
        .map(|(i, (name, node))| {
            let name = name.unwrap_or_else(|| {
                if node.vent {
                    vents += 1;
                    format!("vent_{}", vents - 1)
                } else {
                    format!("p{i}")
                }
            });
            leak_str(&name)
        })
        .collect();
    let nodes = graph.nodes.iter().zip(&names).map(|(node, &name)| (name, node.at.x, node.at.y, node.at.z)).collect();
    let edges = graph.edges.iter().map(|edge| (names[edge.from], names[edge.to], edge.gate)).collect();
    (nodes, edges)
}

/// `loaded` as a `Layout`, with `geometry` and `graph` its own (see `validate::inspect`). It is
/// leaked: a Map once loaded lasts as long as the game.
pub fn layout_of(loaded: LoadedMap, geometry: Geometry, graph: &PathGraph) -> Result<&'static Layout, Unplayable> {
    let LoadedMap { map, hash, source, dir } = loaded;
    // Its assets can be read, by their hashes, through `map://`.
    custom_assets::register(&dir, &map.assets);
    let mut resolve = Resolve { map: &map, wrong: Vec::new() };
    resolve.unsupported();
    for why in custom_assets::material_set_problems(&map) {
        resolve.refuse(why);
    }
    let zones = resolve.zones();
    let walls = resolve.walls(&geometry);
    let (ground, blocks) = resolve.solids(&zones.beds);
    let tide = resolve.tide();
    let windows: Vec<(ZoneId, Vec3, Vec2)> = geometry.windows.iter().map(|window| (window.zone, window.centre, window.out)).collect();
    if windows.len() != map.windows.len() || geometry.doors.len() != map.doors.len() {
        resolve.refuse("a window or Door couldn't be built");
    }
    if map.seats.len() < ROOM_SEATS {
        resolve.refuse(format!("it needs {ROOM_SEATS} Seats"));
    }
    let seats: [Vec3; 4] = std::array::from_fn(|i| map.seats.get(i).map_or(Vec3::ZERO, |seat| Vec3::from(seat.at)));

    let spawns = |kind: FileSpawn| -> Vec<(ZoneId, Vec3)> { map.spawn_points.iter().filter(|spawn| spawn.kind == kind).map(|spawn| (ZoneId(spawn.zone), Vec3::from(spawn.at.at))).collect() };
    let mut custom_props: Vec<CustomProp> = Vec::new();
    let mut shapes: HashMap<String, Option<ModelShape>> = HashMap::new();
    let props: Vec<Prop> = map
        .props
        .iter()
        .filter_map(|prop| {
            if let Some(asset) = custom_assets::model_asset(&map, &prop.model) {
                let zone = resolve.zone_of(&geometry, prop.at.at, "a Prop");
                custom_props.extend(resolve.custom_prop(&dir, &mut shapes, prop, asset, zone));
                return None;
            }
            let kind = resolve.prop_kind(&prop.model)?;
            let Some(size) = prop.size.filter(|_| prop.collider.as_deref() == Some("box")) else {
                resolve.refuse(format!("the {} at {:?} needs a box collider and its size", prop.model, prop.at.at));
                return None;
            };
            let scale = if prop.scale > 0.0 { prop.scale } else { 1.0 };
            if !prop.at.yaw.is_finite() {
                resolve.refuse(format!("the {} at {:?} has no sensible turn", prop.model, prop.at.at));
            }
            let (turn, skew) = prop_turn(prop.at.yaw);
            let zone = resolve.zone_of(&geometry, prop.at.at, "a Prop");
            Some(Prop { kind, zone, at: Vec3::from(prop.at.at), size: Vec3::from(size) * scale, turn, skew })
        })
        .collect();
    let structures: Vec<(Prop, refinery_plant::Part)> = map
        .look
        .structures
        .iter()
        .filter_map(|structure| {
            let Some(part) = refinery_plant::Part::named(&structure.kind) else {
                resolve.refuse(format!("there is no structure called {:?}", structure.kind));
                return None;
            };
            let Some(prop) = props.iter().find(|prop| prop.at == Vec3::from(structure.at)) else {
                resolve.refuse(format!("the {} at {:?} dresses no Prop", structure.kind, structure.at));
                return None;
            };
            Some((*prop, part))
        })
        .collect();
    let pipe_runs: Vec<(Vec3, f32, f32, bool)> = map.look.pipe_runs.iter().map(|run| (Vec3::from(run.at), run.across, run.long, run.along_z)).collect();
    let soot: Vec<(Vec2, Vec2)> = map.look.soot.iter().map(|[x0, z0, x1, z1]| (Vec2::new(*x0, *z0), Vec2::new(*x1, *z1))).collect();
    if let Some(name) = map.look.skyline.as_deref().filter(|name| scenery::skyline(name).is_none()) {
        resolve.refuse(format!("there is no skyline called {name:?}"));
    }
    resolve.check_scenery();
    resolve.check_shapes();
    let garnish = resolve.garnish();
    let extra_probes = resolve.probes();
    let drips = resolve.drips();
    let scenery = (map.look.skyline.is_some() || map.look.daylight.is_some() || map.look.floating_pages > 0 || map.look.flood_spill.is_some() || !drips.is_empty()).then_some(scenery::draw as super::Scenery);
    let lamps: Vec<(ZoneId, Vec3)> = map
        .lamps
        .iter()
        .map(|lamp| {
            let zone = lamp.zone.map(ZoneId).filter(|zone| usize::from(zone.0) < map.zones.len()).unwrap_or_else(|| resolve.zone_of(&geometry, lamp.at, "a lamp"));
            (zone, Vec3::from(lamp.at))
        })
        .collect();

    let machines = &map.machines;
    let perk_machines: Vec<(Perk, Vec3, Vec3)> = machines
        .perk_machines
        .iter()
        .filter_map(|machine| {
            let perk = Perk::ALL.into_iter().find(|perk| perk.name() == machine.kind);
            if perk.is_none() {
                resolve.refuse(format!("there is no Perk called {:?}", machine.kind));
            }
            Some((perk?, Vec3::from(machine.at.at), facing(machine.at.yaw)))
        })
        .collect();
    let (pack_a_punch, pack_a_punch_yaw) = match machines.pack_a_punch.as_slice() {
        [one] => (Vec3::from(one.at.at), if one.at.yaw.is_finite() { one.at.yaw } else { 0.0 }),
        _ => {
            resolve.refuse("it needs exactly one Pack-a-Punch");
            (Vec3::ZERO, 0.0)
        }
    };
    let power_switch = machines.power_switch.as_ref().map(|switch| (Vec3::from(switch.at.at), facing(switch.at.yaw)));
    let traps: Vec<TrapSpot> = machines.traps.iter().filter_map(|trap| resolve.trap(trap)).collect();
    let teleporter = resolve.teleporter(&geometry);
    let quarantined = resolve.quarantine(&geometry);
    let lamp_style = resolve.lamp_style();
    let mut sound = resolve.soundscape();
    let (bed, stings) = resolve.slots(&mut sound);
    sound.drips = leak(drips);
    let jump_pads = resolve.jump_pads(&geometry);
    let fuel_lines = resolve.fuel_lines();
    let floods = resolve.floods();
    let contested = resolve.contested(&geometry);
    let pieces = resolve.pieces();
    let ziplines = resolve.ziplines(&geometry);
    let equipment = resolve.equipment(&geometry);
    let wall_weapons = resolve.wall_weapons(&geometry);
    let box_locations: Vec<(ZoneId, Vec3, Vec2)> = machines
        .box_locations
        .iter()
        .map(|machine| {
            let front = facing(machine.at.yaw);
            (resolve.zone_of(&geometry, machine.at.at, "a Box Location"), Vec3::from(machine.at.at), Vec2::new(front.x, front.z))
        })
        .collect();
    if box_locations.is_empty() {
        resolve.refuse("it needs a Box Location");
    }

    let look = match map.look.preset.as_deref() {
        None => crate::maps::look::NIGHT,
        Some(name) => crate::maps::look::preset(name).unwrap_or_else(|| {
            resolve.refuse(format!("there is no Look called {name:?}"));
            crate::maps::look::NIGHT
        }),
    };
    let look = resolve.look_numbers(look);
    let outside = map.look.outside.as_ref().and_then(|outside| Some(Outside { floor: resolve.material(&outside.floor)?, wall: resolve.material(&outside.wall)? }));
    let sun = map.look.sun.map_or(Vec3::new(-1.0, -3.0, -2.0), Vec3::from);
    let gate_doors = match map.look.gate_doors.as_deref() {
        None | Some("boarded") => DoorLook::Boarded,
        Some("grille") => DoorLook::Grille,
        Some(other) => {
            resolve.refuse(format!("there is no gate look called {other:?}"));
            DoorLook::Boarded
        }
    };
    let plan = map.plan.map(|(min, max)| (Vec2::from(min), Vec2::from(max))).unwrap_or_else(|| {
        let floors = map.zones.iter().flat_map(Zone::footprints).chain(map.ground.iter().map(|ground| &ground.footprint));
        let (min, max) = bounds(floors).unwrap_or_default();
        (min - Vec2::splat(PLAN_MARGIN), max + Vec2::splat(PLAN_MARGIN))
    });

    let scripts = crate::maps::script::read_scripts(&dir, &map).unwrap_or_else(|why| {
        resolve.refuse(why);
        Vec::new()
    });

    let wrong = std::mem::take(&mut resolve.wrong);
    if !wrong.is_empty() {
        return Err(Unplayable(wrong));
    }

    let (nodes, edges) = name_graph(&fire::with_fire(&quarantine::with_rests(graph, &quarantined.doorways), fuel_lines));
    let (risers, wading, hellhound_spawns, special_spawns, vents) = (spawns(FileSpawn::Riser), spawns(FileSpawn::Wading), spawns(FileSpawn::Hellhound), spawns(FileSpawn::Special), spawns(FileSpawn::Vent));
    let name = leak_str(&map.name);
    let blurb = leak_str(&map.description);
    let tour = crate::tour::views(map.id);
    let rail_style = if walls.iter().any(|wall| wall.open) { RailStyle::Open } else { RailStyle::Solid };
    let player_walls = map.player_walls.iter().map(|wall| (Vec3::from(wall.size), Vec3::from(wall.at))).collect();
    let file = Box::leak(Box::new(FileMap { map, hash, source, geometry, walls, ground, blocks, player_walls, structures, pipe_runs }));
    let layout = Layout {
        name,
        blurb,
        tour,
        sound,
        dressing: Dressing {
                ground_roof: file.map.look.ground_roof,
                palettes: leak(zones.palettes),
                materials: leak(zones.materials),
                bare_trees: file.map.look.bare_trees,
                steady_lamps: leak(zones.steady),
                raised_materials: leak(zones.raised_materials),
                iron_windows: file.map.look.iron_windows,
                grated_windows: leak(zones.grated),
                gate_doors,
                pendant_drops: leak(zones.pendant_drops),
                probes_reach_stairwells: file.map.look.probes_reach_stairwells,
                soot: leak(soot),
                grated_fires: leak(zones.grated_fires),
                scenery,
                garnish: leak(garnish),
                extra_probes: leak(extra_probes),
                ..Dressing::PLAIN
        },
        machines: Machines {
            perk_machines: leak(perk_machines),
            pack_a_punch,
            pack_a_punch_yaw,
            power_switch,
            traps: leak(traps),
            equipment_walls: leak(equipment),
            teleporter,
        },
        zones: leak(zones.defs),
        seats,
        wall_weapons: leak(wall_weapons),
        windows: leak(windows),
        box_locations: leak(box_locations),
        risers: leak(risers),
        wading: leak(wading),
        hellhound_spawns: leak(hellhound_spawns),
        special_spawns: leak(special_spawns),
        vents: leak(vents),
        raised_floors: leak(zones.raised),
        infills: leak(zones.infills),
        slopes: leak(zones.slopes),
        sunken: leak(zones.sunken),
        water: leak(zones.water),
        tide,
        props: leak(props),
        custom: CustomAssets {
            props: leak(custom_props),
            bed,
            stings: leak(stings),
            sounds: leak(file.map.assets.iter().filter(|asset| asset.kind == AssetKind::Sound).map(|asset| CustomSound { hash: leak_str(&asset.hash), path: leak_str(&custom_assets::path_of(asset)) }).collect()),
        },
        lamps: leak(lamps),
        fixed_joins: leak(graph.joins.clone()),
        shifting: if quarantined.shifting.is_empty() { leak(pieces) } else { quarantined.shifting },
        quarantine: quarantined.quarantine,
        fuel_lines,
        floods,
        nav_nodes: leak(nodes),
        nav_edges: leak(edges),
        jump_pads: leak(jump_pads),
        ziplines: leak(ziplines),
        sapper: contested.sapper,
        sections: contested.sections,
        generators: contested.generators,
        darkness: contested.darkness,
        surge: contested.surge,
        charging: contested.charging,
        outdoor: leak(zones.outdoor),
        roofed: file.map.look.roofed,
        outside,
        sun,
        look,
        lamp_style,
        rail_style,
        bulb_zones: leak(zones.bulb),
        plan,
        file,
        scripts: leak(scripts),
    };
    Ok(Box::leak(Box::new(layout)))
}

/// The game's `assets/` folder, as Bevy finds it: under `BEVY_ASSET_ROOT`, the crate under
/// `cargo`, or beside the exe.
fn assets_root() -> PathBuf {
    crate::storage::assets::root()
}

/// Validates and resolves a loaded Map File (from its folder, or built into the web build).
fn play(loaded: Result<load::LoadedMap, load::MapFileError>) -> Result<&'static Layout, Unplayable> {
    let loaded = loaded.map_err(|error| Unplayable(vec![error.to_string()]))?;
    let (report, built) = crate::maps::validate::inspect(&loaded.map, loaded.source, &loaded.dir);
    let errors: Vec<String> = report.errors().map(|finding| finding.to_string()).collect();
    match built {
        Some((geometry, graph)) if errors.is_empty() => layout_of(loaded, geometry, &graph),
        _ => Err(Unplayable(errors)),
    }
}

/// The folders of `assets/maps/` the game plays its Shipped Maps from.
const SHIPPED_FOLDERS: [&str; 9] = ["greybox", "quarry", "village", "dam", "cove", "sanatorium", "archive", "polder", "refinery"];

fn shipped_dir(folder: &str) -> PathBuf {
    assets_root().join("maps").join(folder)
}

/// Loads every Shipped Map File, for the release smoke check: the first that can't be played, and
/// why.
pub fn check_shipped() -> Result<usize, String> {
    for folder in SHIPPED_FOLDERS {
        let dir = shipped_dir(folder);
        play(load::load_shipped_dir(&dir)).map_err(|why| format!("{}: {why}", dir.display()))?;
    }
    Ok(SHIPPED_FOLDERS.len())
}

/// The Shipped Map in `assets/maps/<folder>/`. The game can't start without it, so one that is
/// missing or can't be played stops the game, saying why.
pub(super) fn shipped(folder: &str) -> &'static Layout {
    let dir = shipped_dir(folder);
    play(load::load_shipped_dir(&dir)).unwrap_or_else(|why| panic!("the Shipped Map in {} can't be played (is assets/ beside the game, or BEVY_ASSET_ROOT set?): {why}", dir.display()))
}

#[cfg(test)]
mod prop_turn_tests {
    use super::prop_turn;
    use std::f32::consts::{FRAC_PI_2, PI};

    #[test]
    fn a_quarter_turn_has_no_skew_whichever_way_round_it_is_written() {
        for (yaw, turn) in [(0.0, 0), (FRAC_PI_2, 1), (PI, 2), (-FRAC_PI_2, 3), (3.0 * FRAC_PI_2, 3), (-PI, 2), (2.0 * PI, 0)] {
            assert_eq!(prop_turn(yaw), (turn, 0.0), "{yaw}");
        }
    }

    #[test]
    fn any_other_turn_is_the_nearest_quarter_and_what_is_left() {
        let (turn, skew) = prop_turn(FRAC_PI_2 + 0.3);
        assert_eq!(turn, 1);
        assert!((skew - 0.3).abs() < 1e-5);
        let (turn, skew) = prop_turn(-0.4);
        assert_eq!(turn, 0);
        assert!((skew + 0.4).abs() < 1e-5);
        assert!(prop_turn(0.7).1.abs() <= std::f32::consts::FRAC_PI_4);
        assert_eq!(prop_turn(f32::NAN), (0, 0.0));
    }
}
