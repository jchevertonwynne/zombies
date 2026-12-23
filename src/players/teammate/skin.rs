//! Teammates' skinned bodies: a MakeHuman soldier on the Zombies' skeleton (`assets/players/survivor/`,
//! made by `tools/player`), with a vest in their Seat's colour. It stands in for the box body once its
//! files have loaded; with one missing, failed, or in headless runs, the boxes stay.
//!
//! There are no clips. The box rig still works out every pose (`animate`) with its boxes hidden, and
//! each bone is set from its pivots: the spine and head turn as they do, the hands reach for the Weapon
//! (or for whatever the box arm's end holds) and the feet for the floor, the elbows and knees bending
//! to suit. So a pose, a Weapon and a prop are where they always were, whichever body wears them.

use std::f32::consts::PI;

use bevy::camera::visibility::NoFrustumCulling;
use bevy::gltf::Gltf;
use bevy::prelude::*;

use super::{ARM, LEG, LEG_X, Rig, SHOULDER_X, SHOULDER_Y, Seat, smoothstep};
use crate::enemies::zombie::skin::{Joint, Skeleton, read_skeleton};
use crate::storage::assets::has;
use crate::tuning::STARTING_WEAPON;
use crate::weapons::gun_model::GunModels;

const BODY: &str = "players/survivor/survivor.glb";
const MAPS: [&str; 3] =
    ["players/survivor/skin/color.ktx2", "players/survivor/shirt/color.ktx2", "players/survivor/pants/color.ktx2"];

/// Added to where the Weapon sits on the box body, for a real one's higher shoulders and shorter reach.
pub(super) const GUN_LIFT: Vec3 = Vec3::new(0.0, 0.1, 0.08);
/// How far past the wrist a hand closes round something.
const HAND: f32 = 0.09;
/// How far a palm stands off the middle of what it holds.
const PALM: f32 = 0.03;
/// The ankle's height over the sole.
const ANKLE: f32 = 0.104;
/// How high a foot lifts as it swings forward.
const STEP_LIFT: f32 = 0.13;

/// The body's files, once they're loaded.
#[derive(Resource, Default)]
pub(super) enum Survivor {
    #[default]
    Absent,
    Loading {
        body: Handle<Gltf>,
        images: [Handle<Image>; 3],
    },
    Ready {
        scene: Handle<WorldAsset>,
        looks: Looks,
    },
}

/// The materials every teammate shares: all but the vest's.
#[derive(Clone)]
pub(super) struct Looks {
    skin: Handle<StandardMaterial>,
    shirt: Handle<StandardMaterial>,
    pants: Handle<StandardMaterial>,
    kit: Handle<StandardMaterial>,
    helmet: Handle<StandardMaterial>,
    lens: Handle<StandardMaterial>,
}

/// A box of the box body, hidden once its Player has a skinned one.
#[derive(Component)]
pub(super) struct BoxPart(pub Entity);

/// A Player's skinned body, on the scene's root.
#[derive(Component)]
pub(super) struct SkinRoot {
    player: Entity,
    vest: Handle<StandardMaterial>,
}

/// A Player who wears a skinned body.
#[derive(Component)]
pub(super) struct Skinned;

pub(super) fn load(mut survivor: ResMut<Survivor>, asset_server: Option<Res<AssetServer>>) {
    let Some(asset_server) = asset_server else { return };
    if has(BODY) && MAPS.iter().all(|map| has(map)) {
        *survivor = Survivor::Loading { body: asset_server.load(BODY), images: MAPS.map(|map| asset_server.load(map)) };
    }
}

