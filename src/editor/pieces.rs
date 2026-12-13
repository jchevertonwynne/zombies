//! Shifting Pieces as the editor authors them: Leaves (sliding or hinged), Rests with the Zone
//! joins each makes, what drives the Piece (Levers, Wheels or the Tide) and the path edges that
//! open only at a Rest. Plain edits of the `MapFile`, tested without a window; `settings_panel`
//! draws them. The loader's rules (`maps::map::file::pieces`) stay the last word: every edit here
//! keeps a Piece one that rule accepts (one driver, every Rest placing every Leaf, no index left
//! pointing at a Rest or Leaf that has gone).

use bevy::prelude::*;

use crate::storage::map_file::model::{Leaf, LeverSpec, MapFile, Piece, Rest, RestEdge, Wheel};

use super::mechanics::{self, Kind};

/// What turns a Piece. A Piece has exactly one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Driver {
    Levers,
    Wheels,
    Tide,
}

impl Driver {
    pub const ALL: [Driver; 3] = [Driver::Levers, Driver::Wheels, Driver::Tide];

    pub fn label(self) -> &'static str {
        match self {
            Driver::Levers => "Levers step it",
            Driver::Wheels => "Wheels roll it",
            Driver::Tide => "the Tide turns it",
        }
    }
}

/// What drives `piece`.
pub fn driver(piece: &Piece) -> Driver {
    if piece.tide.is_some() {
        Driver::Tide
    } else if !piece.wheels.is_empty() {
        Driver::Wheels
    } else {
        Driver::Levers
    }
}

fn piece_mut(map: &mut MapFile, n: usize) -> Result<&mut Piece, String> {
    map.mechanics
        .pieces
        .get_mut(n)
        .ok_or_else(|| format!("there is no Piece {}", n + 1))
}

/// Somewhere in `piece`'s Zone to put a Lever or Wheel: beside its first Leaf.
fn beside(piece: &Piece) -> Vec3 {
    piece
        .leaves
        .first()
        .map_or(Vec3::ZERO, |leaf| Vec3::from(leaf.hinge) + Vec3::Z * 2.0)
}

fn new_lever(piece: &Piece) -> LeverSpec {
    LeverSpec {
        zone: piece.zone,
        at: beside(piece).to_array(),
        facing: [0.0, 1.0],
    }
}

fn new_wheel(piece: &Piece, rest: usize) -> Wheel {
    let at = beside(piece) + Vec3::X * rest as f32;
    Wheel {
        zone: piece.zone,
        at: at.to_array(),
        facing: [0.0, 1.0],
        rest: rest as u8,
    }
}

/// Changes what drives Piece `n`, putting in the part the new driver can't work without (a Lever,
/// a Wheel at every Rest, or the Tide's phases in Rest order) and taking out the old one's. The
/// Tide can only drive a Piece on a Map that has one.
pub fn set_driver(map: &mut MapFile, n: usize, to: Driver) -> Result<(), String> {
    if to == Driver::Tide && !mechanics::is_on(map, Kind::Tide) {
        return Err("turn the Tide on first: only a Map with one can have it turn a Piece".into());
    }
    let piece = piece_mut(map, n)?;
    if driver(piece) == to {
        return Ok(());
    }
    piece.levers.clear();
    piece.wheels.clear();
    piece.tide = None;
    match to {
        Driver::Levers => piece.levers.push(new_lever(piece)),
        Driver::Wheels => {
            piece.wheels = (0..piece.rests.len())
                .map(|rest| new_wheel(piece, rest))
                .collect()
        }
        Driver::Tide => {
            piece.tide = Some(std::array::from_fn(|phase| {
                phase.min(piece.rests.len().saturating_sub(1)) as u8
            }))
        }
    }
    Ok(())
}

// ---- Leaves ----

