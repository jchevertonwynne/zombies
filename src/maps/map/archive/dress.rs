//! What the Archive has that its Map File can't say: the look of its Ranges' rails and soffits,
//! the iron lattice on the book-lift core, the tide mark round the Flooded Cellar, its daylight,
//! its sounds and the dressing that is code (a reading table's chairs, the drifting pages). These
//! only draw or sound; nothing here is solid or on the wire, and the Ranges themselves, their
//! gates, the walls, the pens, the pool and the Causeway are all the file's.
//!
//! The Ranges are read back from the file's Pieces, so a Range moved in the file takes its rail
//! and lettering with it.

use bevy::prelude::*;

use crate::audio::ambience::{BedRule, Soundscape};
use crate::audio::cues::Cue;
use crate::maps::map::build::Builder;
use crate::maps::map::door_look::DoorLook;
use crate::maps::map::textures::Material;
use crate::maps::map::{
    BLOCK_COLUMN, BOOK_PILE, BOOK_PRESS, BOOK_TROLLEY, BRICK_PIER, BUCKET, CARD_CATALOGUE, CHALKBOARD, DEED_BOXES, DINING_TABLE, DISPLAY_CASE, Dressing, GLOBE, GOTHIC_CABINET, GRANDFATHER_CLOCK, GUILLOTINE,
    ISSUE_DESK, Infill, LECTERN, LampStyle, Layout, MapId, PANEL_BOX, PROJECTOR, PUMP_ENGINE, PropVariant, SAFE, THEATRE_TIERS, WOODEN_LADDER,
};
use crate::maps::shifting::Motion;
use crate::maps::stacks_look;
use crate::maps::zone::ZoneId;
use crate::tuning::{AISLE_WIDTH, BOOKCASE_DEPTH, BOOKCASE_HEIGHT, BOOKCASE_LENGTH};

use super::{flood, setup, zones};

/// The Prop variants the Archive's file names, besides the shared ones.
pub(crate) const VARIANTS: [(&str, PropVariant); 23] = [
    ("card_catalogue", CARD_CATALOGUE),
    ("grandfather_clock", GRANDFATHER_CLOCK),
    ("book_trolley", BOOK_TROLLEY),
    ("panel_box", PANEL_BOX),
    ("dining_table", DINING_TABLE),
    ("issue_desk", ISSUE_DESK),
    ("display_case", DISPLAY_CASE),
    ("wooden_ladder", WOODEN_LADDER),
    ("globe", GLOBE),
    ("lectern", LECTERN),
    ("gothic_cabinet", GOTHIC_CABINET),
    ("theatre_tiers", THEATRE_TIERS),
    ("projector", PROJECTOR),
    ("chalkboard", CHALKBOARD),
    ("book_pile", BOOK_PILE),
    ("book_press", BOOK_PRESS),
    ("guillotine", GUILLOTINE),
    ("brick_pier", BRICK_PIER),
    ("bucket", BUCKET),
    ("block_column", BLOCK_COLUMN),
    ("deed_boxes", DEED_BOXES),
    ("safe", SAFE),
    ("pump_engine", PUMP_ENGINE),
];

/// A Bookcase is 1.2 m deep (along the rail), 5.0 m long (across it) and 3.0 m tall to a soffit; the Aisle is 3.0 m
/// wide; a clear 0.6 m of floor lies beyond each end of the Aisles, for the mouth nodes and the Wheels' posts.
pub(super) const BOOKCASE: Vec3 = Vec3::new(BOOKCASE_DEPTH, BOOKCASE_HEIGHT, BOOKCASE_LENGTH);
pub(super) const AISLE: f32 = AISLE_WIDTH;
pub(super) const MOUTH: f32 = 0.6;

/// A Range, as its Piece in the file says: 2 to 4 Bookcases on one floor rail, with exactly one 3 m Aisle open.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rail {
    /// Whether the rail runs along x (its wall along x at `line`, z) or along z (its wall at x = `line`).
    pub along_x: bool,
    /// Where the wall stands across the rail.
    pub(crate) line: f32,
    /// Where the rail starts along its length.
    pub rail: f32,
    pub bookcases: u8,
    /// The floor it stands on.
    pub floor: f32,
}

impl Rail {
    /// The Ranges of `layout`, in the order of its Pieces.
    pub(crate) fn of(layout: &Layout) -> Vec<Rail> {
        layout
            .shifting
            .iter()
            .filter_map(|piece| {
                let leaf = piece.leaves.first()?;
                let Motion::Rail(dir) = leaf.motion else { return None };
                let along_x = dir.x.abs() > 0.5;
                let (along, across) = if along_x { (leaf.hinge.x, leaf.hinge.z) } else { (leaf.hinge.z, leaf.hinge.x) };
                Some(Rail { along_x, line: across, rail: along - BOOKCASE.x / 2.0, bookcases: piece.leaves.len() as u8, floor: leaf.hinge.y })
            })
            .collect()
    }

    /// How long its rail is.
    pub fn length(&self) -> f32 {
        f32::from(self.bookcases) * BOOKCASE.x + AISLE
    }