/// Makes the materials once everything has loaded.
pub(super) fn prepare(
    mut survivor: ResMut<Survivor>,
    asset_server: Option<Res<AssetServer>>,
    gltfs: Option<Res<Assets<Gltf>>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (Some(asset_server), Some(gltfs)) = (asset_server, gltfs) else { return };
    let Survivor::Loading { body, images } = &*survivor else { return };
    let mut ids = std::iter::once(body.id().untyped()).chain(images.iter().map(|image| image.id().untyped()));
    if ids.any(|id| matches!(asset_server.load_state(id), bevy::asset::LoadState::Failed(_))) {
        warn!("a teammate's body failed to load, staying boxes");
        *survivor = Survivor::Absent;
        return;
    }
    if !asset_server.is_loaded_with_dependencies(body) || !images.iter().all(|image| asset_server.is_loaded_with_dependencies(image)) {
        return;
    }
    let Some(scene) = gltfs.get(body).and_then(|file| file.scenes.first().cloned()) else { return };
    let mut mapped = |image: &Handle<Image>, roughness: f32| {
        materials.add(StandardMaterial {
            base_color_texture: Some(image.clone()),
            perceptual_roughness: roughness,
            reflectance: 0.25,
            ..default()
        })
    };
    let [skin, shirt, pants] = [mapped(&images[0], 0.7), mapped(&images[1], 0.95), mapped(&images[2], 0.95)];
    let mut flat = |colour: Color, metallic: f32, roughness: f32| {
        materials.add(StandardMaterial { base_color: colour, metallic, perceptual_roughness: roughness, cull_mode: None, double_sided: true, ..default() })
    };
    let looks = Looks {
        skin,
        shirt,
        pants,
        kit: flat(Color::srgb(0.2, 0.15, 0.1), 0.0, 0.85),
        helmet: flat(Color::srgb(0.24, 0.27, 0.17), 0.2, 0.6),
        lens: flat(Color::srgb(0.03, 0.03, 0.04), 0.4, 0.15),
    };
    *survivor = Survivor::Ready { scene, looks };
}

/// Puts the body on each teammate who hasn't one, and hides their boxes.
pub(super) fn attach(
    mut commands: Commands,
    survivor: Res<Survivor>,
    mut bodies: Query<(Entity, &mut Rig, &Seat), Without<Skinned>>,
    mut boxes: Query<(&BoxPart, &mut Visibility)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Survivor::Ready { scene, .. } = &*survivor else { return };
    for (player, mut rig, seat) in &mut bodies {
        let vest = materials.add(StandardMaterial {
            base_color: seat.colour(),
            perceptual_roughness: 0.9,
            reflectance: 0.2,
            cull_mode: None,
            double_sided: true,
            ..default()
        });
        rig.gun_lift = GUN_LIFT;
        let root = rig.root;
        commands.entity(player).insert(Skinned);
        commands.spawn((
            Name::new("Teammate body"),
            SkinRoot { player, vest },
            WorldAssetRoot(scene.clone()),
            Transform::from_rotation(facing()),
            Visibility::default(),
            ChildOf(root),
        ));
        for (part, mut visibility) in &mut boxes {
            if part.0 == player {
                *visibility = Visibility::Hidden;
            }
        }
    }
}

/// Dresses each mesh of a new body by its material's name.
pub(super) fn dress(
    mut commands: Commands,
    survivor: Res<Survivor>,
    meshes: Query<(Entity, &Name), Added<Mesh3d>>,
    parents: Query<&ChildOf>,
    roots: Query<&SkinRoot>,
) {
    let Survivor::Ready { looks, .. } = &*survivor else { return };
    for (entity, name) in &meshes {
        let Some(root) = parents.iter_ancestors(entity).find_map(|at| roots.get(at).ok()) else { continue };
        let material = [
            ("SurvivorVest", &root.vest),
            ("SurvivorKit", &looks.kit),
            ("SurvivorHelmet", &looks.helmet),
            ("SurvivorLens", &looks.lens),
            ("ZombieShirt", &looks.shirt),
            ("ZombiePants", &looks.pants),
        ]
        .into_iter()
        .find(|(of, _)| name.contains(of))
        .map_or(&looks.skin, |(_, material)| material);
        // Its bounds are the T pose's, and lying down is nowhere near them.
        commands.entity(entity).try_insert((MeshMaterial3d(material.clone()), NoFrustumCulling));
    }
}

