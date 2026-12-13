//! What the editor shows of the Map, built afresh from the owned `MapFile` after every change.
//! The floors, Walls, windows and Doors are built by the Map File geometry's own `spawn`; the
//! rest is drawn as plain shapes. Everything is dropped and its assets freed at the next rebuild.

use std::collections::HashMap;

use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;

use crate::maps::custom_assets;
use crate::maps::geometry::{Geometry, spawn};
use crate::maps::map::textures::{Material, Shape, Textured};
use crate::maps::validate::MachineList;
use crate::state::InRun;
use crate::storage::map_file::model::{MapFile, SpawnKind};

use super::Editor;
use super::item::{self, Bounds, Item, MACHINE_LISTS, NavList};
use super::ops;

/// Everything the preview draws. (What the geometry's `spawn` builds is `InRun`, and nothing else
/// is while the editor is open, so it goes with these.)
#[derive(Component)]
pub struct Previewed;

/// The version of the Map the preview shows, and how.
#[derive(Resource, Default)]
pub struct Shown(Option<(u64, bool)>);

fn prop_material(model: &str) -> Material {
    match model {
        "Crate" | "Table" | "Bench" | "Counter" | "Shelf" | "Catalogue" | "Ladder" => Material::WeatheredPlanks,
        "Altar" | "Headstone" => Material::RockWall08,
        "Pillar" => Material::PlasteredStoneWall,
        "Rubble" => Material::BrokenWall,
        _ => Material::RustyMetal02,
    }
}

fn machine_colour(list: MachineList) -> Color {
    match list {
        MachineList::PerkMachine => Color::srgb(0.8, 0.2, 0.2),
        MachineList::PackAPunch => Color::srgb(0.55, 0.2, 0.75),
        MachineList::PowerSwitch => Color::srgb(0.95, 0.8, 0.1),
        MachineList::BoxLocation => Color::srgb(0.15, 0.55, 0.9),
        MachineList::WallWeapon => Color::srgb(0.9, 0.9, 0.85),
        MachineList::EquipmentWall => Color::srgb(0.5, 0.75, 0.35),
        MachineList::Trap => Color::srgb(0.9, 0.5, 0.1),
        MachineList::Teleporter => Color::srgb(0.2, 0.85, 0.8),
        MachineList::Zipline | MachineList::JumpPad | MachineList::Generator => Color::srgb(0.5, 0.5, 0.5),
    }
}

fn spawn_colour(kind: SpawnKind) -> Color {
    match kind {
        SpawnKind::Riser => Color::srgb(0.2, 0.8, 0.2),
        SpawnKind::Wading => Color::srgb(0.2, 0.5, 0.8),
        SpawnKind::Hellhound => Color::srgb(0.9, 0.35, 0.05),
        SpawnKind::Special => Color::srgb(0.8, 0.1, 0.8),
        SpawnKind::Vent => Color::srgb(0.35, 0.35, 0.4),
    }
}

struct Painter<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    materials: &'a mut Assets<StandardMaterial>,
    paints: HashMap<([u8; 4], bool), Handle<StandardMaterial>>,
    cube: Handle<Mesh>,
    ball: Handle<Mesh>,
    /// Where the Player's own models can be loaded from, if they can be.
    models: Option<&'a AssetServer>,
}

