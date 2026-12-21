//! Viewport weather rendering driven by authored `RainEffect` flow state.

use bevy::math::{Vec2, Vec3, Vec4};
use bevy::prelude::{Projection, Transform};
use igix_gameplay::flow::WeatherState;

use crate::effect_hash::mix64;

/// Engine fallback particle capacity matching the retail 80-entry weather task.
const ENGINE_WEATHER_PARTICLE_COUNT: usize = 80;

/// Engine fallback minimum viewport weather near depth in metres.
const ENGINE_WEATHER_MIN_NEAR_DEPTH: f32 = 0.5;

/// Engine fallback minimum depth span between authored traceline endpoints.
const ENGINE_WEATHER_MIN_DEPTH_SPAN: f32 = 0.5;

/// Engine fallback rain fall speed in metres per second.
const ENGINE_RAIN_FALL_SPEED: f32 = 18.0;

/// Engine fallback snow drift speed in metres per second.
const ENGINE_SNOW_DRIFT_SPEED: f32 = 2.0;

/// Engine fallback rain line length in metres.
const ENGINE_RAIN_LINE_LENGTH: f32 = 0.9;

/// Engine fallback rain line width in metres.
const ENGINE_RAIN_LINE_WIDTH: f32 = 0.012;

/// Engine fallback snow quad side length in metres at full fade.
const ENGINE_SNOW_QUAD_SIZE: f32 = 0.08;

/// Engine fallback snow minimum scale multiplier at zero fade.
const ENGINE_SNOW_MIN_FADE_SCALE: f32 = 0.5;

/// Engine fallback aspect ratio when no projection is available.
const ENGINE_WEATHER_FALLBACK_ASPECT: f32 = 16.0 / 9.0;

/// Engine fallback half vertical field tangent when no projection is available.
const ENGINE_WEATHER_FALLBACK_TAN_HALF_FOV: f32 = 0.75;

/// Engine fallback hashed seed salt per weather particle channel.
const WEATHER_HASH_SEED: u64 = 0x9e37_79b9_7f4a_7c15;

/// Deterministic camera basis and frustum shape for viewport weather.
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

    /// Viewport aspect ratio.
    pub(crate) aspect: f32,

    /// Half vertical field tangent.
    pub(crate) tan_half_fov_y: f32,
}

impl WeatherCamera {
    /// Builds one weather camera basis from a Bevy transform and projection.
    #[must_use]
    pub(crate) fn from_transform(transform: &Transform, projection: Option<&Projection>) -> Self {
        let rotation = transform.rotation;
        let (aspect, tan_half_fov_y) = projection.and_then(projection_shape).unwrap_or((
            ENGINE_WEATHER_FALLBACK_ASPECT,
            ENGINE_WEATHER_FALLBACK_TAN_HALF_FOV,
        ));

        Self {
            position: transform.translation,
            forward: rotation * Vec3::NEG_Z,
            right: rotation * Vec3::X,
            up: rotation * Vec3::Y,
            aspect,
            tan_half_fov_y,
        }
    }

    /// Maps one camera-space depth and normalized lateral coordinates to world space.
    #[must_use]
    pub(crate) fn world_point(&self, depth: f32, lateral: f32, vertical: f32) -> Vec3 {
        let half_height = depth * self.tan_half_fov_y;
        let half_width = half_height * self.aspect;

        self.position
            + self.forward * depth
            + self.right * (lateral * half_width)
            + self.up * (vertical * half_height)
    }
}

/// Returns viewport aspect and half vertical field tangent from one projection.
fn projection_shape(projection: &Projection) -> Option<(f32, f32)> {
    let Projection::Perspective(perspective) = projection else {
        return None;
    };

    let aspect = perspective.aspect_ratio.max(0.01);
    let tan_half_fov_y = (perspective.fov * 0.5).tan().max(0.01);

    Some((aspect, tan_half_fov_y))
}

/// One generated weather mesh batch before GPU upload.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WeatherBatch {
    /// World-space vertex positions.
    pub(crate) positions: Vec<Vec3>,

    /// World-space vertex normals.
    pub(crate) normals: Vec<Vec3>,

    /// Authored snow or fallback rain UV coordinates.
    pub(crate) uvs: Vec<Vec2>,

    /// Per-vertex white RGB and authored alpha values.
    pub(crate) colours: Vec<Vec4>,

    /// Triangle indices in upload order.
    pub(crate) indices: Vec<u32>,

    /// Whether the batch selects the snow texture instead of rain lines.
    pub(crate) uses_snow_texture: bool,
}

/// Returns the effective near and far depth range from authored traceline fields.
#[must_use]
pub(crate) fn weather_depth_range(state: &WeatherState) -> (f32, f32) {
    let start = state.traceline_start.abs();
    let end = state.traceline_end.abs();
    let near = start.min(end).max(ENGINE_WEATHER_MIN_NEAR_DEPTH);
    let far = start.max(end).max(near + ENGINE_WEATHER_MIN_DEPTH_SPAN);

    (near, far)
}

/// Returns the effective weather opacity from authored alpha and active fade.
#[must_use]
pub(crate) fn weather_opacity(state: &WeatherState) -> f32 {
    (state.rain_alpha.clamp(0.0, 1.0) * state.fade.clamp(0.0, 1.0)).clamp(0.0, 1.0)
}

