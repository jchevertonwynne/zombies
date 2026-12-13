//! The Map's built-in mechanics as the editor sets them (ADR 0011): each on or off, its numbers,
//! and the parts it places (the Tide's Canals, the Quarantine's Wings, a Shifting Piece). Plain
//! edits of the `MapFile`, so they are tested without a window; `settings_panel` draws them.
//!
//! What a mechanic needs of the rest of the file is the loader's say (`maps::map::file`): the
//! Sections come with Generators, the Surge needs one, the Quarantine needs two Doors to a Wing,
//! and Shifting needs a Piece. Turning one on puts in what it can't be played without, and says why
//! when it can't (a Wing needs Doors the Map doesn't have yet).

use bevy::prelude::*;

use crate::enemies::sapper::SapperTiming;
use crate::maps::darkness::Darkness;
use crate::maps::generator::ChargeRules;
use crate::maps::geometry::Geometry;
use crate::maps::quarantine::QuarantineTimes;
use crate::maps::surge::SurgeRules;
use crate::maps::tide::TideTimes;
use crate::storage::map_file::model::{CanalSpec, DoorKind, Footprint, LeverSpec, Leaf, Machine, MapFile, Mechanic, Piece, Placement, Rest};

/// The most Wings a Map has (the loader's own cap).
pub const MOST_WINGS: usize = 8;
/// The Tide's most Canals, so a Pool's number stays a byte.
pub const MOST_CANALS: usize = 255;
/// The largest number a mechanic can be set to (the loader's own cap).
const MOST: f32 = 100_000.0;
/// How far from a doorway's centre the Zone on a side of it is looked for.
const SIDE: f32 = 0.6;
/// How high above a floor a point is when asking which Zone it is in.
const UP: f32 = 0.1;
/// What a new Canal's surface stands at, low to high.
const NEW_CANAL: (f32, f32, f32) = (0.0, 0.5, 1.0);
/// What a Generator put in by turning Sections on costs to Claim, and what its Section is called.
const NEW_GENERATOR_COST: u32 = 1500;
const NEW_SECTION: &str = "Section";

/// One built-in mechanic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Darkness,
    Sections,
    Surge,
    Sapper,
    Tide,
    Quarantine,
    Shifting,
}

impl Kind {
    pub const ALL: [Kind; 7] = [Kind::Darkness, Kind::Sections, Kind::Surge, Kind::Sapper, Kind::Tide, Kind::Quarantine, Kind::Shifting];

    pub fn label(self) -> &'static str {
        match self {
            Kind::Darkness => "Darkness",
            Kind::Sections => "Sections (Generators)",
            Kind::Surge => "Surge",
            Kind::Sapper => "Sapper",
            Kind::Tide => "Tide",
            Kind::Quarantine => "Quarantine",
            Kind::Shifting => "Shifting Pieces",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Kind::Darkness => "Close fog: how far a Player sees.",
            Kind::Sections => "Generators Power Sections of the Map. Turning it on puts in a Generator and takes out the Power Switch; move it and set its Zones in its properties.",
            Kind::Surge => "Zombies pour in while a Generator charges. Comes with Sections.",
            Kind::Sapper => "The Round the Sapper first comes in, and the Rounds between its visits.",
            Kind::Tide => "Canals rise and fall through Low, Mid and High; Pools follow one.",
            Kind::Quarantine => "Wings of two Doors that seal on a timer. Pick two bought Doors to make a Wing.",
            Kind::Shifting => "Solid Leaves that slide or swing between Rests, stepped by Levers.",
        }
    }
}

/// One number a mechanic is set by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Number {
    pub key: &'static str,
    pub label: &'static str,
    /// What the game uses when the file doesn't say.
    pub default: f32,
    pub least: f32,
    pub most: f32,
    /// A count or a place in a list: whole numbers only.
    pub whole: bool,
}

