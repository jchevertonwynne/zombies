//! The editor's free-fly camera: the movement keys fly, holding the right mouse button looks
//! round, and the wheel moves in and out.

use std::f32::consts::FRAC_PI_2;

use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions};
use bevy_egui::input::EguiWantsInput;

/// How fast it flies, in metres a second, and how many times that with Shift.
const SPEED: f32 = 10.0;
const HURRY: f32 = 3.0;
/// Radians turned per pixel the mouse moves.
const LOOK: f32 = 0.004;
/// Metres moved per notch of the wheel.
const WHEEL: f32 = 1.5;

/// Where the camera is and which way it looks.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Fly {
    pub at: Vec3,
    pub yaw: f32,
    pub pitch: f32,
}

impl Fly {
    /// Above and behind `feet`, looking down at it.
    pub fn over(feet: Vec3) -> Self {
        Self { at: feet + Vec3::new(0.0, 14.0, 11.0), yaw: 0.0, pitch: -0.9 }
    }

    /// At `eye`, looking at `target`.
    pub fn looking(eye: Vec3, target: Vec3) -> Self {
        let way = (target - eye).normalize_or(Vec3::NEG_Z);
        Self { at: eye, yaw: f32::atan2(-way.x, -way.z), pitch: way.y.asin() }
    }

    pub fn rotation(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0)
    }

    pub fn transform(&self) -> Transform {
        Transform::from_translation(self.at).with_rotation(self.rotation())
    }
}

/// Whether a command key is held, so letters are shortcuts and not movement.
pub fn commanding(keys: &ButtonInput<KeyCode>) -> bool {
    keys.any_pressed([KeyCode::SuperLeft, KeyCode::SuperRight, KeyCode::ControlLeft, KeyCode::ControlRight])
}

pub fn fly(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    time: Res<Time<Real>>,
    egui: Res<EguiWantsInput>,
    mut cameras: Query<(&mut Fly, &mut Transform)>,
    mut cursor: Query<&mut CursorOptions>,
    mut looking: Local<bool>,
) {
    if buttons.just_pressed(MouseButton::Right) && !egui.is_pointer_over_area() {
        *looking = true;
    }
    if !buttons.pressed(MouseButton::Right) {
        *looking = false;
    }
    for mut cursor in &mut cursor {
        let grab = if *looking { CursorGrabMode::Locked } else { CursorGrabMode::None };
        if cursor.grab_mode != grab {
            cursor.grab_mode = grab;
            cursor.visible = !*looking;
        }
    }
    for (mut fly, mut transform) in &mut cameras {
        let mut next = *fly;
        if *looking {
            next.yaw -= motion.delta.x * LOOK;
            next.pitch = (next.pitch - motion.delta.y * LOOK).clamp(0.01 - FRAC_PI_2, FRAC_PI_2 - 0.01);
        }
        if !egui.wants_keyboard_input() && !commanding(&keys) {
            let held = |key| f32::from(u8::from(keys.pressed(key)));
            let forward = Quat::from_rotation_y(next.yaw) * Vec3::NEG_Z;
            let right = Quat::from_rotation_y(next.yaw) * Vec3::X;
            let go = forward * (held(KeyCode::KeyW) - held(KeyCode::KeyS))
                + right * (held(KeyCode::KeyD) - held(KeyCode::KeyA))
                + Vec3::Y * (held(KeyCode::KeyE) + held(KeyCode::Space) - held(KeyCode::KeyQ));
            let hurry = if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) { HURRY } else { 1.0 };
            next.at += go.normalize_or_zero() * SPEED * hurry * time.delta_secs().min(0.1);
        }
        if !egui.is_pointer_over_area() {
            let notches = match scroll.unit {
                MouseScrollUnit::Line => scroll.delta.y,
                MouseScrollUnit::Pixel => scroll.delta.y / 40.0,
            };
            next.at += next.rotation() * Vec3::NEG_Z * notches * WHEEL;
        }
        if *fly != next {
            *fly = next;
        }
        transform.set_if_neq(fly.transform());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_camera_looking_at_a_spot_faces_it() {
        let (eye, target) = (Vec3::new(3.0, 5.0, 2.0), Vec3::new(-4.0, 0.0, -7.0));
        let way = Fly::looking(eye, target).rotation() * Vec3::NEG_Z;
        assert!(way.abs_diff_eq((target - eye).normalize(), 1e-4), "{way}");
    }
}
