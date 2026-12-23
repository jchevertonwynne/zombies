//! Hotspots in Co-op. The Host places and judges one; a client is told how it stands and runs the
//! clocks, and a quarry's marker, on itself (`hotspot::run_shown`), so its ring, HUD and cues are the
//! Host's.

use bevy::prelude::*;

use super::{Heard, Mirror, SeatReturned, Tell, WorldEvent};
use crate::run::gauntlet::hotspot::{Hotspot, Kind, Outcome, Spot};
use crate::tuning::{GAUNTLET_HUNT_TELL_SECS, GENERATOR_CHARGE_TELL_SECS};

/// What about a Hotspot is told the moment it changes, rather than now and then: all but the clocks
/// and where a quarry has run to.
fn news(spot: Option<Spot>) -> Option<(Kind, Option<[f32; 3]>, bool, Outcome)> {
    spot.map(|spot| (spot.kind, (spot.kind != Kind::Hunt).then_some(spot.at), spot.live, spot.outcome))
}

/// Tells everyone the Hold as it goes up, is stood in or left, and is decided, and its clocks now
/// and then between.
pub fn tell_spot(mut tell: Tell, mut mirror: ResMut<Mirror>, hotspot: Option<Res<Hotspot>>, time: Res<Time>) {
    let Some(hotspot) = hotspot else { return };
    let now = hotspot.spot;
    mirror.spot_told += time.delta_secs();
    let hunting = now.is_some_and(|spot| spot.kind == Kind::Hunt);
    let gap = if hunting { GAUNTLET_HUNT_TELL_SECS } else { GENERATOR_CHARGE_TELL_SECS };
    let due = mirror.spot != now && mirror.spot_told >= gap;
    if news(mirror.spot) != news(now) || due {
        mirror.spot = now;
        mirror.spot_told = 0.0;
        tell.all(&WorldEvent::Hotspot(now));
    }
}

/// Tells a Player who has come back the Spot, if there is one.
pub fn catch_up_spot(mut tell: Tell, mut returned: MessageReader<SeatReturned>, mirror: Res<Mirror>) {
    for &SeatReturned { seat } in returned.read() {
        let Some(&(peer, _)) = tell.roster.0.iter().find(|&&(_, held)| held == seat.0) else { continue };
        tell.to(peer, &WorldEvent::Hotspot(mirror.spot));
    }
}

pub fn hear_spot(mut heard: MessageReader<Heard>, hotspot: Option<ResMut<Hotspot>>) {
    let Some(mut hotspot) = hotspot else { return };
    for Heard(event) in heard.read() {
        let WorldEvent::Hotspot(told) = *event else { continue };
        // A quarry's marker closes on where it is told rather than jumping there.
        let shown = hotspot.spot.filter(|shown| shown.kind == Kind::Hunt);
        hotspot.heading = told.map(|spot| spot.centre());
        hotspot.spot = told.map(|spot| match shown {
            Some(shown) if spot.kind == Kind::Hunt => Spot { at: shown.at, ..spot },
            _ => spot,
        });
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
        let mut hold = Spot::new(Kind::Hold, Vec3::new(3.0, 0.0, -4.0), ZoneId(1));
        let show = |run: &mut Run, hold: Option<Spot>| {
            run.world(0).resource_mut::<Hotspot>().spot = hold;
            run.step(10);
            for on in 1..3 {
                assert_eq!(run.world(on).resource::<Hotspot>().spot, hold, "game {on}");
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
        let mut hold = Spot::new(Kind::Hold, Vec3::ZERO, ZoneId(1));
        let mut told = 0;
        for _ in 0..crate::tuning::FIXED_HZ {
            hold.tick(1.0 / crate::tuning::FIXED_HZ as f32, true);
            run.world(0).resource_mut::<Hotspot>().spot = Some(hold);
            let before = run.world(0).resource::<Mirror>().spot;
            run.step(1);
            told += u32::from(run.world(0).resource::<Mirror>().spot != before);
        }
        assert!((1..=4).contains(&told), "{told} tellings in a second");
    }

    #[test]
    fn a_quarrys_marker_follows_it_on_a_client_rather_than_jumping() {
        let mut run = Run::with(1, &|app| {
            app.init_resource::<Hotspot>().add_systems(
                Update,
                crate::run::gauntlet::hotspot::run_shown.run_if(in_state(crate::authority::Authority::Client)),
            );
        });
        let mut hunt = Spot::new(Kind::Hunt, Vec3::ZERO, ZoneId(1));
        run.world(0).resource_mut::<Hotspot>().spot = Some(hunt);
        run.step(20);
        hunt.at = [4.0, 0.0, 0.0];
        run.world(0).resource_mut::<Hotspot>().spot = Some(hunt);
        let mut last = 0.0;
        for _ in 0..120 {
            run.step(1);
            let at = run.world(1).resource::<Hotspot>().spot.unwrap().at[0];
            assert!(at >= last && at - last < 1.0, "from {last} to {at} in a tick");
            last = at;
        }
        assert!((last - 4.0).abs() < 0.01, "and gets there: {last}");
    }

    #[test]
    fn a_returning_player_is_told_the_hold() {
        let mut run = Run::with(1, &|app| {
            app.init_resource::<Hotspot>();
        });
        let hold = Some(Spot::new(Kind::Hold, Vec3::ONE, ZoneId(2)));
        run.world(0).resource_mut::<Hotspot>().spot = hold;
        run.step(10);
        run.world(1).resource_mut::<Hotspot>().spot = None;
        run.world(0).write_message(SeatReturned { seat: crate::players::player::Seat(1) });
        run.step(10);
        assert_eq!(run.world(1).resource::<Hotspot>().spot, hold);
    }
}
