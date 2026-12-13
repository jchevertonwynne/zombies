//! The Archive's flooded cellar (#539): what the Flooded Cellar's water looks like beyond its
//! colour (`Look.water`, drawn by `maps::water`). 24 loose pages float on the Pool, 6 drip points
//! (3 over the Pool, 2 in the Undercroft, 1 in the Well Stair) send out ripple rings, and a darker
//! tide mark runs round the Cellar's walls, piers and the Causeway's sides at the water line.
//!
//! All of it is a cosmetic that every machine builds from the Layout and the consts below: the
//! pages' lines and the drips' schedule come from hashes of the Map's own numbers and the local
//! clock, so nothing is on the wire and no machine can see something another can't. A drip lands
//! as a `DripLanded` message for the sound ticket to play `Drip` from. No asset file is needed:
//! the ripples are code-built, the pages are `DecalPiece`s that wait for their file or are left
//! out, and the tide mark is a textured box that stays plain paint until its material loads.

use crate::storage::map_file::model::TideMark;
use std::f32::consts::FRAC_PI_2;

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::super::build::Builder;
use super::super::decals::{Decal, DecalPiece, PAGE_SIZE, Page, page_transform};
use super::super::textures::{Material, Tint};
use super::super::{Layout, PropKind, palette};
use super::{PEN, PEN_HALF};
use crate::maps::darkness::lamp_flicker::position_hash;
use crate::maps::water::{Drifter, drifters};
use crate::maps::zone::ZoneId;
use crate::state::InRun;

/// How far a page's middle rides over the surface when it's level, so it floats on it.
const PAGE_LIFT: f32 = 0.004;
/// How far the Causeway's keep-out reaches past it, to take in its steps and a wader's room.
const CAUSEWAY_MARGIN: f32 = 1.5;
/// How far a pier or a hatch's pen is kept clear of.
const KEEP_CLEAR: f32 = 0.3;

/// A place the ceiling drips: the spot a ripple spreads from, on the water (or the wet floor).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DripPoint {
    pub zone: ZoneId,
    pub at: Vec3,
}

/// How long a ripple takes to spread and fade, and how wide it gets.
pub const RIPPLE_SECONDS: f32 = 0.8;
const RIPPLE_RADIUS: f32 = 0.6;
/// How long between drips at one point: from this to this, on a hash.
pub const DRIP_EVERY: (f32, f32) = (1.5, 4.0);
/// How far over the surface a ripple lies.
const RIPPLE_LIFT: f32 = 0.01;
const RIPPLE: Color = Color::srgba(0.75, 0.62, 0.42, 0.5);

fn unit(hash: u32) -> f32 {
    (hash >> 8) as f32 / (1u32 << 24) as f32
}

/// How long drip `n` at `point` falls after drip `n - 1` (after the start, for the first).
pub fn drip_interval(at: Vec3, n: u32) -> f32 {
    DRIP_EVERY.0 + (DRIP_EVERY.1 - DRIP_EVERY.0) * unit(position_hash(Vec3::new(at.x, at.z, n as f32 + 0.5)))
}

/// When drip `n` falls at `point`, in seconds on the clock: the same on every machine.
pub fn drip_time(at: Vec3, n: u32) -> f32 {
    (0..=n).map(|k| drip_interval(at, k)).sum()
}

/// A drip has fallen at `at` (a ripple spreads from there): what the sound ticket plays `Drip` for.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct DripLanded {
    pub zone: ZoneId,
    pub at: Vec3,
}

/// A drip point's ripple ring: which point, which drip is next and when, and when the last fell.
#[derive(Component, Debug)]
pub struct Ripple {
    point: DripPoint,
    next: u32,
    next_at: f32,
    last: f32,
}

/// A page afloat on the Pool: where it drifts, and the surface it floats on.
#[derive(Component, Debug)]
pub struct FloatingPage {
    drifter: Drifter,
    surface: f32,
}

