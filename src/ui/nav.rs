//! Keyboard and gamepad navigation for the game's egui screens (#578). egui already moves focus
//! with Tab, Shift-Tab and the arrows and activates the focused widget with Enter, so this feeds
//! it what it lacks: gamepad input becomes the same key events (D-pad and left stick move focus,
//! A activates, B backs out), and the arrow keys start focus when nothing has it yet.
//!
//! Esc and B back out through Bevy's `ButtonInput<KeyCode>`, the way the screens' own Esc handling
//! reads it, so there is one back path. Nothing here runs while a rebind waits for its key.
//! Every machine runs this on its own input and screens, so Co-op behaves as single player does.

use bevy::input::gamepad::{Gamepad, GamepadButton};
use bevy::prelude::*;
use bevy_egui::input::EguiInputEvent;
use bevy_egui::{EguiContext, EguiInputSet, egui};

use crate::state::{GameState, Pause};
use crate::ui::gui::GameUiCamera;
use crate::ui::settings::{Rebinding, capture_binding};

/// How far the left stick must lean to count as a move.
pub const STICK_THRESHOLD: f32 = 0.6;

pub struct NavPlugin;

impl Plugin for NavPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PreUpdate,
            (gamepad_back.before(capture_binding), feed_nav_events.before(EguiInputSet::WriteEguiEvents))
                .after(bevy::input::InputSystems),
        );
    }
}

/// A way to move focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// What the player did on a gamepad, as far as the screens care.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadAction {
    Move(Direction),
    Activate,
    Back,
}

/// The direction a stick leans, if it leans past `threshold`; the stronger axis wins.
pub fn stick_direction(stick: Vec2, threshold: f32) -> Option<Direction> {
    if stick.length() < threshold {
        return None;
    }
    Some(if stick.x.abs() > stick.y.abs() {
        if stick.x > 0.0 { Direction::Right } else { Direction::Left }
    } else if stick.y > 0.0 {
        Direction::Up
    } else {
        Direction::Down
    })
}

/// The key (and whether Shift is held) that moves egui's focus `direction`. With a widget focused
/// the arrows move by position; with none, every direction steps through the widgets in order
/// with Tab, so the first press lands somewhere.
pub fn focus_key(direction: Direction, has_focus: bool) -> (egui::Key, egui::Modifiers) {
    use egui::Key;
    if has_focus {
        let key = match direction {
            Direction::Up => Key::ArrowUp,
            Direction::Down => Key::ArrowDown,
            Direction::Left => Key::ArrowLeft,
            Direction::Right => Key::ArrowRight,
        };
        return (key, egui::Modifiers::NONE);
    }
    match direction {
        Direction::Up | Direction::Left => (Key::Tab, egui::Modifiers::SHIFT),
        Direction::Down | Direction::Right => (Key::Tab, egui::Modifiers::NONE),
    }
}

/// The egui events for one tap of `key`.
pub fn tap(key: egui::Key, modifiers: egui::Modifiers) -> [egui::Event; 2] {
    [true, false].map(|pressed| egui::Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers })
}

/// The egui events a pad action makes. Back makes none: it goes through Bevy's Esc.
pub fn events_for(action: PadAction, has_focus: bool) -> Vec<egui::Event> {
    match action {
        PadAction::Move(direction) => {
            let (key, modifiers) = focus_key(direction, has_focus);
            tap(key, modifiers).to_vec()
        }
        PadAction::Activate => tap(egui::Key::Enter, egui::Modifiers::NONE).to_vec(),
        PadAction::Back => Vec::new(),
    }
}

/// The arrow keys' direction, if one was just pressed.
pub fn arrow_direction(pressed: impl Fn(KeyCode) -> bool) -> Option<Direction> {
    [
        (KeyCode::ArrowUp, Direction::Up),
        (KeyCode::ArrowDown, Direction::Down),
        (KeyCode::ArrowLeft, Direction::Left),
        (KeyCode::ArrowRight, Direction::Right),
    ]
    .into_iter()
    .find(|&(key, _)| pressed(key))
    .map(|(_, direction)| direction)
}