const fn secs(key: &'static str, label: &'static str, default: f32) -> Number {
    Number { key, label, default, least: 0.1, most: MOST, whole: false }
}

const fn count(key: &'static str, label: &'static str, default: f32, least: f32) -> Number {
    Number { key, label, default, least, most: MOST, whole: true }
}

/// The numbers `kind` is set by, as the loader knows them.
pub fn numbers(kind: Kind, map: &MapFile) -> Vec<Number> {
    match kind {
        Kind::Darkness => {
            let usual = Darkness::DEFAULT;
            vec![Number { key: "fog_start", label: "Fog starts (m)", default: usual.fog_start, least: 0.0, most: MOST, whole: false }, secs("fog_end", "Fog ends (m)", usual.fog_end)]
        }
        Kind::Sections => {
            let usual = ChargeRules::DEFAULT;
            vec![secs("claim_secs", "Claim takes (s)", usual.claim_secs), secs("reclaim_secs", "Reclaim takes (s)", usual.reclaim_secs)]
        }
        Kind::Surge => {
            let usual = SurgeRules::DEFAULT;
            vec![
                secs("gap_secs", "Gap between Zombies (s)", usual.gap_secs),
                count("alive_max", "Most alive at once", usual.alive_max as f32, 0.0),
                count("per_extra_player", "More for each extra Player", usual.per_extra_player as f32, 0.0),
            ]
        }
        Kind::Sapper => {
            let usual = SapperTiming::DEFAULT;
            vec![
                count("first_from", "First comes from Round", *usual.first.start() as f32, 1.0),
                count("first_to", "First comes by Round", *usual.first.end() as f32, 1.0),
                count("gap_from", "Next after at least (Rounds)", *usual.gaps.start() as f32, 1.0),
                count("gap_to", "Next after at most (Rounds)", *usual.gaps.end() as f32, 1.0),
            ]
        }
        Kind::Tide => {
            let usual = TideTimes::DEFAULT;
            let last = map.zones.len().saturating_sub(1) as f32;
            vec![
                Number { key: "bell_zone", label: "Bell tolls in Zone", default: 0.0, least: 0.0, most: last, whole: true },
                secs("bell_secs", "Bell tolls before a Turn (s)", usual.bell_secs),
                secs("turn_secs", "A Turn takes (s)", usual.turn_secs),
            ]
        }
        Kind::Quarantine => {
            let usual = QuarantineTimes::DEFAULT;
            vec![
                secs("all_clear_secs", "All clear for (s)", usual.all_clear_secs),
                secs("warning_secs", "Warning lasts (s)", usual.warning_secs),
                secs("sealed_secs", "Sealed for (s)", usual.sealed_secs),
                secs("release_secs", "Release takes (s)", usual.release_secs),
            ]
        }
        Kind::Shifting => Vec::new(),
    }
}

pub fn mechanic(map: &MapFile, kind: Kind) -> Option<&Mechanic> {
    let all = &map.mechanics;
    match kind {
        Kind::Darkness => all.darkness.as_ref(),
        Kind::Sections => all.sections.as_ref(),
        Kind::Surge => all.surge.as_ref(),
        Kind::Sapper => all.sapper.as_ref(),
        Kind::Tide => all.tide.as_ref(),
        Kind::Quarantine => all.quarantine.as_ref(),
        Kind::Shifting => all.shifting.as_ref(),
    }
}

fn slot(map: &mut MapFile, kind: Kind) -> &mut Option<Mechanic> {
    let all = &mut map.mechanics;
    match kind {
        Kind::Darkness => &mut all.darkness,
        Kind::Sections => &mut all.sections,
        Kind::Surge => &mut all.surge,
        Kind::Sapper => &mut all.sapper,
        Kind::Tide => &mut all.tide,
        Kind::Quarantine => &mut all.quarantine,
        Kind::Shifting => &mut all.shifting,
    }
}

pub fn is_on(map: &MapFile, kind: Kind) -> bool {
    mechanic(map, kind).is_some()
}