    #[cfg(test)]
    /// Where its Aisle is at `rest`, as the middle of the Aisle along the rail.
    pub fn aisle_mid(&self, rest: u8) -> f32 {
        self.rail + BOOKCASE.x * f32::from(rest) + AISLE / 2.0
    }

    /// A rectangle from `along` (a start and end on the rail) and `across` (offsets from the wall).
    pub(crate) fn rect(&self, along: (f32, f32), across: (f32, f32)) -> (Vec2, Vec2) {
        if self.along_x {
            (Vec2::new(along.0, self.line + across.0), Vec2::new(along.1, self.line + across.1))
        } else {
            (Vec2::new(self.line + across.0, along.0), Vec2::new(self.line + across.1, along.1))
        }
    }

    /// A point `along` the rail and `across` it from the wall.
    pub fn point(&self, along: f32, across: f32) -> Vec2 {
        if self.along_x { Vec2::new(along, self.line + across) } else { Vec2::new(self.line + across, along) }
    }

    /// Its sweep: the rail's length by the Bookcases' length, where they roll.
    pub(crate) fn sweep(&self) -> (Vec2, Vec2) {
        self.rect((self.rail, self.rail + self.length()), (-BOOKCASE.z / 2.0, BOOKCASE.z / 2.0))
    }

    /// Its two mouth strips, each `MOUTH` deep beyond the sweep's end, across the whole rail.
    pub(crate) fn mouth_strips(&self) -> [(Vec2, Vec2); 2] {
        let (rail, half) = ((self.rail, self.rail + self.length()), BOOKCASE.z / 2.0);
        [self.rect(rail, (-half - MOUTH, -half)), self.rect(rail, (half, half + MOUTH))]
    }

    #[cfg(test)]
    /// The open Aisle at `rest`, as a rectangle on the floor.
    pub fn aisle(&self, rest: u8) -> (Vec2, Vec2) {
        let lo = self.rail + BOOKCASE.x * f32::from(rest);
        self.rect((lo, lo + AISLE), (-BOOKCASE.z / 2.0, BOOKCASE.z / 2.0))
    }
}

/// A Range's look (#537): the iron rail flush in the floor along the whole of its length, and its brass letter on the soffit (the wall
/// over its 3 m opening) on both faces of the wall.
fn rail_and_soffit(b: &mut Builder, piece: usize, r: &Rail) {
    let length = r.length();
    // The rail's own frame runs along the rail from where it starts, across it from the wall's line.
    let (at, turn) = if r.along_x {
        (Vec3::new(r.rail, r.floor, r.line), Quat::IDENTITY)
    } else {
        (Vec3::new(r.line, r.floor, r.rail), Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2))
    };
    b.look(&format!("rail {length}"), stacks_look::rail(length), at, turn);
    let mid = r.rail + length / 2.0;
    for side in [-1.0, 1.0] {
        let spot = r.point(mid, side * stacks_look::WALL_FACE);
        let out = if r.along_x { Vec3::Z } else { Vec3::X } * side;
        let letters = stacks_look::soffit(&stacks_look::soffit_label(piece), stacks_look::soffit_height(piece));
        b.look(&format!("soffit {piece}"), letters, Vec3::new(spot.x, r.floor, spot.y), stacks_look::facing(out));
    }
}

/// The book-lift core: a 6 x 6 m shaft at x -3..3, z 17..23 that runs from the Strong Room to the Stacks level as a quarter Infill in each
/// Zone it crosses, and as a half or a cut-back pit in the cellar's three (#515 section 7).
pub(super) const CORE: (Vec2, Vec2) = (Vec2::new(-3.0, 17.0), Vec2::new(3.0, 23.0));

/// Whether an Infill is part of the core.
pub(super) fn is_core(infill: &Infill) -> bool {
    infill.min.cmpge(CORE.0).all() && infill.max.cmple(CORE.1).all()
}

/// The lattice's flats: how wide and how far proud of the face they stand, how far apart the uprights are, and how far over the floor and
/// under the cornice they run.
const FLAT_WIDTH: f32 = 0.04;
const FLAT_PROUD: f32 = 0.02;
const UPRIGHT_PITCH: f32 = 0.5;
const LATTICE_FOOT: f32 = 0.15;
const LATTICE_HEAD: f32 = 0.35;
const FLAT_IRON: Color = Color::srgb(0.02, 0.02, 0.025);

