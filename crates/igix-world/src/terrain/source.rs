//! Owned terrain source data used to rebuild camera-relative LOD cuts.

use igix_core::{RawPosition, RenderPosition};
use igix_formats_terrain::{BitmapGrid, TerrainControlTree, TerrainGeometryBlock, TerrainVertex};

use crate::error::WorldError;
use crate::terrain::materials::MaterialSetup;
use crate::terrain::mesh::MeshInputs;
use crate::terrain::{
    TerrainCell, TerrainDiscardPlacement, TerrainLightmapPlacement, TerrainMeshGroup, control, mesh,
};

/// Raw units in one render-local metre.
const RAW_UNITS_PER_METRE: f64 = 4096.0;

/// One source-wound terrain triangle with named corner indices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GeometryTriangle {
    /// First vertex index.
    pub(crate) first: u8,

    /// Second vertex index.
    pub(crate) second: u8,

    /// Third vertex index.
    pub(crate) third: u8,
}

/// Owned terrain geometry block used by repeated dynamic LOD cuts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GeometryBlockData {
    /// Absolute block byte offset from the `.cmd` start.
    pub(crate) offset: usize,

    /// Number of group-A vertices stored before group-B reference vertices.
    pub(crate) group_a_count: usize,

    /// Packed vertices in file order, group A then group B.
    pub(crate) vertices: Vec<TerrainVertex>,

    /// Source-wound triangle corner triples.
    pub(crate) triangles: Vec<GeometryTriangle>,
}

impl GeometryBlockData {
    /// Copies one parsed borrowed block into an owned template.
    pub(crate) fn from_parsed(block: &TerrainGeometryBlock<'_>) -> Self {
        Self {
            offset: block.offset(),
            group_a_count: block.group_a_count(),
            vertices: block.vertices().to_vec(),
            triangles: block
                .triangles()
                .iter()
                .map(|triangle| {
                    let indices = triangle.indices();

                    GeometryTriangle {
                        first: indices[0],
                        second: indices[1],
                        third: indices[2],
                    }
                })
                .collect(),
        }
    }
}

/// Owned terrain inputs capable of producing camera-relative LOD mesh cuts.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainSource {
    /// Player spawn raw origin used for render-local rebasing and camera math.
    origin_raw: RawPosition,

    /// Original `.ctr` control table bytes.
    control_bytes: Vec<u8>,

    /// Original `.bit` bitmap grid bytes.
    bitmap_bytes: Vec<u8>,

    /// Optional original `.hmp` height grid bytes.
    height_bytes: Option<Vec<u8>>,

    /// Owned geometry blocks sorted by ascending `.cmd` byte offset.
    blocks: Vec<GeometryBlockData>,

    /// Validated material tables, modifiers and heightmap placements.
    material_setup: MaterialSetup,

    /// Snapped terrain lightmap placements.
    lightmaps: Vec<TerrainLightmapPlacement>,

    /// Snapped terrain discard hole placements.
    discards: Vec<TerrainDiscardPlacement>,
}

/// Owned inputs for constructing one terrain source.
pub(crate) struct TerrainSourceParts {
    /// Player spawn raw origin used for render-local rebasing and camera math.
    pub(crate) origin_raw: RawPosition,

    /// Original `.ctr` control table bytes.
    pub(crate) control_bytes: Vec<u8>,

    /// Original `.bit` bitmap grid bytes.
    pub(crate) bitmap_bytes: Vec<u8>,

    /// Optional original `.hmp` height grid bytes.
    pub(crate) height_bytes: Option<Vec<u8>>,

    /// Owned geometry blocks sorted by ascending `.cmd` byte offset.
    pub(crate) blocks: Vec<GeometryBlockData>,

    /// Validated material tables, modifiers and heightmap placements.
    pub(crate) material_setup: MaterialSetup,

    /// Snapped terrain lightmap placements.
    pub(crate) lightmaps: Vec<TerrainLightmapPlacement>,

    /// Snapped terrain discard hole placements.
    pub(crate) discards: Vec<TerrainDiscardPlacement>,
}