/// Where no page may float in `zone`: the Causeway and its steps (a margin round it), each pier and each hatch's pen.
pub fn page_keep_out(layout: &Layout, zone: ZoneId) -> Vec<(Vec2, Vec2)> {
    let mut out = Vec::new();
    for raised in layout.raised_floors.iter().filter(|raised| raised.zone == zone) {
        out.push((raised.min - Vec2::splat(CAUSEWAY_MARGIN), raised.max + Vec2::splat(CAUSEWAY_MARGIN)));
    }
    for prop in layout.props.iter().filter(|prop| prop.zone == zone && prop.kind == PropKind::Pillar) {
        let half = Vec2::new(prop.size.x, prop.size.z) / 2.0 + Vec2::splat(KEEP_CLEAR);
        let at = Vec2::new(prop.at.x, prop.at.z);
        out.push((at - half, at + half));
    }
    for &(_, centre, out_of) in layout.windows.iter().filter(|(window_zone, ..)| *window_zone == zone) {
        let (at, along) = (Vec2::new(centre.x, centre.z), Vec2::new(out_of.y.abs(), out_of.x.abs()));
        let (a, b) = (at - along * PEN_HALF, at + out_of * PEN + along * PEN_HALF);
        out.push((a.min(b) - Vec2::splat(KEEP_CLEAR), a.max(b) + Vec2::splat(KEEP_CLEAR)));
    }
    out
}

/// The Pool's pages: `PAGES` of them, each adrift on a line wholly inside the Pool and off the keep-out.
pub fn pages(layout: &Layout) -> Vec<FloatingPage> {
    let count = layout.file.map.look.floating_pages as usize;
    let Some(pool) = layout.water.first() else { return Vec::new() };
    let keep_out = page_keep_out(layout, pool.zone);
    let reach = PAGE_SIZE.length() / 2.0;
    let surface = pool.surface(layout.canals(), Default::default());
    drifters(pool, &keep_out, reach, count).into_iter().map(|drifter| FloatingPage { drifter, surface }).collect()
}

impl FloatingPage {
    /// Its transform at `now` seconds.
    pub fn transform(&self, now: f32) -> Transform {
        let (at, bob) = self.drifter.at(now);
        page_transform(&Page { at, yaw: self.drifter.yaw }, self.surface + PAGE_LIFT + bob)
    }
}