impl Painter<'_, '_, '_> {
    fn paint(&mut self, colour: Color, glows: bool) -> Handle<StandardMaterial> {
        let materials = &mut *self.materials;
        self.paints
            .entry((colour.to_srgba().to_u8_array(), glows))
            .or_insert_with(|| {
                let emissive = if glows { LinearRgba::from(colour) * 3.0 } else { LinearRgba::BLACK };
                materials.add(StandardMaterial { base_color: colour, emissive, perceptual_roughness: 0.85, ..default() })
            })
            .clone()
    }

    fn shape(&mut self, mesh: Handle<Mesh>, transform: Transform, colour: Color, glows: bool) -> Entity {
        let paint = self.paint(colour, glows);
        self.commands.spawn((Previewed, Mesh3d(mesh), MeshMaterial3d(paint), transform)).id()
    }

    fn block(&mut self, bounds: Bounds, colour: Color) -> Entity {
        let transform = Transform::from_translation(bounds.centre).with_rotation(bounds.rotation()).with_scale(bounds.half * 2.0);
        self.shape(self.cube.clone(), transform, colour, false)
    }

    fn textured(&mut self, bounds: Bounds, colour: Color, material: Material) {
        let id = self.block(bounds, colour);
        self.commands.entity(id).insert(Textured { material, shape: Shape::Cuboid });
    }

    /// A pale plate on the front of a box standing facing `way`.
    fn front(&mut self, bounds: Bounds, way: Vec2) {
        let way = Vec3::new(way.x, 0.0, way.y);
        // How far out the box's face is that way.
        let local = bounds.rotation().inverse() * way;
        let reach = (local.abs() * bounds.half).element_sum();
        let transform = Transform::from_translation(bounds.centre + way * (reach + 0.02) + Vec3::Y * bounds.half.y * 0.4)
            .looking_to(way, Vec3::Y)
            .with_scale(Vec3::new(0.35, 0.12, 0.03));
        self.shape(self.cube.clone(), transform, Color::srgb(1.0, 0.95, 0.6), true);
    }

    fn marker(&mut self, at: Vec3, radius: f32, colour: Color) {
        let id = self.shape(self.ball.clone(), Transform::from_translation(at).with_scale(Vec3::splat(radius)), colour, true);
        self.commands.entity(id).insert((NotShadowCaster, NotShadowReceiver));
    }

    fn map(&mut self, map: &MapFile, geometry: &Geometry) {
        let shape = |item: Item| item::bounds(map, geometry, item);
        for (i, block) in map.blocks.iter().enumerate() {
            let Some(bounds) = shape(Item::Block(i)) else { continue };
            let colour = Color::srgb(block.paint[0], block.paint[1], block.paint[2]);
            match block.material.as_deref().and_then(Material::named) {
                Some(material) => self.textured(bounds, colour, material),
                None => {
                    self.block(bounds, colour);
                }
            }
        }
        for (i, prop) in map.props.iter().enumerate() {
            let Some(bounds) = shape(Item::Prop(i)) else { continue };
            // The real model, where it can be loaded; without a loader it stays a box.
            if let (Some(server), Some(asset)) = (self.models, custom_assets::model_asset(map, &prop.model)) {
                let scene = server.load(GltfAssetLabel::Scene(0).from_asset(custom_assets::path_of(asset)));
                let turn = Quat::from_rotation_y(prop.at.yaw);
                self.commands.spawn((Previewed, WorldAssetRoot(scene), Transform::from_translation(Vec3::from(prop.at.at)).with_rotation(turn).with_scale(Vec3::splat(prop.scale))));
                continue;
            }
            self.textured(bounds, Color::srgb(0.55, 0.42, 0.28), prop_material(&prop.model));
            self.front(bounds, ops::prop_facing(prop));
        }
        for list in MACHINE_LISTS {
            for (i, machine) in item::machines(map, list).iter().enumerate() {
                let Some(bounds) = shape(Item::Machine(list, i)) else { continue };
                self.block(bounds, machine_colour(list));
                if matches!(list, MachineList::PerkMachine | MachineList::BoxLocation | MachineList::PowerSwitch) {
                    self.front(bounds, Vec2::new(machine.at.yaw.sin(), machine.at.yaw.cos()));
                }
            }
        }
        if let (Some(bounds), Some(mainframe)) = (shape(Item::Mainframe), &map.machines.mainframe) {
            self.block(bounds, Color::srgb(0.1, 0.6, 0.55));
            self.front(bounds, Vec2::new(mainframe.at.yaw.sin(), mainframe.at.yaw.cos()));
            self.marker(Vec3::from(mainframe.arrival) + Vec3::Y * 0.2, 0.2, Color::srgb(0.2, 0.85, 0.8));
        }
        for spawn in &map.spawn_points {
            let at = Vec3::from(spawn.at.at);
            self.marker(at + Vec3::Y * 0.25, 0.22, spawn_colour(spawn.kind));
        }
        for seat in &map.seats {
            let at = Vec3::from(seat.at);
            self.marker(at + Vec3::Y * 0.3, 0.3, Color::srgb(0.25, 0.4, 1.0));
            self.marker(at + Vec3::Y * 1.5, 0.18, Color::srgb(0.25, 0.4, 1.0));
        }
        for (i, lamp) in map.lamps.iter().enumerate() {
            let at = Vec3::from(lamp.at);
            let tint = lamp
                .zone
                .map(usize::from)
                .or_else(|| geometry.zone_at(at).map(|zone| zone.0.into()))
                .and_then(|zone| map.zones.get(zone)?.dressing.as_ref())
                .map_or(Color::srgb(1.0, 0.85, 0.6), |dressing| Color::srgb(dressing.paint.light[0], dressing.paint.light[1], dressing.paint.light[2]));
            if item::bounds(map, geometry, Item::Lamp(i)).is_some() {
                self.marker(at, 0.14, tint);
                self.commands.spawn((Previewed, PointLight { color: tint, intensity: 120_000.0, range: 14.0, ..default() }, Transform::from_translation(at - Vec3::Y * 0.3)));
            }
        }
        for list in NavList::ALL {
            for &at in list.nodes(map) {
                self.marker(Vec3::from(at) + Vec3::Y * 0.15, 0.12, Color::srgb(1.0, 1.0, 0.2));
            }
        }
    }
}