/// What `key` of `kind` is: the file's, or the game's own.
pub fn value(map: &MapFile, kind: Kind, key: &str) -> Option<f32> {
    let number = numbers(kind, map).into_iter().find(|number| number.key == key)?;
    let set = mechanic(map, kind).and_then(|mechanic| mechanic.numbers.iter().find(|(name, _)| name == key));
    Some(set.map_or(number.default, |&(_, value)| value))
}

/// Sets `key` of `kind`, held to what it can be. Nothing if the mechanic is off or has no such number.
pub fn set_value(map: &mut MapFile, kind: Kind, key: &str, to: f32) {
    let Some(number) = numbers(kind, map).into_iter().find(|number| number.key == key) else { return };
    if !to.is_finite() {
        return;
    }
    let to = if number.whole { to.round() } else { to };
    let to = to.clamp(number.least, number.most.max(number.least));
    let Some(mechanic) = slot(map, kind).as_mut() else { return };
    match mechanic.numbers.iter_mut().find(|(name, _)| name == key) {
        Some(set) => set.1 = to,
        None => mechanic.numbers.push((key.to_string(), to)),
    }
}

/// The middle of Zone `zone`'s floor, on it. A Footprint's vertices are `[x, z, height]`.
fn centre(map: &MapFile, zone: usize) -> Option<Vec3> {
    let floor = &map.zones.get(zone)?.floor;
    let (lo, hi) = outline(floor)?;
    let middle = (lo + hi) / 2.0;
    Some(Vec3::new(middle.x, floor.vertices.first()?[2], middle.y))
}

/// A new Generator in `zone`, Powering it alone.
fn new_generator(map: &MapFile, zone: usize) -> Option<Machine> {
    let at = centre(map, zone)?;
    Some(Machine { at: Placement { at: at.to_array(), yaw: 0.0 }, kind: NEW_SECTION.into(), cost: NEW_GENERATOR_COST, settings: vec![(ZONES.into(), zone.to_string())], mount: None })
}

// ---- Generators and their Sections ----

/// The most Generators a Map has (the loader's own cap).
pub const MOST_GENERATORS: usize = 8;
/// The setting of a Generator that lists its Section's Zones.
const ZONES: &str = "zones";

/// The Zones of the Section `generator` Powers.
pub fn section_zones(generator: &Machine) -> Vec<u8> {
    let listed = generator.settings.iter().find(|(key, _)| key == ZONES).map_or("", |(_, value)| value.as_str());
    listed.split_whitespace().filter_map(|zone| zone.parse().ok()).collect()
}

/// Sets the Zones the Section of Generator `n` Powers (written in order, none twice).
pub fn set_section_zones(map: &mut MapFile, n: usize, zones: &[u8]) {
    let Some(generator) = map.machines.generators.get_mut(n) else { return };
    let mut zones = zones.to_vec();
    zones.sort_unstable();
    zones.dedup();
    let text = zones.iter().map(u8::to_string).collect::<Vec<_>>().join(" ");
    match generator.settings.iter_mut().find(|(key, _)| key == ZONES) {
        Some(set) => set.1 = text,
        None => generator.settings.push((ZONES.into(), text)),
    }
}

/// The Section of another Generator than `n` that has `zone`, by its name.
pub fn zone_taken_by(map: &MapFile, n: usize, zone: u8) -> Option<&str> {
    map.machines.generators.iter().enumerate().find(|&(i, other)| i != n && section_zones(other).contains(&zone)).map(|(_, other)| other.kind.as_str())
}

