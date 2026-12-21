//! Terrain lightmap task placement, UV math and decoded indexed lightmap textures.

use igix_core::RawPosition;
use igix_formats_terrain::TerrainLightmaps;
use igix_mission::{MissionData, TerrainLightMapTask};

use crate::error::WorldError;
use crate::material::TextureSampler;
use crate::terrain::TerrainLightmapPlacement;
use crate::texture::{Rgba8, SceneTexture};

/// Lightmap placements and decoded chunk textures used by terrain meshes.
pub(crate) struct LightmapSetup {
    /// Resolved placements in typed task order.
    pub placements: Vec<TerrainLightmapPlacement>,

    /// Decoded indexed chunk textures in `.lmp` chunk order.
    pub textures: Vec<SceneTexture>,
}

impl LightmapSetup {
    /// Builds lightmap placements and textures from one `.lmp` sequence.
    pub(crate) fn build(
        mission: &MissionData,
        lightmaps: &TerrainLightmaps<'_>,
        palette: &[Rgba8],
    ) -> Result<Self, WorldError> {
        let sampler = TextureSampler::terrain();
        let mut textures = Vec::with_capacity(lightmaps.chunks().len());

        for (index, chunk) in lightmaps.chunks().iter().enumerate() {
            textures.push(SceneTexture::from_lightmap(index, chunk, palette, sampler)?);
        }

        let mut placements = Vec::with_capacity(mission.environment_state.terrain_light_maps.len());

        for (task_index, task) in mission
            .environment_state
            .terrain_light_maps
            .iter()
            .enumerate()
        {
            placements.push(build_placement(task_index, task, lightmaps)?);
        }

        Ok(Self {
            placements,
            textures,
        })
    }
}

/// Validates and snaps one typed terrain lightmap task into placement form.
fn build_placement(
    task_index: usize,
    task: &TerrainLightMapTask,
    lightmaps: &TerrainLightmaps<'_>,
) -> Result<TerrainLightmapPlacement, WorldError> {
    let level = validate_level(task.level)?;
    let chunk_index = usize::try_from(task.texture_index).map_err(|_| {
        WorldError::terrain(
            "terrain/lightmap",
            format!("negative lightmap texture index {}", task.texture_index),
        )
    })?;
    let density = validate_chunk(lightmaps, chunk_index, task.size)?;

    super::validate_finite_position(task.position, "terrain/lightmap")?;

    let snapped =
        SnappedCell::snap_and_center(task.position.x, task.position.y, task.position.z, level);
    let shift = (23 - i32::from(level)) as u32;
    let world_uv_scale = (1.0_f32 / (1_u64 << shift) as f32) / 256.0;
    let texel_offset = 0.5 / density as f32;

    Ok(TerrainLightmapPlacement {
        task_index,
        texture_index: task.texture_index,
        chunk_index,
        level,
        density,
        world_uv_scale,
        texel_offset,
        origin_raw: snapped.origin_raw,
        center_raw: snapped.center_raw,
    })
}

/// Resolves one lightmap chunk and validates authored density against it.
fn validate_chunk(
    lightmaps: &TerrainLightmaps<'_>,
    chunk_index: usize,
    size: i32,
) -> Result<u32, WorldError> {
    let chunk = lightmaps.chunk(chunk_index).ok_or_else(|| {
        WorldError::terrain(
            "terrain/lightmap",
            format!("lightmap chunk {chunk_index} is outside the .lmp file"),
        )
    })?;
    let density = u32::try_from(size).map_err(|_| {
        WorldError::terrain("terrain/lightmap", format!("invalid lightmap size {size}"))
    })?;

    if density == 0 || chunk.dimension() != density {
        return Err(WorldError::terrain(
            "terrain/lightmap",
            format!(
                "task density {density} disagrees with chunk dimension {}",
                chunk.dimension()
            ),
        ));
    }

    Ok(density)
}

/// Validates a lightmap level in the 0..=23 range required by the UV shift.
fn validate_level(level: i32) -> Result<u8, WorldError> {
    if !(0..=23).contains(&level) {
        return Err(WorldError::terrain(
            "terrain/lightmap",
            format!("lightmap level {level} outside 0..=23"),
        ));
    }

    Ok(level as u8)
}

/// Snapped cell origin and centered position in raw coordinates.
#[derive(Debug, Clone, Copy)]
pub(super) struct SnappedCell {
    /// Snapped raw origin used as the cell's lower corner.
    pub(super) origin_raw: RawPosition,

    /// Snapped raw centre of the centered cell.
    pub(super) center_raw: RawPosition,
}

impl SnappedCell {
    /// Computes snapped origin and centered cell bounds for one terrain cell task.
    pub(super) fn snap_and_center(x: f32, y: f32, z: f32, level: u8) -> Self {
        let cell_size = 1_i64 << (30 - u32::from(level));
        let mask = -(cell_size * 2);
        let snap = |value: f32| -> i64 {
            let rounded = if value >= 0.0 {
                (f64::from(value) + 0.5) as i64
            } else {
                (f64::from(value) - 0.5) as i64
            };

            rounded & mask
        };
        let snapped_x = snap(x);
        let snapped_y = snap(y);
        let snapped_z = snap(z);

        Self {
            origin_raw: RawPosition {
                x: snapped_x as f64,
                y: snapped_y as f64,
                z: snapped_z as f64,
            },
            center_raw: RawPosition {
                x: (snapped_x + cell_size) as f64,
                y: (snapped_y + cell_size) as f64,
                z: (snapped_z + cell_size) as f64,
            },
        }
    }
}

impl TerrainLightmapPlacement {
    /// Finds the highest-level lightmap placement whose snapped cell covers a point.
    pub(crate) fn find_covering(placements: &[Self], center_raw: RawPosition) -> Option<&Self> {
        let mut chosen: Option<&Self> = None;

        for candidate in placements {
            let extent = (1_u64 << (30 - u32::from(candidate.level))) as f64;
            let covers = (center_raw.x - candidate.center_raw.x).abs() <= extent
                && (center_raw.y - candidate.center_raw.y).abs() <= extent;

            if !covers {
                continue;
            }

            chosen = choose_covering(chosen, candidate);
        }

        chosen
    }

    /// Computes lightmap UV coordinates for one raw world position.
    pub(crate) fn lightmap_uv(&self, raw_x: f64, raw_y: f64) -> crate::texture::TextureCoordinate {
        crate::texture::TextureCoordinate {
            u: ((raw_x - self.origin_raw.x) as f32) * self.world_uv_scale + self.texel_offset,
            v: ((raw_y - self.origin_raw.y) as f32) * self.world_uv_scale + self.texel_offset,
        }
    }
}

/// Chooses the more detailed or lower-index covering lightmap placement.
fn choose_covering<'a>(
    current: Option<&'a TerrainLightmapPlacement>,
    candidate: &'a TerrainLightmapPlacement,
) -> Option<&'a TerrainLightmapPlacement> {
    let Some(current) = current else {
        return Some(candidate);
    };

    if candidate.level > current.level {
        return Some(candidate);
    }

    if candidate.level == current.level && candidate.chunk_index < current.chunk_index {
        return Some(candidate);
    }

    Some(current)
}
