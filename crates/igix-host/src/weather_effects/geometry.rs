//! Viewport weather mesh generation driven by authored `RainEffect` flow state.

use bevy::math::{Vec2, Vec3, Vec4};
use bevy::prelude::{Projection, Transform};
use igix_gameplay::flow::WeatherState;

use super::terrain::{
    CELL_PITCH_METRES, SLAB_SPAN_METRES, WeatherCellPlacement, WeatherProbeBand, WeatherSlabCounts,
    weather_cell_placements,
};

pub(crate) use super::terrain::weather_traceline_probe;

#[cfg(test)]
pub(crate) use super::terrain::weather_traceline_probe_raw;
use crate::effect_hash::mix64;
use crate::effect_mesh::quad_uvs;

/// Raw engine units in one render-local metre.
use super::terrain::RAW_UNITS_PER_METRE;

/// Engine fallback particle capacity matching the retail 80-entry weather task.
const ENGINE_WEATHER_PARTICLE_COUNT: usize = 80;

/// Engine fallback rain fall speed in metres per second.
const ENGINE_RAIN_FALL_SPEED: f32 = (2048.0 / RAW_UNITS_PER_METRE) * 30.0;

/// Engine fallback snow fall speed in metres per second.
const ENGINE_SNOW_FALL_SPEED: f32 = (204.8 / RAW_UNITS_PER_METRE) * 30.0;

/// Engine fallback maximum snow lateral drift speed in metres per second.
const ENGINE_SNOW_DRIFT_SPEED: f32 = ((136.533_34 / RAW_UNITS_PER_METRE) * 0.5) * 30.0;

/// Engine fallback maximum rain line length in metres at full fade.
const ENGINE_RAIN_LINE_LENGTH: f32 = 2048.0 / RAW_UNITS_PER_METRE;

/// Engine fallback rain line width in metres.
const ENGINE_RAIN_LINE_WIDTH: f32 = 0.012;

/// Engine fallback snow card half-size in metres at full fade.
const ENGINE_SNOW_QUAD_HALF_SIZE: f32 = 81.92 / RAW_UNITS_PER_METRE;

/// Engine fallback hashed seed salt per weather particle channel.
const WEATHER_HASH_SEED: u64 = 0x9e37_79b9_7f4a_7c15;

/// Fallback viewport aspect ratio when no perspective projection is supplied.
const ENGINE_WEATHER_FALLBACK_ASPECT: f32 = 16.0 / 9.0;

/// Fallback half vertical field tangent when no perspective projection is supplied.
const ENGINE_WEATHER_FALLBACK_TAN_HALF_FOV: f32 = 0.75;

/// Deterministic camera basis for viewport weather.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WeatherCamera {
    /// Camera world position in metres.
    pub(crate) position: Vec3,

    /// Camera forward direction.
    pub(crate) forward: Vec3,

    /// Camera right direction.
    pub(crate) right: Vec3,

    /// Camera up direction.
    pub(crate) up: Vec3,

    /// Viewport aspect ratio used for weather cell culling.
    pub(crate) aspect: f32,

    /// Half vertical field-of-view tangent used for weather cell culling.
    pub(crate) tan_half_fov_y: f32,
}

impl WeatherCamera {
    /// Builds one weather camera basis from a Bevy transform and optional projection.
    #[must_use]
    pub(crate) fn from_view(transform: &Transform, projection: Option<&Projection>) -> Self {
        let rotation = transform.rotation;
        let shape = projection_shape(projection).unwrap_or(ProjectionShape {
            aspect: ENGINE_WEATHER_FALLBACK_ASPECT,
            tan_half_fov_y: ENGINE_WEATHER_FALLBACK_TAN_HALF_FOV,
        });

        Self {
            position: transform.translation,
            forward: rotation * Vec3::NEG_Z,
            right: rotation * Vec3::X,
            up: rotation * Vec3::Y,
            aspect: shape.aspect,
            tan_half_fov_y: shape.tan_half_fov_y,
        }
    }

