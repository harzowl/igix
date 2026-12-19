//! Terrain file loading and scene assembly from parsed terrain inputs.

use igix_assets::{ResourceStore, SharedBytes};
use igix_core::{RawPosition, RenderPosition};
use igix_formats_terrain::{
    BitmapGrid, HeightGrid, TerrainControlTree, TerrainGeometry, TerrainLightmaps,
};
use igix_mission::MissionData;

use crate::error::WorldError;
use crate::material::TerrainPassStates;
use crate::texture::{Rgba8, SceneTexture, decode_terrain_atlas};

use super::source::{GeometryBlockData, TerrainSourceParts};
use super::{
    TERRAIN_LOD_GRID_SIZE, TerrainMeshGroup, TerrainScene, TerrainSource, control, discards,
    lightmaps, materials,
};

/// Terrain outputs and measured structural counters for world statistics.
pub(crate) struct TerrainLoad {
    /// Assembled terrain scene with the spawn-camera LOD cut.
    pub scene: TerrainScene,

    /// Owned terrain source retained for camera-relative LOD rebuilds.
    pub source: TerrainSource,

    /// Decoded 128x128 terrain atlas textures.
    pub textures: Vec<SceneTexture>,

    /// Decoded indexed lightmap textures in `.lmp` chunk order.
    pub lightmap_textures: Vec<SceneTexture>,

    /// Number of control cells including the null slot.
    pub control_cell_count: usize,

    /// Number of traversal leaf cells carrying geometry groups.
    pub leaf_count: usize,

    /// Number of distinct parsed `.cmd` geometry blocks.
    pub geometry_block_count: usize,

    /// Sum of triangle words across all distinct geometry blocks.
    pub triangle_count: usize,

    /// Sum of vertices across all distinct geometry blocks.
    pub vertex_count: usize,

    /// Sum of group-B reference vertices across all distinct geometry blocks.
    pub group_b_vertex_count: usize,

    /// Number of generated leaf/material mesh groups.
    pub mesh_group_count: usize,

    /// Sum of triangle counts across generated mesh groups.
    pub mesh_triangle_count: usize,
}

/// Owned loose terrain bytes for one mission level.
struct TerrainFiles {
    /// Level terrain directory used in logical error inputs.
    directory: String,

    /// `.ctr` control cell table bytes.
    ctr: SharedBytes,

    /// `.cmd` geometry block bytes.
    cmd: SharedBytes,

    /// `.bit` bitmap grid bytes.
    bit: SharedBytes,

    /// Optional `.hmp` height grid bytes.
    hmp: Option<SharedBytes>,

    /// `.lmp` indexed lightmap sequence bytes.
    lmp: SharedBytes,

    /// `.tex` terrain atlas bytes.
    tex: SharedBytes,
}

/// Parsed terrain tables borrowing the owned terrain file bytes.
struct ParsedTerrain<'a> {
    /// Parsed control tree.
    tree: TerrainControlTree<'a>,

    /// Decoded control-cell geometry blocks paired with the control tree.
    geometry: TerrainGeometry<'a>,

    /// Parsed bitmap grid table.
    bitmaps: BitmapGrid<'a>,

    /// Parsed optional height grid table.
    heights: Option<HeightGrid<'a>>,

    /// Parsed lightmap chunk table.
    lightmaps: TerrainLightmaps<'a>,

    /// Decoded terrain atlas textures.
    textures: Vec<SceneTexture>,
}

/// Intermediate scene pieces used to build the final load record.
struct AssembleOutput {
    /// Final terrain load result.
    load: TerrainLoad,
}

/// Loads and assembles all static terrain files for one mission level.
pub(crate) fn load_terrain(
    mission: &MissionData,
    store: &ResourceStore,
    level_path: &str,
    origin_raw: RawPosition,
    spawn_position: RenderPosition,
    palette: &[Rgba8],
) -> Result<TerrainLoad, WorldError> {
    let files = read_terrain_files(store, level_path)?;
    let Some(parsed) = parse_terrain(&files)? else {
        return Ok(empty_terrain());
    };

    if parsed.textures.is_empty() {
        let input = format!("{}/terrain.tex", files.directory);

        return Err(WorldError::terrain(
            &input,
            "terrain atlas has no texture blocks",
        ));
    }

    AssembleOutput::build(
        mission,
        &parsed,
        &files,
        palette,
        origin_raw,
        spawn_position,
    )
    .map(|output| output.load)
}

