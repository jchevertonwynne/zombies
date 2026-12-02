//! Building a Map File's geometry into the world: colliders for avian3d, and what is seen of
//! them. Every floor is solid prisms under its triangles, so the movement step, Jump Pads and Zombies read a
//! Footprint exactly as they read a box's floor.

use std::collections::HashMap;

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::economy::buy::{Buyable, Refused};
use crate::layers::GameLayer;
use crate::maps::door::{Door, LINKED_DOOR_PROMPT, OpensOnLinks};
use crate::maps::map::door_look::{self, Part, Piece as LookPiece};
use crate::maps::map::textures::{Material, Shape, Textured, Veneer, box_uv, box_uv_mesh};
use crate::maps::map::{SpawnKind, SpawnPoint};
use crate::maps::zone::ZoneId;
use crate::state::InRun;
use crate::storage::map_file::model::{DoorKind, Footprint, MapFile, Zone};
use crate::tuning::*;

use super::footprint::{Triangle, clip, flat, ground_area, sensible};
use super::{BuiltDoor, BuiltWall, BuiltWindow, Cut, Geometry, Piece, Run};

/// How thick a floor's slab is, below what any Sunken area in its Zone needs.
const FLOOR_THICKNESS: f32 = 0.2;
/// How thick the slab under a ramp is, square to its face.
const RAMP_THICKNESS: f32 = 0.3;
const CEILING_THICKNESS: f32 = 0.2;
/// A Sunken area at least this deep is left open to the sky: water and stairwells a storey down.
const OPEN_DEPTH: f32 = 1.5;
/// How high a step is drawn, about.
const STEP_RISE: f32 = 0.15;
/// How thick a Door's slab is.
const DOOR_THICKNESS: f32 = 0.25;
/// How wide the frame round a Door's or an Opening's gap is, and how far it stands proud of each
/// face.
const FRAME: Vec2 = Vec2::new(0.1, 0.02);
/// The `look` of a Wall drawn as an open railing rather than a solid face.
const OPEN_LOOK: &str = "open";
/// An open railing's rails (how thick), and its posts (how thick, and how far apart).
const RAIL: f32 = 0.05;
const POST: f32 = 0.07;
const POST_GAP: f32 = 1.5;
/// How many metres one repeat of a surface with no material covers.
const PLAIN_TILE: f32 = 2.0;

/// What surfaces wear until (or without) a material.
const FLOOR_PAINT: Color = Color::srgb(0.3, 0.28, 0.26);
const WALL_PAINT: Color = Color::srgb(0.46, 0.44, 0.4);
const TRIM_PAINT: Color = Color::srgb(0.2, 0.17, 0.14);
const DOOR_PAINT: Color = Color::srgb(0.85, 0.45, 0.1);
const POWER_DOOR_PAINT: Color = Color::srgb(0.5, 0.3, 0.8);
const SHUTTER_FRAME_PAINT: Color = Color::srgb(0.2, 0.21, 0.23);
const WATER_PAINT: Color = Color::srgba(0.3, 0.55, 0.6, 0.6);

/// The triangles of a surface being drawn, each face flat.
#[derive(Default)]
struct Surface {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl Surface {
    /// A flat convex face with corners `corners` in order round it, seen from the side `outward`
    /// points to.
    fn face(&mut self, corners: &[Vec3], outward: Vec3, tile: f32) {
        if corners.len() < 3 {
            return;
        }
        // The fan's first triangle with any area says which way round the corners go.
        let Some(normal) = (1..corners.len() - 1).find_map(|i| (corners[i] - corners[0]).cross(corners[i + 1] - corners[0]).try_normalize()) else {
            return;
        };
        let turned = normal.dot(outward) < 0.0;
        let normal = if turned { -normal } else { normal };
        let first = self.positions.len() as u32;
        for &corner in corners {
            self.positions.push(corner.to_array());
            self.normals.push(normal.to_array());
            self.uvs.push(box_uv(corner, normal, tile).to_array());
        }
        for i in 1..corners.len() as u32 - 1 {
            let (a, b) = if turned { (i + 1, i) } else { (i, i + 1) };
            self.indices.extend([first, first + a, first + b]);
        }
    }