/// Builds the pages and the ripple rings.
pub fn spawn(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, layout: &Layout) {
    for page in pages(layout) {
        commands.spawn((InRun, DecalPiece(Decal::Page), page.transform(0.0), page));
    }
    let ring = meshes.add(Annulus::new(0.85, 1.0));
    for &spot in layout.sound.drips {
        let material = materials.add(StandardMaterial { base_color: RIPPLE.with_alpha(0.0), unlit: true, alpha_mode: AlphaMode::Add, cull_mode: None, double_sided: true, ..default() });
        commands.spawn((
            InRun,
            Ripple { point: spot, next: 0, next_at: drip_time(spot.at, 0), last: f32::NEG_INFINITY },
            Mesh3d(ring.clone()),
            MeshMaterial3d(material),
            Transform { translation: spot.at + Vec3::Y * RIPPLE_LIFT, rotation: Quat::from_rotation_x(-FRAC_PI_2), scale: Vec3::ZERO },
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }
}

/// The pages drift and bob.
pub fn drift_pages(time: Res<Time>, mut pages: Query<(&FloatingPage, &mut Transform)>) {
    let now = time.elapsed_secs();
    for (page, mut at) in &mut pages {
        *at = page.transform(now);
    }
}

/// Each drip point's ripple spreads and fades after a drip, and a drip that has just fallen is announced.
pub fn ripple_rings(
    time: Res<Time>,
    mut rings: Query<(&mut Ripple, &mut Transform, &mut Visibility, &MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut landed: MessageWriter<DripLanded>,
) {
    let now = time.elapsed_secs();
    for (mut ripple, mut at, mut visibility, material) in &mut rings {
        while ripple.next_at <= now {
            ripple.last = ripple.next_at;
            ripple.next += 1;
            ripple.next_at += drip_interval(ripple.point.at, ripple.next);
            // Not the drips a long first frame caught up on, only one that has just fallen.
            if now - ripple.last < 0.25 {
                let spot = ripple.point;
                landed.write(DripLanded { zone: spot.zone, at: spot.at });
            }
        }
        let age = (now - ripple.last) / RIPPLE_SECONDS;
        if (0.0..1.0).contains(&age) {
            let radius = RIPPLE_RADIUS * age.sqrt();
            at.scale = Vec3::new(radius, radius, 1.0);
            *visibility = Visibility::Inherited;
            if let Some(mut material) = materials.get_mut(&material.0) {
                material.base_color = RIPPLE.with_alpha(RIPPLE.alpha() * (1.0 - age));
            }
        } else {
            *visibility = Visibility::Hidden;
        }
    }
}

// ---------------------------------------------------------------- The tide mark

/// The band's boxes (size, middle) of a tide mark: each of its bands is a thin box along a line.
pub fn tide_bands(mark: &TideMark) -> Vec<(Vec3, Vec3)> {
    mark.bands
        .iter()
        .map(|band| {
            let (from, to) = (Vec2::from(band.from), Vec2::from(band.to));
            let high = band.high.unwrap_or(mark.high);
            let (low, tall) = (mark.low, high - mark.low);
            let along_x = (from.y - to.y).abs() < 1e-4;
            let middle = Vec3::new((from.x + to.x) / 2.0, (low + high) / 2.0, (from.y + to.y) / 2.0);
            let size = if along_x { Vec3::new((to.x - from.x).abs(), tall, mark.thickness) } else { Vec3::new(mark.thickness, tall, (to.y - from.y).abs()) };
            (size, middle)
        })
        .collect()
}

/// Draws the tide mark: a darker band of the Zone's wall material (at the mark's Tint) at the water line.
pub(in crate::maps::map) fn tide_mark(b: &mut Builder, mark: &TideMark) {
    let wall = palette(b.map(), Some(ZoneId(mark.zone))).wall.to_srgba();
    let tint = mark.tint;
    let dark = Color::srgb(wall.red * tint, wall.green * tint, wall.blue * tint);
    for (size, at) in tide_bands(mark) {
        let band = b.shape_in(size, at, Quat::IDENTITY, dark, Some(Material::DarkBrickWall));
        b.tag(band, (Tint(Color::srgb(tint, tint, tint)), NotShadowCaster));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maps::map::MapId;
    use crate::maps::map::archive::zones;

    const PAGES: usize = 24;
    const MARK_THICKNESS: f32 = 0.02;

    fn archive() -> &'static Layout {
        MapId::Archive.layout()
    }

    #[test]
    fn floating_pages_stay_in_the_pool_and_off_the_causeway() {
        let layout = archive();
        let pool = layout.water[0];
        let pages = pages(layout);
        assert_eq!(pages.len(), PAGES);
        let causeway = layout.raised_floors.iter().find(|raised| raised.zone == pool.zone).expect("a Causeway");
        let reach = PAGE_SIZE.length() / 2.0;
        let keep_out = page_keep_out(layout, pool.zone);
        let surface = pool.surface(layout.canals(), Default::default());
        for page in &pages {
            for step in 0..400 {
                let now = step as f32 * 7.3;
                let (at, bob) = page.drifter.at(now);
                assert!(bob.abs() <= crate::maps::water::BOB / 2.0 + 1e-6);
                // The page's corners all lie in the Pool and off the Causeway.
                for corner in [Vec2::splat(reach), Vec2::splat(-reach), Vec2::new(reach, -reach), Vec2::new(-reach, reach)] {
                    let spot = at + corner;
                    assert!(pool.covers(spot), "{at} left the Pool at {now}");
                    assert!(!(spot.cmpge(causeway.min).all() && spot.cmple(causeway.max).all()), "{at} is on the Causeway at {now}");
                }
                for &(min, max) in &keep_out {
                    assert!(!(at.cmpgt(min - Vec2::splat(reach - 1e-3)).all() && at.cmplt(max + Vec2::splat(reach - 1e-3)).all()), "{at} is in a keep-out at {now}");
                }
                let height = page.transform(now).translation.y;
                assert!((height - (surface + PAGE_LIFT)).abs() < 0.0071, "{height}");
            }
        }
    }

    #[test]
    fn pages_drift_slowly() {
        let page = &pages(archive())[0];
        let (a, _) = page.drifter.at(10.0);
        let (b, _) = page.drifter.at(11.0);
        assert!(a.distance(b) <= crate::maps::water::DRIFT_SPEED + 1e-4);
    }

    #[test]
    fn drip_points_are_the_same_on_every_machine() {
        // Six, in the Zones the look names, each inside its Zone's volume and (over the Pool) clear of piers and the Causeway.
        let count = |zone| archive().sound.drips.iter().filter(|drip| drip.zone == zone).count();
        assert_eq!((count(zones::FLOODED_CELLAR), count(zones::UNDERCROFT), count(zones::WELL_STAIR)), (3, 2, 1));
        let layout = archive();
        let keep_out = page_keep_out(layout, zones::FLOODED_CELLAR);
        let surface = layout.water[0].surface(layout.canals(), Default::default());
        for &spot in layout.sound.drips {
            let (lo, hi) = crate::maps::map::MapId::Archive.layout().volume(spot.zone);
            assert!(spot.at.cmpgt(lo).all() && spot.at.cmplt(hi).all(), "{spot:?} is outside {:?}", spot.zone);
            if spot.zone == zones::FLOODED_CELLAR {
                let flat = Vec2::new(spot.at.x, spot.at.z);
                assert!(layout.water[0].covers(flat));
                assert_eq!(spot.at.y, surface);
                assert!(!keep_out.iter().any(|&(min, max)| flat.cmpgt(min).all() && flat.cmplt(max).all()), "{spot:?}");
            }
            // The schedule is a function of the point and the drip, not of any state: asked twice, or by a client, it's the same,
            // and every gap is between 1.5 and 4 s.
            let mut last = 0.0;
            for n in 0..50 {
                let time = drip_time(spot.at, n);
                assert_eq!(time, drip_time(spot.at, n));
                let gap = time - last;
                assert!((DRIP_EVERY.0..=DRIP_EVERY.1).contains(&gap), "{gap}");
                last = time;
            }
        }
        // The pages are built from the Layout alone, and no two points drip in step.
        let lines = |layout| pages(layout).iter().map(|page| page.drifter).collect::<Vec<_>>();
        assert_eq!(lines(layout), lines(layout));
        let firsts: Vec<f32> = layout.sound.drips.iter().map(|spot| drip_time(spot.at, 0)).collect();
        for (i, a) in firsts.iter().enumerate() {
            assert!(firsts[i + 1..].iter().all(|b| a != b));
        }
    }

    #[test]
    fn a_drip_is_announced_once_and_its_ripple_fades_in_under_a_second() {
        use bevy::ecs::system::RunSystemOnce;
        use std::time::Duration;
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).add_message::<DripLanded>().init_resource::<Assets<StandardMaterial>>();
        let drips = archive().sound.drips;
        let drip_at = drip_time(drips[0].at, 0);
        app.world_mut().spawn((
            Ripple { point: drips[0], next: 0, next_at: drip_at, last: f32::NEG_INFINITY },
            Transform::default(),
            Visibility::Hidden,
            MeshMaterial3d(Handle::<StandardMaterial>::default()),
        ));
        app.world_mut().resource_mut::<Time>().advance_to(Duration::from_secs_f32(drip_at + 0.1));
        app.world_mut().run_system_once(ripple_rings).unwrap();
        let heard: Vec<DripLanded> = app.world_mut().resource_mut::<Messages<DripLanded>>().drain().collect();
        assert_eq!(heard, [DripLanded { zone: drips[0].zone, at: drips[0].at }]);
        let visibility = *app.world_mut().query::<&Visibility>().single(app.world()).unwrap();
        assert_eq!(visibility, Visibility::Inherited);
        // After its 0.8 s it's gone again, and nothing more is announced before the next drip.
        app.world_mut().resource_mut::<Time>().advance_to(Duration::from_secs_f32(drip_at + RIPPLE_SECONDS + 0.1));
        app.world_mut().run_system_once(ripple_rings).unwrap();
        let visibility = *app.world_mut().query::<&Visibility>().single(app.world()).unwrap();
        assert_eq!(visibility, Visibility::Hidden);
        assert!(app.world_mut().resource_mut::<Messages<DripLanded>>().drain().next().is_none());
    }

    #[test]
    fn the_tide_mark_is_a_band_at_the_water_line_round_walls_piers_and_causeway() {
        let layout = archive();
        let bands = tide_bands(layout.file.map.look.tide_mark.as_ref().expect("a tide mark"));
        let surface = layout.water[0].surface(layout.canals(), Default::default());
        for (size, at) in &bands {
            let (low, high) = (at.y - size.y / 2.0, at.y + size.y / 2.0);
            assert!((low - surface).abs() < 1e-5, "{at}");
            assert!(high <= surface + 0.15 + 1e-5 && size.y > 0.09, "{at}");
            assert!(size.min_element() >= MARK_THICKNESS - 1e-6);
        }
        // Four faces for each of the 8 piers, and the Causeway's two sides, are among them.
        let piers = layout.props.iter().filter(|prop| prop.zone == zones::FLOODED_CELLAR && prop.kind == PropKind::Pillar).count();
        assert_eq!(piers, 8);
        assert!(bands.len() >= piers * 4 + 2 + 4);
        // None of it crosses a doorway: not D9, D10 or the Power Door.
        for (size, at) in &bands {
            let (centre, half) = (Vec2::new(at.x, at.z), Vec2::new(size.x, size.z) / 2.0 + Vec2::splat(0.3));
            for door_at in [Vec2::new(20.0, 10.0), Vec2::new(-10.0, 20.0), Vec2::new(10.0, 20.0)] {
                assert!(!(door_at.cmpgt(centre - half).all() && door_at.cmplt(centre + half).all()), "a band crosses the doorway at {door_at}");
            }
        }
    }
}
