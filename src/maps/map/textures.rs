//! Real materials on the Map's pieces: the material library, the per-piece meshes whose UVs tile
//! each material at its real-world size, and the swap from a piece's flat palette colour to its
//! material once every file has loaded.
//!
//! A piece the builder gives a material is spawned in its palette colour, as ever, with a
//! `Textured` naming the material. `TexturesPlugin` (in the real game only, never in headless
//! runs) loads the material's KTX2 files if they're all on disk, and once they've loaded bakes the
//! piece its own mesh: the box (or drum) at its full size, its UVs in world metres over the
//! material's tile size, so textures run on across neighbouring pieces without seams. A missing
//! or broken file leaves every piece wearing it in the palette.

#[cfg(test)]
use crate::maps::map::zones;
use std::collections::HashMap;

use bevy::asset::LoadState;
use bevy::asset::io::file::FileAssetReader;
use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;

use crate::audio::cues::FloorFamily;

/// A tiling PBR material: a Poly Haven (or other CC0) set under `assets/materials/<dir>/`, as
/// `color.ktx2`, `normal.ktx2` and `orm.ktx2` (made by `tools/texpack`), and how many metres one
/// repeat of it covers in the world.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Material {
    DarkWoodenPlanks,
    DamagedPlaster,
    FloorTiles06,
    WornMossyPlasterwall,
    DiagonalParquet,
    PeelingPaintedWall,
    WornBrickFloor,
    BrickWall001,
    ConcreteFloor02,
    RustyCorrugatedIron,
    MossyCobblestone,
    PlasteredStoneWall,
    // The Props'.
    WeatheredPlanks,
    RockWall08,
    FabricPattern07,
    BrokenWall,
    RustyMetal02,
    BarkBrown02,
    Hessian230,
    AsphaltFloor,
    ConcreteSlabWall02,
    ConcreteWall006,
    PaintedConcrete,
    ConcreteWall007,
    DamagedConcreteFloor03,
    RibbedConcreteWall,
    SmoothConcreteFloor,
    ConcreteLayers02,
    BrushedConcrete04,
    ConcreteWall008,
    OldMosaicFloor,
    BlueMetalPlate,
    MetalPlate02,
    GreenMetalRust,
    GranularConcrete,
    RockEmbeddedConcreteWall,
    HangarConcreteFloor,
    ConcreteTileFacade,
    WornConcreteFloor,
    ConcreteBlockWall02,
    ConcreteMoss,
    CrackedConcrete,
    WhiteSandstoneBricks03,
    WhitePlasterRough01,
    // The Village's.
    MuddyTracks,
    LeafyGrass,
    RockWall05,
    GrassGround,
    SlateFloor02,
    WhiteStucco,
    YellowStoneWall,
    TerracottaFloorTiles,
    CoastSand04,
    SandyGravel02,
    CobblestoneFloor02,
    DarkRock,
    GravelGround01,
    GrayRocks,
    BlackPaintedPlanks,
    CheckeredPavementTiles,
    // The Polder's.
    DarkBrickWall,
    CastleBrick02Red,
    CobblestoneFloor06,
    BeigeWall001,
    // The Sanatorium's: tile, linoleum, painted plaster and steel (the last four from ambientCG).
    OldLinoleumFlooring01,
    DirtyTiles,
    LongWhiteTiles,
    DecrepitWallpaper,
    WornTileFloor,
    PaintedMetalShutter,
    PaintedPlaster003,
    Tiles133D,
    Tiles132D,
    Tiles053,
    // The Archive's: old wood, stone and plaster, leather, book cloth and paper (the last from ambientCG).
    HerringboneParquet,
    OldWoodenFloor02,
    DarkPaneledWood,
    // Worn on the Archive's Bookcases, desks, seats and book fill, which come with its Props (no Zone wears them).
    #[cfg_attr(not(test), allow(dead_code))]
    WoodTableWorn,
    MedievalBlocks05,
    MonasteryStoneFloor,
    WornPlasterWall,
    #[cfg_attr(not(test), allow(dead_code))]
    BrownLeather,
    #[cfg_attr(not(test), allow(dead_code))]
    BookPattern,
    Paper006,
    // The Refinery's, all Poly Haven: blast-wall concrete, oily and burnt ground, grating, tread plate and steel sheet.
    RebarReinforcedConcrete,
    TarredGravel,
    BurnedGround01,
    MetalGrateRusty,
    MetalPlate,
    RustyMetal04,
    ContainerSide,
    CorrugatedIron03,
    /// A Material Set of a Player's own textures, by its number in `custom_assets::set`.
    Custom(u8),
}

