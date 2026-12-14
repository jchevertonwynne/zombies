//! What the Players read when a Map's Scripts stop (#735): a line across the top of the screen,
//! for a few seconds, on every machine in the Run. The Host sets `ScriptStop` itself and a client
//! when the Host says so (`WorldEvent::ScriptsStopped`), so the notice is the same in Co-op.

use bevy::prelude::*;

use super::ScriptStop;
use crate::state::InRun;
use crate::ui::hud::text;

/// How long the line stays up.
pub const NOTICE_SECS: f32 = 12.0;

#[derive(Component)]
pub struct ScriptNotice {
    left: f32,
}

/// Shows the line when the Scripts stop, and takes it down after `NOTICE_SECS`.
pub fn show(
    mut commands: Commands,
    stop: Res<ScriptStop>,
    mut shown: Local<bool>,
    mut notices: Query<(Entity, &mut ScriptNotice)>,
    time: Option<Res<Time>>,
) {
    let dt = time.map_or(0.0, |time| time.delta_secs());
    for (entity, mut notice) in &mut notices {
        notice.left -= dt;
        if notice.left <= 0.0 || stop.0.is_none() {
            commands.entity(entity).despawn();
        }
    }
    match stop.0 {
        Some(reason) if !*shown => {
            *shown = true;
            commands
                .spawn((
                    InRun,
                    ScriptNotice { left: NOTICE_SECS },
                    Node {
                        position_type: PositionType::Absolute,
                        width: percent(100.0),
                        top: percent(6.0),
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                ))
                .with_child(text(reason.sentence(), 26.0, Color::srgb(1.0, 0.55, 0.3)));
        }
        None => *shown = false,
        _ => {}
    }
}