    /// Builds one weather camera basis using the fallback viewport projection.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn from_transform(transform: &Transform) -> Self {
        Self::from_view(transform, None)
    }

    /// Reports whether one axis-aligned box intersects the vertical perspective frustum.
    #[must_use]
    pub(crate) fn volume_visible(&self, center: Vec3, half_extents: Vec3) -> bool {
        let relative = center - self.position;
        let tan_width = self.tan_half_fov_y * self.aspect;
        let planes = [
            -self.forward,
            self.right - self.forward * tan_width,
            -self.right - self.forward * tan_width,
            self.up - self.forward * self.tan_half_fov_y,
            -self.up - self.forward * self.tan_half_fov_y,
        ];

        for normal in planes {
            let distance = relative.dot(normal);
            let radius = half_extents.x * normal.x.abs()
                + half_extents.y * normal.y.abs()
                + half_extents.z * normal.z.abs();

            if distance - radius > 0.0 {
                return false;
            }
        }

        true
    }

    /// Reports whether one world point lies inside the vertical perspective frustum.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn point_visible(&self, point: Vec3) -> bool {
        let relative = point - self.position;
        let forward = relative.dot(self.forward);

        if forward <= f32::EPSILON {
            return false;
        }

        let half_height = forward * self.tan_half_fov_y;
        let half_width = half_height * self.aspect;

        relative.dot(self.right).abs() <= half_width && relative.dot(self.up).abs() <= half_height
    }

    /// Maps one camera-local metre offset to world space.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn world_point(&self, depth: f32, lateral: f32, vertical: f32) -> Vec3 {
        self.position + self.forward * depth + self.right * lateral + self.up * vertical
    }
}

/// Viewport aspect ratio and half vertical field tangent used for weather culling.
struct ProjectionShape {
    /// Horizontal viewport aspect ratio clamped to at least 0.01.
    aspect: f32,

    /// Tangent of half the vertical perspective field of view, clamped positive.
    tan_half_fov_y: f32,
}

/// Resolves viewport aspect and half vertical field tangent from one projection.
fn projection_shape(projection: Option<&Projection>) -> Option<ProjectionShape> {
    let Some(Projection::Perspective(perspective)) = projection else {
        return None;
    };

    let aspect = perspective.aspect_ratio.max(0.01);
    let tan_half_fov_y = (perspective.fov * 0.5).tan().max(0.01);

    Some(ProjectionShape {
        aspect,
        tan_half_fov_y,
    })
}

/// One local weather particle mesh and its terrain-cell instances.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WeatherBatch {
    /// Local cell mesh vertex positions.
    pub(crate) positions: Vec<Vec3>,

    /// Local cell mesh normals.
    pub(crate) normals: Vec<Vec3>,

    /// Local cell mesh UV coordinates.
    pub(crate) uvs: Vec<Vec2>,

    /// Per-vertex white RGB and authored alpha values.
    pub(crate) colours: Vec<Vec4>,

    /// Local cell mesh triangle indices.
    pub(crate) indices: Vec<u32>,

    /// Whether the batch selects the snow texture instead of rain lines.
    pub(crate) uses_snow_texture: bool,

    /// Authored traceline probe band around the active camera.
    pub(crate) probe: WeatherProbeBand,

    /// Terrain cell slab placements sharing this local particle mesh.
    pub(crate) cells: Vec<WeatherCellPlacement>,

    /// Cell-placement counts assigned to each terrain-relative depth slab.
    pub(crate) slab_counts: WeatherSlabCounts,
}

/// Returns the effective weather opacity from authored alpha and active fade.
#[must_use]
pub(crate) fn weather_opacity(state: &WeatherState) -> f32 {
    (state.rain_alpha.clamp(0.0, 1.0) * state.fade.clamp(0.0, 1.0)).clamp(0.0, 1.0)
}

/// Builds one local weather mesh and terrain-clipped cell grid using flat ground.
#[cfg(test)]
#[must_use]
pub(crate) fn build_weather_batch(
    state: &WeatherState,
    camera: &WeatherCamera,
    time_seconds: f64,
) -> Option<WeatherBatch> {
    build_weather_batch_with_terrain(state, camera, time_seconds, |_, _, _| Some(0.0))
}

/// Builds one weather mesh using an optional per-corner collision height probe.
#[must_use]
pub(crate) fn build_weather_batch_with_terrain<F>(
    state: &WeatherState,
    camera: &WeatherCamera,
    time_seconds: f64,
    terrain_height: F,
) -> Option<WeatherBatch>
where
    F: Fn(f32, f32, WeatherProbeBand) -> Option<f32>,
{
    let opacity = weather_opacity(state);

    if opacity <= 0.0 || state.fade <= 0.0 {
        return None;
    }

    let probe = weather_traceline_probe(state);
    let samples = weather_particle_samples(state, time_seconds);
    let heights: Vec<f32> = samples.iter().map(|sample| sample.height).collect();
    let cells = weather_cell_placements(camera, probe, &heights, &terrain_height);

    if cells.is_empty() {
        return None;
    }

    let mut slab_counts = WeatherSlabCounts::default();

    for cell in &cells {
        slab_counts.record(cell.slab);
    }

    let mut batch = empty_weather_batch(state, probe, cells, slab_counts);

    for sample in samples {
        let context = WeatherLocalParticle {
            state,
            camera,
            center: Vec3::new(sample.lateral_x, sample.height, sample.lateral_z),
            opacity,
        };

        if state.is_rain {
            push_rain_particle(&mut batch, &context);
        } else {
            push_snow_particle(&mut batch, &context);
        }
    }

    Some(batch)
}