impl Material {
    pub const ALL: [Material; 92] = [
        Material::DarkWoodenPlanks,
        Material::DamagedPlaster,
        Material::FloorTiles06,
        Material::WornMossyPlasterwall,
        Material::DiagonalParquet,
        Material::PeelingPaintedWall,
        Material::WornBrickFloor,
        Material::BrickWall001,
        Material::ConcreteFloor02,
        Material::RustyCorrugatedIron,
        Material::MossyCobblestone,
        Material::PlasteredStoneWall,
        Material::WeatheredPlanks,
        Material::RockWall08,
        Material::FabricPattern07,
        Material::BrokenWall,
        Material::RustyMetal02,
        Material::BarkBrown02,
        Material::Hessian230,
        Material::AsphaltFloor,
        Material::ConcreteSlabWall02,
        Material::ConcreteWall006,
        Material::PaintedConcrete,
        Material::ConcreteWall007,
        Material::DamagedConcreteFloor03,
        Material::RibbedConcreteWall,
        Material::SmoothConcreteFloor,
        Material::ConcreteLayers02,
        Material::BrushedConcrete04,
        Material::ConcreteWall008,
        Material::OldMosaicFloor,
        Material::BlueMetalPlate,
        Material::MetalPlate02,
        Material::GreenMetalRust,
        Material::GranularConcrete,
        Material::RockEmbeddedConcreteWall,
        Material::HangarConcreteFloor,
        Material::ConcreteTileFacade,
        Material::WornConcreteFloor,
        Material::ConcreteBlockWall02,
        Material::ConcreteMoss,
        Material::CrackedConcrete,
        Material::WhiteSandstoneBricks03,
        Material::WhitePlasterRough01,
        Material::MuddyTracks,
        Material::LeafyGrass,
        Material::RockWall05,
        Material::GrassGround,
        Material::SlateFloor02,
        Material::WhiteStucco,
        Material::YellowStoneWall,
        Material::TerracottaFloorTiles,
        Material::CoastSand04,
        Material::SandyGravel02,
        Material::CobblestoneFloor02,
        Material::DarkRock,
        Material::GravelGround01,
        Material::GrayRocks,
        Material::BlackPaintedPlanks,
        Material::CheckeredPavementTiles,
        Material::DarkBrickWall,
        Material::CastleBrick02Red,
        Material::CobblestoneFloor06,
        Material::BeigeWall001,
        Material::OldLinoleumFlooring01,
        Material::DirtyTiles,
        Material::LongWhiteTiles,
        Material::DecrepitWallpaper,
        Material::WornTileFloor,
        Material::PaintedMetalShutter,
        Material::PaintedPlaster003,
        Material::Tiles133D,
        Material::Tiles132D,
        Material::Tiles053,
        Material::HerringboneParquet,
        Material::OldWoodenFloor02,
        Material::DarkPaneledWood,
        Material::WoodTableWorn,
        Material::MedievalBlocks05,
        Material::MonasteryStoneFloor,
        Material::WornPlasterWall,
        Material::BrownLeather,
        Material::BookPattern,
        Material::Paper006,
        Material::RebarReinforcedConcrete,
        Material::TarredGravel,
        Material::BurnedGround01,
        Material::MetalGrateRusty,
        Material::MetalPlate,
        Material::RustyMetal04,
        Material::ContainerSide,
        Material::CorrugatedIron03,
    ];