/// Returns an empty terrain scene for levels whose control table is unusable.
fn empty_terrain() -> TerrainLoad {
    TerrainLoad {
        scene: TerrainScene::empty(),
        source: TerrainSource::default(),
        textures: Vec::new(),
        lightmap_textures: Vec::new(),
        control_cell_count: 0,
        leaf_count: 0,
        geometry_block_count: 0,
        triangle_count: 0,
        vertex_count: 0,
        group_b_vertex_count: 0,
        mesh_group_count: 0,
        mesh_triangle_count: 0,
    }
}

/// Reads all required and optional loose terrain files from the resource store.
fn read_terrain_files(store: &ResourceStore, level_path: &str) -> Result<TerrainFiles, WorldError> {
    let directory = format!("{level_path}/terrain");

    Ok(TerrainFiles {
        ctr: read_member(store, &directory, "ctr")?,
        cmd: read_member(store, &directory, "cmd")?,
        bit: read_member(store, &directory, "bit")?,
        hmp: read_optional_member(store, &directory, "hmp")?,
        lmp: read_member(store, &directory, "lmp")?,
        tex: read_member(store, &directory, "tex")?,
        directory,
    })
}

/// Reads one required terrain file by directory and extension.
fn read_member(
    store: &ResourceStore,
    directory: &str,
    extension: &str,
) -> Result<SharedBytes, WorldError> {
    let path = format!("{directory}/terrain.{extension}");
    let bytes = store
        .read_loose(&path)
        .map_err(|error| WorldError::from_asset(&error))?;

    Ok(bytes)
}

/// Reads one optional terrain file, treating absence as an empty input.
fn read_optional_member(
    store: &ResourceStore,
    directory: &str,
    extension: &str,
) -> Result<Option<SharedBytes>, WorldError> {
    let path = format!("{directory}/terrain.{extension}");

    store
        .read_loose_optional(&path)
        .map_err(|error| WorldError::from_asset(&error))
}

/// Parses and cross-validates terrain files while their bytes stay alive.
fn parse_terrain(files: &TerrainFiles) -> Result<Option<ParsedTerrain<'_>>, WorldError> {
    let directory = &files.directory;
    let ctr_path = format!("{directory}/terrain.ctr");
    let cmd_path = format!("{directory}/terrain.cmd");
    let tree = match TerrainControlTree::parse(&files.ctr) {
        Ok(tree) => tree,
        Err(_) if is_legacy_44_byte_control_table(&files.ctr) => return Ok(None),
        Err(error) => return Err(WorldError::from_terrain(&ctr_path, &error)),
    };
    let geometry = TerrainGeometry::parse(&files.cmd)
        .map_err(|error| WorldError::from_terrain(&cmd_path, &error))?;

    tree.validate_geometry(&geometry)
        .map_err(|error| WorldError::from_terrain(&ctr_path, &error))?;

    let bitmaps = BitmapGrid::parse(&files.bit)
        .map_err(|error| WorldError::from_terrain(&format!("{directory}/terrain.bit"), &error))?;
    let heights = files
        .hmp
        .as_deref()
        .map(|bytes| {
            HeightGrid::parse(bytes).map_err(|error| {
                WorldError::from_terrain(&format!("{directory}/terrain.hmp"), &error)
            })
        })
        .transpose()?;
    let lightmaps = TerrainLightmaps::parse(&files.lmp)
        .map_err(|error| WorldError::from_terrain(&format!("{directory}/terrain.lmp"), &error))?;
    let const_path = format!("{directory}/terrain.tex");
    let textures = decode_terrain_atlas(&files.tex, &const_path)?;

    Ok(Some(ParsedTerrain {
        tree,
        geometry,
        bitmaps,
        heights,
        lightmaps,
        textures,
    }))
}