/// Puts `zone` in the Section of Generator `n`, or takes it out. Says why when another Section has it.
pub fn toggle_section_zone(map: &mut MapFile, n: usize, zone: u8, on: bool) -> Result<(), String> {
    let Some(generator) = map.machines.generators.get(n) else { return Ok(()) };
    let mut zones = section_zones(generator);
    if on {
        if let Some(other) = zone_taken_by(map, n, zone) {
            return Err(format!("that Zone is in the Section {other:?} already: take it out of there first"));
        }
        zones.push(zone);
    } else {
        zones.retain(|&z| z != zone);
    }
    set_section_zones(map, n, &zones);
    Ok(())
}

/// Names the Section of Generator `n`, refusing a name another Section has. The name is kept as
/// typed (the loader trims it), so a space can be typed on the way to a longer name.
pub fn rename_section(map: &mut MapFile, n: usize, to: &str) -> Result<(), String> {
    if !to.trim().is_empty() && map.machines.generators.iter().enumerate().any(|(i, other)| i != n && other.kind.trim() == to.trim()) {
        return Err(format!("another Section is called {:?}", to.trim()));
    }
    if let Some(generator) = map.machines.generators.get_mut(n) {
        generator.kind = to.to_string();
    }
    Ok(())
}

/// A name no Section has yet.
fn fresh_section(map: &MapFile) -> String {
    let taken = |name: &str| map.machines.generators.iter().any(|generator| generator.kind.trim() == name);
    if !taken(NEW_SECTION) {
        return NEW_SECTION.into();
    }
    (2..).map(|n| format!("{NEW_SECTION} {n}")).find(|name| !taken(name)).unwrap_or_default()
}

/// Places a Generator at `at` in Zone `zone`, Powering that Zone alone, facing `yaw`. Turns Sections
/// on if they weren't, and takes out the one Power Switch they replace.
pub fn add_generator(map: &mut MapFile, zone: usize, at: Vec3, yaw: f32) -> Result<usize, String> {
    if map.machines.generators.len() >= MOST_GENERATORS {
        return Err(format!("a Map has at most {MOST_GENERATORS} Generators: move one"));
    }
    let id = u8::try_from(zone).map_err(|_| "that Zone is out of range".to_string())?;
    if let Some(other) = zone_taken_by(map, usize::MAX, id) {
        return Err(format!("that Zone is in the Section {other:?} already: put the Generator in another Zone, or take it out of that Section first"));
    }
    let generator = Machine { at: Placement { at: at.to_array(), yaw }, kind: fresh_section(map), cost: NEW_GENERATOR_COST, settings: vec![(ZONES.into(), id.to_string())], mount: None };
    map.machines.generators.push(generator);
    map.machines.power_switch = None;
    map.mechanics.sections.get_or_insert_with(Mechanic::default);
    Ok(map.machines.generators.len() - 1)
}

/// What is left to do after a Generator goes: no Generators, no Sections or Surge.
pub fn generators_removed(map: &mut MapFile) {
    if map.machines.generators.is_empty() {
        map.mechanics.sections = None;
        map.mechanics.surge = None;
    }
}

/// A new Piece in `zone`: a solid Leaf that slides aside, a Lever beside it to step it.
fn new_piece(map: &MapFile, zone: usize) -> Option<Piece> {
    let at = centre(map, zone)?;
    let leaf = Leaf { hinge: at.to_array(), size: [2.0, 2.0, 0.4], offset: [0.0, 1.0, 0.0], rail: [1.0, 0.0], hinged: false };
    let lever = LeverSpec { zone: zone as u8, at: (at + Vec3::new(0.0, 0.0, 2.0)).to_array(), facing: [0.0, 1.0] };
    Some(Piece {
        zone: zone as u8,
        leaves: vec![leaf],
        rests: vec![Rest { at: vec![0.0], joins: Vec::new() }, Rest { at: vec![3.0], joins: Vec::new() }],
        start: 0,
        levers: vec![lever],
        ..Piece::default()
    })
}

/// Turns `kind` on or off, with what goes with it. Says why when it can't.
pub fn set_on(map: &mut MapFile, kind: Kind, on: bool) -> Result<(), String> {
    if is_on(map, kind) == on {
        return Ok(());
    }
    if on { turn_on(map, kind) } else { turn_off(map, kind) }
}