    /// The material whose directory under `assets/materials/` is `name`, as a Map File names it.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|material| material.def().0 == name)
    }

    /// Its directory under `assets/materials/`, and the real-world size of one repeat in metres,
    /// as its source gives it.
    pub fn def(self) -> (&'static str, f32) {
        match self {
            Material::DarkWoodenPlanks => ("dark_wooden_planks", 2.0),
            Material::DamagedPlaster => ("damaged_plaster", 1.85),
            Material::FloorTiles06 => ("floor_tiles_06", 3.0),
            Material::WornMossyPlasterwall => ("worn_mossy_plasterwall", 1.8),
            Material::DiagonalParquet => ("diagonal_parquet", 2.36),
            Material::PeelingPaintedWall => ("peeling_painted_wall", 1.8),
            Material::WornBrickFloor => ("worn_brick_floor", 2.0),
            Material::BrickWall001 => ("brick_wall_001", 3.0),
            Material::ConcreteFloor02 => ("concrete_floor_02", 2.0),
            Material::RustyCorrugatedIron => ("rusty_corrugated_iron", 2.0),
            Material::MossyCobblestone => ("mossy_cobblestone", 2.0),
            Material::PlasteredStoneWall => ("plastered_stone_wall", 2.5),
            Material::WeatheredPlanks => ("weathered_planks", 2.0),
            Material::RockWall08 => ("rock_wall_08", 1.8),
            Material::FabricPattern07 => ("fabric_pattern_07", 0.4),
            Material::BrokenWall => ("broken_wall", 3.0),
            Material::RustyMetal02 => ("rusty_metal_02", 1.0),
            Material::BarkBrown02 => ("bark_brown_02", 1.0),
            Material::AsphaltFloor => ("asphalt_floor", 2.35),
            Material::ConcreteSlabWall02 => ("concrete_slab_wall_02", 2.1),
            Material::ConcreteWall006 => ("concrete_wall_006", 2.0),
            Material::PaintedConcrete => ("painted_concrete", 2.0),
            Material::ConcreteWall007 => ("concrete_wall_007", 2.16),
            Material::DamagedConcreteFloor03 => ("damaged_concrete_floor_03", 2.0),
            Material::RibbedConcreteWall => ("ribbed_concrete_wall", 2.0),
            Material::SmoothConcreteFloor => ("smooth_concrete_floor", 2.0),
            Material::ConcreteLayers02 => ("concrete_layers_02", 2.0),
            Material::BrushedConcrete04 => ("brushed_concrete_04", 2.0),
            Material::ConcreteWall008 => ("concrete_wall_008", 2.71),
            Material::OldMosaicFloor => ("old_mosaic_floor", 2.0),
            Material::BlueMetalPlate => ("blue_metal_plate", 2.5),
            Material::MetalPlate02 => ("metal_plate_02", 2.0),
            Material::GreenMetalRust => ("green_metal_rust", 1.0),
            Material::GranularConcrete => ("granular_concrete", 2.4),
            Material::RockEmbeddedConcreteWall => ("rock_embedded_concrete_wall", 1.76),
            Material::HangarConcreteFloor => ("hangar_concrete_floor", 2.0),
            Material::ConcreteTileFacade => ("concrete_tile_facade", 2.09),
            Material::WornConcreteFloor => ("worn_concrete_floor", 2.0),
            Material::ConcreteBlockWall02 => ("concrete_block_wall_02", 2.005),
            Material::ConcreteMoss => ("concrete_moss", 3.0),
            Material::CrackedConcrete => ("cracked_concrete", 2.0),
            Material::WhiteSandstoneBricks03 => ("white_sandstone_bricks_03", 2.0),
            Material::WhitePlasterRough01 => ("white_plaster_rough_01", 2.0),
            Material::MuddyTracks => ("muddy_tracks", 2.25),
            Material::LeafyGrass => ("leafy_grass", 2.0),
            Material::RockWall05 => ("rock_wall_05", 2.26),
            Material::GrassGround => ("grass_ground", 2.51),
            Material::SlateFloor02 => ("slate_floor_02", 2.0),
            Material::WhiteStucco => ("white_stucco", 1.998),
            Material::YellowStoneWall => ("yellow_stone_wall", 2.0),
            Material::TerracottaFloorTiles => ("terracotta_floor_tiles", 2.08),
            Material::CoastSand04 => ("coast_sand_04", 3.94),
            Material::SandyGravel02 => ("sandy_gravel_02", 2.53),
            Material::CobblestoneFloor02 => ("cobblestone_floor_02", 2.0),
            Material::DarkRock => ("dark_rock", 2.42),
            Material::GravelGround01 => ("gravel_ground_01", 3.0),
            Material::GrayRocks => ("gray_rocks", 1.8),
            Material::BlackPaintedPlanks => ("black_painted_planks", 1.6),
            Material::CheckeredPavementTiles => ("checkered_pavement_tiles", 2.0),
            Material::DarkBrickWall => ("dark_brick_wall", 1.05),
            Material::CastleBrick02Red => ("castle_brick_02_red", 1.5),
            Material::CobblestoneFloor06 => ("cobblestone_floor_06", 2.0),
            Material::BeigeWall001 => ("beige_wall_001", 3.0),
            Material::Hessian230 => ("hessian_230", 0.2688),
            Material::OldLinoleumFlooring01 => ("old_linoleum_flooring_01", 1.99),
            Material::DirtyTiles => ("dirty_tiles", 2.26),
            Material::LongWhiteTiles => ("long_white_tiles", 1.27),
            Material::DecrepitWallpaper => ("decrepit_wallpaper", 2.5),
            Material::WornTileFloor => ("worn_tile_floor", 2.0),
            Material::PaintedMetalShutter => ("painted_metal_shutter", 2.0),
            Material::PaintedPlaster003 => ("paintedplaster003", 2.0),
            Material::Tiles133D => ("tiles133d", 1.8),
            Material::Tiles132D => ("tiles132d", 1.8),
            Material::Tiles053 => ("tiles053", 1.6),
            Material::HerringboneParquet => ("herringbone_parquet", 3.4),
            Material::OldWoodenFloor02 => ("old_wooden_floor_02", 2.03),
            Material::DarkPaneledWood => ("dark_paneled_wood", 1.4),
            Material::WoodTableWorn => ("wood_table_worn", 0.55),
            Material::MedievalBlocks05 => ("medieval_blocks_05", 2.0),
            Material::MonasteryStoneFloor => ("monastery_stone_floor", 1.8),
            Material::WornPlasterWall => ("worn_plaster_wall", 1.8),
            Material::BrownLeather => ("brown_leather", 0.4),
            Material::BookPattern => ("book_pattern", 0.3),
            Material::Paper006 => ("paper006", 0.3),
            Material::RebarReinforcedConcrete => ("rebar_reinforced_concrete", 2.0),
            Material::TarredGravel => ("tarred_gravel", 2.2),
            Material::BurnedGround01 => ("burned_ground_01", 1.0),
            Material::MetalGrateRusty => ("metal_grate_rusty", 0.5),
            Material::MetalPlate => ("metal_plate", 0.5),
            Material::RustyMetal04 => ("rusty_metal_04", 2.0),
            Material::ContainerSide => ("container_side", 1.94),
            Material::CorrugatedIron03 => ("corrugated_iron_03", 2.0),
            // Named as a Zone names it, so it round-trips through a Map File.
            Material::Custom(n) => (crate::maps::custom_assets::set(n).name, CUSTOM_TILE),
        }
    }

    /// What the albedo is multiplied by: white, but for the sets that read pale under the lamps.
    pub fn tint(self) -> Color {
        match self {
            Material::RustyMetal02 | Material::BrokenWall => Color::srgb(0.62, 0.62, 0.62),
            // White tile gone grey-green with damp.
            Material::LongWhiteTiles => Color::srgb(0.7, 0.82, 0.72),
            // The Quarantine Leaves' cream-green paint.
            Material::PaintedMetalShutter => Color::srgb(0.66, 0.72, 0.6),
            // Burlap is a muddy khaki once it's a sandbag.
            Material::Hessian230 => Color::srgb(0.62, 0.58, 0.46),
            _ => Color::WHITE,
        }
    }

    pub fn tile(self) -> f32 {
        self.def().1
    }

    /// What it sounds like underfoot, if it's a floor: the family whose footstep slot plays on it.
    pub fn family(self) -> FloorFamily {
        use self::Material::*;
        match self {
            DarkWoodenPlanks | WeatheredPlanks | DiagonalParquet | BlackPaintedPlanks | BarkBrown02 | HerringboneParquet | OldWoodenFloor02
            | DarkPaneledWood | WoodTableWorn => FloorFamily::Wood,
            FloorTiles06 | TerracottaFloorTiles | CheckeredPavementTiles | OldMosaicFloor | SlateFloor02 | ConcreteTileFacade
            | OldLinoleumFlooring01 | DirtyTiles | LongWhiteTiles | WornTileFloor | Tiles133D | Tiles132D | Tiles053 | MonasteryStoneFloor => {
                FloorFamily::Tile
            }
            WornBrickFloor | BrickWall001 | DarkBrickWall | CastleBrick02Red | WhiteSandstoneBricks03 | ConcreteBlockWall02 | MedievalBlocks05 => {
                FloorFamily::Brick
            }
            RustyCorrugatedIron | RustyMetal02 | BlueMetalPlate | MetalPlate02 | GreenMetalRust | PaintedMetalShutter | MetalGrateRusty | MetalPlate
            | RustyMetal04 | ContainerSide | CorrugatedIron03 => FloorFamily::Metal,
            MossyCobblestone | CobblestoneFloor02 | CobblestoneFloor06 | RockWall08 | RockWall05 | DarkRock => FloorFamily::Cobble,
            MuddyTracks | LeafyGrass | GrassGround | CoastSand04 | SandyGravel02 | GravelGround01 | GrayRocks | TarredGravel | BurnedGround01 => FloorFamily::Dirt,
            DamagedPlaster | WornMossyPlasterwall | PeelingPaintedWall | PlasteredStoneWall | ConcreteFloor02 | FabricPattern07
            | BrokenWall | AsphaltFloor | ConcreteSlabWall02 | ConcreteWall006 | PaintedConcrete | ConcreteWall007
            | DamagedConcreteFloor03 | RibbedConcreteWall | SmoothConcreteFloor | ConcreteLayers02 | BrushedConcrete04
            | ConcreteWall008 | GranularConcrete | RockEmbeddedConcreteWall | HangarConcreteFloor | WornConcreteFloor
            | ConcreteMoss | CrackedConcrete | WhitePlasterRough01 | WhiteStucco | YellowStoneWall | BeigeWall001 | Hessian230 | PaintedPlaster003
            | DecrepitWallpaper | WornPlasterWall | BrownLeather | BookPattern | Paper006 | RebarReinforcedConcrete => {
                FloorFamily::Concrete
            }
            // Nothing says what a Player's textures sound like underfoot.
            Custom(_) => FloorFamily::Concrete,
        }
    }

    /// Its three files, as asset paths. A custom set may lack a normal or an ORM map: its `parts`
    /// say which, and here each missing one is its colour map again.
    pub fn files(self) -> [String; 3] {
        match self {
            Material::Custom(n) => {
                let set = crate::maps::custom_assets::set(n);
                [set.color.clone(), set.normal.unwrap_or_else(|| set.color.clone()), set.orm.unwrap_or(set.color)]
            }
            _ => {
                let dir = self.def().0;
                ["color", "normal", "orm"].map(|map| format!("materials/{dir}/{map}.ktx2"))
            }
        }
    }

    /// Its colour, normal and ORM files: a shipped set has all three, a custom one at least the
    /// colour.
    pub fn parts(self) -> [Option<String>; 3] {
        match self {
            Material::Custom(n) => {
                let set = crate::maps::custom_assets::set(n);
                [Some(set.color), set.normal, set.orm]
            }
            _ => self.files().map(Some),
        }
    }
}