/// Rebuilds the preview when the Map (or whether ceilings are shown) has changed.
pub fn rebuild(
    mut commands: Commands,
    editor: Res<Editor>,
    mut shown: ResMut<Shown>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Option<Res<AssetServer>>,
    old: Query<Entity, (Or<(With<InRun>, With<Previewed>)>, Without<ChildOf>)>,
) {
    let wanted = (editor.doc.revision(), editor.ceilings);
    if shown.0 == Some(wanted) {
        return;
    }
    shown.0 = Some(wanted);
    for entity in &old {
        commands.entity(entity).despawn();
    }
    custom_assets::register(editor.doc.dir(), &editor.doc.map().assets);
    build(&mut commands, &mut meshes, &mut materials, editor.doc.map(), editor.ceilings, server.as_deref());
}

/// Builds the preview of `map`.
pub fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, map: &MapFile, ceilings: bool, models: Option<&AssetServer>) {
    let geometry = Geometry::new(map);
    if ceilings {
        spawn::spawn(commands, meshes, materials, map, &geometry);
    } else {
        // Without them the editor can look down into every room.
        let mut open = map.clone();
        open.zones.iter_mut().for_each(|zone| zone.indoor = false);
        spawn::spawn(commands, meshes, materials, &open, &geometry);
    }
    let cube = meshes.add(Cuboid::from_length(1.0));
    let ball = meshes.add(Sphere::new(1.0));
    Painter { commands, materials, paints: HashMap::new(), cube, ball, models }.map(map, &geometry);
}

/// Takes the preview down as the editor closes, and forgets it.
pub fn clear(mut commands: Commands, mut shown: ResMut<Shown>, old: Query<Entity, (Or<(With<InRun>, With<Previewed>)>, Without<ChildOf>)>) {
    shown.0 = None;
    for entity in &old {
        commands.entity(entity).despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::doc::tests::greybox;

    #[test]
    fn rebuilding_after_a_change_leaves_nothing_of_the_last_build_behind() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .insert_resource(Editor::new(greybox()))
            .init_resource::<Shown>()
            .add_systems(Update, rebuild);
        let count = |app: &mut App| {
            for _ in 0..4 {
                app.update();
            }
            let world = app.world_mut();
            (world.query::<()>().iter(world).count(), world.resource::<Assets<Mesh>>().len(), world.resource::<Assets<StandardMaterial>>().len())
        };
        let first = count(&mut app);
        assert!(first.0 > 300 && first.1 > 20, "{first:?}");
        for step in 1..20 {
            app.world_mut().resource_mut::<Editor>().doc.edit(|map| ops::translate(map, Item::Prop(0), Vec3::X * 0.01 * step as f32));
            assert_eq!(count(&mut app), first, "after {step} changes");
        }
    }
}