/// Reads each new body's skeleton once its scene has spawned.
pub(super) fn read_skeletons(
    mut commands: Commands,
    roots: Query<(Entity, &Children), (With<SkinRoot>, Without<Skeleton>)>,
    nodes: Query<(&Name, &Transform, Option<&Children>)>,
) {
    for (root, top) in &roots {
        if let Some(skeleton) = read_skeleton(top.iter(), &nodes) {
            commands.entity(root).try_insert(skeleton);
        }
    }
}

/// The model faces +Z, and a Player -Z.
fn facing() -> Quat {
    Quat::from_rotation_y(PI)
}

/// What the box body is doing, off its pivots: all in the Player's own frame, from between their feet.
#[derive(Debug, Clone, Copy)]
struct Stand {
    hips_y: f32,
    /// How the whole body tips, then its trunk, head and arms on that, each from the last but the
    /// head and aim, which both turn on the trunk.
    tilt: Quat,
    torso: Quat,
    head: Quat,
    aim: Quat,
    arms: [Quat; 2],
    legs: [Quat; 2],
    /// Where the Weapon sits against the shoulders.
    gun: Vec3,
    /// Where the left hand, then the right, holds it, from its receiver.
    holds: [Vec3; 2],
    /// Which hands are on it. A hand that isn't goes where the box arm's does.
    gripping: [bool; 2],
    /// How far each foot is off the floor, mid-stride.
    lift: [f32; 2],
}

impl Stand {
    /// Where a point on the box body's trunk is, from the hips' pivot.
    fn on_trunk(&self, at: Vec3) -> Vec3 {
        Vec3::Y * self.hips_y + self.tilt * (self.torso * at)
    }

    /// Where a hand goes.
    fn hand(&self, side: usize) -> Vec3 {
        let held = if self.gripping[side] {
            self.gun + self.holds[side]
        } else {
            Vec3::X * mirror(side) * SHOULDER_X + self.arms[side] * (Vec3::NEG_Y * ARM.y)
        };
        self.on_trunk(Vec3::Y * SHOULDER_Y + self.aim * held)
    }

    /// Which way a palm faces: round the grip from the right, under the fore-end from the left, and
    /// inward for a hand with no Weapon in it.
    fn palm(&self, side: usize) -> Vec3 {
        let turned = match (side, self.gripping[side]) {
            (0, true) => Vec3::new(0.5, 1.0, 0.0),
            (_, true) => Vec3::new(-1.0, 0.0, -0.2),
            _ => Vec3::new(-mirror(side), -0.5, 0.0),
        };
        self.tilt * (self.torso * (self.aim * turned.normalize()))
    }

    /// How far it lies down, 0 upright to 1 along the floor.
    fn lying(&self) -> f32 {
        smoothstep((self.tilt.angle_between(Quat::IDENTITY) - 0.4) / 0.6)
    }
}

/// -1 for the left side, 1 for the right.
fn mirror(side: usize) -> f32 {
    if side == 0 { -1.0 } else { 1.0 }
}

/// Two bones of lengths `upper` and `lower` from `from` reaching for `to`, bending toward `pole`:
/// which way each points. Out of reach, they lie straight along the way there.
fn reach(from: Vec3, to: Vec3, upper: f32, lower: f32, pole: Vec3) -> [Vec3; 2] {
    let along = (to - from).normalize_or(Vec3::NEG_Y);
    let far = from.distance(to).clamp((upper - lower).abs() + 0.02, (upper + lower) * 0.999);
    let a = (upper * upper - lower * lower + far * far) / (2.0 * far);
    let out = (upper * upper - a * a).max(0.0).sqrt();
    let side = pole.reject_from_normalized(along).normalize_or(along.any_orthonormal_vector());
    let joint = along * a + side * out;
    [joint.normalize(), (along * far - joint).normalize()]
}

/// The turn from rest that lays a hand resting palm down along `rest` out along `along`, its palm as
/// near to `palm` as that lets it.
fn laid_along(rest: Vec3, along: Vec3, palm: Vec3) -> Quat {
    let basis = |along: Vec3, palm: Vec3| {
        let palm = palm.reject_from_normalized(along).normalize_or(along.any_orthonormal_vector());
        Mat3::from_cols(along, palm, along.cross(palm))
    };
    Quat::from_mat3(&(basis(along, palm) * basis(rest, Vec3::NEG_Y).transpose()))
}

