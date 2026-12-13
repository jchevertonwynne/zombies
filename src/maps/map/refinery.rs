//! The Refinery Map: an oil refinery at night, in 15 Zones on three levels, with its six Fuel Lines (seven Blazes and twelve
//! Valves, #507 and #508).
//!
//! Built at the world origin (ADR 0009), plan (-60, 0) to (60, 90), north +z. Two networks laid over each other:
//!
//! - The ground (y 0): a 3 x 3 grid of yards and sheds, hemmed by a 3 m blast wall and cut by 3.6 m fire walls with a Door in each. South
//!   row: the Tanker Dock, the Gatehouse (start) and the Fitting Shop; middle row: the Tank Farm, the Rack Road and the Compressor House;
//!   north row: the Flare Yard, the Column Yard and the Substation. Nine Zones, three of them (the sheds) indoors.
//! - The catwalks (y 4) over the yards: the Rack Walk down the middle (the top deck of the pipe rack), the Tank Walk (the Girder Ring round
//!   Tank A and the North Gantry) to the west, the Pipe Bridge to the east, the Control House on stilts and the Column Platform.
//! - The Tower Deck (y 8) round the cracking column, with Pack-a-Punch.
//!
//! Six flights of steel stairs (S1 to S6) climb in bays that stand in no ground Zone's box (`ZoneDef::notches`), each owned by the Zone at its
//! top, its Door at the foot. The one drop is the gap in the Rack Walk's east railing at z 30, on a 1 m cantilever, a 4 m fall into the Rack
//! Road's east lane, gated on S1.
//!
//! What is in the file the game reads (`assets/maps/refinery/map.ron`): the Zones and what is in them, the walls, pens and cages, the Fuel
//! Lines, the floodlights, the Props, the lamps, the machines and the path nodes. What is here names its Zones, holds the code that draws the plant
//! structures (`plant`, whose colliders are Props of the file) and the sky (`sky`), and holds the file to what it promises. The file itself
//! says which Props are which structure, its soot, its grated fire and its skyline (`look.structures`, `soot`, `skyline`; ADR 0011), so a
//! Custom Map can say them too.

/// The Zone ids the code and its tests name; the Zones themselves are in the Map File.
#[allow(dead_code)]
pub mod zones;
pub(crate) mod plant;
pub(crate) mod sky;

#[cfg(test)]
use bevy::prelude::*;

#[cfg(test)]
use crate::maps::fire::{Blaze, FuelLineId, LitMask, blaze_at, walk_crosses};
#[cfg(test)]
use crate::maps::zone::ZoneId;
#[cfg(test)]
use super::{Layout, STOREY};

/// The levels: the ground, the catwalks a storey up and the Tower Deck two.
#[cfg(test)]
const GROUND: f32 = 0.0;
#[cfg(test)]
const CATWALK: f32 = STOREY;
#[cfg(test)]
const DECK: f32 = 2.0 * STOREY;
/// How tall a railing is.
#[cfg(test)]
const RAIL: f32 = 1.1;

