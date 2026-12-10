//! One-click windows, Doors and Openings: a click on a Wall's face cuts one in, or says why it
//! can't. A window comes with what it needs to be played: the ground its Zombies come up on, put
//! outside it if there is none.

use bevy::prelude::*;

use crate::maps::geometry::footprint::flat;
use crate::maps::geometry::{Cut, Geometry, Run};
use crate::maps::map::{DOOR_WIDTH, WINDOW_SPAWN_OUT};
use crate::storage::map_file::model::{Door, Footprint, Ground, MapFile, OnWall, Opening, Window};
use crate::tuning::BARRIER_PLANKS;

use super::item::{self, Item};
use super::ops::{self, tidy};

/// What a new Door costs to open, in Points.
pub const DOOR_COST: u32 = 750;
/// How wide a new Opening is.
pub const OPENING_WIDTH: f32 = DOOR_WIDTH;
/// How far across the ground put outside a window is, so it is room to come up and be shot at.
const PATCH: f32 = 4.0;
/// How far a floor can be under, or over, where a window's Zombies come up and still be what they
/// stand on (as validation reckons it).
const BELOW: f32 = 0.2;
const ABOVE: f32 = 0.5;

/// What is cut into a Wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gap {
    Window,
    Door,
    Opening,
}

impl Gap {
    pub const ALL: [Gap; 3] = [Gap::Window, Gap::Door, Gap::Opening];

    pub fn label(self) -> &'static str {
        match self {
            Gap::Window => "window",
            Gap::Door => "Door",
            Gap::Opening => "Opening",
        }
    }

    fn cut(self, run: &Run, at: f32) -> Option<Cut> {
        match self {
            Gap::Window => Cut::window(run, at),
            Gap::Door => Cut::door(run, at),
            Gap::Opening => Cut::opening(run, at, OPENING_WIDTH, None),
        }
    }

    /// How wide it is, cut.
    pub fn width(self) -> f32 {
        match self {
            Gap::Window => crate::maps::map::WINDOW_WIDTH,
            Gap::Door => DOOR_WIDTH,
            Gap::Opening => OPENING_WIDTH,
        }
    }
}

/// What is already cut into Wall `wall`: its name, and from and to how far along.
pub fn taken(map: &MapFile, wall: usize) -> Vec<(String, f32, f32)> {
    let Some(run) = map.walls.get(wall).and_then(Run::new) else { return Vec::new() };
    let on = |on: &OnWall| on.wall as usize == wall;
    let windows = map.windows.iter().enumerate().filter(|(_, w)| on(&w.on)).filter_map(|(i, w)| Some((format!("Window {i}"), Cut::window(&run, w.on.at)?)));
    let doors = map.doors.iter().enumerate().filter(|(_, d)| on(&d.on)).filter_map(|(i, d)| Some((format!("Door {i}"), Cut::door(&run, d.on.at)?)));
    let openings = map.openings.iter().enumerate().filter(|(_, o)| on(&o.on)).filter_map(|(i, o)| Some((format!("Opening {i}"), Cut::opening(&run, o.on.at, o.width, o.height)?)));
    windows.chain(doors).chain(openings).map(|(name, cut)| (name, cut.start, cut.end)).collect()
}

/// The Zones on the front and back faces of `run`, `at` metres along it.
pub fn faces(geometry: &Geometry, run: &Run, at: f32) -> [Option<u8>; 2] {
    [1.0, -1.0].map(|side| {
        let p = run.point(at, side * (run.thickness / 2.0 + 0.1));
        geometry.zone_at(Vec3::new(p.x, run.base_at(at) + 1.0, p.y)).map(|zone| zone.0)
    })
}

/// Whether some floor is where a window's Zombies come up.
fn floored(map: &MapFile, spawn: Vec3) -> bool {
    item::floors(map).any(|triangle| triangle.covers(flat(spawn)) && (spawn.y - BELOW..=spawn.y + ABOVE).contains(&triangle.height(flat(spawn))))
}