/// Every joint's local transform for a body standing as `stand` says.
fn posed(joints: &[Joint], stand: &Stand) -> Vec<Transform> {
    let frame = facing();
    // From the Player's frame to the model's: a place, and a turn.
    let place = |at: Vec3| frame.inverse() * at;
    let turn = |turn: Quat| frame.inverse() * turn * frame;
    let named = |name: &str| joints.iter().position(|joint| joint.name == name);
    let length = |name: &str| named(name).map_or(0.3, |i| joints[i].rest.translation.length());
    let lying = stand.lying();
    let face_down = (stand.tilt * Vec3::NEG_Z).y < 0.0;
    let trunk = stand.tilt * stand.torso;
    let mut global: Vec<Transform> = Vec::with_capacity(joints.len());
    let mut locals = Vec::with_capacity(joints.len());
    // Which way each forearm and shin points, and how each hand is turned from rest.
    let mut second = [Vec3::NEG_Y; 4];
    let mut hands = [Quat::IDENTITY; 2];
    for joint in joints {
        let parent = joint.parent.map_or(Transform::IDENTITY, |p| global[p]);
        let mut now = parent * joint.rest;
        let side = usize::from(joint.name.ends_with("_r"));
        let suffix = if side == 0 { "_l" } else { "_r" };
        let rest_dir = (joint.rest_global * joint.axis).normalize();
        let bare = joint.name.trim_end_matches(suffix);
        let spine = |share: f32| turn(stand.tilt * Quat::IDENTITY.slerp(stand.torso, share)) * joint.rest_global;
        match bare {
            "pelvis" => {
                let rest = joint.rest_global;
                let height = parent.translation.y + (parent * joint.rest).translation.y;
                now.translation = Vec3::Y * (stand.hips_y * height / LEG.y);
                now.rotation = turn(stand.tilt) * rest;
            }
            "spine_01" => now.rotation = spine(1.0 / 3.0),
            "spine_02" => now.rotation = spine(2.0 / 3.0),
            "spine_03" => now.rotation = spine(1.0),
            "Head" => now.rotation = turn(trunk * stand.head) * joint.rest_global,
            "upperarm" => {
                let long = length(&format!("lowerarm{suffix}")) + length(&format!("hand{suffix}")) + HAND;
                let mut to = place(stand.hand(side));
                // The left hand slides back along the Weapon until the arm reaches it.
                let mut held = *stand;
                while side == 0 && stand.gripping[0] && held.holds[0].z < stand.holds[1].z && to.distance(now.translation) > long * 0.97 {
                    held.holds[0].z += 0.02;
                    to = place(held.hand(side));
                }
                let pole = place(trunk * Vec3::new(mirror(side) * 0.6, -1.0, 0.1));
                let bones = [length(&format!("lowerarm{suffix}")), length(&format!("hand{suffix}"))];
                let palm = place(stand.palm(side));
                // The hand lies on along the forearm, so where the wrist goes and which way the
                // forearm points are found together.
                let mut limb = reach(now.translation, to, bones[0], bones[1], pole);
                for _ in 0..6 {
                    let wrist = to - limb[1] * HAND - palm.reject_from_normalized(limb[1]).normalize_or_zero() * PALM;
                    limb = reach(now.translation, wrist, bones[0], bones[1], pole);
                }
                let [upper, lower] = limb;
                second[side] = lower;
                now.rotation = Quat::from_rotation_arc(rest_dir, upper) * joint.rest_global;
            }
            "lowerarm" | "hand" => {
                // Palms down at rest. The forearm takes half of the hand's turn.
                let held = laid_along(rest_dir, second[side], place(stand.palm(side)));
                let laid = if bare == "hand" { held } else { Quat::from_rotation_arc(rest_dir, second[side]).slerp(held, 0.5) };
                hands[side] = laid;
                now.rotation = laid * joint.rest_global;
            }
            "thigh" => {
                let hung = Vec3::X * mirror(side) * LEG_X + stand.legs[side] * (Vec3::NEG_Y * LEG.y);
                let foot = Vec3::Y * stand.hips_y + stand.tilt * hung;
                let hip = frame * now.translation;
                let (upper, lower) = (length(&format!("calf{suffix}")), length(&format!("foot{suffix}")));
                // Standing, the sole is where the box leg's end is, on the floor or off it; lying, the
                // leg runs the way the box leg does.
                let standing = Vec3::new(hip.x, foot.y.max(0.0) + ANKLE + stand.lift[side], foot.z * 0.8);
                let along = hip + stand.tilt * (stand.legs[side] * Vec3::NEG_Y) * (upper + lower) * 0.97;
                // A crawl's kick stays on the floor.
                let along = along.with_y(along.y.max(0.07));
                let ankle = standing.lerp(along, lying);
                // Knees bend forward; face down, that is the floor, so they splay.
                let knee = (stand.tilt * Vec3::NEG_Z).lerp(Vec3::X * mirror(side), if face_down { lying } else { 0.0 });
                let [thigh, shin] = reach(now.translation, place(ankle), upper, lower, place(knee));
                second[2 + side] = shin;
                now.rotation = Quat::from_rotation_arc(rest_dir, thigh) * joint.rest_global;
            }
            "calf" => now.rotation = Quat::from_rotation_arc(rest_dir, second[2 + side]) * joint.rest_global,
            "foot" => {
                // Flat to the floor, the toes dropping as it lifts; lying, along with the body.
                let flat = Quat::from_rotation_x(-stand.lift[side] * 3.0);
                // Face down, the toes point back along the floor.
                let pointed = if face_down { Quat::from_rotation_x(-1.3) } else { Quat::IDENTITY };
                now.rotation = turn(flat.slerp(stand.tilt * pointed, lying)) * joint.rest_global;
            }
            finger => {
                let bend = match finger.rsplit('_').find_map(|part| part.parse::<u32>().ok()) {
                    Some(1) => 0.8,
                    Some(2) => 1.7,
                    Some(3) => 2.3,
                    _ => 0.0,
                };
                let is_finger = ["index", "middle", "ring", "pinky"].iter().any(|name| finger.starts_with(name));
                if is_finger && bend > 0.0 {
                    // At rest they lie straight out along X, palm down.
                    now.rotation = hands[side] * Quat::from_rotation_z(mirror(side) * bend) * joint.rest_global;
                }
            }
        }
        locals.push(Transform {
            translation: if bare == "pelvis" {
                parent.rotation.inverse() * (now.translation - parent.translation)
            } else {
                joint.rest.translation
            },
            rotation: parent.rotation.inverse() * now.rotation,
            scale: joint.rest.scale,
        });
        global.push(now);
    }
    locals
}

