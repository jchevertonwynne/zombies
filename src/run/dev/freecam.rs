//! The free camera, a Developer mode Cheat (ADR 0010): the `LocalPlayer`'s camera leaves the body
//! and flies on its own while the body stands still.
//!
//! It is a view on this machine alone, so it is local in Co-op as it is solo: nothing of it goes
//! over the wire except the `Cheats` toggle the Host already tells each Player (the Host judged the
//! request and tainted the Run). A client follows its own toggle and the Host's `DevMode` word, so
//! the camera comes home when the Host switches Developer mode off. It flies on real time, so the
//! time scale does not slow it.

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;

use super::{Cheats, DevAccess};
use crate::players::controls::{Action, Controls};
use crate::players::player::{FreeCam, LocalPlayer, PlayerCamera, Seat};
use crate::state::{GameState, input_runs};
use crate::storage::settings::Settings;
use crate::tuning::{NOCLIP_SPEED, NOCLIP_SPRINT_MULT};

const PITCH_LIMIT: f32 = std::f32::consts::FRAC_PI_2 - 0.01;

pub struct FreeCamPlugin;

impl Plugin for FreeCamPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (sync_free_cam, fly_free_cam.run_if(input_runs).run_if(resource_exists::<FreeCam>)).chain().run_if(in_state(GameState::Playing)))
            .add_systems(PostUpdate, place_free_cam.before(TransformSystems::Propagate).run_if(resource_exists::<FreeCam>))
            .add_systems(OnExit(GameState::Playing), |mut commands: Commands| commands.remove_resource::<FreeCam>());
    }
}

/// Whether the camera should be free: the Player's `Cheats` say so and Developer mode still allows it.
pub fn wanted(cheats: Option<&Cheats>, access: &DevAccess, seat: Seat) -> bool {
    access.0.allows(seat.0 == 0) && cheats.is_some_and(|cheats| cheats.free_cam)
}

/// Lets the camera go where it is when the toggle comes on, and brings it home when it goes off.
fn sync_free_cam(
    mut commands: Commands,
    access: Res<DevAccess>,
    free: Option<Res<FreeCam>>,
    local: Query<(&Seat, Option<&Cheats>), With<LocalPlayer>>,
    mut camera: Query<(&GlobalTransform, &mut Transform), With<PlayerCamera>>,
) {
    let Ok((seat, cheats)) = local.single() else { return };
    let want = wanted(cheats, &access, *seat);
    match (want, free) {
        (true, None) => {
            let Ok((global, local)) = camera.single_mut() else { return };
            let (yaw, pitch, _) = global.rotation().to_euler(EulerRot::YXZ);
            let body_pitch = local.rotation.to_euler(EulerRot::YXZ).1;
            commands.insert_resource(FreeCam { position: global.translation(), yaw, pitch, body_pitch });
        }
        (false, Some(free)) => {
            if let Ok((_, mut local)) = camera.single_mut() {
                local.rotation = Quat::from_rotation_x(free.body_pitch);
            }
            commands.remove_resource::<FreeCam>();
        }
        _ => {}
    }
}

/// One frame of flight: the mouse turns the camera and the move keys carry it along the look.
fn fly_free_cam(
    mut free: ResMut<FreeCam>,
    controls: Controls,
    settings: Res<Settings>,
    mouse: Res<AccumulatedMouseMotion>,
    time: Res<Time<Real>>,
) {
    let delta = settings.look_delta(mouse.delta);
    free.yaw -= delta.x;
    free.pitch = (free.pitch - delta.y).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    let axis = |plus, minus| f32::from(controls.pressed(plus)) - f32::from(controls.pressed(minus));
    let wish = Vec3::new(axis(Action::Right, Action::Left), axis(Action::Jump, Action::Crouch), -axis(Action::Forward, Action::Back));
    let speed = NOCLIP_SPEED * if controls.pressed(Action::Sprint) { NOCLIP_SPRINT_MULT } else { 1.0 };
    let rotation = Quat::from_euler(EulerRot::YXZ, free.yaw, free.pitch, 0.0);
    // Forward and back follow the look, strafe stays level, Jump and Crouch are straight up and down.
    let along = rotation * Vec3::new(wish.x, 0.0, wish.z);
    free.position += (along + Vec3::Y * wish.y).clamp_length_max(1.0) * speed * time.delta_secs();
}