/// Cuts a `gap` into the Wall nearest `point` (or `wall`), where `point` is along it, and says
/// what it made. Says why it can't instead: no Wall, no room, something already there, or Zones
/// that don't suit it (a Door joins two Zones; a window looks out of one onto none). A window
/// puts ground outside it if there is none for its Zombies to come up on.
pub fn place(map: &mut MapFile, geometry: &Geometry, gap: Gap, point: Vec3, wall: Option<usize>, grid: f32) -> Result<Item, String> {
    let name = gap.label();
    let (index, run) = match wall {
        Some(i) => (i, map.walls.get(i).and_then(Run::new).ok_or("there is no such Wall")?),
        None => ops::nearest_wall(map, point).map(|spot| (spot.wall, spot.run)).ok_or("there is no Wall there: click on a Wall")?,
    };
    let width = gap.width();
    if run.length < width {
        return Err(format!("Wall {index} is only {:.1} m long: too short for a {name} {width:.1} m wide", run.length));
    }
    let clicked = (flat(point) - run.from).dot(run.along);
    let half = width / 2.0;
    if clicked < half || clicked > run.length - half {
        let end = clicked.clamp(0.0, run.length).min(run.length - clicked.clamp(0.0, run.length));
        return Err(format!(
            "too near the corner: a {name} is {width:.1} m wide, so it needs {half:.1} m of Wall either side of its middle, and that spot is {end:.1} m from the end of Wall {index}"
        ));
    }
    let at = ops::along(run, clicked, width, grid);
    let cut = gap.cut(&run, at).ok_or_else(|| format!("a {name} doesn't fit there on Wall {index}"))?;
    if let Some((other, ..)) = taken(map, index).into_iter().find(|&(_, start, end)| cut.start < end && start < cut.end) {
        return Err(format!("it would overlap {other}: click on a clear part of the Wall"));
    }
    let [front, back] = faces(geometry, &run, at);
    let on = OnWall { wall: index as u32, at };
    match gap {
        Gap::Door | Gap::Opening => match (front, back) {
            (Some(a), Some(b)) if a == b && gap == Gap::Door => return Err("both faces of that Wall are the same Zone: a Door joins two Zones".into()),
            (Some(_), Some(_)) => {}
            _ => {
                let side = |zone: Option<u8>| if zone.is_some() { "a Zone" } else { "no Zone" };
                return Err(format!(
                    "a {name} joins two Zones, and this Wall has {} on one face and {} on the other",
                    side(front),
                    side(back)
                ));
            }
        },
        Gap::Window => match (front, back) {
            (Some(_), None) | (None, Some(_)) => {}
            (Some(_), Some(_)) => return Err("both faces of that Wall look into Zones: a window needs an outside, with no Zone, to let Zombies in from".into()),
            (None, None) => return Err("neither face of that Wall looks into a Zone: a window lets into a Zone".into()),
        },
    }
    if gap == Gap::Window {
        // It looks out of the face with no Zone.
        let normal = if back.is_none() { -run.normal() } else { run.normal() };
        let ground = run.point(cut.middle(), 0.0);
        let centre = Vec3::new(ground.x, run.base_at(cut.middle()), ground.y);
        let spawn = centre + Vec3::new(normal.x, 0.0, normal.y) * WINDOW_SPAWN_OUT;
        if geometry.zone_at(spawn + Vec3::Y * 0.1).is_some() {
            return Err("the ground outside that window is inside another Zone: Zombies come up outside every Zone".into());
        }
        if !floored(map, spawn) {
            let (min, max) = (flat(spawn) - Vec2::splat(PATCH / 2.0), flat(spawn) + Vec2::splat(PATCH / 2.0));
            map.ground.push(Ground { footprint: Footprint::rect(min.map(tidy), max.map(tidy), tidy(spawn.y)), material: None });
        }
        map.windows.push(Window { on, boards: BARRIER_PLANKS, ..default() });
        return Ok(Item::Window(map.windows.len() - 1));
    }
    if gap == Gap::Door {
        map.doors.push(Door { on, cost: DOOR_COST, ..default() });
        return Ok(Item::Door(map.doors.len() - 1));
    }
    map.openings.push(Opening { on, width, height: None });
    Ok(Item::Opening(map.openings.len() - 1))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::storage::map_file::load::MapSource;
    use crate::storage::map_file::model::{Wall, Zone};
    use std::path::Path;
    use uuid::Uuid;

    fn wall(from: Vec2, to: Vec2) -> Wall {
        Wall { from: from.to_array(), to: to.to_array(), base: [0.0; 2], height: 4.0, thickness: 0.4, ..default() }
    }

    /// Two rooms side by side, walled round and divided, with no ground outside.
    pub(crate) fn rooms() -> MapFile {
        let mut map = MapFile::new(Uuid::from_u128(7), "Ada", "Rooms");
        let room = |name: &str, min: Vec2, max: Vec2| Zone { name: name.into(), floor: Footprint::rect(min, max, 0.0), top: 4.0, ..default() };
        map.zones = vec![room("West", Vec2::new(-8.0, -4.0), Vec2::new(0.0, 4.0)), room("East", Vec2::new(0.0, -4.0), Vec2::new(8.0, 4.0))];
        let v = Vec2::new;
        map.walls = vec![
            wall(v(-8.0, -4.0), v(8.0, -4.0)),
            wall(v(-8.0, 4.0), v(8.0, 4.0)),
            wall(v(-8.0, -4.0), v(-8.0, 4.0)),
            wall(v(8.0, -4.0), v(8.0, 4.0)),
            wall(v(0.0, -4.0), v(0.0, 4.0)),
        ];
        map
    }

    fn report(map: &MapFile) -> crate::maps::validate::Report {
        crate::maps::validate::validate(map, MapSource::Player, Path::new("/nonexistent"))
    }

    #[test]
    fn one_click_window_gets_a_riser() {
        let mut map = rooms();
        let geometry = Geometry::new(&map);
        // A click on the west end Wall's outer face, in the middle of it.
        let item = place(&mut map, &geometry, Gap::Window, Vec3::new(-8.3, 1.0, 0.0), Some(2), 0.25).unwrap();
        assert_eq!(item, Item::Window(0));
        assert_eq!(map.windows[0].boards, BARRIER_PLANKS);
        // The game plays the default Riser only: this one stands on ground put there for it.
        assert!(map.windows[0].riser.is_none());
        assert_eq!(map.ground.len(), 1, "no floor outside, so ground is laid");
        let built = Geometry::new(&map);
        let spawn = built.windows[0].spawn;
        assert!(spawn.x < -9.0, "{spawn}");
        assert!(map.ground[0].footprint.height_at(flat(spawn)).is_some());
        let found = report(&map);
        assert!(!found.findings.iter().any(|finding| matches!(finding.check, crate::maps::validate::Check::WindowWithoutRiser | crate::maps::validate::Check::RiserInAnotherZone)), "{:?}", found.findings);

        // A second one beside it uses the ground that is there.
        let beside = place(&mut map, &built, Gap::Window, Vec3::new(-8.3, 1.0, 1.7), Some(2), 0.0);
        assert_eq!(beside, Ok(Item::Window(1)));
        assert_eq!(map.ground.len(), 1);
        // One on another Wall needs ground of its own, on the face that has no Zone.
        let north = place(&mut map, &built, Gap::Window, Vec3::new(0.0, 1.0, -4.3), Some(0), 0.25);
        assert_eq!(north, Ok(Item::Window(2)));
        assert_eq!(map.ground.len(), 2);
        assert!(Geometry::new(&map).windows[2].spawn.z < -5.0);
        // One that overlaps another is refused.
        let over = place(&mut map, &built, Gap::Window, Vec3::new(-8.3, 1.0, 1.0), Some(2), 0.0).unwrap_err();
        assert!(over.contains("overlap Window"), "{over}");
    }

    #[test]
    fn an_opening_too_near_a_corner_is_refused() {
        let mut map = rooms();
        let geometry = Geometry::new(&map);
        let before = map.clone();
        // A Wall's end is at z = -4: 0.5 m from it is closer than half an Opening.
        let near = place(&mut map, &geometry, Gap::Opening, Vec3::new(0.0, 1.0, -3.5), Some(4), 0.25).unwrap_err();
        assert!(near.contains("too near the corner") && near.contains("0.5 m from the end"), "{near}");
        assert_eq!(map, before, "a refusal changes nothing");
        // And the same for the other end, and for a Door and a window.
        for gap in Gap::ALL {
            let far = place(&mut map, &geometry, gap, Vec3::new(-8.0, 1.0, 3.9), Some(2), 0.25).unwrap_err();
            assert!(far.contains("too near the corner"), "{gap:?}: {far}");
        }
        // The middle is fine.
        assert_eq!(place(&mut map, &geometry, Gap::Opening, Vec3::new(0.2, 1.0, 0.0), Some(4), 0.25), Ok(Item::Opening(0)));
        assert_eq!(map.openings[0].on.at, 4.0);
        // Another on top of it is refused, and says which it overlaps.
        let over = place(&mut map, &geometry, Gap::Door, Vec3::new(0.2, 1.0, 1.0), Some(4), 0.25).unwrap_err();
        assert!(over.contains("overlap Opening 0"), "{over}");
        // And a Wall too short for one says how short it is.
        map.walls.push(wall(Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0)));
        let short = place(&mut map, &geometry, Gap::Door, Vec3::new(0.5, 1.0, 0.0), Some(5), 0.25).unwrap_err();
        assert!(short.contains("only 1.0 m long"), "{short}");
    }

    #[test]
    fn a_door_and_a_window_each_say_which_zones_they_need() {
        let mut map = rooms();
        let geometry = Geometry::new(&map);
        // The middle Wall has West on one face and East on the other: no window, a Door is fine.
        let window = place(&mut map, &geometry, Gap::Window, Vec3::new(0.0, 1.0, 0.0), Some(4), 0.25).unwrap_err();
        assert!(window.contains("needs an outside"), "{window}");
        // An outer Wall has a Zone on one face only: no Door.
        let door = place(&mut map, &geometry, Gap::Door, Vec3::new(-8.0, 1.0, 0.0), Some(2), 0.25).unwrap_err();
        assert!(door.contains("joins two Zones"), "{door}");
        assert_eq!(place(&mut map, &geometry, Gap::Door, Vec3::new(0.0, 1.0, 0.0), Some(4), 0.25), Ok(Item::Door(0)));
        assert_eq!((map.doors[0].cost, map.doors[0].on.at), (DOOR_COST, 4.0));
    }
}