/// The pad actions this frame: the D-pad, the stick (once per lean, until it returns to centre),
/// A and B. `stick_was` is what the stick leaned to last frame.
pub fn pad_actions(
    just_pressed: impl Fn(GamepadButton) -> bool,
    stick: Vec2,
    stick_was: &mut Option<Direction>,
) -> Vec<PadAction> {
    let mut actions = Vec::new();
    for (button, direction) in [
        (GamepadButton::DPadUp, Direction::Up),
        (GamepadButton::DPadDown, Direction::Down),
        (GamepadButton::DPadLeft, Direction::Left),
        (GamepadButton::DPadRight, Direction::Right),
    ] {
        if just_pressed(button) {
            actions.push(PadAction::Move(direction));
        }
    }
    let leaning = stick_direction(stick, STICK_THRESHOLD);
    if leaning != *stick_was {
        if let Some(direction) = leaning {
            actions.push(PadAction::Move(direction));
        }
        *stick_was = leaning;
    }
    if just_pressed(GamepadButton::South) {
        actions.push(PadAction::Activate);
    }
    if just_pressed(GamepadButton::East) {
        actions.push(PadAction::Back);
    }
    actions
}

/// Whether a screen is up to navigate: anywhere but a Run that is running (Paused and Frozen, which a screen layers over, count).
pub fn screens_up(state: GameState, pause: Option<Pause>) -> bool {
    match state {
        GameState::Playing => matches!(pause, Some(Pause::Paused | Pause::Frozen)),
        GameState::Editor => false,
        GameState::MainMenu | GameState::GameOver => true,
    }
}

fn navigating(state: &State<GameState>, pause: Option<&State<Pause>>, rebinding: Option<&Rebinding>) -> bool {
    rebinding.is_none_or(|rebinding| rebinding.0.is_none()) && screens_up(*state.get(), pause.map(|pause| *pause.get()))
}

fn pad_this_frame(gamepads: &Query<&Gamepad>, stick_was: &mut Option<Direction>) -> Vec<PadAction> {
    let mut actions = Vec::new();
    for pad in gamepads {
        actions.extend(pad_actions(|button| pad.just_pressed(button), pad.left_stick(), stick_was));
    }
    actions
}

/// B presses Esc for the screens' own back handling, and lets go of it the frame after.
fn gamepad_back(
    gamepads: Query<&Gamepad>,
    state: If<Res<State<GameState>>>,
    pause: Option<Res<State<Pause>>>,
    rebinding: Option<Res<Rebinding>>,
    mut keys: If<ResMut<ButtonInput<KeyCode>>>,
    mut held: Local<bool>,
) {
    if std::mem::take(&mut *held) {
        keys.release(KeyCode::Escape);
    }
    if !navigating(&state, pause.as_deref(), rebinding.as_deref()) {
        return;
    }
    if gamepads.iter().any(|pad| pad.just_pressed(GamepadButton::East)) {
        keys.press(KeyCode::Escape);
        *held = true;
    }
}