/// Puts the camera at the free pose, as an offset from the body it is still a child of.
fn place_free_cam(
    free: Res<FreeCam>,
    player: Query<&Transform, (With<LocalPlayer>, Without<PlayerCamera>)>,
    mut camera: Query<&mut Transform, With<PlayerCamera>>,
) {
    let (Ok(body), Ok(mut camera)) = (player.single(), camera.single_mut()) else { return };
    let world = Transform { translation: free.position, rotation: Quat::from_euler(EulerRot::YXZ, free.yaw, free.pitch, 0.0), scale: Vec3::ONE };
    *camera = Transform::from_matrix(body.to_matrix().inverse() * world.to_matrix());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::dev::DevMode;

    fn access(mode: DevMode) -> DevAccess {
        DevAccess(mode)
    }

    #[test]
    fn the_camera_is_free_only_while_the_toggle_is_on_and_developer_mode_allows_it() {
        let on = Cheats { free_cam: true, ..default() };
        let off = Cheats::default();
        assert!(wanted(Some(&on), &access(DevMode::On), Seat(1)));
        assert!(wanted(Some(&on), &access(DevMode::HostOnly), Seat(0)));
        assert!(!wanted(Some(&on), &access(DevMode::HostOnly), Seat(1)), "a client when it is Host only");
        assert!(!wanted(Some(&on), &access(DevMode::Off), Seat(0)));
        assert!(!wanted(Some(&off), &access(DevMode::On), Seat(0)));
        assert!(!wanted(None, &access(DevMode::On), Seat(0)));
    }

    fn rig() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(DevAccess(DevMode::On))
            .add_systems(Update, sync_free_cam)
            .add_systems(PostUpdate, place_free_cam.run_if(resource_exists::<FreeCam>));
        app.world_mut().spawn((LocalPlayer, Seat(0), Transform::from_xyz(10.0, 1.0, 0.0)));
        app
    }

    #[test]
    fn it_leaves_the_body_where_it_is_and_comes_home_with_the_body_pitch() {
        let mut app = rig();
        let body = app.world_mut().query_filtered::<Entity, With<LocalPlayer>>().single(app.world()).unwrap();
        let camera = app
            .world_mut()
            .spawn((PlayerCamera, Transform::from_xyz(0.0, 0.7, 0.0).with_rotation(Quat::from_rotation_x(0.3)), GlobalTransform::from(Transform::from_xyz(10.0, 1.7, 0.0).with_rotation(Quat::from_rotation_x(0.3)))))
            .id();
        app.update();
        assert!(app.world().get_resource::<FreeCam>().is_none(), "no toggle, no free camera");

        app.world_mut().entity_mut(body).insert(Cheats { free_cam: true, ..default() });
        app.update();
        let free = *app.world().resource::<FreeCam>();
        assert_eq!(free.position, Vec3::new(10.0, 1.7, 0.0));
        assert!((free.body_pitch - 0.3).abs() < 1e-4);

        app.world_mut().resource_mut::<FreeCam>().position = Vec3::new(20.0, 5.0, 3.0);
        app.update();
        let at = app.world().get::<Transform>(camera).unwrap().translation;
        assert!((at - Vec3::new(10.0, 4.0, 3.0)).length() < 1e-4, "the offset from the body, got {at}");

        app.world_mut().entity_mut(body).remove::<Cheats>();
        app.update();
        assert!(app.world().get_resource::<FreeCam>().is_none());
        let back = app.world().get::<Transform>(camera).unwrap().rotation.to_euler(EulerRot::YXZ).1;
        assert!((back - 0.3).abs() < 1e-4);
    }

    #[test]
    fn developer_mode_going_off_brings_the_camera_home() {
        let mut app = rig();
        let body = app.world_mut().query_filtered::<Entity, With<LocalPlayer>>().single(app.world()).unwrap();
        app.world_mut().spawn((PlayerCamera, Transform::default(), GlobalTransform::default()));
        app.world_mut().entity_mut(body).insert(Cheats { free_cam: true, ..default() });
        app.update();
        assert!(app.world().get_resource::<FreeCam>().is_some());
        app.world_mut().resource_mut::<DevAccess>().0 = DevMode::Off;
        app.update();
        assert!(app.world().get_resource::<FreeCam>().is_none());
    }
}
