//! A box-built Map's Zones, floors and walls as a Map File has them: a box is two triangles. The
//! Shipped Map ports (#551 on) start from this; until then only tests use it, to hold the two
//! ways of building a Map to the same floors, walls and Zone lookups.

use bevy::prelude::*;
use uuid::Uuid;

use crate::maps::map::{BoxGap, MapId, Slope, STOREY, WALL_THICKNESS, materials, porting};
use crate::maps::water::TideLevel;
use crate::maps::zone::ZoneId;
use crate::storage::map_file::model::{Door, DoorKind, Footprint, Ground, MapFile, OnWall, Opening, Pool, Ramp, Wall, Window, Zone};
use crate::tuning::*;

use super::{Run, ZoneIndex};

type Rect = (Vec2, Vec2);

/// The rectangle two share, if they share any.
fn shared(a: Rect, b: Rect) -> Option<Rect> {
    let (lo, hi) = (a.0.max(b.0), a.1.min(b.1));
    (hi.x - lo.x > 0.01 && hi.y - lo.y > 0.01).then_some((lo, hi))
}

/// The rectangles at height `y` as one Footprint, sharing the corners they have in common.
fn footprint(rects: &[Rect], y: f32) -> Footprint {
    let mut out = Footprint::default();
    for &(min, max) in rects {
        merge(&mut out, &Footprint::rect(min, max, y));
    }
    out
}

fn merge(into: &mut Footprint, other: &Footprint) {
    let indices: Vec<u32> = other
        .vertices
        .iter()
        .map(|vertex| {
            let found = into.vertices.iter().position(|v| v == vertex);
            found.unwrap_or_else(|| {
                into.vertices.push(*vertex);
                into.vertices.len() - 1
            }) as u32
        })
        .collect();
    into.triangles.extend(other.triangles.iter().map(|triangle| triangle.map(|i| indices[i as usize])));
}

/// A flight of steps or a ramp as a Footprint: the face a Player walks on.
pub fn ramp(slope: &Slope) -> Ramp {
    let along = slope.up;
    let across = Vec2::new(-along.y, along.x) * slope.width / 2.0;
    let foot = Vec2::new(slope.foot.x, slope.foot.z);
    let end = foot + along * slope.run;
    let at = |ground: Vec2, y: f32| Vec3::new(ground.x, y, ground.y);
    let top = slope.foot.y + slope.rise;
    Ramp { footprint: Footprint::quad([at(foot - across, slope.foot.y), at(foot + across, slope.foot.y), at(end + across, top), at(end - across, top)]), steps: slope.steps, material: None, paint: None }
}