/// Gamepad moves and A, and the arrow keys when nothing is focused, become egui key events for
/// the game's contexts.
fn feed_nav_events(
    gamepads: Query<&Gamepad>,
    keys: If<Res<ButtonInput<KeyCode>>>,
    state: If<Res<State<GameState>>>,
    pause: Option<Res<State<Pause>>>,
    rebinding: Option<Res<Rebinding>>,
    mut contexts: Query<(Entity, &mut EguiContext), With<GameUiCamera>>,
    mut writer: MessageWriter<EguiInputEvent>,
    mut stick_was: Local<Option<Direction>>,
) {
    let actions = pad_this_frame(&gamepads, &mut stick_was);
    if !navigating(&state, pause.as_deref(), rebinding.as_deref()) {
        return;
    }
    let arrow = arrow_direction(|key| keys.just_pressed(key));
    for (entity, mut context) in &mut contexts {
        let has_focus = context.get_mut().memory(|memory| memory.focused().is_some());
        let mut mine = actions.clone();
        // With focus egui moves by the arrows itself; without it they step through in order.
        if let Some(direction) = arrow.filter(|_| !has_focus) {
            mine.push(PadAction::Move(direction));
        }
        for action in mine {
            for event in events_for(action, has_focus) {
                writer.write(EguiInputEvent { context: entity, event });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lean_past_the_threshold_picks_the_stronger_axis() {
        assert_eq!(stick_direction(Vec2::new(0.1, 0.9), 0.6), Some(Direction::Up));
        assert_eq!(stick_direction(Vec2::new(0.1, -0.9), 0.6), Some(Direction::Down));
        assert_eq!(stick_direction(Vec2::new(-0.8, 0.3), 0.6), Some(Direction::Left));
        assert_eq!(stick_direction(Vec2::new(0.8, -0.3), 0.6), Some(Direction::Right));
        assert_eq!(stick_direction(Vec2::new(0.3, 0.3), 0.6), None);
        assert_eq!(stick_direction(Vec2::ZERO, 0.6), None);
    }

    #[test]
    fn with_focus_directions_are_arrows_and_without_they_tab() {
        assert_eq!(focus_key(Direction::Up, true), (egui::Key::ArrowUp, egui::Modifiers::NONE));
        assert_eq!(focus_key(Direction::Right, true), (egui::Key::ArrowRight, egui::Modifiers::NONE));
        assert_eq!(focus_key(Direction::Down, false), (egui::Key::Tab, egui::Modifiers::NONE));
        assert_eq!(focus_key(Direction::Up, false), (egui::Key::Tab, egui::Modifiers::SHIFT));
        assert_eq!(focus_key(Direction::Left, false), (egui::Key::Tab, egui::Modifiers::SHIFT));
    }

    #[test]
    fn a_tap_presses_then_releases() {
        let events = tap(egui::Key::Enter, egui::Modifiers::NONE);
        let pressed: Vec<bool> = events
            .iter()
            .map(|event| matches!(event, egui::Event::Key { pressed: true, key: egui::Key::Enter, .. }))
            .collect();
        assert_eq!(pressed, [true, false]);
        assert!(matches!(events[1], egui::Event::Key { pressed: false, .. }));
    }

    #[test]
    fn a_activates_and_b_makes_no_egui_event() {
        assert_eq!(events_for(PadAction::Activate, false).len(), 2);
        assert!(events_for(PadAction::Back, true).is_empty());
        assert_eq!(events_for(PadAction::Move(Direction::Down), true).len(), 2);
    }

    #[test]
    fn the_dpad_stick_a_and_b_make_actions() {
        let mut was = None;
        let actions = pad_actions(|b| matches!(b, GamepadButton::DPadDown | GamepadButton::South | GamepadButton::East), Vec2::ZERO, &mut was);
        assert_eq!(actions, [PadAction::Move(Direction::Down), PadAction::Activate, PadAction::Back]);
    }

    #[test]
    fn a_held_stick_moves_once() {
        let mut was = None;
        let none = |_| false;
        assert_eq!(pad_actions(none, Vec2::new(0.0, -1.0), &mut was), [PadAction::Move(Direction::Down)]);
        assert!(pad_actions(none, Vec2::new(0.0, -1.0), &mut was).is_empty());
        assert!(pad_actions(none, Vec2::ZERO, &mut was).is_empty());
        assert_eq!(pad_actions(none, Vec2::new(0.0, -1.0), &mut was), [PadAction::Move(Direction::Down)]);
    }

    #[test]
    fn the_arrow_keys_name_their_direction() {
        assert_eq!(arrow_direction(|key| key == KeyCode::ArrowLeft), Some(Direction::Left));
        assert_eq!(arrow_direction(|_| false), None);
    }

    #[test]
    fn screens_are_up_outside_a_running_run() {
        assert!(screens_up(GameState::MainMenu, None));
        assert!(screens_up(GameState::GameOver, None));
        assert!(screens_up(GameState::Playing, Some(Pause::Paused)));
        assert!(screens_up(GameState::Playing, Some(Pause::Frozen)));
        assert!(!screens_up(GameState::Playing, Some(Pause::Running)));
        assert!(!screens_up(GameState::Playing, None));
        assert!(!screens_up(GameState::Editor, None));
    }
}