/// A spot on a wall or a floor's plan in the Refinery.
#[cfg(test)]
const fn v(x: f32, z: f32) -> Vec2 {
    Vec2::new(x, z)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemies::nav::NavGraph;
    use crate::maps::map::{MapId, window_spawn};

    fn refinery() -> &'static Layout {
        MapId::Refinery.layout()
    }

    /// The Props the plant doesn't dress: the 119 of the Tanker Dock, the sheds and the yards.
    fn props() -> &'static [crate::maps::map::Prop] {
        &refinery().props[plant::PLANT.len()..]
    }

    const GROUND_ZONES: [ZoneId; 9] = [zones::GATEHOUSE, zones::TANKER_DOCK, zones::FITTING_SHOP, zones::TANK_FARM, zones::RACK_ROAD, zones::COMPRESSOR_HOUSE, zones::FLARE_YARD, zones::COLUMN_YARD, zones::SUBSTATION];
    const CATWALK_ZONES: [ZoneId; 5] = [zones::RACK_WALK, zones::TANK_WALK, zones::PIPE_BRIDGE, zones::CONTROL_HOUSE, zones::COLUMN_PLATFORM];

    #[test]
    fn fifteen_zones_starting_in_the_gatehouse_centred_on_the_origin_twelve_of_them_out_of_doors() {
        assert_eq!(refinery().ids().len(), 15);
        assert_eq!(refinery().start_zone(), zones::GATEHOUSE);
        assert_eq!(refinery().plan, (Vec2::new(-60.0, 0.0), Vec2::new(60.0, 90.0)));
        for zone in GROUND_ZONES {
            assert_eq!(crate::maps::map::MapId::Refinery.layout().floor(zone), GROUND, "{}", crate::maps::map::MapId::Refinery.layout().zone_name(zone));
        }
        for zone in CATWALK_ZONES {
            assert_eq!(crate::maps::map::MapId::Refinery.layout().floor(zone), CATWALK, "{}", crate::maps::map::MapId::Refinery.layout().zone_name(zone));
        }
        assert_eq!(crate::maps::map::MapId::Refinery.layout().floor(zones::TOWER_DECK), DECK);
        assert_eq!(refinery().outdoor.len(), 12);
        for zone in [zones::FITTING_SHOP, zones::COMPRESSOR_HOUSE, zones::CONTROL_HOUSE] {
            assert!(refinery().indoor(zone), "{}", crate::maps::map::MapId::Refinery.layout().zone_name(zone));
        }
        for zone in refinery().ids().iter().filter(|zone| ![zones::FITTING_SHOP, zones::COMPRESSOR_HOUSE, zones::CONTROL_HOUSE].contains(zone)) {
            assert!(!refinery().indoor(*zone), "{}", crate::maps::map::MapId::Refinery.layout().zone_name(*zone));
        }
        assert!(refinery().roofed && refinery().outside.is_some());
        assert!(refinery().sections.is_empty() && refinery().generators.is_empty() && !refinery().dark() && refinery().shifting.is_empty());
        assert_eq!(refinery().zones.len(), 15);
        assert_eq!(MapId::Refinery.barriers().count(), 29);
    }

    /// The Zones' boxes at #508's volumes: the Tank Walk's is its three rectangles' bounding box, and every ground Zone is a yard or shed of the grid.
    #[test]
    fn the_zones_stand_where_the_plan_puts_them() {
        let rect = |zone: ZoneId| {
            let (lo, hi) = crate::maps::map::MapId::Refinery.layout().volume(zone);
            (lo.x, hi.x, lo.z, hi.z)
        };
        assert_eq!(rect(zones::GATEHOUSE), (-20.0, 20.0, 0.0, 20.0));
        assert_eq!(rect(zones::TANKER_DOCK), (-60.0, -20.0, 0.0, 20.0));
        assert_eq!(rect(zones::FITTING_SHOP), (20.0, 60.0, 0.0, 20.0));
        assert_eq!(rect(zones::TANK_FARM), (-60.0, -20.0, 20.0, 60.0));
        assert_eq!(rect(zones::RACK_ROAD), (-20.0, 20.0, 20.0, 60.0));
        assert_eq!(rect(zones::COMPRESSOR_HOUSE), (20.0, 60.0, 20.0, 60.0));
        assert_eq!(rect(zones::FLARE_YARD), (-60.0, -20.0, 60.0, 90.0));
        assert_eq!(rect(zones::COLUMN_YARD), (-20.0, 20.0, 60.0, 90.0));
        assert_eq!(rect(zones::SUBSTATION), (20.0, 60.0, 60.0, 90.0));
        assert_eq!(rect(zones::RACK_WALK), (-4.0, 4.0, 20.0, 64.0));
        assert_eq!(rect(zones::TANK_WALK), (-58.0, -4.0, 30.0, 64.0));
        assert_eq!(rect(zones::PIPE_BRIDGE), (4.0, 36.0, 52.0, 62.0));
        assert_eq!(rect(zones::CONTROL_HOUSE), (24.0, 56.0, 62.0, 86.0));
        assert_eq!(rect(zones::COLUMN_PLATFORM), (-12.0, 12.0, 64.0, 88.0));
        assert_eq!(rect(zones::TOWER_DECK), (-8.0, 8.0, 68.0, 84.0));
        // The Tank Walk is three rectangles: the Girder Ring, the North Gantry and the landing of S3.
        let walk = zones::TANK_WALK;
        let on_walk = |x: f32, z: f32| crate::maps::map::MapId::Refinery.layout().has(walk, Vec3::new(x, CATWALK + 0.1, z));
        assert!(on_walk(-48.0, 32.0) && on_walk(-30.0, 52.0) && on_walk(-56.0, 55.0));
        assert!(!on_walk(-20.0, 40.0) && !on_walk(-30.0, 60.0) && !on_walk(-56.0, 60.0));
    }

    /// Boxes may be stacked (a catwalk's over a ground Zone's) but never overlap in all three axes.
    #[test]
    fn refinery_zone_boxes_do_not_overlap_across_levels() {
        let mut stacked = 0;
        for &a in refinery().ids() {
            for &b in refinery().ids().iter().filter(|&&b| b != a) {
                let ((alo, ahi), (blo, bhi)) = (crate::maps::map::MapId::Refinery.layout().volume(a), crate::maps::map::MapId::Refinery.layout().volume(b));
                let overlap_plan = alo.x < bhi.x && blo.x < ahi.x && alo.z < bhi.z && blo.z < ahi.z;
                let overlap_height = alo.y < bhi.y && blo.y < ahi.y;
                assert!(!(overlap_plan && overlap_height), "{} overlaps {}", crate::maps::map::MapId::Refinery.layout().zone_name(a), crate::maps::map::MapId::Refinery.layout().zone_name(b));
                if overlap_plan && !overlap_height {
                    stacked += 1;
                }
            }
        }
        assert!(stacked > 10, "only {stacked} stacked pairs");
    }

    /// Every stair bay stands in no ground Zone's box (S3's crosses the Tank Farm and the Flare Yard's wall), and each Door at its foot joins the
    /// Zone it climbs from to the Zone at its top.
    #[test]
    fn refinery_stair_bays_sit_in_no_ground_zone() {
        let bays = [("S1", zones::REFINERY_S1), ("S2", zones::REFINERY_S2), ("S3", zones::REFINERY_S3), ("S4", zones::REFINERY_S4), ("S5", zones::REFINERY_S5), ("S6", zones::REFINERY_S6)];
        for (name, (min, max)) in bays {
            let mut x = min.x + 0.2;
            while x < max.x {
                let mut z = min.y + 0.2;
                while z < max.y {
                    for y in [0.1, 1.0, 3.0] {
                        let zone = crate::enemies::nav::zone_at(MapId::Refinery, Vec3::new(x, y, z));
                        assert!(zone.is_none_or(|zone| crate::maps::map::MapId::Refinery.layout().floor(zone) != GROUND), "the {name}'s bay is in the {zone:?}'s box at ({x}, {y}, {z})");
                    }
                    z += 0.5;
                }
                x += 0.5;
            }
        }
        // The stairs are owned by the Zone at their top: each Slope's Zone is a catwalk or the Tower Deck.
        let stairs: Vec<_> = refinery().slopes.iter().filter(|slope| refinery().floor(slope.zone) >= CATWALK).collect();
        assert_eq!(stairs.len(), 6);
        for slope in stairs {
            assert!(crate::maps::map::MapId::Refinery.layout().floor(slope.zone) >= CATWALK, "{}", crate::maps::map::MapId::Refinery.layout().zone_name(slope.zone));
            assert_eq!((slope.rise, slope.run), (STOREY, 8.0));
        }
        // A ground Zone's notches are exactly the bays it holds.
        assert!(crate::maps::map::MapId::Refinery.layout().zone(zones::TANK_FARM).notches.len() == 2 && crate::maps::map::MapId::Refinery.layout().zone(zones::FLARE_YARD).notches.len() == 1 && crate::maps::map::MapId::Refinery.layout().zone(zones::RACK_ROAD).notches.len() == 1);
        assert!(crate::maps::map::MapId::Refinery.layout().zone(zones::COLUMN_YARD).notches.len() == 2 && crate::maps::map::MapId::Refinery.layout().zone(zones::SUBSTATION).notches.len() == 1);
    }

    /// Every Blaze of every line as (line, name, blaze).
    fn blazes() -> Vec<(FuelLineId, &'static str, &'static Blaze)> {
        refinery().fuel_lines.iter().enumerate().flat_map(|(i, line)| line.blazes.iter().map(move |blaze| (FuelLineId(i as u8), line.name, blaze))).collect()
    }

    /// How far (flat) a point is from a Blaze's rectangle: 0 inside it.
    fn rect_distance(blaze: &Blaze, at: Vec3) -> f32 {
        Vec2::new((blaze.min.x - at.x).max(0.0).max(at.x - blaze.max.x), (blaze.min.y - at.z).max(0.0).max(at.z - blaze.max.y)).length()
    }

    fn every_line() -> LitMask {
        LitMask::first(refinery().fuel_lines.len())
    }

    /// Every Door bought and every drop open, as `NavState` joins.
    fn every_door() -> Vec<(ZoneId, ZoneId)> {
        refinery()
            .nav_edges
            .iter()
            .filter_map(|&(_, _, gate)| match gate {
                crate::enemies::nav::Gate::Door(a, b) | crate::enemies::nav::Gate::DoorDrop(a, b) => Some((a, b)),
                _ => None,
            })
            .collect()
    }

    /// The Refinery has six Fuel Lines of seven Blazes and twelve Valves in the order of #508, and every other Map has none.
    #[test]
    fn refinery_has_six_fuel_lines_seven_blazes_and_twelve_valves_and_no_other_map_has_any() {
        let names: Vec<_> = refinery().fuel_lines.iter().map(|line| line.name).collect();
        assert_eq!(names, ["Rack Line", "Bund Line", "Gantry Line", "Flare Line", "Furnace Line", "Dock Line"]);
        assert_eq!(blazes().len(), 7);
        assert_eq!(refinery().fuel_lines.iter().map(|line| line.valves.len()).sum::<usize>(), 12);
        assert!(refinery().fuel_lines.len() <= crate::maps::fire::MAX_LINES);
        for map in MapId::ALL.into_iter().filter(|&map| map != MapId::Refinery) {
            assert!(map.layout().fuel_lines.is_empty(), "{map:?}");
            assert!(!map.layout().nav_edges.iter().any(|&(_, _, gate)| matches!(gate, crate::enemies::nav::Gate::Fire(_))), "{map:?}");
        }
    }

    /// No path node stands in a Blaze (the edges of the rectangle count as in).
    #[test]
    fn no_path_node_in_a_blaze() {
        for &(node, x, y, z) in refinery().nav_nodes {
            assert_eq!(blaze_at(refinery(), every_line(), Vec3::new(x, y, z)), None, "node {node} at ({x}, {y}, {z})");
        }
    }

    /// Every edge whose straight walk crosses a Blaze is `Gate::Fire` of that very line, and every `Gate::Fire` edge crosses a Blaze of its line.
    #[test]
    fn every_edge_across_a_blaze_is_fire_gated_by_its_line() {
        let graph = NavGraph::new(MapId::Refinery);
        let (mut gated, mut crossing) = (0, 0);
        for edge in &graph.edges {
            let (a, b) = (graph.nodes[edge.from].at, graph.nodes[edge.to].at);
            let crosses = walk_crosses(refinery(), every_line(), a, b, 0.0);
            if crosses.is_some() {
                crossing += 1;
            }
            match (crosses, edge.gate) {
                (Some(line), crate::enemies::nav::Gate::Fire(gate)) => {
                    assert_eq!(line, gate, "{} - {}", graph.nodes[edge.from].name, graph.nodes[edge.to].name);
                    gated += 1;
                }
                (None, crate::enemies::nav::Gate::Fire(_)) => panic!("{} - {} is Fire-gated but crosses no Blaze", graph.nodes[edge.from].name, graph.nodes[edge.to].name),
                (Some(_), gate) => panic!("{} - {} crosses a Blaze with gate {gate:?}", graph.nodes[edge.from].name, graph.nodes[edge.to].name),
                (None, _) => {}
            }
        }
        assert_eq!((gated, crossing), (7, 7), "one edge across each of the seven Blazes");
        // Each line has an edge across each of its Blazes.
        for (i, line) in refinery().fuel_lines.iter().enumerate() {
            let n = graph.edges.iter().filter(|edge| edge.gate == crate::enemies::nav::Gate::Fire(FuelLineId(i as u8))).count();
            assert_eq!(n, line.blazes.len(), "{}", line.name);
        }
    }

    /// With every line Lit and every Door open, every path node reaches every other (but a window's outside node, which is only entered
    /// the one way, through its Barrier).
    #[test]
    fn every_zone_is_reachable_with_every_line_lit() {
        let graph = NavGraph::new(MapId::Refinery);
        let doors = every_door();
        let yes = |_: crate::maps::map::BarrierId| true;
        let state = crate::enemies::nav::NavState::new(&doors, &yes).with_lit(every_line());
        let start = graph.nearest(refinery().seat_start(0));
        let inside: Vec<usize> = (0..graph.nodes.len()).filter(|&i| !graph.nodes[i].name.ends_with("_out")).collect();
        assert!(inside.len() > 400);
        for &node in &inside {
            assert!(graph.plan(start, node, state).is_some(), "{} is cut off from the start with every line Lit", graph.nodes[node].name);
            assert!(graph.plan(node, start, state).is_some(), "{} can't reach the start with every line Lit", graph.nodes[node].name);
        }
        // And the Rack Line's pocket between its Blazes is among them.
        let pocket = graph.nearest(Vec3::new(-1.7454548, 0.0, 38.254547));
        assert!(graph.plan(start, pocket, state).is_some());
        // Whereas the same walk is shorter with a line Shut (the Fire gate is a real gate).
        let shut = crate::enemies::nav::NavState::new(&doors, &yes);
        let (a, b) = (graph.nearest(Vec3::new(-40.0, 0.0, 36.5)), graph.nearest(Vec3::new(-40.0, 0.0, 43.5)));
        let length = |state| graph.plan(a, b, state).unwrap().len();
        assert_eq!(length(shut), 2, "straight through the Bund Line's gap when it is Shut");
        assert!(length(state) > 4, "round the tank when it is Lit");
    }

    #[test]
    fn power_and_pack_a_punch_are_reachable_from_the_start_with_every_line_lit() {
        let graph = NavGraph::new(MapId::Refinery);
        let doors = every_door();
        let yes = |_: crate::maps::map::BarrierId| true;
        let state = crate::enemies::nav::NavState::new(&doors, &yes).with_lit(every_line());
        let start = graph.nearest(refinery().seat_start(0));
        for (what, at) in [("the Power Switch", crate::maps::power::switch_spot(MapId::Refinery).unwrap().0), ("Pack-a-Punch", crate::weapons::pack_a_punch::machine_at(MapId::Refinery))] {
            let near = graph.nearest(at);
            assert!(graph.plan(start, near, state).is_some(), "{what} is cut off from the start with every line Lit");
            assert!(graph.plan(near, start, state).is_some(), "{what} can't reach the start with every line Lit");
        }
    }

    /// The shortest ways to the Power Switch and to Pack-a-Punch (with every line Shut, so nothing is closed) cross no Fire-gated edge: the
    /// Power route never depends on a Valve.
    #[test]
    fn refinery_power_and_pack_a_punch_routes_cross_no_fire_gated_edge() {
        let graph = NavGraph::new(MapId::Refinery);
        let doors = every_door();
        let yes = |_: crate::maps::map::BarrierId| true;
        let open = crate::enemies::nav::NavState::new(&doors, &yes);
        let start = graph.nearest(refinery().seat_start(0));
        for (what, at) in [("the Power Switch", crate::maps::power::switch_spot(MapId::Refinery).unwrap().0), ("Pack-a-Punch", crate::weapons::pack_a_punch::machine_at(MapId::Refinery))] {
            let path = graph.plan(start, graph.nearest(at), open).unwrap();
            for pair in path.windows(2) {
                let gated = graph.edges.iter().any(|edge| matches!(edge.gate, crate::enemies::nav::Gate::Fire(_)) && ((edge.from, edge.to) == (pair[0], pair[1]) || (edge.to, edge.from) == (pair[0], pair[1])));
                assert!(!gated, "the route to {what} crosses a Blaze at {} - {}", graph.nodes[pair[0]].name, graph.nodes[pair[1]].name);
            }
        }
    }

    /// Each Blaze stands in its own Zone on that Zone's floor, never in the Gatehouse (where every Run starts) and never in a doorway.
    #[test]
    fn no_blaze_in_the_starting_zone_or_a_doorway() {
        for (_, name, blaze) in blazes() {
            assert_ne!(blaze.zone, refinery().start_zone(), "the {name}");
            assert_eq!(blaze.floor, crate::maps::map::MapId::Refinery.layout().floor(blaze.zone), "the {name} burns on its Zone's floor");
            for corner in [blaze.min, blaze.max, Vec2::new(blaze.min.x, blaze.max.y), Vec2::new(blaze.max.x, blaze.min.y)] {
                assert!(crate::maps::map::MapId::Refinery.layout().has(blaze.zone, Vec3::new(corner.x, blaze.floor + 0.1, corner.y)), "the {name}'s corner {corner} is in {}", crate::maps::map::MapId::Refinery.layout().zone_name(blaze.zone));
            }
        }
        // A doorway is the middle of every Door edge's two nodes (they stand 1.8 m either side of the wall gap).
        let graph = NavGraph::new(MapId::Refinery);
        for edge in graph.edges.iter().filter(|edge| matches!(edge.gate, crate::enemies::nav::Gate::Door(..))) {
            let mid = (graph.nodes[edge.from].at + graph.nodes[edge.to].at) / 2.0;
            for (_, name, blaze) in blazes() {
                if (mid.y - blaze.floor).abs() < 1.0 {
                    assert!(rect_distance(blaze, mid) >= 1.5, "the {name} is {} m from the Door at {mid}", rect_distance(blaze, mid));
                }
            }
        }
    }

    /// Nothing placed stands within 1.5 m of a Blaze: no Spawn Point, Barrier, Buyable, Box Location, Trap or Valve (a Valve's spot is also
    /// clear of the plant and of the Blaze itself).
    #[test]
    fn nothing_stands_within_1_5_m_of_a_blaze() {
        use crate::economy::perk::Perk;
        let layout = refinery();
        let mut things: Vec<(String, Vec3)> = Vec::new();
        for i in 0..layout.windows.len() {
            let barrier = crate::maps::map::BarrierId(i as u8);
            things.push((format!("window {i}'s Barrier"), crate::maps::map::window_centre(MapId::Refinery, barrier)));
            things.push((format!("window {i}'s Spawn Point"), window_spawn(crate::maps::map::MapId::Refinery, barrier)));
        }
        for &(_, at) in layout.risers.iter().chain(layout.hellhound_spawns).chain(layout.special_spawns) {
            things.push(("a Spawn Point".into(), at));
        }
        for &(weapon, _, at, _) in layout.wall_weapons {
            things.push((format!("the {weapon:?} wall"), at));
        }
        for &(wall, _, at, _) in crate::weapons::equipment::equipment_walls(MapId::Refinery) {
            things.push((format!("the {wall:?} wall"), at));
        }
        for perk in Perk::ALL {
            things.push((format!("{perk:?}"), perk.machine_spot(MapId::Refinery).unwrap().0));
        }
        things.push(("the Power Switch".into(), crate::maps::power::switch_spot(MapId::Refinery).unwrap().0));
        things.push(("Pack-a-Punch".into(), crate::weapons::pack_a_punch::machine_at(MapId::Refinery)));
        for i in MapId::Refinery.box_locations() {
            things.push((format!("Box Location {i}"), MapId::Refinery.layout().box_locations[i].1));
        }
        for &((a, b), at, switch_x) in crate::maps::trap::traps(MapId::Refinery) {
            things.push((format!("the Trap at {} / {}", crate::maps::map::MapId::Refinery.layout().zone_name(a), crate::maps::map::MapId::Refinery.layout().zone_name(b)), at));
            things.push(("a Trap switch".into(), Vec3::new(switch_x, at.y, at.z)));
        }
        for line in layout.fuel_lines {
            for &(_, spot, _) in line.valves {
                things.push((format!("a Valve of the {}", line.name), spot));
            }
        }
        // The Doors: every wall gap in the Layout's nav graph (its `d<n>_a` and `_b` nodes stand 1.8 m either side of a Door).
        for &(node, x, y, z) in layout.nav_nodes.iter().filter(|(n, ..)| n.ends_with("_a") || n.ends_with("_b")) {
            things.push((format!("the Door node {node}"), Vec3::new(x, y, z)));
        }
        let mut bad = Vec::new();
        for (what, at) in &things {
            for (_, name, blaze) in blazes() {
                // The one on a catwalk is judged against catwalk fixtures only, and the ground ones against the ground's.
                if (at.y - blaze.floor).abs() > 1.0 {
                    continue;
                }
                let d = rect_distance(blaze, *at);
                if d < 1.5 {
                    bad.push(format!("{what} at {at} is {d:.2} m from the {name}"));
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// Each line has two Valves, one each side of its Blazes, on its Blazes' floor, outside them and clear of the plant.
    #[test]
    fn every_fuel_line_has_two_valves_outside_its_blazes() {
        for line in refinery().fuel_lines {
            assert_eq!(line.valves.len(), 2, "the {}", line.name);
            assert!((1..=3).contains(&line.blazes.len()), "the {}", line.name);
            for &(zone, spot, facing) in line.valves {
                assert!(crate::maps::map::MapId::Refinery.layout().has(zone, spot + Vec3::Y * 0.1), "the {}'s Valve at {spot} is in {}", line.name, crate::maps::map::MapId::Refinery.layout().zone_name(zone));
                assert!((facing.length() - 1.0).abs() < 1e-5);
                for blaze in line.blazes {
                    assert!(rect_distance(blaze, spot) >= 1.5, "the {}'s Valve at {spot} is {} m from its Blaze", line.name, rect_distance(blaze, spot));
                    // It looks at the Blaze: the way it faces gets nearer to it.
                    let ahead = spot + Vec3::new(facing.x, 0.0, facing.y);
                    assert!(rect_distance(blaze, ahead) < rect_distance(blaze, spot), "the {}'s Valve at {spot} faces away", line.name);
                }
            }
            // One each side: the two Valves are on opposite sides of the line's Blazes' middle.
            let middle = line.blazes.iter().map(|blaze| blaze.centre()).sum::<Vec3>() / line.blazes.len() as f32;
            let (a, b) = (line.valves[0].1 - middle, line.valves[1].1 - middle);
            assert!(a.x * b.x + a.z * b.z < 0.0, "the {}'s Valves are on one side", line.name);
        }
    }

    /// #508's six Training loops that "survive" with every line Lit: each is a ring of path nodes round its centre that winds right round
    /// it by edges that are not Fire-gated, every node 3 m or more from every Blaze. (A winding cycle: walking a spanning tree and
    /// unwrapping the angle about the centre, some edge closes it up a full turn out.)
    #[test]
    fn refinery_training_loops_survive_every_line_lit() {
        use crate::enemies::nav::Gate;
        let graph = NavGraph::new(MapId::Refinery);
        // (name, centre x, z, half extent x, z of what it winds round, level y)
        let loops: [(&str, f32, f32, f32, f32, f32); 6] = [
            ("Weighbridge", 0.5, 11.0, 2.5, 6.0, 0.0),
            ("Rack loop", 0.0, 40.0, 4.1, 16.0, 0.0),
            ("Twin Tanks", -40.0, 40.0, 14.0, 6.0, 0.0),
            ("Girder Ring", -48.0, 40.0, 6.0, 6.0, 4.0),
            ("Column and Heater", 6.5, 76.0, 9.5, 6.0, 0.0),
            ("Transformer pen", 40.0, 76.0, 5.0, 7.0, 0.0),
        ];
        let mut failed = Vec::new();
        for (name, cx, cz, hx, hz, level) in &loops {
            let (name, cx, cz, hx, hz, level) = (name, *cx, *cz, *hx, *hz, *level);
            let outside = |at: Vec3| Vec2::new((at.x - cx).abs() - hx, (at.z - cz).abs() - hz).max(Vec2::ZERO).length();
            let ring: Vec<usize> = (0..graph.nodes.len())
                .filter(|&i| {
                    let node = &graph.nodes[i];
                    (node.at.y - level).abs() < 0.5
                        && outside(node.at) > 0.0
                        && outside(node.at) <= 14.0
                        && blazes().iter().all(|(_, _, blaze)| (blaze.floor - node.at.y).abs() > 1.0 || rect_distance(blaze, node.at) >= 3.0)
                })
                .collect();
            let angle = |i: usize| (graph.nodes[i].at.z - cz).atan2(graph.nodes[i].at.x - cx);
            let wrap = |a: f32| (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            let mut adjacent: std::collections::HashMap<usize, Vec<usize>> = std::collections::HashMap::new();
            for edge in &graph.edges {
                if matches!(edge.gate, Gate::Open) && ring.contains(&edge.from) && ring.contains(&edge.to) {
                    adjacent.entry(edge.from).or_default().push(edge.to);
                    adjacent.entry(edge.to).or_default().push(edge.from);
                }
            }
            let mut unwrapped: std::collections::HashMap<usize, f32> = std::collections::HashMap::new();
            let mut winds = false;
            for &root in &ring {
                if unwrapped.contains_key(&root) {
                    continue;
                }
                unwrapped.insert(root, angle(root));
                let mut queue = std::collections::VecDeque::from([root]);
                while let Some(u) = queue.pop_front() {
                    for &v in adjacent.get(&u).into_iter().flatten() {
                        let want = unwrapped[&u] + wrap(angle(v) - angle(u));
                        match unwrapped.get(&v) {
                            None => {
                                unwrapped.insert(v, want);
                                queue.push_back(v);
                            }
                            Some(&have) => winds |= (want - have).abs() > std::f32::consts::PI,
                        }
                    }
                }
            }
            if !winds {
                failed.push(*name);
            }
        }
        assert!(failed.is_empty(), "these loops do not survive with every line Lit: {failed:?}");
    }

    /// The Rack Walk's one drop, the sleepers, the heater and the tanks are solid where a Zombie walks: the sleepers and the heater stop a
    /// Zombie's body (the Players hop the sleepers, but a Zombie can't: they are 1 m high).
    #[test]
    fn refinery_sleepers_and_heater_are_solid_to_zombies() {
        use avian3d::prelude::*;
        use bevy::ecs::system::RunSystemOnce;

        use crate::enemies::zombie::headless::Sim;
        use crate::layers::GameLayer;
        use crate::tuning::ZOMBIE_RADIUS;
        let mut sim = Sim::on(MapId::Refinery, 60.0, |_| {});
        let blocked: Vec<String> = sim
            .world_mut()
            .run_system_once(|spatial: SpatialQuery| -> Vec<String> {
                let filter = SpatialQueryFilter::from_mask(GameLayer::World);
                let body = Collider::sphere(ZOMBIE_RADIUS * 0.8);
                let blocked = |from: Vec3, to: Vec3| {
                    let dir = Dir3::new(to - from).unwrap();
                    spatial.cast_shape(&body, from, Quat::IDENTITY, dir, &ShapeCastConfig::from_max_distance(from.distance(to)), &filter).is_some()
                };
                let mut out = Vec::new();
                // From each side lane into the channel, across the sleepers, at knee height of a walking Zombie, along several z.
                for z in [26.0, 30.0, 36.0, 44.0, 50.0, 54.0] {
                    for (from, to) in [(Vec3::new(-6.0, 0.5, z), Vec3::new(-2.0, 0.5, z)), (Vec3::new(6.0, 0.5, z), Vec3::new(2.0, 0.5, z))] {
                        if !blocked(from, to) {
                            out.push(format!("a Zombie walks over the sleepers at z {z}"));
                        }
                    }
                }
                // Through the heater (x 8..16, z 70..82) in each direction.
                for (from, to) in [
                    (Vec3::new(6.0, 1.0, 76.0), Vec3::new(18.0, 1.0, 76.0)),
                    (Vec3::new(12.0, 1.0, 68.0), Vec3::new(12.0, 1.0, 84.0)),
                ] {
                    if !blocked(from, to) {
                        out.push("a Zombie walks through the heater".into());
                    }
                }
                // And the sleepers are low enough for the Player to hop: their top is 1 m.
                let hit = spatial.cast_ray(Vec3::new(-4.0, 3.0, 48.0), Dir3::NEG_Y, 4.0, true, &filter).map(|hit| 3.0 - hit.distance);
                if hit.is_none_or(|top| (top - 1.0).abs() > 0.01) {
                    out.push(format!("the sleepers' top is {hit:?}, not 1 m"));
                }
                out
            })
            .unwrap();
        assert!(blocked.is_empty(), "{blocked:#?}");
    }

    /// Each catwalk's outer edge has a railing at least 1.1 m high, but at the Rack Walk's one Ledge (the gap in its east railing at z 28.5..31.5,
    /// where the cantilever's deck is flush with the floor) and where a bay, a Door or a window opens it (stairs, doors, archways and cages' windows).
    #[test]
    fn refinery_catwalk_railings_are_at_least_1_1_m_except_at_the_ledge() {
        use avian3d::prelude::*;
        use bevy::ecs::system::RunSystemOnce;

        use crate::enemies::zombie::headless::Sim;
        use crate::layers::GameLayer;
        let mut sim = Sim::on(MapId::Refinery, 60.0, |_| {});
        let low: Vec<String> = sim
            .world_mut()
            .run_system_once(|spatial: SpatialQuery| -> Vec<String> {
                let filter = SpatialQueryFilter::from_mask(GameLayer::World);
                // (name, level, edge: from, to along the edge, inset direction into the deck)
                let edges: Vec<(&str, f32, Vec2, Vec2, Vec2)> = vec![
                    ("Rack Walk west", CATWALK, v(-4.0, 20.0), v(-4.0, 64.0), Vec2::X),
                    ("Rack Walk east", CATWALK, v(4.0, 20.0), v(4.0, 64.0), Vec2::NEG_X),
                    ("Rack Walk south", CATWALK, v(-4.0, 20.0), v(4.0, 20.0), Vec2::Y),
                    ("Pipe Bridge north", CATWALK, v(4.0, 62.0), v(36.0, 62.0), Vec2::NEG_Y),
                    ("Pipe Bridge south", CATWALK, v(4.0, 52.0), v(36.0, 52.0), Vec2::Y),
                    ("Pipe Bridge east", CATWALK, v(36.0, 52.0), v(36.0, 62.0), Vec2::NEG_X),
                    ("Girder Ring south", CATWALK, v(-58.0, 30.0), v(-38.0, 30.0), Vec2::Y),
                    ("Girder Ring west", CATWALK, v(-58.0, 30.0), v(-58.0, 54.0), Vec2::X),
                    ("Girder Ring east", CATWALK, v(-38.0, 30.0), v(-38.0, 50.0), Vec2::NEG_X),
                    ("North Gantry south", CATWALK, v(-38.0, 50.0), v(-4.0, 50.0), Vec2::Y),
                    ("North Gantry north", CATWALK, v(-54.0, 54.0), v(-4.0, 54.0), Vec2::NEG_Y),
                    ("Column Platform south", CATWALK, v(-12.0, 64.0), v(12.0, 64.0), Vec2::Y),
                    ("Column Platform west", CATWALK, v(-12.0, 64.0), v(-12.0, 88.0), Vec2::X),
                    ("Column Platform east", CATWALK, v(12.0, 64.0), v(12.0, 88.0), Vec2::NEG_X),
                    ("Column Platform north", CATWALK, v(-12.0, 88.0), v(12.0, 88.0), Vec2::NEG_Y),
                    ("Tower Deck south", DECK, v(-8.0, 68.0), v(8.0, 68.0), Vec2::Y),
                    ("Tower Deck west", DECK, v(-8.0, 68.0), v(-8.0, 84.0), Vec2::X),
                    ("Tower Deck north", DECK, v(-8.0, 84.0), v(8.0, 84.0), Vec2::NEG_Y),
                    ("Tower Deck east", DECK, v(8.0, 68.0), v(8.0, 84.0), Vec2::NEG_X),
                ];
                // Where each edge is open on purpose: a bay's landing, a stair's top, a Door's gap, a window's, an archway, the Ledge.
                let open = |name: &str, along: f32, level: f32| -> bool {
                    match name {
                        "Rack Walk west" => (40.0..=44.0).contains(&along) || (51.3..=52.7).contains(&along),
                        "Rack Walk east" => (28.5..=31.5).contains(&along) || (35.2..=36.8).contains(&along) || (55.8..=58.2).contains(&along),
                        "Rack Walk south" => false,
                        "Pipe Bridge north" => (28.0..=32.0).contains(&along),
                        "Pipe Bridge south" => (11.2..=12.8).contains(&along),
                        "Girder Ring south" => (-50.0..=-46.0).contains(&along) || (-42.8..=-41.2).contains(&along),
                        "Girder Ring west" => (54.0..=54.1).contains(&along),
                        "North Gantry north" => (-12.8..=-11.2).contains(&along),
                        "Column Platform south" => (-1.2..=1.2).contains(&along),
                        "Column Platform west" => (76.0..=78.0).contains(&along) || (83.2..=84.8).contains(&along),
                        "Column Platform east" => (70.0..=82.0).contains(&along) || (85.2..=86.8).contains(&along),
                        "Tower Deck north" => (-6.8..=-5.2).contains(&along),
                        "Tower Deck east" => (80.0..=82.0).contains(&along),
                        _ => {
                            let _ = level;
                            false
                        }
                    }
                };
                let mut out = Vec::new();
                for (name, level, from, to, inward) in edges {
                    let length = from.distance(to);
                    let dir = (to - from) / length;
                    let steps = (length / 0.25) as usize;
                    for i in 0..=steps {
                        let along = i as f32 * 0.25;
                        let p = from + dir * along;
                        // The coordinate along the edge, as the open ranges give it (z for a west or east edge, x for the others).
                        let coord = if dir.x.abs() > 0.5 { p.x } else { p.y };
                        if open(name, coord, level) {
                            continue;
                        }
                        // Looking down a hand's width outside the deck: the railing's top, not the deck.
                        let at = p - inward * 0.1;
                        let Some(hit) = spatial.cast_ray(Vec3::new(at.x, level + 3.0, at.y), Dir3::NEG_Y, 4.0, true, &filter) else {
                            out.push(format!("{name} at ({}, {}) has no railing", at.x, at.y));
                            continue;
                        };
                        let top = level + 3.0 - hit.distance;
                        if top < level + RAIL - 0.05 {
                            out.push(format!("{name} at ({}, {}) is only {} m", at.x, at.y, top - level));
                        }
                    }
                }
                out
            })
            .unwrap();
        assert!(low.is_empty(), "{low:#?}");
        // The Ledge is a gap: the east railing is gone but for the cantilever's own deck, flush with the floor.
        let mut sim = Sim::on(MapId::Refinery, 60.0, |_| {});
        let tops: Vec<f32> = sim
            .world_mut()
            .run_system_once(|spatial: SpatialQuery| {
                let filter = SpatialQueryFilter::from_mask(crate::layers::GameLayer::World);
                [28.7, 29.5, 30.0, 30.5, 31.3]
                    .into_iter()
                    .map(|z| spatial.cast_ray(Vec3::new(3.9, CATWALK + 3.0, z), Dir3::NEG_Y, 4.0, true, &filter).map_or(f32::NEG_INFINITY, |hit| CATWALK + 3.0 - hit.distance))
                    .collect::<Vec<f32>>()
            })
            .unwrap();
        assert!(tops.iter().all(|&top| top <= CATWALK + 0.05), "the Ledge is not open: {tops:?}");
    }

    /// Every ladder cage's Spawn Point (a catwalk window's) stands on a floor: the ladder landing's slab, a hand's breadth under the point.
    #[test]
    fn refinery_ladder_cage_spawn_points_stand_on_a_floor() {
        use avian3d::prelude::*;
        use bevy::ecs::system::RunSystemOnce;

        use crate::enemies::zombie::headless::Sim;
        use crate::layers::GameLayer;
        let mut sim = Sim::on(MapId::Refinery, 60.0, |_| {});
        let bad: Vec<String> = sim
            .world_mut()
            .run_system_once(|spatial: SpatialQuery| -> Vec<String> {
                let filter = SpatialQueryFilter::from_mask(GameLayer::World);
                MapId::Refinery
                    .barriers()
                    .filter_map(|barrier| {
                        let spawn = window_spawn(crate::maps::map::MapId::Refinery, barrier);
                        let hit = spatial.cast_ray(spawn + Vec3::Y * 0.5, Dir3::NEG_Y, 1.0, true, &filter);
                        let floor = hit.map(|hit| spawn.y + 0.5 - hit.distance);
                        (floor.is_none_or(|floor| (floor - spawn.y).abs() > 0.05)).then(|| format!("window {} at {spawn}: floor {floor:?}", barrier.0))
                    })
                    .collect()
            })
            .unwrap();
        assert!(bad.is_empty(), "{bad:#?}");
        // 9 of the 29 are on a catwalk or the Tower Deck (the Control House's two are in its walls and count here too).
        let cages = MapId::Refinery.barriers().filter(|b| window_spawn(crate::maps::map::MapId::Refinery, *b).y > GROUND).count();
        assert_eq!(cages, 9);
    }

    /// The Doors a Run can buy, with their joins: 20 bought and the one Power Door.
    fn doors_of(sim: &mut crate::enemies::zombie::headless::Sim) -> Vec<(Option<(ZoneId, ZoneId)>, Option<u64>)> {
        use bevy::ecs::system::RunSystemOnce;

        use crate::maps::door::Door;
        sim.world_mut()
            .run_system_once(|doors: Query<&Door>| doors.iter().map(|door| (door.route(), door.price)).collect::<Vec<_>>())
            .unwrap()
    }

    /// The cheapest price of Doors from the Gatehouse to each Zone, doors bought one by one (a fixed join costs nothing).
    fn door_costs(doors: &[(Option<(ZoneId, ZoneId)>, Option<u64>)]) -> std::collections::HashMap<ZoneId, u64> {
        let mut cost = std::collections::HashMap::from([(zones::GATEHOUSE, 0u64)]);
        for _ in 0..30 {
            for &(joins, price) in doors {
                let (Some((a, b)), Some(price)) = (joins, price) else { continue };
                for (from, to) in [(a, b), (b, a)] {
                    let Some(&here) = cost.get(&from) else { continue };
                    let best = cost.entry(to).or_insert(u64::MAX);
                    *best = (*best).min(here + price);
                }
            }
            for &(a, b) in refinery().fixed_joins {
                for (from, to) in [(a, b), (b, a)] {
                    if let Some(&here) = cost.get(&from) {
                        let best = cost.entry(to).or_insert(u64::MAX);
                        *best = (*best).min(here);
                    }
                }
            }
        }
        cost
    }

    /// 21 Doors (20 bought and PD) and the fixed join F1: the Power costs 3000 from the start (D3, S1 and G1, across the Pipe Bridge).
    #[test]
    fn refinery_power_costs_3000_from_the_start() {
        use crate::enemies::zombie::headless::Sim;
        let mut sim = Sim::on(MapId::Refinery, 60.0, |_| {});
        let doors = doors_of(&mut sim);
        assert_eq!(doors.len(), 21);
        assert_eq!(doors.iter().filter(|(_, price)| price.is_none()).count(), 1, "one Power Door");
        let cost = door_costs(&doors);
        assert_eq!(cost[&zones::CONTROL_HOUSE], 3000);
        // The dearer way, D2, D5, D10 and S4, is 4000.
        let price = |a: ZoneId, b: ZoneId| doors.iter().find(|(joins, _)| matches!(joins, Some((x, y)) if (*x, *y) == (a, b) || (*x, *y) == (b, a))).and_then(|d| d.1).unwrap();
        assert_eq!(price(zones::GATEHOUSE, zones::FITTING_SHOP) + price(zones::FITTING_SHOP, zones::COMPRESSOR_HOUSE) + price(zones::COMPRESSOR_HOUSE, zones::SUBSTATION) + price(zones::SUBSTATION, zones::CONTROL_HOUSE), 4000);
        assert_eq!(price(zones::GATEHOUSE, zones::RACK_ROAD) + price(zones::RACK_ROAD, zones::RACK_WALK) + price(zones::RACK_WALK, zones::PIPE_BRIDGE), 3000);
    }

    /// PD opens on the Power, so Pack-a-Punch is the Doors that reach the Control House and the Column Platform: D3, S1, G1 and G2 come to 4000.
    #[test]
    fn refinery_pack_a_punch_costs_4000_and_pd_opens_on_the_power() {
        use crate::enemies::zombie::headless::Sim;
        let mut sim = Sim::on(MapId::Refinery, 60.0, |_| {});
        let doors = doors_of(&mut sim);
        let power_door = doors.iter().find(|(_, price)| price.is_none()).unwrap().0.unwrap();
        assert!(power_door == (zones::COLUMN_PLATFORM, zones::TOWER_DECK) || power_door == (zones::TOWER_DECK, zones::COLUMN_PLATFORM));
        let bought: Vec<((ZoneId, ZoneId), u64)> = doors.iter().filter_map(|&(joins, price)| Some((joins?, price?))).collect();
        assert_eq!(bought.len(), 20);
        let mut cheapest = u64::MAX;
        for mask in 0u32..(1 << bought.len()) {
            let cost: u64 = (0..bought.len()).filter(|i| mask >> i & 1 == 1).map(|i| bought[i].1).sum();
            if cost >= cheapest {
                continue;
            }
            let mut reached = std::collections::HashSet::from([zones::GATEHOUSE]);
            loop {
                let before = reached.len();
                for (i, &((a, b), _)) in bought.iter().enumerate() {
                    if mask >> i & 1 == 1 && (reached.contains(&a) || reached.contains(&b)) {
                        reached.insert(a);
                        reached.insert(b);
                    }
                }
                for &(a, b) in refinery().fixed_joins {
                    if reached.contains(&a) || reached.contains(&b) {
                        reached.insert(a);
                        reached.insert(b);
                    }
                }
                if reached.len() == before {
                    break;
                }
            }
            // The Power is on once the Control House is reached; PD then joins the Column Platform to the Tower Deck.
            if reached.contains(&zones::CONTROL_HOUSE) && reached.contains(&zones::COLUMN_PLATFORM) {
                cheapest = cost;
            }
        }
        assert_eq!(cheapest, 4000, "D3, S1 and G1 for the Power, then G2 to the Column Platform, where PD opens");
        // The ground route (D3, D9 and S5) reaches the Column Platform for 3000 too.
        let mut sim = Sim::on(MapId::Refinery, 60.0, |_| {});
        let cost = door_costs(&doors_of(&mut sim));
        assert_eq!(cost[&zones::COLUMN_PLATFORM], 3000);
    }

    #[test]
    fn refinery_box_starts_two_doors_out() {
        use crate::enemies::zombie::headless::Sim;
        let mut sim = Sim::on(MapId::Refinery, 60.0, |_| {});
        let doors = doors_of(&mut sim);
        let first = MapId::Refinery.box_locations().next().unwrap();
        let zone = MapId::Refinery.layout().box_locations[first].0;
        let mut hops = std::collections::HashMap::from([(zones::GATEHOUSE, 0u32)]);
        for step in 0..8 {
            for &(joins, _) in &doors {
                let Some((a, b)) = joins else { continue };
                for (from, to) in [(a, b), (b, a)] {
                    if hops.get(&from) == Some(&step) && !hops.contains_key(&to) {
                        hops.insert(to, step + 1);
                    }
                }
            }
        }
        assert_eq!(zone, zones::TANK_FARM);
        assert_eq!(hops[&zone], 2, "the Box starts in the Tank Farm, two Doors out (D1 and D4)");
        assert_eq!(door_costs(&doors)[&zone], 1750);
    }

    #[test]
    fn refinery_counts_29_barriers_6_risers_19_hellhound_spawns_and_four_special_zones() {
        let layout = refinery();
        assert_eq!(MapId::Refinery.barriers().count(), 29);
        assert_eq!(layout.risers.len(), 6);
        assert_eq!(layout.hellhound_spawns.len(), 19);
        assert_eq!(layout.lamps.len(), 87);
        for &zone in layout.ids() {
            let want = if matches!(zone, zones::RACK_ROAD | zones::TANK_FARM | zones::FLARE_YARD | zones::COLUMN_YARD) { 2 } else { 1 };
            assert_eq!(layout.hellhound_spawns.iter().filter(|(z, _)| *z == zone).count(), want, "{}", crate::maps::map::MapId::Refinery.layout().zone_name(zone));
        }
        let specials: Vec<ZoneId> = layout.special_spawns.iter().map(|&(zone, _)| zone).collect();
        assert_eq!(specials, [zones::RACK_ROAD, zones::TANK_FARM, zones::COLUMN_YARD, zones::SUBSTATION]);
        let boxes: Vec<ZoneId> = MapId::Refinery.layout().box_locations.iter().map(|location| location.0).collect();
        assert_eq!(boxes, [zones::TANK_FARM, zones::RACK_ROAD, zones::FITTING_SHOP, zones::COMPRESSOR_HOUSE, zones::COLUMN_YARD, zones::SUBSTATION]);
        let zones_of = |zone: ZoneId| MapId::Refinery.barriers().filter(|b| MapId::Refinery.layout().windows[usize::from(b.0)].0 == zone).count();
        for (zone, count) in [(zones::GATEHOUSE, 2), (zones::TANKER_DOCK, 3), (zones::FITTING_SHOP, 3), (zones::FLARE_YARD, 3), (zones::SUBSTATION, 3), (zones::TANK_FARM, 2), (zones::COMPRESSOR_HOUSE, 2), (zones::COLUMN_YARD, 2)] {
            assert_eq!(zones_of(zone), count, "{}", crate::maps::map::MapId::Refinery.layout().zone_name(zone));
        }
        for zone in [zones::TANK_WALK, zones::COLUMN_PLATFORM, zones::CONTROL_HOUSE] {
            assert_eq!(zones_of(zone), 2, "{}", crate::maps::map::MapId::Refinery.layout().zone_name(zone));
        }
        for zone in [zones::RACK_WALK, zones::PIPE_BRIDGE, zones::TOWER_DECK] {
            assert_eq!(zones_of(zone), 1, "{}", crate::maps::map::MapId::Refinery.layout().zone_name(zone));
        }
        assert_eq!(zones_of(zones::RACK_ROAD), 0);
        // Every lamp: 28 sodium posts, 17 catwalk lamps and 42 indoor ones.
        let lamps_in = |zones: &[ZoneId]| layout.lamps.iter().filter(|(zone, _)| zones.contains(zone)).count();
        assert_eq!(lamps_in(&[zones::GATEHOUSE, zones::TANKER_DOCK, zones::TANK_FARM, zones::RACK_ROAD, zones::FLARE_YARD, zones::COLUMN_YARD, zones::SUBSTATION]), 28);
        assert_eq!(lamps_in(&[zones::RACK_WALK, zones::TANK_WALK, zones::PIPE_BRIDGE, zones::COLUMN_PLATFORM, zones::TOWER_DECK]), 17);
        assert_eq!(lamps_in(&[zones::FITTING_SHOP, zones::COMPRESSOR_HOUSE, zones::CONTROL_HOUSE]), 42);
        // Every Hellhound, Special and Riser Spawn Point stands in the Zone it serves.
        for &(zone, at) in layout.hellhound_spawns.iter().chain(layout.special_spawns).chain(layout.risers) {
            assert_eq!(crate::enemies::nav::zone_at(MapId::Refinery, at + Vec3::Y * 0.1), Some(zone), "a Spawn Point at {at}");
        }
    }

    /// The nav graph and the windows: every window has its one Barrier edge, and every node is on the graph.
    #[test]
    fn refinery_graph_has_a_window_edge_for_every_barrier() {
        let graph = NavGraph::new(MapId::Refinery);
        for barrier in MapId::Refinery.barriers() {
            let edges: Vec<_> = graph.edges.iter().filter(|e| e.gate == crate::enemies::nav::Gate::Barrier(barrier)).collect();
            assert_eq!(edges.len(), 1, "window {}", barrier.0);
        }
    }

    /// The Refinery's 119 Props (#574, #510 section 8's table, then the 47 more of #656's richer rooms): so many of each kind in each Zone after the plant structures, every one fitting a
    /// unit model of its Zone's set within 15% on every axis (so none stays a box), and the pump sets, tankers and transformers among them where the
    /// look decision puts them.
    #[test]
    fn refinery_has_119_props() {
        use crate::maps::map::{PropKind::*, fitting, prop_variant};
        let layout = refinery();
        assert_eq!(props().len(), 119);
        // The plant (25 structures) first, then the 119, all in the one Layout.
        assert_eq!(layout.props.len(), plant::PLANT.len() + 119);
        assert_eq!(&layout.props[..plant::PLANT.len()], &plant::PLANT[..]);
        assert_eq!(&layout.props[plant::PLANT.len()..], props());
        let table = [
            (zones::GATEHOUSE, vec![(Sandbags, 7), (Machine, 1), (Barrel, 3)]),
            (zones::TANKER_DOCK, vec![(Vehicle, 2), (Machine, 2), (Barrel, 10), (Crate, 2)]),
            (zones::FITTING_SHOP, vec![(Machine, 2), (Shelf, 3), (Table, 3), (Crate, 3)]),
            (zones::TANK_FARM, vec![(Ladder, 2), (Barrel, 8), (Machine, 1)]),
            (zones::RACK_ROAD, vec![(Pipe, 7), (Barrel, 7), (Machine, 2)]),
            (zones::COMPRESSOR_HOUSE, vec![(Machine, 4), (Pipe, 6), (Shelf, 5)]),
            (zones::FLARE_YARD, vec![(Barrel, 6), (Sandbags, 5), (Pipe, 1)]),
            (zones::COLUMN_YARD, vec![(Pipe, 3), (Machine, 2), (Barrel, 6)]),
            (zones::SUBSTATION, vec![(Machine, 5)]),
            (zones::CONTROL_HOUSE, vec![(Table, 7), (Machine, 3)]),
            (zones::COLUMN_PLATFORM, vec![(Machine, 1)]),
        ];
        let mut total = 0;
        for (zone, kinds) in &table {
            for &(kind, count) in kinds {
                assert_eq!(props().iter().filter(|prop| prop.zone == *zone && prop.kind == kind).count(), count, "{kind:?} in the {}", crate::maps::map::MapId::Refinery.layout().zone_name(*zone));
            }
            let (all, listed) = (props().iter().filter(|prop| prop.zone == *zone).count(), kinds.iter().map(|(_, n)| n).sum::<usize>());
            assert_eq!(all, listed, "the {}'s Props", crate::maps::map::MapId::Refinery.layout().zone_name(*zone));
            total += all;
        }
        assert_eq!(total, 119);
        let (mut fitted, mut models) = (0, std::collections::BTreeSet::new());
        for (nth, prop) in layout.props.iter().enumerate().skip(plant::PLANT.len()) {
            let variant = prop_variant(crate::maps::map::MapId::Refinery, prop.zone, prop.kind, nth, prop.size).unwrap_or_else(|| panic!("the {:?} at {} has no look", prop.kind, prop.at));
            let (path, unit) = variant.model.unwrap_or_else(|| panic!("the {:?} at {} in the {} names no model and would stay a box", prop.kind, prop.at, crate::maps::map::MapId::Refinery.layout().zone_name(prop.zone)));
            let fit = fitting::fit(unit, prop.size).unwrap_or_else(|| panic!("{path} does not fit the {:?} at {} ({})", prop.kind, prop.at, prop.size));
            assert!(fit.scale.to_array().into_iter().all(|s| (1.0 - fitting::MAX_STRETCH..=1.0 + fitting::MAX_STRETCH).contains(&s)), "{:?} at {}: {fit:?}", prop.kind, prop.at);
            models.insert(path);
            fitted += 1;
        }
        assert_eq!(fitted, 119);
        // Every unit of the Props ticket is worn by some Prop: the 8 Poly Haven models' nine units (the flood lights are the masts', not a Prop's) and the
        // four Prop kitbashes (the flood mast is the floods').
        for unit in ["models/concrete_road_barrier", "models/utility_box_01", "models/portable_welding_cart", "models/old_military_compressor", "models/metal_jerrycan", "models/pipe_manifold", "models/pipe_run", "models/fire_escape", "props/tanker", "props/transformer", "props/pump_set", "props/loading_arm"] {
            assert!(models.iter().any(|path| path.starts_with(unit)), "no Prop wears {unit}");
        }
        // The tankers are the Dock's two long Machines, the transformers the pen's three, the pump sets the Compressor House's four.
        assert!(props().iter().filter(|prop| prop.kind == crate::maps::map::PropKind::Vehicle).all(|prop| prop.zone == zones::TANKER_DOCK && prop.size == Vec3::new(4.0, 3.0, 12.0)));
        assert_eq!(MapId::Refinery.pump_sets().count(), 4);
        assert!(MapId::Refinery.pump_sets().all(|at| crate::maps::map::MapId::Refinery.layout().has(zones::COMPRESSOR_HOUSE, at)));
    }

    /// Every machine builds the same Props from the Layout, and nothing about them is on the wire: two separately built Refineries (a Host's and a client's
    /// are each built by `spawn_map` from the `Layout` alone) hold the same colliders, and the same unit models in the same places and turns, and the same
    /// 119 + 25 Props' worth of both.
    #[test]
    fn every_machine_builds_the_same_refinery_props() {
        use avian3d::prelude::*;

        use crate::enemies::zombie::headless::Sim;
        use crate::maps::map::fitting::FittedModel;
        let built = || {
            let mut sim = Sim::on(MapId::Refinery, 60.0, |_| {});
            sim.world_mut()
                .run_system_once(|models: Query<&FittedModel>, colliders: Query<(&Collider, &Transform)>| {
                    let bits = |v: Vec3| v.to_array().map(f32::to_bits);
                    let mut fitted: Vec<_> = models.iter().map(|model| (model.path, bits(model.at), bits(model.size), model.turn)).collect();
                    fitted.sort();
                    let mut solid: Vec<_> = colliders.iter().map(|(collider, at)| (format!("{:?}", collider.shape().shape_type()), bits(at.translation))).collect();
                    solid.sort();
                    (fitted, solid)
                })
                .unwrap()
        };
        use bevy::ecs::system::RunSystemOnce;
        let (host, client) = (built(), built());
        assert_eq!(host.0.len(), 119, "every Prop of the 119 wears a unit model");
        assert_eq!(host, client);
        // Each Prop's collider is in the build, at its middle.
        for prop in refinery().props {
            let middle = (prop.at + Vec3::Y * prop.size.y / 2.0).to_array().map(f32::to_bits);
            assert!(host.1.iter().any(|(_, at)| *at == middle), "the {:?} at {} has no collider", prop.kind, prop.at);
        }
    }

    /// Nothing the Props ticket places is within 1.5 m of a Blaze or a Valve (the hook's rule), and the Props on a floor stand clear of that floor's
    /// lamp posts and flood masts, of the Infills, and of every path node (the layout script steers the nodes and edges round them).
    #[test]
    fn no_refinery_prop_within_1_5_m_of_a_blaze_or_valve() {
        let layout = refinery();
        let gap = |a: (Vec2, Vec2), b: (Vec2, Vec2)| Vec2::new((a.0.x - b.1.x).max(b.0.x - a.1.x).max(0.0), (a.0.y - b.1.y).max(b.0.y - a.1.y).max(0.0)).length();
        let mut bad = Vec::new();
        for prop in props().iter() {
            let rect = (Vec2::new(prop.at.x - prop.size.x / 2.0, prop.at.z - prop.size.z / 2.0), Vec2::new(prop.at.x + prop.size.x / 2.0, prop.at.z + prop.size.z / 2.0));
            let floor = crate::maps::map::MapId::Refinery.layout().floor(prop.zone);
            for (_, name, blaze) in blazes() {
                if (blaze.floor - floor).abs() < 1.0 && gap(rect, (blaze.min, blaze.max)) < 1.5 {
                    bad.push(format!("the {:?} at {} is {:.2} m from the {name}'s Blaze", prop.kind, prop.at, gap(rect, (blaze.min, blaze.max))));
                }
            }
            for line in layout.fuel_lines {
                for &(_, spot, _) in line.valves {
                    let d = gap(rect, (Vec2::new(spot.x, spot.z), Vec2::new(spot.x, spot.z)));
                    if (spot.y - floor).abs() < 1.0 && d < 1.5 {
                        bad.push(format!("the {:?} at {} is {d:.2} m from a Valve of the {}", prop.kind, prop.at, line.name));
                    }
                }
            }
            for &(zone, at) in layout.lamps.iter().filter(|(zone, at)| *zone == prop.zone && at.y - crate::maps::map::MapId::Refinery.layout().floor(*zone) > 6.0 && at.y - crate::maps::map::MapId::Refinery.layout().floor(*zone) < 7.5) {
                let d = gap(rect, (Vec2::new(at.x, at.z), Vec2::new(at.x, at.z)));
                if d < 0.9 && zone == prop.zone {
                    bad.push(format!("the {:?} at {} is {d:.2} m from the post lamp at {at}", prop.kind, prop.at));
                }
            }
            for flood in layout.floods.iter().filter(|flood| flood.zone == prop.zone) {
                let d = gap(rect, (Vec2::new(flood.at.x, flood.at.z), Vec2::new(flood.at.x, flood.at.z)));
                if d < 1.4 {
                    bad.push(format!("the {:?} at {} is {d:.2} m from the flood mast at {}", prop.kind, prop.at, flood.at));
                }
            }
            for infill in layout.infills.iter().filter(|infill| infill.zone == prop.zone) {
                if gap(rect, (infill.min, infill.max)) < 0.3 {
                    bad.push(format!("the {:?} at {} touches the Infill at {}", prop.kind, prop.at, infill.min));
                }
            }
            for &(name, x, y, z) in layout.nav_nodes {
                let d = gap(rect, (Vec2::new(x, z), Vec2::new(x, z)));
                if (y - prop.at.y).abs() < 0.6 && d < 0.3 {
                    bad.push(format!("the {:?} at {} covers the path node {name}", prop.kind, prop.at));
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }
}