fn turn_on(map: &mut MapFile, kind: Kind) -> Result<(), String> {
    match kind {
        Kind::Sections | Kind::Surge => {
            if map.machines.generators.is_empty() {
                let generator = new_generator(map, 0).ok_or("the Map needs a Zone with a floor to put a Generator in")?;
                map.machines.generators.push(generator);
                // A Map with Generators has none of the one Power Switch: they Power it instead.
                map.machines.power_switch = None;
            }
            map.mechanics.sections.get_or_insert_with(Mechanic::default);
        }
        Kind::Tide => {
            let (low, mid, high) = NEW_CANAL;
            *slot(map, kind) = Some(Mechanic { canals: vec![CanalSpec { name: "Canal".into(), low, mid, high }], ..Mechanic::default() });
            return Ok(());
        }
        Kind::Quarantine => return Err("make a Wing from two bought Doors to turn the Quarantine on".into()),
        Kind::Shifting => {
            let piece = new_piece(map, 0).ok_or("the Map needs a Zone with a floor to put a Piece in")?;
            map.mechanics.pieces.push(piece);
        }
        Kind::Darkness | Kind::Sapper => {}
    }
    slot(map, kind).get_or_insert_with(Mechanic::default);
    Ok(())
}

fn turn_off(map: &mut MapFile, kind: Kind) -> Result<(), String> {
    match kind {
        Kind::Sections => {
            map.machines.generators.clear();
            map.mechanics.surge = None;
        }
        Kind::Tide => {
            if let Some(n) = map.mechanics.pieces.iter().position(|piece| piece.tide.is_some()) {
                return Err(format!("Piece {n} is driven by the Tide: change how it is driven first"));
            }
            let canals = mechanic(map, kind).map(|tide| tide.canals.clone()).unwrap_or_default();
            for zone in &mut map.zones {
                for pool in &mut zone.pools {
                    if let Some(canal) = pool.canal.take() {
                        pool.surface = canals.get(usize::from(canal)).map_or(pool.surface, |canal| canal.mid);
                    }
                }
            }
        }
        Kind::Shifting => {
            map.mechanics.pieces.clear();
            map.nav.rest_edges.clear();
        }
        Kind::Darkness | Kind::Surge | Kind::Sapper | Kind::Quarantine => {}
    }
    *slot(map, kind) = None;
    Ok(())
}

// ---- the Tide's Canals ----

pub fn canals(map: &MapFile) -> &[CanalSpec] {
    map.mechanics.tide.as_ref().map_or(&[], |tide| &tide.canals)
}

pub fn add_canal(map: &mut MapFile) -> Result<(), String> {
    let tide = map.mechanics.tide.as_mut().ok_or("turn the Tide on first")?;
    if tide.canals.len() >= MOST_CANALS {
        return Err(format!("a Map has at most {MOST_CANALS} Canals"));
    }
    let (low, mid, high) = NEW_CANAL;
    tide.canals.push(CanalSpec { name: format!("Canal {}", tide.canals.len() + 1), low, mid, high });
    Ok(())
}

/// Takes Canal `n` out: the Pools that followed it hold still at its middle level, and the ones that
/// followed a later one follow it a place earlier.
pub fn remove_canal(map: &mut MapFile, n: usize) -> Result<(), String> {
    let tide = map.mechanics.tide.as_mut().ok_or("turn the Tide on first")?;
    if tide.canals.len() <= 1 {
        return Err("the Tide needs a Canal: turn it off instead".into());
    }
    if n >= tide.canals.len() {
        return Ok(());
    }
    let gone = tide.canals.remove(n);
    for pool in map.zones.iter_mut().flat_map(|zone| zone.pools.iter_mut()) {
        match pool.canal {
            Some(canal) if usize::from(canal) == n => {
                pool.canal = None;
                pool.surface = gone.mid;
            }
            Some(canal) if usize::from(canal) > n => pool.canal = Some(canal - 1),
            _ => {}
        }
    }
    Ok(())
}