/// Creates an empty local weather batch with preallocated cell mesh buffers.
fn empty_weather_batch(
    state: &WeatherState,
    probe: WeatherProbeBand,
    cells: Vec<WeatherCellPlacement>,
    slab_counts: WeatherSlabCounts,
) -> WeatherBatch {
    WeatherBatch {
        positions: Vec::with_capacity(ENGINE_WEATHER_PARTICLE_COUNT * 4),
        normals: Vec::with_capacity(ENGINE_WEATHER_PARTICLE_COUNT * 4),
        uvs: Vec::with_capacity(ENGINE_WEATHER_PARTICLE_COUNT * 4),
        colours: Vec::with_capacity(ENGINE_WEATHER_PARTICLE_COUNT * 4),
        indices: Vec::with_capacity(ENGINE_WEATHER_PARTICLE_COUNT * 6),
        uses_snow_texture: !state.is_rain,
        probe,
        cells,
        slab_counts,
    }
}

/// One deterministic particle offset inside a weather grid cell.
struct WeatherParticleSample {
    /// Local horizontal X offset in metres.
    lateral_x: f32,

    /// Local height above the slab base in metres.
    height: f32,

    /// Local horizontal Z offset in metres.
    lateral_z: f32,
}

/// Generates deterministic particles sorted from highest to lowest local height.
fn weather_particle_samples(state: &WeatherState, time_seconds: f64) -> Vec<WeatherParticleSample> {
    let mut samples: Vec<WeatherParticleSample> = (0..ENGINE_WEATHER_PARTICLE_COUNT)
        .map(|index| weather_particle_sample(state, time_seconds, index))
        .collect();

    samples.sort_by(|left, right| {
        right
            .height
            .partial_cmp(&left.height)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    samples
}

/// Computes one deterministic particle location inside one weather grid cell.
fn weather_particle_sample(
    state: &WeatherState,
    time_seconds: f64,
    index: usize,
) -> WeatherParticleSample {
    let time = time_seconds.max(0.0) as f32;
    let speed = if state.is_rain {
        ENGINE_RAIN_FALL_SPEED
    } else {
        ENGINE_SNOW_FALL_SPEED
    };
    let height = (hash_unit(state.task_id, index, 0) * SLAB_SPAN_METRES - time * speed)
        .rem_euclid(SLAB_SPAN_METRES);
    let half_cell = CELL_PITCH_METRES * 0.5;
    let mut lateral_x = (hash_unit(state.task_id, index, 1) * 2.0 - 1.0) * half_cell;
    let mut lateral_z = (hash_unit(state.task_id, index, 2) * 2.0 - 1.0) * half_cell;

    if !state.is_rain {
        let drift_x = (hash_unit(state.task_id, index, 3) * 2.0 - 1.0) * ENGINE_SNOW_DRIFT_SPEED;
        let drift_z = (hash_unit(state.task_id, index, 4) * 2.0 - 1.0) * ENGINE_SNOW_DRIFT_SPEED;

        lateral_x = wrap_cell(lateral_x + time * drift_x, half_cell);
        lateral_z = wrap_cell(lateral_z + time * drift_z, half_cell);
    }

    WeatherParticleSample {
        lateral_x,
        height,
        lateral_z,
    }
}

/// Wraps a local horizontal offset into the centered cell interval.
fn wrap_cell(value: f32, half_cell: f32) -> f32 {
    let span = (half_cell * 2.0).max(f32::EPSILON);

    (value + half_cell).rem_euclid(span) - half_cell
}

/// One weather particle quad vertex with its local position and colour.
#[derive(Debug, Clone, Copy)]
struct WeatherQuadVertex {
    /// Local cell-space vertex position in metres.
    position: Vec3,

    /// White RGB vertex colour whose alpha carries authored weather opacity.
    colour: Vec4,
}

/// Four weather particle vertices in the order shared by mesh UV and index expansion.
#[derive(Debug, Clone, Copy)]
struct WeatherQuad {
    /// Vertex assigned UV corner (0, 0), starting the first quad triangle.
    min_u_min_v: WeatherQuadVertex,

    /// Vertex assigned UV corner (1, 0), sharing the first triangle's horizontal edge.
    max_u_min_v: WeatherQuadVertex,

    /// Vertex assigned UV corner (1, 1), bridging the first and second triangles.
    max_u_max_v: WeatherQuadVertex,

    /// Vertex assigned UV corner (0, 1), closing the second quad triangle.
    min_u_max_v: WeatherQuadVertex,
}

/// Shared local particle inputs used by rain and snow quad builders.
struct WeatherLocalParticle<'a> {
    /// Owning weather state.
    state: &'a WeatherState,

    /// Active camera basis.
    camera: &'a WeatherCamera,

    /// Particle centre in local cell metres.
    center: Vec3,

    /// Effective authored alpha multiplied by fade.
    opacity: f32,
}

/// Appends one vertical rain line quad with fade-scaled length.
fn push_rain_particle(batch: &mut WeatherBatch, particle: &WeatherLocalParticle<'_>) {
    let fade = particle.state.fade.clamp(0.0, 1.0);
    let line_length = ENGINE_RAIN_LINE_LENGTH * fade;
    let half_width = ENGINE_RAIN_LINE_WIDTH * 0.5;
    let right = particle.camera.right * half_width;
    let top = particle.center + Vec3::Y * line_length;
    let bottom = particle.center;
    let quad = WeatherQuad {
        min_u_min_v: weather_quad_vertex(top - right, weather_colour(0.0)),
        max_u_min_v: weather_quad_vertex(top + right, weather_colour(0.0)),
        max_u_max_v: weather_quad_vertex(bottom + right, weather_colour(particle.opacity)),
        min_u_max_v: weather_quad_vertex(bottom - right, weather_colour(particle.opacity)),
    };

    append_quad(batch, -particle.camera.forward, quad);
}

/// Appends one fade-scaled camera-facing snow card quad.
fn push_snow_particle(batch: &mut WeatherBatch, particle: &WeatherLocalParticle<'_>) {
    let fade = particle.state.fade.clamp(0.0, 1.0);
    let half_size = ENGINE_SNOW_QUAD_HALF_SIZE * fade;
    let right = particle.camera.right * half_size;
    let up = particle.camera.up * half_size;
    let center = particle.center;
    let colour = weather_colour(particle.opacity);
    let quad = WeatherQuad {
        min_u_min_v: weather_quad_vertex(center - right - up, colour),
        max_u_min_v: weather_quad_vertex(center + right - up, colour),
        max_u_max_v: weather_quad_vertex(center + right + up, colour),
        min_u_max_v: weather_quad_vertex(center - right + up, colour),
    };

    append_quad(batch, -particle.camera.forward, quad);
}

/// Builds one white weather vertex colour with the supplied alpha.
fn weather_colour(alpha: f32) -> Vec4 {
    let mut colour = Vec4::ONE;

    colour.w = alpha.clamp(0.0, 1.0);

    colour
}

/// Pairs one local quad vertex position with its authored vertex colour.
fn weather_quad_vertex(position: Vec3, colour: Vec4) -> WeatherQuadVertex {
    WeatherQuadVertex { position, colour }
}

/// Appends one quad with shared UVs, normals and triangle indices.
fn append_quad(batch: &mut WeatherBatch, normal: Vec3, quad: WeatherQuad) {
    let base = batch.positions.len() as u32;
    let uv = quad_uvs();

    batch.positions.extend([
        quad.min_u_min_v.position,
        quad.max_u_min_v.position,
        quad.max_u_max_v.position,
        quad.min_u_max_v.position,
    ]);
    batch.normals.extend([normal; 4]);
    batch.uvs.extend([
        uv.min_u_min_v,
        uv.max_u_min_v,
        uv.max_u_max_v,
        uv.min_u_max_v,
    ]);
    batch.colours.extend([
        quad.min_u_min_v.colour,
        quad.max_u_min_v.colour,
        quad.max_u_max_v.colour,
        quad.min_u_max_v.colour,
    ]);
    batch
        .indices
        .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
}

/// Returns a deterministic unit value for one weather particle hash channel.
fn hash_unit(task_id: i32, index: usize, channel: u64) -> f32 {
    let hash = WEATHER_HASH_SEED
        ^ (task_id as u32 as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9)
        ^ (index as u64).wrapping_mul(0x94d0_49bb_1331_11eb)
        ^ channel.wrapping_mul(0xd6e8_feb8_6659_fd93);
    let mixed = mix64(hash);

    (mixed >> 40) as f32 / ((1_u32 << 24) as f32)
}