/// How many metres one repeat of a Player's own texture covers.
const CUSTOM_TILE: f32 = 2.0;

/// The shape a textured piece is drawn as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Cuboid,
    /// Upright, its diameter its size's x (and z). For the Props' drums.
    Cylinder,
    /// Its mesh is already baked with UVs (a Door, a Plank), so only its material is swapped in.
    Baked,
}

/// A Map piece that wears `material` once it has loaded. Its `Transform`'s scale is its size
/// until then.
#[derive(Component, Debug, Clone, Copy)]
pub struct Textured {
    pub material: Material,
    pub shape: Shape,
}

/// A `Textured` piece whose material is multiplied by a paint colour once it has loaded (the Perk
/// Machines' paint on one shared metal).
#[derive(Component, Debug, Clone, Copy)]
pub struct Tint(pub Color);

/// A tinted piece that is metal, not paint (a brass plate, a polished rail): its `Tint` keeps the
/// set's roughness map scaled by `roughness` and is `metallic` instead of 0.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Polish {
    pub metallic: f32,
    pub roughness: f32,
}

/// A piece of decoration (a Door's frame, a Barrier's jambs) that is hidden until `Material` has
/// loaded, so with the files missing the Map keeps its plain look.
#[derive(Component, Debug, Clone, Copy)]
pub struct Veneer(pub Material);

/// A `Veneer` that has been shown.
#[derive(Component)]
struct Revealed;

/// A `Textured` piece whose material has been settled: it wears it, or stays in the palette for
/// good because a file is missing or failed.
#[derive(Component)]
struct Dressed;

/// How far one of a material's files has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Load {
    Loading,
    Loaded,
    Failed,
}

/// What a piece wears.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dress {
    /// Its palette colour, for good.
    Palette,
    /// Its palette colour, for now: the files are still loading.
    Wait,
    /// Its material.
    Textured,
}

/// What a piece wears, given whether all its material's files are on disk and how far each has
/// loaded. Only when every one has loaded does it leave the palette.
pub fn dress(files_present: bool, loads: &[Load]) -> Dress {
    if !files_present || loads.contains(&Load::Failed) {
        Dress::Palette
    } else if loads.iter().all(|&load| load == Load::Loaded) {
        Dress::Textured
    } else {
        Dress::Wait
    }
}

/// The world-space box UV of a point on a face whose outward normal is `normal`, in repeats of
/// `tile` metres. Each face projects onto its own plane, the right way round as seen from outside,
/// with v running down walls.
pub fn box_uv(world: Vec3, normal: Vec3, tile: f32) -> Vec2 {
    let a = normal.abs();
    let uv = if a.y >= a.x && a.y >= a.z {
        Vec2::new(world.x, world.z * normal.y.signum())
    } else if a.x >= a.z {
        Vec2::new(-world.z * normal.x.signum(), -world.y)
    } else {
        Vec2::new(world.x * normal.z.signum(), -world.y)
    };
    uv / tile
}

fn attribute(mesh: &Mesh, id: bevy::mesh::MeshVertexAttribute) -> &Vec<[f32; 3]> {
    match mesh.attribute(id) {
        Some(VertexAttributeValues::Float32x3(values)) => values,
        _ => unreachable!("built meshes carry positions and normals"),
    }
}

/// A box `size` across, set `rotation` and centred on `at` (its transform, with a scale of one),
/// whose UVs tile a material of `tile` metres in world space.
pub fn box_uv_mesh(size: Vec3, at: Vec3, rotation: Quat, tile: f32) -> Mesh {
    let mut mesh = Cuboid::from_size(size).mesh().build();
    let uvs: Vec<[f32; 2]> = attribute(&mesh, Mesh::ATTRIBUTE_POSITION)
        .iter()
        .zip(attribute(&mesh, Mesh::ATTRIBUTE_NORMAL))
        .map(|(&p, &n)| box_uv(at + rotation * Vec3::from(p), rotation * Vec3::from(n), tile).to_array())
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.with_generated_tangents().expect("a cuboid has everything tangents need")
}