/// Every Pool, as (its Zone, its place in the Zone, the Canal it follows).
pub fn pools(map: &MapFile) -> Vec<(usize, usize, Option<u8>)> {
    map.zones.iter().enumerate().flat_map(|(z, zone)| zone.pools.iter().enumerate().map(move |(i, pool)| (z, i, pool.canal))).collect()
}

pub fn set_pool_canal(map: &mut MapFile, zone: usize, pool: usize, canal: Option<u8>) {
    let canals = canals(map).to_vec();
    let Some(pool) = map.zones.get_mut(zone).and_then(|zone| zone.pools.get_mut(pool)) else { return };
    if canal.is_some_and(|canal| usize::from(canal) >= canals.len()) {
        return;
    }
    if canal.is_none()
        && let Some(was) = pool.canal.and_then(|canal| canals.get(usize::from(canal)))
    {
        pool.surface = was.mid;
    }
    pool.canal = canal;
}

// ---- the Quarantine's Wings ----

/// A Wing: its name and its two doorways.
#[derive(Debug, Clone, PartialEq)]
pub struct Wing {
    pub name: String,
    pub doorways: [Placement; 2],
}

pub fn wings(map: &MapFile) -> Vec<Wing> {
    let Some(quarantine) = &map.mechanics.quarantine else { return Vec::new() };
    quarantine
        .parts
        .chunks(2)
        .zip(&quarantine.names)
        .filter_map(|(pair, name)| Some(Wing { name: name.clone(), doorways: [pair.first()?.clone(), pair.get(1)?.clone()] }))
        .collect()
}

/// The Doors a Wing can be made at: bought, and naming the Zones either side. As (place in the Map's
/// Doors, a label).
pub fn wing_doors(map: &MapFile, geometry: &Geometry) -> Vec<(usize, String)> {
    geometry
        .doors
        .iter()
        .filter(|door| door.kind == DoorKind::Bought && door.joins.is_some())
        .map(|door| {
            let (a, b) = door.joins.map_or((0, 0), |(a, b)| (usize::from(a.0), usize::from(b.0)));
            let name = |zone: usize| map.zones.get(zone).map_or("?", |zone| zone.name.as_str());
            (door.index, format!("Door {}: {} and {}", door.index, name(a), name(b)))
        })
        .collect()
}

/// The doorway a Quarantine Door stands in at Door `door`, its yaw the way `outside` looks at it.
pub(super) fn doorway(geometry: &Geometry, door: usize, outside: crate::maps::zone::ZoneId) -> Option<Placement> {
    let door = geometry.doors.iter().find(|built| built.index == door)?;
    let middle = door.run.point(door.cut.middle(), 0.0);
    let floor = door.cut.bottom;
    let normal = door.run.point(door.cut.middle(), 1.0) - middle;
    let looks = |side: f32| geometry.zone_at(Vec3::new(middle.x + normal.x * side * SIDE, floor + UP, middle.y + normal.y * side * SIDE));
    let out = if looks(1.0) == Some(outside) {
        normal
    } else if looks(-1.0) == Some(outside) {
        -normal
    } else {
        return None;
    };
    Some(Placement { at: [middle.x, floor, middle.y], yaw: out.x.atan2(out.y) })
}