/// Builds one camera-relative rain-line or snow-quad mesh for one weather state.
#[must_use]
pub(crate) fn build_weather_batch(
    state: &WeatherState,
    camera: &WeatherCamera,
    time_seconds: f64,
) -> Option<WeatherBatch> {
    let opacity = weather_opacity(state);

    if opacity <= 0.0 || state.fade <= 0.0 {
        return None;
    }

    let (near, far) = weather_depth_range(state);
    let mut batch = WeatherBatch {
        positions: Vec::with_capacity(ENGINE_WEATHER_PARTICLE_COUNT * 4),
        normals: Vec::with_capacity(ENGINE_WEATHER_PARTICLE_COUNT * 4),
        uvs: Vec::with_capacity(ENGINE_WEATHER_PARTICLE_COUNT * 4),
        colours: Vec::with_capacity(ENGINE_WEATHER_PARTICLE_COUNT * 4),
        indices: Vec::with_capacity(ENGINE_WEATHER_PARTICLE_COUNT * 6),
        uses_snow_texture: !state.is_rain,
    };

    for index in 0..ENGINE_WEATHER_PARTICLE_COUNT {
        let input = WeatherParticleInput {
            state,
            camera,
            near,
            far,
            time_seconds,
            opacity,
            index,
        };

        if state.is_rain {
            push_rain_particle(&mut batch, &input);
        } else {
            push_snow_particle(&mut batch, &input);
        }
    }

    Some(batch)
}

/// Shared per-particle inputs for one weather geometry batch.
struct WeatherParticleInput<'a> {
    /// Owning weather state.
    state: &'a WeatherState,

    /// Active camera basis.
    camera: &'a WeatherCamera,

    /// Authored near depth in metres.
    near: f32,

    /// Authored far depth in metres.
    far: f32,

    /// Elapsed wall time in seconds.
    time_seconds: f64,

    /// Authored alpha multiplied by active fade.
    opacity: f32,

    /// Deterministic particle index.
    index: usize,
}

/// Appends one camera-facing rain line quad.
fn push_rain_particle(batch: &mut WeatherBatch, input: &WeatherParticleInput<'_>) {
    let (center, normal) = particle_center(input, ENGINE_RAIN_FALL_SPEED, 0);
    let half_length = ENGINE_RAIN_LINE_LENGTH * 0.5;
    let half_width = ENGINE_RAIN_LINE_WIDTH * 0.5;
    let top = center + input.camera.up * half_length;
    let bottom = center - input.camera.up * half_length;
    let left = input.camera.right * half_width;
    let positions = [top - left, top + left, bottom + left, bottom - left];
    let colours = [
        weather_colour(0.0),
        weather_colour(0.0),
        weather_colour(input.opacity),
        weather_colour(input.opacity),
    ];

    append_quad(batch, positions, normal, colours);
}

/// Appends one snow card quad sampling the authored `snow.tex` texture.
fn push_snow_particle(batch: &mut WeatherBatch, input: &WeatherParticleInput<'_>) {
    let (center, normal) = particle_center(input, ENGINE_SNOW_DRIFT_SPEED, 3);
    let fade_scale = ENGINE_SNOW_MIN_FADE_SCALE
        + (1.0 - ENGINE_SNOW_MIN_FADE_SCALE) * input.state.fade.clamp(0.0, 1.0);
    let size = ENGINE_SNOW_QUAD_SIZE * fade_scale;
    let right = input.camera.right * size;
    let up = input.camera.up * size;
    let positions = [
        center - right - up,
        center + right - up,
        center + right + up,
        center - right + up,
    ];
    let colour = weather_colour(input.opacity);

    append_quad(batch, positions, normal, [colour; 4]);
}

/// Builds one white weather vertex colour with the supplied alpha.
fn weather_colour(alpha: f32) -> Vec4 {
    let mut colour = Vec4::ONE;

    colour.w = alpha.clamp(0.0, 1.0);

    colour
}

/// Samples one deterministic camera-relative particle centre and facing normal.
fn particle_center(input: &WeatherParticleInput<'_>, speed: f32, channel: u64) -> (Vec3, Vec3) {
    let state = input.state;
    let depth = particle_depth(
        state,
        input.near,
        input.far,
        input.time_seconds,
        speed,
        input.index,
        channel,
    );
    let lateral = hash_unit(state.task_id, input.index, channel + 1) * 2.0 - 1.0;
    let vertical = hash_unit(state.task_id, input.index, channel + 2) * 2.0 - 1.0;
    let center = input.camera.world_point(depth, lateral, vertical);

    (center, -input.camera.forward)
}

/// Appends one quad with shared UVs, normals and triangle indices.
fn append_quad(batch: &mut WeatherBatch, positions: [Vec3; 4], normal: Vec3, colours: [Vec4; 4]) {
    let base = batch.positions.len() as u32;

    batch.positions.extend(positions);
    batch.normals.extend([normal; 4]);
    batch.uvs.extend([
        Vec2::new(0.0, 0.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(0.0, 1.0),
    ]);
    batch.colours.extend(colours);
    batch
        .indices
        .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
}

/// Computes one wrapped particle depth inside the authored traceline range.
fn particle_depth(
    state: &WeatherState,
    near: f32,
    far: f32,
    time_seconds: f64,
    speed: f32,
    index: usize,
    channel: u64,
) -> f32 {
    let span = (far - near).max(ENGINE_WEATHER_MIN_DEPTH_SPAN);
    let initial = hash_unit(state.task_id, index, channel) * span;
    let elapsed = (time_seconds.max(0.0) as f32 * speed).rem_euclid(span);
    let depth = (initial - elapsed).rem_euclid(span);

    near + depth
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