/// `map`'s Zones, floors and walls. Its machines, Props, lamps and the rest are the ports'.
pub fn from_layout(map: MapId) -> MapFile {
    let layout = map.layout();
    let mut file = MapFile::new(Uuid::nil(), "the game", map.name());
    let floor_material = |zone: ZoneId| materials(map, Some(zone)).map(|set| set.floor.def().0.to_string());
    for id in layout.zone_ids() {
        let def = layout.zone(id);
        let own = layout.floor(id);
        let (lo, hi) = layout.volume(id);
        let plan = (Vec2::new(def.min.x, def.min.z), Vec2::new(def.max.x, def.max.z));
        // The floor as built, less the notches, which are no part of the Zone. A ground Zone's
        // floor runs on under its notches (stair bays): that is ground outside every Zone.
        let mut floor = Vec::new();
        for rect in porting::floor_rects(map, id) {
            floor.extend(porting::rects_around(rect, def.notches));
            let bays: Vec<Rect> = def.notches.iter().filter_map(|&notch| shared(rect, notch)).collect();
            // Each bay is a floor of its own.
            for bay in bays {
                file.ground.push(Ground { footprint: footprint(&[bay], own), material: floor_material(id) });
            }
        }
        let mut zone = Zone {
            name: def.name.to_string(),
            floor: footprint(&floor, own),
            top: hi.y,
            ceiling: Some((hi.y / STOREY).ceil() * STOREY),
            indoor: layout.indoor(id),
            material: floor_material(id),
            ..default()
        };
        if let Some(infill) = layout.infills.iter().find(|infill| infill.zone == id) {
            zone.ceiling = Some(infill.span(map).1);
        }
        for sunken in layout.sunken.iter().filter(|sunken| sunken.zone == id) {
            let y = own - sunken.depth;
            let within = shared((sunken.min, sunken.max), plan);
            // A well the Zone's volume reaches down into is part of it. One in the floor of a
            // Zone stacked over another stands outside it.
            if lo.y < y + 0.5
                && let Some(inside) = within
            {
                zone.sunken.push(Footprint::rect(inside.0, inside.1, y));
            } else {
                file.ground.push(Ground { footprint: Footprint::rect(sunken.min, sunken.max, y), material: floor_material(id) });
                if let Some(inside) = within {
                    for rect in porting::rects_around(inside, def.notches) {
                        zone.wells.push(Footprint::rect(rect.0, rect.1, own));
                    }
                }
            }
        }
        zone.raised = layout.raised_floors.iter().filter(|raised| raised.zone == id).map(|raised| Footprint::rect(raised.min, raised.max, raised.height)).collect();
        zone.ramps = layout.slopes.iter().filter(|slope| slope.zone == id).map(ramp).collect();
        for infill in layout.infills.iter().filter(|infill| infill.zone == id) {
            // One standing in a recessed bed reaches down to it.
            let sunk = layout.sunken.iter().find(|s| s.zone == id && infill.min.cmpge(s.min).all() && infill.max.cmple(s.max).all()).map_or(0.0, |s| s.depth);
            zone.infills.push(Footprint::rect(infill.min, infill.max, own - sunk));
        }
        zone.pools = layout.water.iter().filter(|pool| pool.zone == id).map(|pool| Pool { footprint: Footprint::rect(pool.min, pool.max, pool.bed), surface: pool.surface(layout.canals(), TideLevel::Low), canal: match pool.level { crate::maps::water::Level::Canal(id) => Some(id.0), _ => None } }).collect();
        file.zones.push(zone);
    }

    // The walls, and what is cut in them.
    let mut windows: Vec<(usize, Window)> = Vec::new();
    for (index, call) in porting::wall_calls(map).iter().enumerate() {
        let (a, b) = (call.a, call.b);
        file.walls.push(Wall {
            from: a.to_array(),
            to: b.to_array(),
            base: [call.y0; 2],
            height: call.height,
            thickness: WALL_THICKNESS,
            material: None,
            look: call.open.then(|| "open".to_string()),
            paint: None,
        });
        for &(at, gap) in &call.gaps {
            let on = OnWall { wall: index as u32, at };
            let door = |cost: Option<u64>| Door { on: on.clone(), cost: cost.unwrap_or(0) as u32, kind: if cost.is_some() { DoorKind::Bought } else { DoorKind::Power }, joins: None, gate: false };
            // A Door's joins are kept for now, and dropped below where its faces say the same.
            let joined = |joins: Option<(ZoneId, ZoneId)>| joins.map(|(a, b)| (a.0, b.0));
            match gap {
                BoxGap::Door(joins, price) => file.doors.push(Door { joins: joined(joins), ..door(price) }),
                // A gate Door joins nothing, but planners go by the Zones it guards.
                BoxGap::Gate(guards, price) => file.doors.push(Door { joins: joined(Some(guards)), gate: true, ..door(Some(price)) }),
                BoxGap::PowerGate(guards) => file.doors.push(Door { joins: joined(Some(guards)), gate: true, ..door(None) }),
                BoxGap::LinkedDoor(joins) => file.doors.push(Door { kind: DoorKind::Linked, joins: joined(joins), ..door(None) }),
                BoxGap::Open { width, height } => file.openings.push(Opening { on, width, height: Some(height) }),
                BoxGap::Window => {
                    let mid = a + (b - a).normalize() * at;
                    let number = layout
                        .windows
                        .iter()
                        .position(|(_, c, _)| (c.x - mid.x).abs() < 0.01 && (c.z - mid.y).abs() < 0.01 && (c.y - call.y0).abs() < 0.01)
                        .expect("every window gap is one of the Map's windows");
                    // Which way it looks out, for the windows with a Zone on both faces.
                    let (_, _, out) = layout.windows[number];
                    let normal = Run::new(file.walls.last().expect("just pushed")).expect("a box Map's wall").normal();
                    windows.push((number, Window { on, riser: None, boards: BARRIER_PLANKS, out_back: Some(normal.dot(out) < 0.0) }));
                }
            }
        }
    }
    // Only a window with Zones on both faces has to say which way it looks.
    let zones = ZoneIndex::new(&file.zones);
    for (_, window) in &mut windows {
        let run = Run::new(&file.walls[window.on.wall as usize]).expect("a box Map's wall");
        let faces = super::sides(&zones, &run, window.on.at);
        if faces.iter().flatten().count() < 2 {
            window.out_back = None;
        }
    }
    for door in &mut file.doors {
        let run = Run::new(&file.walls[door.on.wall as usize]).expect("a box Map's wall");
        if let (Some((a, b)), [Some(front), Some(back)]) = (door.joins, super::sides(&zones, &run, door.on.at))
            && ((front.0, back.0) == (a, b) || (back.0, front.0) == (a, b))
        {
            door.joins = None;
        }
    }
    // Numbered as the Map numbers them.
    windows.sort_by_key(|&(number, _)| number);
    file.windows = windows.into_iter().map(|(_, window)| window).collect();
    file
}