/// Adds a sliding Leaf to Piece `n`, beside the last one, at pose 0 in every Rest.
pub fn add_leaf(map: &mut MapFile, n: usize) -> Result<(), String> {
    let piece = piece_mut(map, n)?;
    let mut leaf = piece.leaves.last().cloned().unwrap_or(Leaf {
        hinge: [0.0; 3],
        size: [2.0, 2.0, 0.4],
        offset: [0.0, 1.0, 0.0],
        rail: [1.0, 0.0],
        hinged: false,
    });
    leaf.hinge[2] += leaf.size[2] + 0.5;
    piece.leaves.push(leaf);
    for rest in &mut piece.rests {
        rest.at.push(0.0);
    }
    Ok(())
}

/// Takes Leaf `l` out of Piece `n` and out of every Rest. A Piece keeps at least one Leaf.
pub fn remove_leaf(map: &mut MapFile, n: usize, l: usize) -> Result<(), String> {
    let piece = piece_mut(map, n)?;
    if piece.leaves.len() <= 1 {
        return Err("a Piece needs at least one Leaf".into());
    }
    if l >= piece.leaves.len() {
        return Ok(());
    }
    piece.leaves.remove(l);
    for rest in &mut piece.rests {
        if l < rest.at.len() {
            rest.at.remove(l);
        }
    }
    Ok(())
}

/// Points Leaf `l`'s rail along `[x, z]`, kept a unit vector (a zero one is left as it was).
pub fn set_rail(map: &mut MapFile, n: usize, l: usize, along: [f32; 2]) {
    let direction = Vec2::from(along);
    if let (Some(leaf), Some(unit)) = (
        map.mechanics
            .pieces
            .get_mut(n)
            .and_then(|piece| piece.leaves.get_mut(l)),
        direction.try_normalize(),
    ) {
        leaf.rail = unit.to_array();
    }
}

// ---- Rests ----

/// Adds a Rest to Piece `n`, a copy of the last one (joins and all), and a Wheel for it if
/// Wheels roll the Piece.
pub fn add_rest(map: &mut MapFile, n: usize) -> Result<(), String> {
    let piece = piece_mut(map, n)?;
    let rest = piece.rests.last().cloned().unwrap_or(Rest {
        at: vec![0.0; piece.leaves.len()],
        joins: Vec::new(),
    });
    piece.rests.push(rest);
    if driver(piece) == Driver::Wheels {
        let at = piece.rests.len() - 1;
        piece.wheels.push(new_wheel(piece, at));
    }
    Ok(())
}

/// Takes Rest `r` out of Piece `n`, and with it the Wheels that roll to it and the path edges that
/// wait on it; every number that named a later Rest moves down one, and one that named this Rest
/// names the first. A Piece keeps at least one Rest, and a Wheel-rolled one a Wheel.
pub fn remove_rest(map: &mut MapFile, n: usize, r: usize) -> Result<(), String> {
    let piece = piece_mut(map, n)?;
    if piece.rests.len() <= 1 {
        return Err("a Piece needs at least one Rest".into());
    }
    if r >= piece.rests.len() {
        return Ok(());
    }
    let was_wheeled = driver(piece) == Driver::Wheels;
    piece.rests.remove(r);
    let shift = |rest: u8| -> u8 {
        match usize::from(rest).cmp(&r) {
            std::cmp::Ordering::Less => rest,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Greater => rest - 1,
        }
    };
    piece.start = shift(piece.start);
    if let Some(by_phase) = &mut piece.tide {
        *by_phase = by_phase.map(shift);
    }
    piece.wheels.retain(|wheel| usize::from(wheel.rest) != r);
    for wheel in &mut piece.wheels {
        wheel.rest = shift(wheel.rest);
    }
    if was_wheeled && piece.wheels.is_empty() {
        piece.wheels.push(new_wheel(piece, 0));
    }
    map.nav
        .rest_edges
        .retain(|edge| usize::from(edge.piece) != n || usize::from(edge.rest) != r);
    for edge in map
        .nav
        .rest_edges
        .iter_mut()
        .filter(|edge| usize::from(edge.piece) == n && usize::from(edge.rest) > r)
    {
        edge.rest -= 1;
    }
    Ok(())
}