    /// The top and the sides of `footprint` taken down to `bottom` under each corner.
    fn slab(&mut self, footprint: &Footprint, bottom: impl Fn(Vec3) -> f32, tile: f32) {
        for triangle in footprint.solid_triangles() {
            self.face(&triangle.0, Vec3::Y, tile);
        }
        for [a, b, inside] in footprint.rim() {
            let edge = flat(b) - flat(a);
            let mut out = Vec2::new(edge.y, -edge.x);
            if out.dot(flat(inside) - flat(a)) > 0.0 {
                out = -out;
            }
            let down = |at: Vec3| at.with_y(bottom(at).min(at.y));
            self.face(&[a, b, down(b), down(a)], Vec3::new(out.x, 0.0, out.y), tile);
        }
    }

    /// A solid with eight corners, round the bottom and then round the top.
    fn block(&mut self, c: &[Vec3; 8], tile: f32) {
        let middle = c.iter().sum::<Vec3>() / 8.0;
        for face in [[0, 1, 2, 3], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]] {
            let corners = face.map(|i| c[i]);
            self.face(&corners, corners.iter().sum::<Vec3>() / 4.0 - middle, tile);
        }
    }

    fn mesh(self) -> Option<Mesh> {
        if self.indices.is_empty() {
            return None;
        }
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
            .with_inserted_indices(Indices::U32(self.indices));
        // Only a normal map wants them, and a surface that can't have them is drawn without.
        let _ = mesh.generate_tangents();
        Some(mesh)
    }
}

/// The most triangles joined into one convex piece, which bounds the work a Map File can ask for.
const MOST_JOINED: usize = 32;

/// A convex piece of a Footprint lying in one plane.
struct Patch {
    corners: Vec<Vec3>,
    triangles: Vec<Triangle>,
}