/// An upright drum `size` across (its diameter `size.x`), set `rotation` and centred on `at`, whose
/// UVs tile a material of `tile` metres: round its side by arc length, across its ends in world
/// space.
pub fn cylinder_uv_mesh(size: Vec3, at: Vec3, rotation: Quat, tile: f32) -> Mesh {
    let mut mesh = Cylinder::new(0.5, 1.0).mesh().build();
    let positions: Vec<[f32; 3]> = attribute(&mesh, Mesh::ATTRIBUTE_POSITION).iter().map(|&p| (Vec3::from(p) * size).to_array()).collect();
    let around = match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
        Some(VertexAttributeValues::Float32x2(uvs)) => uvs.clone(),
        _ => unreachable!("a cylinder carries UVs"),
    };
    let circumference = std::f32::consts::PI * size.x;
    let uvs: Vec<[f32; 2]> = positions
        .iter()
        .zip(attribute(&mesh, Mesh::ATTRIBUTE_NORMAL))
        .zip(&around)
        .map(|((&p, &n), uv)| {
            let world = at + rotation * Vec3::from(p);
            let normal = rotation * Vec3::from(n);
            if n[1].abs() > 0.5 {
                box_uv(world, normal, tile).to_array()
            } else {
                [uv[0] * circumference / tile, -world.y / tile]
            }
        })
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.with_generated_tangents().expect("a cylinder has everything tangents need")
}

/// What's known of each material asked for so far.
enum Entry {
    /// A file isn't on disk.
    Missing,
    Loading { material: Handle<StandardMaterial>, images: Vec<Handle<Image>> },
}

#[derive(Resource, Default)]
struct Library(HashMap<Material, Entry>);

pub struct TexturesPlugin;

impl Plugin for TexturesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Library>()
            .init_resource::<super::decals::DecalLibrary>()
            .add_systems(Update, ((request, put_on, reveal).chain(), (super::decals::request_decals, super::decals::place_decals).chain(), (super::fitting::request_models, super::fitting::put_on_models).chain(), super::garnish::put_on_garnish, super::garnish::flicker_flames));
    }
}

/// Starts loading each material a new piece asks for, if all its files are on disk.
fn request(
    mut library: ResMut<Library>,
    asset_server: Res<AssetServer>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    pieces: Query<(Option<&Textured>, Option<&Veneer>), Or<(Added<Textured>, Added<Veneer>)>>,
) {
    for material in pieces.iter().filter_map(|(textured, veneer)| textured.map(|t| t.material).or(veneer.map(|v| v.0))) {
        library.0.entry(material).or_insert_with(|| {
            let tint = material.tint();
            let files = material.parts();
            if !files.iter().flatten().all(|file| on_disk(file)) {
                debug!("{material:?}: files missing, staying in the palette");
                return Entry::Missing;
            }
            // Only the colour map is sRGB; a normal or ORM map is data (a KTX2 says so itself, a PNG doesn't).
            let load = |slot: usize, srgb: bool| files[slot].clone().map(|file| load_tiling(&asset_server, file, srgb));
            let (color, normal, orm) = (load(0, true), load(1, false), load(2, false));
            // A set with no ORM map is plain rough non-metal; with one, its green and blue are the
            // roughness and metal, as they are.
            let (roughness, metallic) = if orm.is_some() { (1.0, 1.0) } else { (0.9, 0.0) };
            let material = materials.add(StandardMaterial {
                base_color: tint,
                base_color_texture: color.clone(),
                normal_map_texture: normal.clone(),
                metallic_roughness_texture: orm.clone(),
                occlusion_texture: orm.clone(),
                perceptual_roughness: roughness,
                metallic,
                ..default()
            });
            Entry::Loading { material, images: [color, normal, orm].into_iter().flatten().collect() }
        });
    }
}

/// Whether the asset at `path` (under `assets/`) is on disk.
pub(crate) fn on_disk(path: &str) -> bool {
    // A Player's own asset is on disk if a loaded Map holds it.
    if path.starts_with("map://") {
        return crate::maps::custom_assets::is_registered(path);
    }
    FileAssetReader::get_base_path().join("assets").join(path).is_file()
}

/// An image that repeats across the piece, sharp at a glancing angle.
fn load_tiling(asset_server: &AssetServer, path: String, srgb: bool) -> Handle<Image> {
    asset_server
        .load_builder()
        .with_settings(move |settings: &mut ImageLoaderSettings| {
            settings.is_srgb = srgb;
            settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                anisotropy_clamp: 8,
                ..ImageSamplerDescriptor::linear()
            });
        })
        .load(path)
}

pub(crate) fn load_of(asset_server: &AssetServer, image: &Handle<Image>) -> Load {
    match asset_server.load_state(image) {
        LoadState::Failed(_) => Load::Failed,
        LoadState::Loaded if asset_server.is_loaded_with_dependencies(image) => Load::Loaded,
        _ => Load::Loading,
    }
}

