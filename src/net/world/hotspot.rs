//! The Hold in Co-op. The Host picks its ring and judges it; a client is told how it stands and runs
//! the clocks on itself (`hotspot::run_shown_hold`), so its ring, HUD and cues are the Host's.

use bevy::prelude::*;

use super::{Heard, Mirror, SeatReturned, Tell, WorldEvent};
use crate::run::gauntlet::hotspot::{Hold, Hotspot, Outcome};
use crate::tuning::GENERATOR_CHARGE_TELL_SECS;

/// What about a Hold is told the moment it changes, rather than with the clocks.
fn news(hold: Option<Hold>) -> Option<([f32; 3], bool, Outcome)> {
    hold.map(|hold| (hold.at, hold.live, hold.outcome))
}

/// Tells everyone the Hold as it goes up, is stood in or left, and is decided, and its clocks now
/// and then between.
pub fn tell_hold(mut tell: Tell, mut mirror: ResMut<Mirror>, hotspot: Option<Res<Hotspot>>, time: Res<Time>) {
    let Some(hotspot) = hotspot else { return };
    let now = hotspot.hold;
    mirror.hold_told += time.delta_secs();
    let due = mirror.hold != now && mirror.hold_told >= GENERATOR_CHARGE_TELL_SECS;
    if news(mirror.hold) != news(now) || due {
        mirror.hold = now;
        mirror.hold_told = 0.0;
        tell.all(&WorldEvent::Hold(now));
    }
}

/// Tells a Player who has come back the Hold, if there is one.
pub fn catch_up_hold(mut tell: Tell, mut returned: MessageReader<SeatReturned>, mirror: Res<Mirror>) {
    for &SeatReturned { seat } in returned.read() {
        let Some(&(peer, _)) = tell.roster.0.iter().find(|&&(_, held)| held == seat.0) else { continue };
        tell.to(peer, &WorldEvent::Hold(mirror.hold));
    }
}

pub fn hear_hold(mut heard: MessageReader<Heard>, hotspot: Option<ResMut<Hotspot>>) {
    let Some(mut hotspot) = hotspot else { return };
    for Heard(event) in heard.read() {
        if let WorldEvent::Hold(hold) = *event {
            hotspot.hold = hold;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Run;
    use super::*;
    use crate::maps::zone::ZoneId;

    #[test]
    fn every_client_sees_the_hold_go_up_fill_and_be_won_and_go() {
        let mut run = Run::with(2, &|app| {
            app.init_resource::<Hotspot>();
        });
        let mut hold = Hold::new(Vec3::new(3.0, 0.0, -4.0), ZoneId(1));
        let show = |run: &mut Run, hold: Option<Hold>| {
            run.world(0).resource_mut::<Hotspot>().hold = hold;
            run.step(10);
            for on in 1..3 {
                assert_eq!(run.world(on).resource::<Hotspot>().hold, hold, "game {on}");
            }
        };
        show(&mut run, Some(hold));
        hold.tick(3.0, true);
        show(&mut run, Some(hold));
        hold.tick(1000.0, true);
        assert_eq!(hold.outcome, Outcome::Won);
        show(&mut run, Some(hold));
        show(&mut run, None);
    }

    #[test]
    fn the_clocks_are_told_now_and_then_not_every_tick() {
        let mut run = Run::with(1, &|app| {
            app.init_resource::<Hotspot>();
        });
        let mut hold = Hold::new(Vec3::ZERO, ZoneId(1));
        let mut told = 0;
        for _ in 0..crate::tuning::FIXED_HZ {
            hold.tick(1.0 / crate::tuning::FIXED_HZ as f32, true);
            run.world(0).resource_mut::<Hotspot>().hold = Some(hold);
            let before = run.world(0).resource::<Mirror>().hold;
            run.step(1);
            told += u32::from(run.world(0).resource::<Mirror>().hold != before);
        }
        assert!((1..=4).contains(&told), "{told} tellings in a second");
    }

    #[test]
    fn a_returning_player_is_told_the_hold() {
        let mut run = Run::with(1, &|app| {
            app.init_resource::<Hotspot>();
        });
        let hold = Some(Hold::new(Vec3::ONE, ZoneId(2)));
        run.world(0).resource_mut::<Hotspot>().hold = hold;
        run.step(10);
        run.world(1).resource_mut::<Hotspot>().hold = None;
        run.world(0).write_message(SeatReturned { seat: crate::players::player::Seat(1) });
        run.step(10);
        assert_eq!(run.world(1).resource::<Hotspot>().hold, hold);
    }
}