/// Twice the ground the convex hull of `points` covers.
fn hull_ground(points: &[Vec3]) -> f32 {
    let mut flat: Vec<Vec2> = points.iter().map(|&p| flat(p)).collect();
    flat.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    flat.dedup();
    if flat.len() < 3 {
        return 0.0;
    }
    let mut hull: Vec<Vec2> = Vec::new();
    // The lower side left to right, then the upper side back.
    for pass in 0..2 {
        let start = hull.len();
        let points: Box<dyn Iterator<Item = &Vec2>> = if pass == 0 { Box::new(flat.iter()) } else { Box::new(flat.iter().rev()) };
        for &p in points {
            while hull.len() >= start + 2 && (hull[hull.len() - 1] - hull[hull.len() - 2]).perp_dot(p - hull[hull.len() - 2]) <= 0.0 {
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
    }
    (0..hull.len()).map(|i| hull[i].perp_dot(hull[(i + 1) % hull.len()])).sum::<f32>().abs()
}

impl Patch {
    /// Takes `triangle` in if the two together are one flat convex piece over a flat bottom: it
    /// shares an edge, lies in the same plane, and leaves no notch.
    fn take(&mut self, triangle: &Triangle, bottom: &impl Fn(Vec3) -> f32) -> bool {
        if self.triangles.len() >= MOST_JOINED {
            return false;
        }
        let first = self.triangles[0];
        let new: Vec<Vec3> = triangle.0.into_iter().filter(|c| !self.corners.contains(c)).collect();
        if new.len() != 1 {
            return false;
        }
        let corner = new[0];
        let under = |t: &Triangle| Triangle(t.0.map(|c| c.with_y(bottom(c))));
        if (first.height(flat(corner)) - corner.y).abs() > 1e-4 || (under(&first).height(flat(corner)) - bottom(corner)).abs() > 1e-4 {
            return false;
        }
        let mut corners = self.corners.clone();
        corners.push(corner);
        let covered: f32 = self.triangles.iter().chain([triangle]).map(|t| 2.0 * ground_area(&t.0)).sum();
        if hull_ground(&corners) > covered + 1e-3 {
            return false;
        }
        self.corners = corners;
        self.triangles.push(*triangle);
        true
    }

    /// Its solid, taken down to `bottom` under each corner.
    fn solid(&self, bottom: &impl Fn(Vec3) -> f32) -> Option<Collider> {
        let under: Vec<Vec3> = self.corners.iter().map(|&c| c.with_y(bottom(c).min(c.y))).collect();
        if self.corners.iter().zip(&under).all(|(top, under)| top.y - under.y < 0.01) {
            return None;
        }
        Collider::convex_hull(&[self.corners.as_slice(), &under].concat())
    }
}

/// The solid of `footprint` taken down to `bottom` under each corner. Neighbouring triangles that
/// make one flat convex piece are one solid, so a box is one block with no seam across it to
/// catch on.
fn solid(footprint: &Footprint, bottom: impl Fn(Vec3) -> f32) -> Option<Collider> {
    let mut patches: Vec<Patch> = Vec::new();
    for triangle in footprint.solid_triangles() {
        // Only the latest few are tried: a mesh is listed with neighbours near each other.
        let recent = patches.len().saturating_sub(8);
        if !patches[recent..].iter_mut().any(|patch| patch.take(&triangle, &bottom)) {
            patches.push(Patch { corners: triangle.0.to_vec(), triangles: vec![triangle] });
        }
    }
    let parts: Vec<(Vec3, Quat, Collider)> = patches.iter().filter_map(|patch| Some((Vec3::ZERO, Quat::IDENTITY, patch.solid(&bottom)?))).collect();
    (!parts.is_empty()).then(|| Collider::compound(parts))
}

/// A flat copy of `footprint` at height `y`.
fn flattened(footprint: &Footprint, y: f32) -> Footprint {
    Footprint { vertices: footprint.vertices.iter().map(|&[x, z, _]| [x, z, y]).collect(), triangles: footprint.triangles.clone() }
}

/// How far straight down a ramp's slab reaches: `RAMP_THICKNESS` square to its steepest face.
fn ramp_depth(footprint: &Footprint) -> f32 {
    let steepest = footprint.solid_triangles().map(|triangle| triangle.normal().y).fold(1.0, f32::min);
    RAMP_THICKNESS / steepest.max(PLAYER_GROUND_NORMAL_Y)
}

/// How many metres one repeat of a surface in `material` covers.
fn tile(material: Option<Material>) -> f32 {
    material.map_or(PLAIN_TILE, Material::tile)
}

/// A frame in a Wall's own axes, `at` metres along it and `y` up: x along the Wall.
fn in_wall(run: &Run, at: f32, y: f32) -> Transform {
    let ground = run.point(at, 0.0);
    Transform::from_xyz(ground.x, y, ground.y).with_rotation(run.rotation())
}

struct Spawner<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
    materials: &'a mut Assets<StandardMaterial>,
    paints: HashMap<[u8; 4], Handle<StandardMaterial>>,
}

impl Spawner<'_, '_, '_> {
    fn paint(&mut self, colour: Color) -> Handle<StandardMaterial> {
        let materials = &mut *self.materials;
        self.paints
            .entry(colour.to_srgba().to_u8_array())
            .or_insert_with(|| {
                let alpha_mode = if colour.alpha() < 1.0 { AlphaMode::Blend } else { AlphaMode::Opaque };
                materials.add(StandardMaterial { base_color: colour, perceptual_roughness: 0.9, alpha_mode, ..default() })
            })
            .clone()
    }

    /// Something seen: `surface` in `colour` until `material` (if any) has loaded, then in that.
    fn draw(&mut self, surface: Surface, colour: Color, material: Option<Material>) -> Option<Entity> {
        let mesh = self.meshes.add(surface.mesh()?);
        let paint = self.paint(colour);
        let mut drawn = self.commands.spawn((InRun, Mesh3d(mesh), MeshMaterial3d(paint), Transform::IDENTITY));
        if let Some(material) = material {
            drawn.insert(Textured { material, shape: Shape::Baked });
        }
        Some(drawn.id())
    }

    /// Something solid with nothing drawn.
    fn collide(&mut self, collider: Collider, transform: Transform, layer: GameLayer) {
        self.commands.spawn((InRun, transform, RigidBody::Static, collider, CollisionLayers::new(layer, LayerMask::ALL)));
    }

    /// `footprint`, solid and drawn down to `bottom` under each corner.
    fn slab(&mut self, footprint: &Footprint, bottom: impl Fn(Vec3) -> f32, colour: Color, material: Option<Material>) {
        if let Some(collider) = solid(footprint, &bottom) {
            self.collide(collider, Transform::IDENTITY, GameLayer::World);
        }
        let mut surface = Surface::default();
        surface.slab(footprint, bottom, tile(material));
        self.draw(surface, colour, material);
    }

    /// A flight of steps: solid as the smooth ramp, drawn as level treads, each step's front
    /// astride the ramp's face.
    fn steps(&mut self, footprint: &Footprint, colour: Color, material: Option<Material>) {
        let thick = ramp_depth(footprint);
        if let Some(collider) = solid(footprint, |at| at.y - thick) {
            self.collide(collider, Transform::IDENTITY, GameLayer::World);
        }
        let corners = || footprint.solid_triangles().flat_map(|triangle| triangle.0).map(|corner| corner.y);
        let (low, high) = (corners().fold(f32::INFINITY, f32::min), corners().fold(f32::NEG_INFINITY, f32::max));
        if high - low < 0.01 {
            return;
        }
        let count = ((high - low) / STEP_RISE).round().clamp(1.0, 200.0) as u32;
        let rise = (high - low) / count as f32;
        let mut surface = Surface::default();
        for i in 1..=count {
            let tread = low + rise * i as f32;
            for triangle in footprint.solid_triangles() {
                // The part of the ramp this tread covers.
                let mut part = clip(&triangle.0, |p| p.y - (tread - rise / 2.0));
                if i < count {
                    part = clip(&part, |p| tread + rise / 2.0 - p.y);
                }
                if part.len() < 3 {
                    continue;
                }
                let top: Vec<Vec3> = part.iter().map(|p| p.with_y(tread)).collect();
                surface.face(&top, Vec3::Y, tile(material));
                let middle = top.iter().sum::<Vec3>() / top.len() as f32;
                for (k, &from) in top.iter().enumerate() {
                    let to = top[(k + 1) % top.len()];
                    let out = (from + to) / 2.0 - middle;
                    surface.face(&[from, to, to.with_y(low), from.with_y(low)], out.with_y(0.0), tile(material));
                }
            }
        }
        self.draw(surface, colour, material);
    }

    fn zone(&mut self, id: ZoneId, zone: &Zone, geometry: &Geometry) {
        let material = zone.material.as_deref().and_then(Material::named);
        // A floor over Sunken areas is solid all the way down their sides.
        let own = zone.floor.lowest().unwrap_or(0.0);
        let deepest = zone.sunken.iter().filter_map(Footprint::lowest).map(|low| own - low).fold(0.0, f32::max);
        self.slab(&zone.floor, |at| at.y - FLOOR_THICKNESS - deepest, FLOOR_PAINT, material);
        for sunken in &zone.sunken {
            self.slab(sunken, |at| at.y - FLOOR_THICKNESS, FLOOR_PAINT, material);
        }
        for raised in &zone.raised {
            self.slab(raised, |at| geometry.zones.floor_of(id, flat(at)).unwrap_or(own), FLOOR_PAINT, material);
        }
        for ramp in &zone.ramps {
            let material = ramp.material.as_deref().and_then(Material::named).or(material);
            if ramp.steps {
                self.steps(&ramp.footprint, FLOOR_PAINT, material);
            } else {
                let thick = ramp_depth(&ramp.footprint);
                self.slab(&ramp.footprint, |at| at.y - thick, FLOOR_PAINT, material);
            }
        }
        for pool in zone.pools.iter().filter(|pool| sensible(pool.surface)) {
            let mut surface = Surface::default();
            for triangle in flattened(&pool.footprint, pool.surface).solid_triangles() {
                surface.face(&triangle.0, Vec3::Y, PLAIN_TILE);
            }
            if let Some(water) = self.draw(surface, WATER_PAINT, None) {
                self.commands.entity(water).insert(NotShadowCaster);
            }
        }
        let ceiling = zone.ceiling.unwrap_or(zone.top);
        if !sensible(ceiling) {
            return;
        }
        for infill in &zone.infills {
            // Solid upwards: the Footprint is its foot, and its top is the ceiling.
            let ground = |x: f32, z: f32| (x.to_bits(), z.to_bits());
            let heights: HashMap<_, _> = infill.vertices.iter().map(|&[x, z, y]| (ground(x, z), y)).collect();
            let foot = |at: Vec3| heights.get(&ground(at.x, at.z)).copied().unwrap_or(own);
            self.slab(&flattened(infill, ceiling), foot, WALL_PAINT, None);
        }
        if zone.indoor {
            // Only drawn, so nothing in the Zone (a Jump Pad's arc) can bump it.
            let shallow = zone.sunken.iter().filter(|sunken| sunken.lowest().is_some_and(|low| own - low < OPEN_DEPTH));
            for footprint in std::iter::once(&zone.floor).chain(shallow) {
                let mut surface = Surface::default();
                surface.slab(&flattened(footprint, ceiling + CEILING_THICKNESS), |_| ceiling, PLAIN_TILE);
                for triangle in flattened(footprint, ceiling).solid_triangles() {
                    surface.face(&triangle.0, Vec3::NEG_Y, PLAIN_TILE);
                }
                self.draw(surface, WALL_PAINT, None);
            }
        }
    }

    fn wall(&mut self, map: &MapFile, wall: &BuiltWall) {
        let source = &map.walls[wall.index];
        let material = source.material.as_deref().and_then(Material::named);
        let run = &wall.run;
        let open = source.look.as_deref() == Some(OPEN_LOOK);
        let mut surface = Surface::default();
        for piece in &wall.pieces {
            let corners = piece.corners(run);
            if piece.level() {
                let size = Vec3::new(piece.end - piece.start, piece.top[0] - piece.bottom[0], run.thickness);
                let at = in_wall(run, (piece.start + piece.end) / 2.0, (piece.bottom[0] + piece.top[0]) / 2.0);
                self.collide(Collider::cuboid(size.x, size.y, size.z), at, GameLayer::World);
            } else if let Some(collider) = Collider::convex_hull(&corners) {
                self.collide(collider, Transform::IDENTITY, GameLayer::World);
            }
            if open {
                railing(&mut surface, run, piece, tile(material));
            } else {
                surface.block(&corners, tile(material));
            }
        }
        self.draw(surface, WALL_PAINT, material);
    }

    /// One piece of a Door's or window's look, in the frame of its middle, hidden until `cover`
    /// has loaded: in `paint` if it has one (trim), else in `cover` itself.
    fn veneer(&mut self, piece: &LookPiece, frame: Transform, cover: Material, paint: Option<Color>) -> (Entity, Transform) {
        let local = Transform::from_translation(piece.at).with_rotation(Quat::from_rotation_z(piece.tilt));
        let world = frame * local;
        // Boards are laid with the grain along their length.
        let grain = if paint.is_none() && cover == Material::WeatheredPlanks { Quat::from_rotation_z(std::f32::consts::FRAC_PI_2) } else { Quat::IDENTITY };
        let mesh = self.meshes.add(box_uv_mesh(piece.size, world.translation, world.rotation * grain, cover.tile()));
        let material = self.paint(paint.unwrap_or(TRIM_PAINT));
        let mut drawn = self.commands.spawn((Mesh3d(mesh), MeshMaterial3d(material), local, Visibility::Hidden, Veneer(cover)));
        if paint.is_none() {
            drawn.insert(Textured { material: cover, shape: Shape::Baked });
        }
        (drawn.id(), world)
    }

    fn window(&mut self, window: &BuiltWindow) {
        let (run, cut) = (&window.run, &window.cut);
        let opening = cut.head - cut.bottom;
        let middle = in_wall(run, cut.middle(), cut.bottom + opening / 2.0);
        // The opening above the Sill is solid to the Player only.
        self.collide(Collider::cuboid(cut.width(), opening, run.thickness), middle, GameLayer::Window);
        for piece in door_look::window_frame(cut.width(), opening, run.thickness) {
            let (id, world) = self.veneer(&piece, middle, Material::WeatheredPlanks, Some(TRIM_PAINT));
            // Nothing's child, so it stands in the world.
            self.commands.entity(id).insert((InRun, world));
        }
        self.commands.spawn((InRun, SpawnPoint { zone: window.zone, kind: SpawnKind::Window(window.barrier) }, Transform::from_translation(window.spawn)));
    }

    /// The frame round a gap in a Wall: two jambs and a head, standing just proud of its faces.
    /// Drawn only.
    fn frame(&mut self, run: &Run, cut: &Cut) {
        let proud = Run { thickness: run.thickness + 2.0 * FRAME.y, ..*run };
        let top = cut.head + FRAME.x;
        let mut surface = Surface::default();
        for (start, end, bottom) in [(cut.start - FRAME.x, cut.start, cut.bottom), (cut.end, cut.end + FRAME.x, cut.bottom), (cut.start, cut.end, cut.head)] {
            let bar = Piece { start, end, bottom: [bottom; 2], top: [top; 2] };
            surface.block(&bar.corners(&proud), PLAIN_TILE);
        }
        self.draw(surface, TRIM_PAINT, None);
    }

    /// A Door's slab: solid and drawn as one entity, which opening the Door moves and then hides.
    fn door(&mut self, door: &BuiltDoor) {
        let (run, cut) = (&door.run, &door.cut);
        let size = Vec3::new(cut.width(), cut.head - cut.bottom, DOOR_THICKNESS);
        let at = in_wall(run, cut.middle(), cut.bottom + size.y / 2.0);
        let power = door.kind != DoorKind::Bought;
        let (colour, cover) = if power { (POWER_DOOR_PAINT, Material::RustyCorrugatedIron) } else { (DOOR_PAINT, Material::WeatheredPlanks) };
        let price = (!power).then_some(u64::from(door.cost));
        let mesh = self.meshes.add(box_uv_mesh(size, at.translation, at.rotation, cover.tile()));
        let paint = self.paint(colour);
        let entity = self
            .commands
            .spawn((
                InRun,
                Mesh3d(mesh),
                MeshMaterial3d(paint),
                Textured { material: cover, shape: Shape::Baked },
                at,
                Visibility::default(),
                RigidBody::Static,
                Collider::cuboid(size.x, size.y, size.z),
                CollisionLayers::new(GameLayer::World, LayerMask::ALL),
                Door { joins: door.joins, price, open: false, gate: None },
            ))
            .id();
        let buyable = |prompt: &str| Buyable { use_point: at.translation, prompt: prompt.into(), price, range: DOOR_USE_RANGE };
        match door.kind {
            DoorKind::Bought => {
                self.commands.entity(entity).insert(buyable(""));
            }
            // It can't be bought either, but its Prompt says what opens it, and the Use key buzzes.
            DoorKind::Linked => {
                self.commands.entity(entity).insert((OpensOnLinks, buyable(LINKED_DOOR_PROMPT), Refused));
            }
            DoorKind::Power => {}
        }
        let (pieces, frame) = if power { (door_look::shutter(size), SHUTTER_FRAME_PAINT) } else { (door_look::boarded(size), TRIM_PAINT) };
        for piece in pieces {
            let (child, _) = self.veneer(&piece, at, cover, (piece.part == Part::Frame).then_some(frame));
            self.commands.entity(entity).add_child(child);
        }
        self.frame(run, cut);
    }
}