/// An iron lattice of black flats on each face of a core quarter that stands free of its Zone's walls: uprights at a half metre and three
/// cross-bars, drawn only (no collider), so what stands in the Infill's face is what the Infill is.
fn lift_lattice(b: &mut Builder, infill: &Infill) {
    let (floor, top) = infill.span(MapId::Archive);
    let (lo, hi) = MapId::Archive.layout().volume(infill.zone);
    let (bottom, ceiling) = (floor + LATTICE_FOOT, top - LATTICE_HEAD);
    let height = ceiling - bottom;
    // Each face: where it lies across its normal, the normal's sign, which way it runs, its run, and the Zone's wall on that side.
    let faces = [
        (infill.min.x, -1.0, false, infill.min.y, infill.max.y, lo.x),
        (infill.max.x, 1.0, false, infill.min.y, infill.max.y, hi.x),
        (infill.min.y, -1.0, true, infill.min.x, infill.max.x, lo.z),
        (infill.max.y, 1.0, true, infill.min.x, infill.max.x, hi.z),
    ];
    for (across, sign, along_x, start, end, wall) in faces {
        // A face on the Zone's wall is inside the wall.
        if (across - wall).abs() < 0.05 {
            continue;
        }
        let out = across + sign * FLAT_PROUD / 2.0;
        let place = |along: f32, y: f32, run: f32, tall: f32| -> (Vec3, Vec3) {
            if along_x {
                (Vec3::new(run, tall, FLAT_PROUD), Vec3::new(along, y, out))
            } else {
                (Vec3::new(FLAT_PROUD, tall, run), Vec3::new(out, y, along))
            }
        };
        let uprights = ((end - start) / UPRIGHT_PITCH).round().max(1.0) as u32;
        for i in 0..=uprights {
            // The two end uprights sit just inside the face's ends.
            let along = (start + (end - start) * i as f32 / uprights as f32).clamp(start + FLAT_WIDTH / 2.0, end - FLAT_WIDTH / 2.0);
            let (size, at) = place(along, (bottom + ceiling) / 2.0, FLAT_WIDTH, height);
            b.shape(size, at, Quat::IDENTITY, FLAT_IRON);
        }
        for k in 1..=3 {
            let (size, at) = place((start + end) / 2.0, bottom + height * k as f32 / 4.0, end - start, FLAT_WIDTH);
            b.shape(size, at, Quat::IDENTITY, FLAT_IRON);
        }
    }
}

/// Everything the Archive draws that the file doesn't lay: its Ranges' rails and soffit lettering, the core's lattice and the tide mark.
fn build(b: &mut Builder) {
    let layout = MapId::Archive.layout();
    for (piece, rail) in Rail::of(layout).iter().enumerate() {
        rail_and_soffit(b, piece, rail);
    }
    for infill in layout.infills.iter().filter(|infill| is_core(infill)) {
        lift_lattice(b, infill);
    }
    flood::tide_mark(b, layout);
}

/// Where no page may lie on a floor at `height`: each of the Ranges' sweeps and mouth strips on that level, which a Bookcase would
/// roll over.
fn page_keep_out(height: f32) -> Vec<(Vec2, Vec2)> {
    Rail::of(MapId::Archive.layout()).iter().filter(|range| (range.floor - height).abs() < 1.0).flat_map(|range| [range.sweep(), range.mouth_strips()[0], range.mouth_strips()[1]]).collect()
}

/// The five Zones below the stacks: the cellar, where the bed plays in place of the tone.
pub(crate) const CELLAR_ZONES: &[ZoneId] = &[zones::WELL_STAIR, zones::FLOODED_CELLAR, zones::UNDERCROFT, zones::STRONG_ROOM, zones::PUMP_ROOM];
/// The Zones a phantom page turn sounds in: the four stack halls and the Reading Room.
const STACK_HALLS: &[ZoneId] = &[zones::OLD_STACKS, zones::FOLIO_STACKS, zones::PERIODICAL_STACKS, zones::NEW_STACKS, zones::READING_ROOM];

/// A tone above and a bed in the cellar, the cellar's drips, the Pump Room's engines, and pages and books that move on their own (#542).
pub(super) const SOUND: Soundscape = Soundscape {
    beds: &[(Cue::ArchiveTone, BedRule::NotIn(CELLAR_ZONES)), (Cue::CellarBed, BedRule::In(CELLAR_ZONES))],
    engines: Some(zones::PUMP_ROOM),
    rustles: STACK_HALLS,
    stack_creaks: true,
    drips: &flood::DRIPS,
    ..Soundscape::SILENT
};

/// Puts on the Archive's file, as the game resolved it, what only the game's code can say.
pub(crate) fn dress(layout: &mut Layout) {
    layout.dressing = Dressing {
        // The Causeway is a stone path over the Cellar's brick bed.
        raised_materials: &[(zones::FLOODED_CELLAR, Material::MonasteryStoneFloor)],
        iron_windows: true,
        grated_windows: &[zones::FLOODED_CELLAR],
        // A Range's gate is a brass grille (#537).
        gate_doors: DoorLook::Grille,
        garnish: setup::garnish,
        page_keep_out,
        // The Reading Room is 6 m high.
        pendant_drops: &[(zones::READING_ROOM, 2.5)],
        // The stairwells run below their Zone's floor (the Map Room's, the Theatre's).
        probes_reach_stairwells: true,
        // A small cool one under the Reading Room's lantern.
        extra_probe: Some(setup::lantern),
        scenery: Some(setup::scenery),
        ..layout.dressing
    };
    layout.sound = SOUND;
    // Brass pendants with opal globes; the five cellar Zones keep caged bulbs, which run at half until the Power.
    layout.lamp_style = LampStyle::Pendant;
    layout.bulb_zones = CELLAR_ZONES;
    layout.build = build;
}