/// Detects the legacy 44-byte control-cell layout whose geometry offsets do not
/// address usable `.cmd` blocks; such levels load without drawable terrain.
fn is_legacy_44_byte_control_table(bytes: &[u8]) -> bool {
    const LEGACY_CELL_SIZE: usize = 44;

    if bytes.len() < LEGACY_CELL_SIZE * 2 || !bytes.len().is_multiple_of(LEGACY_CELL_SIZE) {
        return false;
    }

    let count = bytes.len() / LEGACY_CELL_SIZE;
    let root = &bytes[LEGACY_CELL_SIZE..LEGACY_CELL_SIZE * 2];
    let active = root[24];

    if active == 0 {
        return false;
    }

    (0..8)
        .filter(|slot| active & (1_u8 << slot) != 0)
        .all(|slot| {
            let child = usize::from(u16::from_le_bytes([root[slot * 2], root[slot * 2 + 1]]));

            child < count && root[16 + slot] <= 7
        })
}

/// Sums unique geometry block counts and spans into one statistics record.
struct BlockTotals {
    /// Distinct block count.
    blocks: usize,

    /// Sum of parsed triangle words.
    triangles: usize,

    /// Sum of parsed vertices.
    vertices: usize,

    /// Sum of group-B reference vertices.
    group_b_vertices: usize,
}

impl BlockTotals {
    /// Counts block geometry once over the full parsed geometry table.
    fn measure(geometry: &TerrainGeometry<'_>) -> Self {
        let blocks = geometry.blocks();

        Self {
            blocks: blocks.len(),
            triangles: blocks.iter().map(|block| block.triangles().len()).sum(),
            vertices: blocks.iter().map(|block| block.vertices().len()).sum(),
            group_b_vertices: blocks.iter().map(|block| block.group_b_count()).sum(),
        }
    }
}

impl AssembleOutput {
    /// Builds mesh groups and final scene data from parsed terrain inputs.
    fn build(
        mission: &MissionData,
        parsed: &ParsedTerrain<'_>,
        files: &TerrainFiles,
        palette: &[Rgba8],
        origin_raw: RawPosition,
        spawn_position: RenderPosition,
    ) -> Result<Self, WorldError> {
        let material_setup = materials::build_materials(
            mission,
            &parsed.bitmaps,
            parsed.heights.as_ref(),
            parsed.textures.len(),
        )?;
        let lightmap_setup = lightmaps::build_lightmaps(mission, &parsed.lightmaps, palette)?;
        let discard_placements = discards::build_discards(mission)?;
        let control = control::build_cells(&parsed.tree, &parsed.geometry, origin_raw)?;
        let blocks: Vec<GeometryBlockData> = parsed
            .geometry
            .blocks()
            .iter()
            .map(GeometryBlockData::from_parsed)
            .collect();
        let source = TerrainSource::new(TerrainSourceParts {
            origin_raw,
            control_bytes: files.ctr.to_vec(),
            bitmap_bytes: files.bit.to_vec(),
            height_bytes: files.hmp.as_ref().map(|bytes| bytes.to_vec()),
            blocks,
            material_setup: material_setup.clone(),
            lightmaps: lightmap_setup.placements.clone(),
            discards: discard_placements.clone(),
        });
        let mesh_groups = source.build_cut(spawn_position, TERRAIN_LOD_GRID_SIZE)?;
        let (mesh_group_count, mesh_triangle_count) = count_mesh_groups(&mesh_groups);
        let totals = BlockTotals::measure(&parsed.geometry);
        let textures = parsed.textures.clone();

        Ok(Self {
            load: TerrainLoad {
                scene: TerrainScene {
                    cells: control.cells,
                    mesh_groups,
                    tile_maps: material_setup.tile_maps,
                    materials: material_setup.materials,
                    modifiers: material_setup.modifiers,
                    height_maps: material_setup.height_maps,
                    discards: discard_placements,
                    lightmaps: lightmap_setup.placements,
                    pass_states: TerrainPassStates::baseline(),
                },
                source,
                textures,
                lightmap_textures: lightmap_setup.textures,
                control_cell_count: control.control_cell_count,
                leaf_count: control.leaf_count,
                geometry_block_count: totals.blocks,
                triangle_count: totals.triangles,
                vertex_count: totals.vertices,
                group_b_vertex_count: totals.group_b_vertices,
                mesh_group_count,
                mesh_triangle_count,
            },
        })
    }
}

/// Counts generated groups and their duplicated triangle-list totals.
fn count_mesh_groups(groups: &[TerrainMeshGroup]) -> (usize, usize) {
    let triangles = groups.iter().map(|group| group.indices.len() / 3).sum();

    (groups.len(), triangles)
}