impl Default for TerrainSource {
    fn default() -> Self {
        Self {
            origin_raw: RawPosition {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            control_bytes: Vec::new(),
            bitmap_bytes: Vec::new(),
            height_bytes: None,
            blocks: Vec::new(),
            material_setup: MaterialSetup {
                tile_maps: Vec::new(),
                materials: Vec::new(),
                modifiers: Vec::new(),
                height_maps: Vec::new(),
                samplers: Vec::new(),
                terrain_texture_count: 0,
            },
            lightmaps: Vec::new(),
            discards: Vec::new(),
        }
    }
}

impl TerrainSource {
    /// Builds one owned terrain source from named input parts.
    pub(crate) fn new(parts: TerrainSourceParts) -> Self {
        Self {
            origin_raw: parts.origin_raw,
            control_bytes: parts.control_bytes,
            bitmap_bytes: parts.bitmap_bytes,
            height_bytes: parts.height_bytes,
            blocks: parts.blocks,
            material_setup: parts.material_setup,
            lightmaps: parts.lightmaps,
            discards: parts.discards,
        }
    }

    /// Reports whether this source holds parsed terrain data.
    #[must_use]
    pub fn has_terrain(&self) -> bool {
        !self.control_bytes.is_empty()
    }

    /// Returns the player spawn raw origin used for rebasing.
    #[must_use]
    pub fn origin_raw(&self) -> RawPosition {
        self.origin_raw
    }

    /// Converts a render-local camera position into absolute raw coordinates.
    #[must_use]
    pub fn camera_raw(&self, camera_local: RenderPosition) -> RawPosition {
        let local = RawPosition {
            x: f64::from(camera_local.x) * RAW_UNITS_PER_METRE,
            y: -f64::from(camera_local.z) * RAW_UNITS_PER_METRE,
            z: f64::from(camera_local.y) * RAW_UNITS_PER_METRE,
        };

        RawPosition {
            x: self.origin_raw.x + local.x,
            y: self.origin_raw.y + local.y,
            z: self.origin_raw.z + local.z,
        }
    }

    /// Builds only the camera-distance terrain LOD cell cut.
    pub fn build_cut_cells(
        &self,
        camera_local: RenderPosition,
        grid_size: i32,
    ) -> Result<Vec<TerrainCell>, WorldError> {
        if !self.has_terrain() {
            return Ok(Vec::new());
        }

        let tree = TerrainControlTree::parse(&self.control_bytes)
            .map_err(|error| WorldError::from_terrain("terrain/terrain.ctr", &error))?;
        let camera_raw = self.camera_raw(camera_local);

        control::render::build_render_cells(
            &tree,
            &self.blocks,
            &self.discards,
            self.origin_raw,
            camera_raw,
            grid_size,
        )
    }

    /// Builds camera-independent morph mesh groups for one selected cell cut.
    pub fn build_cut_groups(
        &self,
        cells: &[TerrainCell],
    ) -> Result<Vec<TerrainMeshGroup>, WorldError> {
        if !self.has_terrain() {
            return Ok(Vec::new());
        }

        let bitmaps = BitmapGrid::parse(&self.bitmap_bytes)
            .map_err(|error| WorldError::from_terrain("terrain/terrain.bit", &error))?;
        let heights = super::heights::parse_optional_height_grid(self.height_bytes.as_deref())?;
        let inputs = MeshInputs {
            setup: &self.material_setup,
            bitmaps: &bitmaps,
            heights: heights.as_ref(),
            lightmaps: &self.lightmaps,
            origin_raw: self.origin_raw,
        };

        mesh::build_mesh_groups(cells, &self.blocks, &inputs)
    }

    /// Builds the camera-distance terrain LOD cut and its mesh groups.
    pub fn build_cut(
        &self,
        camera_local: RenderPosition,
        grid_size: i32,
    ) -> Result<Vec<TerrainMeshGroup>, WorldError> {
        let cells = self.build_cut_cells(camera_local, grid_size)?;

        self.build_cut_groups(&cells)
    }

    /// Builds an owned on-demand terrain collision collider for this source.
    pub fn collision_collider(&self) -> Result<super::TerrainCollider, WorldError> {
        super::collision::TerrainCollider::new(
            self.origin_raw,
            &self.control_bytes,
            self.height_bytes.as_deref(),
            &self.blocks,
            &self.material_setup.height_maps,
            &self.discards,
        )
    }
}