/// Sets every bone of each body from the pivots of its box rig.
pub(super) fn pose_skins(
    skins: Query<(&SkinRoot, &Skeleton)>,
    rigs: Query<&Rig>,
    mut transforms: Query<&mut Transform>,
    visible: Query<&Visibility>,
    guns: Res<GunModels>,
) {
    for (root, skeleton) in &skins {
        let Ok(rig) = rigs.get(root.player) else { continue };
        let of = |entity: Entity| transforms.get(entity).copied().unwrap_or_default();
        let hips = of(rig.hips);
        let held = rig.shown.as_ref().map_or(STARTING_WEAPON, |held| held.id);
        let armed = visible.get(rig.gun).is_ok_and(|visibility| *visibility != Visibility::Hidden);
        let crawling = hips.rotation.angle_between(Quat::IDENTITY) > 0.4;
        let stride = if crawling { 0.0 } else { (rig.speed / 1.5).min(1.0) };
        let lift = STEP_LIFT * stride * rig.phase.cos();
        let stand = Stand {
            hips_y: hips.translation.y,
            tilt: hips.rotation,
            torso: of(rig.torso).rotation,
            head: of(rig.head).rotation,
            aim: of(rig.aim).rotation,
            arms: rig.arms.map(|arm| of(arm).rotation),
            legs: rig.legs.map(|leg| of(leg).rotation),
            gun: of(rig.gun).translation,
            holds: guns.hands(held),
            gripping: [armed && rig.action != super::Action::Reload, armed],
            lift: [lift.max(0.0), (-lift).max(0.0)],
        };
        for (&bone, local) in skeleton.entities.iter().zip(posed(&skeleton.joints, &stand)) {
            if let Ok(mut transform) = transforms.get_mut(bone) {
                *transform = local;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Doing, Pose, Stance, body};
    use super::*;
    use crate::players::teammate::Action;

    /// The real skeleton, off the body's own file.
    fn joints() -> Vec<Joint> {
        let bytes = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join(BODY)).unwrap();
        let length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let file: serde_json::Value = serde_json::from_slice(&bytes[20..20 + length]).unwrap();
        let nodes = file["nodes"].as_array().unwrap();
        let children = |i: usize| -> Vec<usize> {
            nodes[i]["children"].as_array().map(|list| list.iter().map(|c| c.as_u64().unwrap() as usize).collect()).unwrap_or_default()
        };
        let floats = |i: usize, key: &str| -> Option<Vec<f32>> {
            nodes[i][key].as_array().map(|list| list.iter().map(|x| x.as_f64().unwrap() as f32).collect())
        };
        let mut joints: Vec<Joint> = Vec::new();
        let root = nodes.iter().position(|node| node["name"] == "Armature").unwrap();
        let mut stack = vec![(root, None)];
        while let Some((i, parent)) = stack.pop() {
            let rest = Transform {
                translation: floats(i, "translation").map_or(Vec3::ZERO, |t| Vec3::from_slice(&t)),
                rotation: floats(i, "rotation").map_or(Quat::IDENTITY, |r| Quat::from_slice(&r)),
                scale: Vec3::ONE,
            };
            let above = parent.map_or(Quat::IDENTITY, |p: usize| joints[p].rest_global);
            let at = joints.len();
            joints.push(Joint {
                name: nodes[i]["name"].as_str().unwrap().into(),
                parent,
                rest,
                rest_global: above * rest.rotation,
                axis: Vec3::X,
            });
            stack.extend(children(i).into_iter().rev().map(|child| (child, Some(at))));
        }
        for i in 0..joints.len() {
            if let Some(child) = joints.iter().find(|joint| joint.parent == Some(i)) {
                joints[i].axis = child.rest.translation.normalize_or(Vec3::X);
            }
        }
        joints
    }

    /// Where every joint of a body doing `pose` is, in the Player's frame, and what it was told.
    fn stood(pose: Pose, speed: f32, phase: f32) -> (std::collections::HashMap<String, Vec3>, Stand) {
        let depth = f32::from(pose.stance.depth());
        let target = body(&Doing { pose, speed, phase, kick: 0.0, clock: 0.5, progress: 0.5, depth });
        let stand = Stand {
            hips_y: target.hips_y,
            tilt: Quat::from_rotation_x(-target.tilt),
            torso: Quat::from_rotation_x(-target.lean),
            head: Quat::from_rotation_x(target.nod),
            aim: Quat::from_rotation_x(target.aim),
            arms: [target.arms[0].rotation(0), target.arms[1].rotation(1)],
            legs: target.legs.map(Quat::from_rotation_x),
            gun: target.gun + GUN_LIFT,
            holds: [Vec3::new(0.0, -0.06, -0.3), Vec3::new(0.0, -0.12, 0.1)],
            gripping: [target.gun_shown && pose.action != Action::Reload, target.gun_shown],
            lift: [0.0; 2],
        };
        let joints = joints();
        let mut global: Vec<Transform> = Vec::new();
        let mut places = std::collections::HashMap::new();
        for (joint, local) in joints.iter().zip(posed(&joints, &stand)) {
            let at = joint.parent.map_or(Transform::IDENTITY, |p| global[p]) * local;
            places.insert(joint.name.clone(), facing() * at.translation);
            global.push(at);
        }
        (places, stand)
    }

    fn poses() -> Vec<Pose> {
        let mut poses = Vec::new();
        for stance in [Stance::Standing, Stance::Crouched, Stance::Prone] {
            for aiming in [false, true] {
                poses.push(Pose { stance, aiming, ..default() });
            }
        }
        poses.push(Pose { last_stand: true, ..default() });
        poses
    }

    #[test]
    fn a_standing_body_is_as_tall_as_the_player_with_its_feet_on_the_floor() {
        let (at, _) = stood(Pose::default(), 0.0, 0.0);
        assert!((1.45..1.65).contains(&at["Head"].y), "{}", at["Head"]);
        for foot in ["foot_l", "foot_r"] {
            assert!((at[foot].y - ANKLE).abs() < 0.03, "{foot} {}", at[foot]);
        }
        assert!(at["hand_l"].x < at["hand_r"].x && at["thigh_l"].x < 0.0, "left is left");
        assert!(at["ball_l"].z < at["foot_l"].z, "the toes point forward");
    }

    #[test]
    fn both_hands_are_on_the_weapon_in_every_stance() {
        for pose in poses() {
            let (at, stand) = stood(pose, 0.0, 0.0);
            for (side, hand) in ["hand_l", "hand_r"].into_iter().enumerate() {
                // The left may be anywhere from the grip to the fore-end.
                let off = (0..=10)
                    .map(|step| {
                        let mut slid = stand;
                        slid.holds[0].z = stand.holds[0].z.lerp(stand.holds[1].z, step as f32 / 10.0);
                        slid.hand(side).distance(at[hand])
                    })
                    .fold(f32::MAX, f32::min);
                assert!(off < HAND + 0.1, "{hand} is {off} m from its place on the Weapon, {pose:?}");
            }
        }
    }

    #[test]
    fn nothing_goes_through_the_floor_in_any_stance() {
        for pose in poses() {
            for speed in [0.0, 4.0] {
                for phase in [0.0, 1.5, 3.0, 4.6] {
                    let (at, _) = stood(pose, speed, phase);
                    for (name, place) in at.iter().filter(|(name, _)| !name.contains("leaf") && *name != "Armature" && *name != "root") {
                        assert!(place.y > -0.06, "{name} at {place}, {pose:?} at {speed} m/s");
                    }
                }
            }
        }
    }

    #[test]
    fn knees_bend_forward_and_a_crouch_bends_them_more() {
        let bend = |stance| {
            let (at, _) = stood(Pose { stance, ..default() }, 0.0, 0.0);
            let straight = (at["thigh_l"] + at["foot_l"]) / 2.0;
            straight.z - at["calf_l"].z
        };
        assert!(bend(Stance::Crouched) > bend(Stance::Standing) + 0.05, "{} {}", bend(Stance::Crouched), bend(Stance::Standing));
    }

    #[test]
    fn a_hand_is_laid_along_the_forearm_with_its_palm_the_way_asked() {
        for along in [Vec3::X, Vec3::NEG_X, Vec3::new(0.6, 0.2, 0.7).normalize()] {
            let laid = laid_along(Vec3::NEG_X, along, Vec3::Z);
            assert!((laid * Vec3::NEG_X).distance(along) < 1e-4, "{along}");
            assert!((laid * Vec3::NEG_Y).dot(Vec3::Z) > 0.6, "{along}: {}", laid * Vec3::NEG_Y);
        }
    }

    #[test]
    fn a_limb_keeps_its_lengths_and_lies_straight_when_it_cannot_reach() {
        let [a, b] = reach(Vec3::ZERO, Vec3::new(0.3, -0.2, -0.1), 0.3, 0.25, Vec3::NEG_Y);
        assert!((a * 0.3 + b * 0.25).distance(Vec3::new(0.3, -0.2, -0.1)) < 1e-4);
        let [a, b] = reach(Vec3::ZERO, Vec3::X * 9.0, 0.3, 0.25, Vec3::NEG_Y);
        assert!(a.dot(b) > 0.99 && a.x > 0.99);
    }
}