/// Makes Piece `n` join Zones `a` and `b` while it stands at Rest `r`.
pub fn add_join(map: &mut MapFile, n: usize, r: usize, a: u8, b: u8) -> Result<(), String> {
    if a == b {
        return Err("a join needs two different Zones".into());
    }
    if usize::from(a.max(b)) >= map.zones.len() {
        return Err("the Map doesn't have that Zone".into());
    }
    let rest = piece_mut(map, n)?
        .rests
        .get_mut(r)
        .ok_or("the Piece doesn't have that Rest")?;
    if rest
        .joins
        .iter()
        .any(|&(x, y)| (x, y) == (a, b) || (x, y) == (b, a))
    {
        return Err("that join is already there".into());
    }
    rest.joins.push((a, b));
    Ok(())
}

/// Takes join `j` out of Piece `n`'s Rest `r`.
pub fn remove_join(map: &mut MapFile, n: usize, r: usize, j: usize) {
    if let Some(rest) = map
        .mechanics
        .pieces
        .get_mut(n)
        .and_then(|piece| piece.rests.get_mut(r))
        && j < rest.joins.len()
    {
        rest.joins.remove(j);
    }
}

// ---- Levers and Wheels ----

/// Adds a Lever to a Lever-stepped Piece.
pub fn add_lever(map: &mut MapFile, n: usize) -> Result<(), String> {
    let piece = piece_mut(map, n)?;
    if driver(piece) != Driver::Levers {
        return Err("this Piece isn't stepped by Levers".into());
    }
    let mut lever = new_lever(piece);
    lever.at[0] += piece.levers.len() as f32;
    piece.levers.push(lever);
    Ok(())
}

/// Takes Lever `v` out. The last one can't go while Levers drive the Piece: change its driver.
pub fn remove_lever(map: &mut MapFile, n: usize, v: usize) -> Result<(), String> {
    let piece = piece_mut(map, n)?;
    if piece.levers.len() <= 1 {
        return Err("a Lever-stepped Piece needs a Lever: change how it is driven instead".into());
    }
    if v < piece.levers.len() {
        piece.levers.remove(v);
    }
    Ok(())
}

/// Adds a Wheel to a Wheel-rolled Piece, rolling it to Rest `rest`.
pub fn add_wheel(map: &mut MapFile, n: usize, rest: usize) -> Result<(), String> {
    let piece = piece_mut(map, n)?;
    if driver(piece) != Driver::Wheels {
        return Err("this Piece isn't rolled by Wheels".into());
    }
    if rest >= piece.rests.len() {
        return Err("the Piece doesn't have that Rest".into());
    }
    let mut wheel = new_wheel(piece, rest);
    wheel.at[2] += piece.wheels.len() as f32 * 0.5;
    piece.wheels.push(wheel);
    Ok(())
}

/// Takes Wheel `w` out. The last one can't go while Wheels drive the Piece.
pub fn remove_wheel(map: &mut MapFile, n: usize, w: usize) -> Result<(), String> {
    let piece = piece_mut(map, n)?;
    if piece.wheels.len() <= 1 {
        return Err("a Wheel-rolled Piece needs a Wheel: change how it is driven instead".into());
    }
    if w < piece.wheels.len() {
        piece.wheels.remove(w);
    }
    Ok(())
}

// ---- Path edges that wait on a Rest ----

/// A path edge between two spots, open only while Piece `n` stands at Rest `r`.
pub fn add_rest_edge(map: &mut MapFile, n: usize, r: usize) -> Result<(), String> {
    let piece = piece_mut(map, n)?;
    if r >= piece.rests.len() {
        return Err("the Piece doesn't have that Rest".into());
    }
    let at = beside(piece);
    map.nav.rest_edges.push(RestEdge {
        a: at.to_array(),
        b: (at + Vec3::X * 2.0).to_array(),
        piece: n as u8,
        rest: r as u8,
    });
    Ok(())
}

/// Takes path edge `e` (its place in the Map's list) out.
pub fn remove_rest_edge(map: &mut MapFile, e: usize) {
    if e < map.nav.rest_edges.len() {
        map.nav.rest_edges.remove(e);
    }
}