/// Makes a Wing of Doors `a` and `b`, which turns the Quarantine on if it wasn't. The Zones inside
/// each are the ones its Door names second, or first with `flip`.
pub fn add_wing(map: &mut MapFile, geometry: &Geometry, a: usize, b: usize, name: &str, flip: bool) -> Result<(), String> {
    if a == b {
        return Err("a Wing is two different Doors".into());
    }
    if map.mechanics.quarantine.as_ref().is_some_and(|quarantine| quarantine.names.len() >= MOST_WINGS) {
        return Err(format!("a Map has at most {MOST_WINGS} Wings"));
    }
    let name = name.trim();
    if name.is_empty() {
        return Err("a Wing needs a name".into());
    }
    let mut made = Vec::new();
    for door in [a, b] {
        let built = geometry.doors.iter().find(|built| built.index == door).ok_or_else(|| format!("there is no Door {door}"))?;
        let (first, second) = built.joins.filter(|_| built.kind == DoorKind::Bought).ok_or_else(|| format!("Door {door} must be bought and join two Zones"))?;
        let outside = if flip { second } else { first };
        made.push(doorway(geometry, door, outside).ok_or_else(|| format!("couldn't tell which side of Door {door} is the outside"))?);
    }
    let quarantine = map.mechanics.quarantine.get_or_insert_with(Mechanic::default);
    quarantine.parts.extend(made);
    quarantine.names.push(name.to_string());
    Ok(())
}

/// Takes Wing `n` away; the last one turns the Quarantine off.
pub fn remove_wing(map: &mut MapFile, n: usize) {
    let Some(quarantine) = map.mechanics.quarantine.as_mut() else { return };
    if n >= quarantine.names.len() {
        return;
    }
    quarantine.names.remove(n);
    quarantine.parts.drain(2 * n..(2 * n + 2).min(quarantine.parts.len()));
    if quarantine.names.is_empty() {
        map.mechanics.quarantine = None;
    }
}

pub fn rename_wing(map: &mut MapFile, n: usize, to: &str) {
    if let Some(name) = map.mechanics.quarantine.as_mut().and_then(|quarantine| quarantine.names.get_mut(n)) {
        *name = to.to_string();
    }
}

// ---- Pieces ----

/// Adds a Piece in `zone`.
pub fn add_piece(map: &mut MapFile, zone: usize) -> Result<(), String> {
    let piece = new_piece(map, zone).ok_or("there is no Zone with a floor to put a Piece in")?;
    map.mechanics.pieces.push(piece);
    map.mechanics.shifting.get_or_insert_with(Mechanic::default);
    Ok(())
}

/// Takes Piece `n` out, with the path edges that wait on it; the last one turns Shifting off.
pub fn remove_piece(map: &mut MapFile, n: usize) {
    if n >= map.mechanics.pieces.len() {
        return;
    }
    map.mechanics.pieces.remove(n);
    map.nav.rest_edges.retain(|edge| usize::from(edge.piece) != n);
    for edge in &mut map.nav.rest_edges {
        if usize::from(edge.piece) > n {
            edge.piece -= 1;
        }
    }
    if map.mechanics.pieces.is_empty() {
        map.mechanics.shifting = None;
    }
}

/// The boxes a Piece's Leaves are solid in at some Rest or other, to draw it by: (centre, size).
pub fn piece_boxes(piece: &Piece) -> Vec<(Vec3, Vec3)> {
    let mut boxes: Vec<(Vec3, Vec3)> = piece.sweeps().into_iter().map(|(centre, size)| (Vec3::from(centre), Vec3::from(size))).collect();
    // A hinged Leaf swings: its box at the hinge, as it stands at pose 0.
    for leaf in piece.leaves.iter().filter(|leaf| leaf.hinged) {
        boxes.push((Vec3::from(leaf.hinge) + Vec3::from(leaf.offset), Vec3::from(leaf.size)));
    }
    boxes
}

/// The corners (x, z) of the box round a Footprint, for outlining it.
pub fn outline(footprint: &Footprint) -> Option<(Vec2, Vec2)> {
    let corners = footprint.vertices.iter().map(|v| Vec2::new(v[0], v[1]));
    let (lo, hi) = corners.fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(lo, hi), c| (lo.min(c), hi.max(c)));
    (lo.x < hi.x && lo.y < hi.y).then_some((lo, hi))
}