/// An open railing over a piece's solid block: a top rail, a mid rail and posts.
fn railing(surface: &mut Surface, run: &Run, piece: &Piece, tile: f32) {
    let thin = Run { thickness: RAIL, ..*run };
    for share in [1.0, 0.5] {
        let bottom = [0, 1].map(|end| piece.bottom[end] + (piece.top[end] - piece.bottom[end]) * share - RAIL);
        let rail = Piece { bottom, top: bottom.map(|y| y + RAIL), ..*piece };
        surface.block(&rail.corners(&thin), tile);
    }
    let length = piece.end - piece.start;
    let posts = (length / POST_GAP).ceil().clamp(1.0, 10_000.0) as usize;
    for k in 0..=posts {
        let share = k as f32 / posts as f32;
        let at = piece.start + length * share;
        let [bottom, top] = [piece.bottom, piece.top].map(|y| y[0] + (y[1] - y[0]) * share);
        let post = Piece { start: at - POST / 2.0, end: at + POST / 2.0, bottom: [bottom; 2], top: [top; 2] };
        surface.block(&post.corners(&Run { thickness: POST, ..*run }), tile);
    }
}

/// Builds `map`'s floors, ceilings, Walls, windows and Doors, as `geometry` (its own) has them
/// worked out. Everything goes with the Run.
pub fn spawn(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, map: &MapFile, geometry: &Geometry) {
    let mut spawner = Spawner { commands, meshes, materials, paints: HashMap::new() };
    for (i, zone) in map.zones.iter().enumerate().take(usize::from(u8::MAX) + 1) {
        spawner.zone(ZoneId(i as u8), zone, geometry);
    }
    for ground in &map.ground {
        let material = ground.material.as_deref().and_then(Material::named);
        spawner.slab(&ground.footprint, |at| at.y - FLOOR_THICKNESS, FLOOR_PAINT, material);
    }
    for wall in &geometry.walls {
        spawner.wall(map, wall);
    }
    for window in &geometry.windows {
        spawner.window(window);
    }
    for door in &geometry.doors {
        spawner.door(door);
    }
    for opening in &geometry.openings {
        spawner.frame(&opening.run, &opening.cut);
    }
}