/// Puts each waiting piece in its material once every file has loaded, baking it its own mesh at
/// its full size; or leaves it in the palette for good if a file is missing or failed.
fn put_on(
    mut commands: Commands,
    library: Res<Library>,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut tinted: Local<HashMap<(Material, [u8; 4], [u8; 2]), Handle<StandardMaterial>>>,
    mut pieces: Query<(Entity, &Textured, Option<&Tint>, Option<&Polish>, &mut Transform, &mut Mesh3d, &mut MeshMaterial3d<StandardMaterial>), Without<Dressed>>,
) {
    for (entity, textured, tint, polish, mut transform, mut mesh, mut paint) in &mut pieces {
        let Some(entry) = library.0.get(&textured.material) else { continue };
        let choice = match entry {
            Entry::Missing => dress(false, &[]),
            Entry::Loading { images, .. } => dress(true, &images.iter().map(|image| load_of(&asset_server, image)).collect::<Vec<_>>()),
        };
        match (choice, entry) {
            (Dress::Wait, _) => continue,
            (Dress::Textured, Entry::Loading { material, .. }) => {
                let tile = textured.material.tile();
                let (size, at, rotation) = (transform.scale, transform.translation, transform.rotation);
                match textured.shape {
                    Shape::Cuboid => mesh.0 = meshes.add(box_uv_mesh(size, at, rotation, tile)),
                    Shape::Cylinder => mesh.0 = meshes.add(cylinder_uv_mesh(size, at, rotation, tile)),
                    Shape::Baked => {}
                }
                paint.0 = match tint {
                    None => material.clone(),
                    Some(Tint(colour)) => tinted
                        .entry((textured.material, colour.to_srgba().to_u8_array(), polish.map_or([0, 0], |p| [(p.metallic * 255.0) as u8, (p.roughness * 255.0) as u8])))
                        .or_insert_with(|| {
                            let mut dyed = materials.get(material).cloned().unwrap_or_default();
                            dyed.base_color = *colour;
                            // Paint isn't metal: a painted piece keeps the set's roughness and shows its colour,
                            // unless it is polished metal.
                            match polish {
                                None => dyed.metallic = 0.0,
                                Some(polish) => {
                                    dyed.metallic = polish.metallic;
                                    dyed.perceptual_roughness = polish.roughness;
                                }
                            }
                            materials.add(dyed)
                        })
                        .clone(),
                };
                if textured.shape != Shape::Baked {
                    transform.scale = Vec3::ONE;
                }
            }
            _ => {}
        }
        commands.entity(entity).try_insert(Dressed);
    }
}

/// Shows each `Veneer` once its material has loaded.
fn reveal(
    mut commands: Commands,
    library: Res<Library>,
    asset_server: Res<AssetServer>,
    mut pieces: Query<(Entity, &Veneer, &mut Visibility), Without<Revealed>>,
) {
    for (entity, veneer, mut visibility) in &mut pieces {
        let Some(Entry::Loading { images, .. }) = library.0.get(&veneer.0) else { continue };
        if dress(true, &images.iter().map(|image| load_of(&asset_server, image)).collect::<Vec<_>>()) == Dress::Textured {
            *visibility = Visibility::Inherited;
            commands.entity(entity).try_insert(Revealed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uvs(mesh: &Mesh) -> Vec<Vec2> {
        match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
            Some(VertexAttributeValues::Float32x2(uvs)) => uvs.iter().map(|&uv| Vec2::from(uv)).collect(),
            _ => panic!("no UVs"),
        }
    }

    /// The UVs of the vertices on the face of `mesh` looking along `normal`.
    fn face(mesh: &Mesh, normal: Vec3) -> Vec<Vec2> {
        attribute(mesh, Mesh::ATTRIBUTE_NORMAL)
            .iter()
            .zip(uvs(mesh))
            .filter(|(n, _)| Vec3::from(**n).dot(normal) > 0.99)
            .map(|(_, uv)| uv)
            .collect()
    }

    fn span(uvs: &[Vec2]) -> Vec2 {
        let (lo, hi) = uvs.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), &uv| (lo.min(uv), hi.max(uv)));
        hi - lo
    }

    #[test]
    fn a_face_repeats_once_per_tile_of_its_size() {
        // A wall 4 m long, 3 m tall and 0.2 m thick, in a 2 m material.
        let mesh = box_uv_mesh(Vec3::new(4.0, 3.0, 0.2), Vec3::new(10.0, 1.5, -6.0), Quat::IDENTITY, 2.0);
        assert!(span(&face(&mesh, Vec3::Z)).abs_diff_eq(Vec2::new(2.0, 1.5), 1e-5));
        assert!(span(&face(&mesh, Vec3::NEG_Z)).abs_diff_eq(Vec2::new(2.0, 1.5), 1e-5));
        assert!(span(&face(&mesh, Vec3::Y)).abs_diff_eq(Vec2::new(2.0, 0.1), 1e-5));
        assert!(span(&face(&mesh, Vec3::X)).abs_diff_eq(Vec2::new(0.1, 1.5), 1e-5));
        // Half the tile, twice the repeats.
        let finer = box_uv_mesh(Vec3::new(4.0, 3.0, 0.2), Vec3::ZERO, Quat::IDENTITY, 1.0);
        assert!(span(&face(&finer, Vec3::Z)).abs_diff_eq(Vec2::new(4.0, 3.0), 1e-5));
    }

    #[test]
    fn neighbouring_pieces_meet_without_a_seam() {
        // Two pieces of one wall either side of x = 2: where they meet, their UVs agree.
        let left = box_uv_mesh(Vec3::new(4.0, 3.0, 0.2), Vec3::new(0.0, 1.5, 0.0), Quat::IDENTITY, 1.85);
        let right = box_uv_mesh(Vec3::new(2.0, 3.0, 0.2), Vec3::new(3.0, 1.5, 0.0), Quat::IDENTITY, 1.85);
        let edge = |mesh: &Mesh, x: f32| -> Vec<Vec2> {
            let mut at: Vec<_> = attribute(mesh, Mesh::ATTRIBUTE_POSITION)
                .iter()
                .zip(attribute(mesh, Mesh::ATTRIBUTE_NORMAL))
                .zip(uvs(mesh))
                .filter(|((p, n), _)| n[2] > 0.99 && (p[0] - x).abs() < 1e-5)
                .map(|(_, uv)| uv)
                .collect();
            at.sort_by(|a, b| a.y.total_cmp(&b.y));
            at
        };
        let (a, b) = (edge(&left, 2.0), edge(&right, -1.0));
        assert_eq!(a.len(), 2);
        for (a, b) in a.iter().zip(&b) {
            assert!(a.abs_diff_eq(*b, 1e-5), "{a} != {b}");
        }
    }

    #[test]
    fn a_face_is_not_mirrored_seen_from_outside() {
        // u grows to the viewer's right on every wall face.
        for normal in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
            let right = normal.cross(Vec3::Y).normalize() * -1.0;
            let du = box_uv(right, normal, 1.0).x - box_uv(Vec3::ZERO, normal, 1.0).x;
            assert!((du - 1.0).abs() < 1e-5, "{normal}: {du}");
        }
    }

    #[test]
    fn a_turned_piece_tiles_on_its_own_faces() {
        // A ramp's slab, turned 30 degrees about x: its top still repeats once per tile of its length.
        let mesh = box_uv_mesh(Vec3::new(2.0, 0.3, 4.0), Vec3::new(0.0, 1.0, 0.0), Quat::from_rotation_x(0.5), 2.0);
        let top = face(&mesh, Vec3::Y);
        assert_eq!(top.len(), 4);
        assert!((span(&top).x - 1.0).abs() < 1e-5);
        assert!(mesh.attribute(Mesh::ATTRIBUTE_TANGENT).is_some());
    }

    #[test]
    fn a_drum_wraps_its_side_by_arc_length() {
        let mesh = cylinder_uv_mesh(Vec3::new(0.6, 0.9, 0.6), Vec3::new(5.0, 0.45, 5.0), Quat::IDENTITY, 1.0);
        let side: Vec<Vec2> = attribute(&mesh, Mesh::ATTRIBUTE_NORMAL)
            .iter()
            .zip(uvs(&mesh))
            .filter(|(n, _)| n[1].abs() < 0.5)
            .map(|(_, uv)| uv)
            .collect();
        let around = span(&side);
        assert!((around.x - std::f32::consts::PI * 0.6).abs() < 1e-4, "{around}");
        assert!((around.y - 0.9).abs() < 1e-5);
        // Its ends are planar, 0.6 m across.
        assert!(span(&face(&mesh, Vec3::Y)).abs_diff_eq(Vec2::splat(0.6), 1e-3));
        assert!(mesh.attribute(Mesh::ATTRIBUTE_TANGENT).is_some());
    }

    #[test]
    fn a_piece_leaves_the_palette_only_once_every_file_has_loaded() {
        use Load::*;
        assert_eq!(dress(false, &[]), Dress::Palette);
        assert_eq!(dress(true, &[Loaded, Loading, Loaded]), Dress::Wait);
        assert_eq!(dress(true, &[Loaded, Failed, Loading]), Dress::Palette);
        assert_eq!(dress(true, &[Loaded, Loaded, Loaded]), Dress::Textured);
    }

    #[test]
    fn every_material_names_three_files_and_a_real_tile() {
        for material in Material::ALL {
            assert!(material.tile() > 0.2 && material.tile() < 10.0, "{material:?}");
            assert!(material.files().iter().all(|f| f.starts_with("materials/") && f.ends_with(".ktx2")));
        }
    }

    /// Every Zone of the Archive wears a Material Set, with no outside (it is all indoors).
    #[test]
    fn every_archive_zone_has_a_material_set() {
        use crate::maps::map::{MapId, materials};
        let archive = MapId::Archive.layout();
        assert_eq!(archive.zones.len(), 14);
        assert!(archive.outside.is_none());
        for &zone in archive.ids() {
            assert!(materials(crate::maps::map::MapId::Archive, Some(zone)).is_some(), "{} has no Material Set", crate::maps::map::MapId::Archive.layout().zone_name(zone));
        }
    }

    /// Two Zones that are joined (by a Door, a Range's gate or the fixed archway) differ in the family of their floor or their wall.
    #[test]
    fn archive_joined_neighbours_differ_in_floor_or_wall_family() {
        use crate::enemies::nav::Gate;
        use crate::maps::map::{MapId, materials};
        let archive = MapId::Archive.layout();
        let mut joins: Vec<_> = archive
            .nav_edges
            .iter()
            .filter_map(|&(.., gate)| match gate {
                Gate::Door(a, b) => Some((a, b)),
                _ => None,
            })
            .collect();
        joins.extend(archive.fixed_joins.iter().copied());
        joins.extend(archive.shifting.iter().filter_map(|piece| piece.door));
        assert!(joins.len() >= 14, "only {} joins", joins.len());
        for (a, b) in joins {
            let (ma, mb) = (materials(crate::maps::map::MapId::Archive, Some(a)).unwrap(), materials(crate::maps::map::MapId::Archive, Some(b)).unwrap());
            assert!(
                ma.floor.family() != mb.floor.family() || ma.wall.family() != mb.wall.family(),
                "{} and {} share floor and wall families",
                crate::maps::map::MapId::Archive.layout().zone_name(a),
                crate::maps::map::MapId::Archive.layout().zone_name(b)
            );
        }
    }

    /// The Archive's ten new sets are real files on disk, in the families and tile sizes the look plan gives them.
    #[test]
    fn archive_material_sets_are_on_disk_with_their_families() {
        use crate::audio::cues::FloorFamily::*;
        let sets = [
            (Material::HerringboneParquet, Wood, 3.4),
            (Material::OldWoodenFloor02, Wood, 2.03),
            (Material::DarkPaneledWood, Wood, 1.4),
            (Material::WoodTableWorn, Wood, 0.55),
            (Material::MedievalBlocks05, Brick, 2.0),
            (Material::MonasteryStoneFloor, Tile, 1.8),
            (Material::WornPlasterWall, Concrete, 1.8),
            (Material::BrownLeather, Concrete, 0.4),
            (Material::BookPattern, Concrete, 0.3),
            (Material::Paper006, Concrete, 0.3),
        ];
        for (material, family, tile) in sets {
            assert_eq!(material.family(), family, "{material:?}");
            assert!((material.tile() - tile).abs() < 1e-6, "{material:?}");
            for file in material.files() {
                assert!(on_disk(&file), "{file} is missing");
            }
        }
    }

    /// The Refinery's Doors, stairs' feet and fixed joins (and the one drop's Door), as pairs of Zones.
    fn refinery_joins() -> Vec<(crate::maps::zone::ZoneId, crate::maps::zone::ZoneId)> {
        use crate::enemies::nav::Gate;
        use crate::maps::map::MapId;
        let refinery = MapId::Refinery.layout();
        let mut joins: Vec<_> = refinery
            .nav_edges
            .iter()
            .filter_map(|&(.., gate)| match gate {
                Gate::Door(a, b) | Gate::DoorDrop(a, b) => Some((a, b)),
                _ => None,
            })
            .collect();
        joins.extend(refinery.fixed_joins.iter().copied());
        joins
    }

    /// Every Zone of the Refinery wears a Material Set, and the plan's edge has an outside (oily gravel under the blast wall's concrete).
    #[test]
    fn every_refinery_zone_has_a_material_set() {
        use crate::maps::map::{MapId, materials};
        let refinery = MapId::Refinery.layout();
        assert_eq!(refinery.zones.len(), 15);
        for &zone in refinery.ids() {
            assert!(materials(crate::maps::map::MapId::Refinery, Some(zone)).is_some(), "{} has no Material Set", crate::maps::map::MapId::Refinery.layout().zone_name(zone));
        }
        let outside = refinery.outside.expect("the Refinery has an outside");
        assert_eq!((outside.floor, outside.wall), (Material::TarredGravel, Material::RebarReinforcedConcrete));
    }

    /// Two Zones that are joined (by a Door, a stair's foot or the fixed join) differ in the material of their floor or their wall, and where either is on the
    /// ground (the yards and the sheds) in the family of their floor or their wall. The catwalks' joins are all steel, so there it is the material that differs.
    #[test]
    fn refinery_joined_neighbours_differ_in_floor_or_wall_material_and_in_family_on_the_ground() {
        use crate::maps::map::materials;
        let joins = refinery_joins();
        assert!(joins.len() >= 20, "only {} joins", joins.len());
        for (a, b) in joins {
            let (ma, mb) = (materials(crate::maps::map::MapId::Refinery, Some(a)).unwrap(), materials(crate::maps::map::MapId::Refinery, Some(b)).unwrap());
            assert!(ma.floor != mb.floor || ma.wall != mb.wall, "{} and {} share floor and wall", crate::maps::map::MapId::Refinery.layout().zone_name(a), crate::maps::map::MapId::Refinery.layout().zone_name(b));
            if crate::maps::map::MapId::Refinery.layout().floor(a) == 0.0 || crate::maps::map::MapId::Refinery.layout().floor(b) == 0.0 {
                assert!(
                    ma.floor.family() != mb.floor.family() || ma.wall.family() != mb.wall.family(),
                    "{} and {} share floor and wall families",
                    crate::maps::map::MapId::Refinery.layout().zone_name(a),
                    crate::maps::map::MapId::Refinery.layout().zone_name(b)
                );
            }
        }
    }

    /// The yards form a checkerboard: across every Door between two of them, one's floor is Concrete and the other's Dirt. The sheds differ in their walls
    /// instead, steel against the blast wall's concrete.
    #[test]
    fn refinery_yards_checkerboard_concrete_and_dirt() {
        use crate::audio::cues::FloorFamily::{Concrete, Dirt, Metal};
        use crate::maps::map::materials;
        let floor = |zone| materials(crate::maps::map::MapId::Refinery, Some(zone)).unwrap().floor.family();
        let yards = [zones::refinery::GATEHOUSE, zones::refinery::TANKER_DOCK, zones::refinery::TANK_FARM, zones::refinery::RACK_ROAD, zones::refinery::FLARE_YARD, zones::refinery::COLUMN_YARD, zones::refinery::SUBSTATION];
        for zone in yards {
            assert!(matches!(floor(zone), Concrete | Dirt), "{}", crate::maps::map::MapId::Refinery.layout().zone_name(zone));
        }
        let mut grid_doors = 0;
        for (a, b) in refinery_joins() {
            if yards.contains(&a) && yards.contains(&b) {
                grid_doors += 1;
                assert_ne!(floor(a), floor(b), "{} and {} are the same ground", crate::maps::map::MapId::Refinery.layout().zone_name(a), crate::maps::map::MapId::Refinery.layout().zone_name(b));
            }
        }
        assert!(grid_doors >= 6, "{grid_doors} yard-to-yard Doors");
        for shed in [zones::refinery::FITTING_SHOP, zones::refinery::COMPRESSOR_HOUSE, zones::refinery::CONTROL_HOUSE] {
            assert_eq!(materials(crate::maps::map::MapId::Refinery, Some(shed)).unwrap().wall.family(), Metal, "{}", crate::maps::map::MapId::Refinery.layout().zone_name(shed));
        }
    }

    /// The Refinery's eight new sets are real files on disk, in the families and tile sizes the look plan gives them.
    #[test]
    fn refinery_material_sets_are_on_disk_with_their_families() {
        use crate::audio::cues::FloorFamily::*;
        let sets = [
            (Material::RebarReinforcedConcrete, Concrete, 2.0),
            (Material::TarredGravel, Dirt, 2.2),
            (Material::BurnedGround01, Dirt, 1.0),
            (Material::MetalGrateRusty, Metal, 0.5),
            (Material::MetalPlate, Metal, 0.5),
            (Material::RustyMetal04, Metal, 2.0),
            (Material::ContainerSide, Metal, 1.94),
            (Material::CorrugatedIron03, Metal, 2.0),
        ];
        for (material, family, tile) in sets {
            assert_eq!(material.family(), family, "{material:?}");
            assert!((material.tile() - tile).abs() < 1e-6, "{material:?}");
            for file in material.files() {
                assert!(on_disk(&file), "{file} is missing");
            }
        }
    }
}
