//! Viewport weather mesh generation driven by authored `RainEffect` flow state.

use bevy::math::{Vec2, Vec3, Vec4};
use igix_gameplay::flow::WeatherState;
use igix_gameplay::random::PseudoRandomState;

use super::WeatherOpacity;
use super::terrain::{SLAB_SPAN_METRES, WeatherCellPlacement, WeatherProbeBand, WeatherSlabCounts};
use crate::effect_mesh::QuadUvCorners;

/// Raw engine units in one render-local metre.
use super::terrain::RAW_UNITS_PER_METRE;

/// Recovered viewport weather particle capacity (`0x50`).
pub(super) const WEATHER_PARTICLE_CAPACITY: usize = 80;

/// Recovered snow particle depth step in raw units per 30 Hz tick.
const SNOW_DEPTH_STEP_RAW: f32 = 204.8;

/// Recovered rain particle depth step in raw units per 30 Hz tick.
const RAIN_DEPTH_STEP_RAW: f32 = 2048.0;

/// Recovered weather particle depth wrap span in raw units.
const WEATHER_DEPTH_WRAP_RAW: f32 = 24576.0;

/// Recovered weather particle lateral wrap span in raw units.
const WEATHER_SIDE_WRAP_RAW: f32 = 10_895.360_351_562_5;

/// Recovered weather particle spawn accumulator threshold in raw units.
const WEATHER_SPAWN_THRESHOLD_RAW: f32 = 307.200_012_207_031_25;

/// Recovered snow particle minimum lifetime in 30 Hz ticks.
const WEATHER_SNOW_LIFETIME_MIN: i32 = 30;

/// Recovered random snow particle lifetime span in 30 Hz ticks.
const WEATHER_SNOW_LIFETIME_RANGE: u32 = 30;

/// Recovered snow lateral velocity scale in raw units per tick.
const WEATHER_VELOCITY_SCALE_RAW: f32 = 136.533_340_454_101_56;

/// Recovered rain line length in raw units at full fade.
const WEATHER_RAIN_LINE_LENGTH_RAW: f32 = 2048.0;

/// Recovered snow card half-size in raw units at full fade.
const WEATHER_SNOW_QUAD_HALF_SIZE_RAW: f32 = 81.92;

mod camera;

pub(crate) use camera::WeatherCamera;

/// One active weather particle in the recovered local cell coordinate space.
#[derive(Debug, Clone, PartialEq)]
struct WeatherParticle {
    /// Lateral local X coordinate in raw units.
    x: f32,

    /// Lateral local depth coordinate in raw units.
    y: f32,

    /// Vertical coordinate in raw units.
    z: f32,

    /// Remaining snow lifetime ticks.
    life: i32,

    /// Lateral X velocity in raw units per tick.
    velocity_x: f32,

    /// Lateral depth velocity in raw units per tick.
    velocity_y: f32,

    /// Render bucket selected at spawn and toggled at lateral wraps.
    bucket: u8,
}

/// Stateful recovered viewport weather particle simulation.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WeatherParticleSimulation {
    /// Active particles in spawn order.
    particles: Vec<WeatherParticle>,

    /// Deterministic generator shared by particle spawn and snow drift.
    random: PseudoRandomState,

    /// Fractional spawn accumulator in raw units.
    accumulator: f32,
}

impl Default for WeatherParticleSimulation {
    fn default() -> Self {
        Self {
            particles: Vec::with_capacity(WEATHER_PARTICLE_CAPACITY),
            random: PseudoRandomState::seeded(0),
            accumulator: 0.0,
        }
    }
}

impl WeatherParticleSimulation {
    /// Creates an empty weather particle simulation with the recovered seed.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Advances the particle simulation one recovered 30 Hz task tick.
    pub(crate) fn step(&mut self, is_rain: bool) {
        let depth_step = if is_rain {
            RAIN_DEPTH_STEP_RAW
        } else {
            SNOW_DEPTH_STEP_RAW
        };

        self.advance_particles(depth_step, !is_rain);
        self.accumulate_spawns(depth_step);
    }

    /// Moves existing particles and refreshes snow lifetimes and drift.
    fn advance_particles(&mut self, depth_step: f32, is_snow: bool) {
        for particle in &mut self.particles {
            particle.z -= depth_step;

            if particle.z < 0.0 {
                particle.z += WEATHER_DEPTH_WRAP_RAW;
            }

            if is_snow {
                advance_snow_particle(particle, &mut self.random);
            }
        }
    }

    /// Adds new particles while the recovered spawn accumulator exceeds the threshold.
    fn accumulate_spawns(&mut self, depth_step: f32) {
        let mut accumulator = depth_step + self.accumulator;

        self.accumulator = accumulator;

        while accumulator > WEATHER_SPAWN_THRESHOLD_RAW {
            if self.particles.len() >= WEATHER_PARTICLE_CAPACITY {
                return;
            }

            let x = self.random.next_unit() as f32 * WEATHER_SIDE_WRAP_RAW;
            let y = self.random.next_unit() as f32 * WEATHER_SIDE_WRAP_RAW;
            let bucket = self.random.bounded(4) as u8;

            self.particles.push(WeatherParticle {
                x,
                y,
                z: WEATHER_DEPTH_WRAP_RAW - depth_step,
                life: 0,
                velocity_x: 0.0,
                velocity_y: 0.0,
                bucket,
            });
            accumulator -= WEATHER_SPAWN_THRESHOLD_RAW;
            self.accumulator = accumulator;
        }
    }

    /// Returns particles ordered from highest to lowest local depth per bucket.
    fn bucket_samples(&self) -> Vec<Vec<WeatherParticleSample>> {
        let mut buckets: Vec<Vec<WeatherParticleSample>> = (0..4).map(|_| Vec::new()).collect();

        for particle in &self.particles {
            let bucket = usize::from(particle.bucket).min(3);

            buckets[bucket].push(sample_from_particle(particle));
        }

        for samples in &mut buckets {
            samples.sort_by(|left, right| {
                right
                    .height
                    .partial_cmp(&left.height)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
        }

        buckets
    }
}

/// Advances one snow particle lifetime, drift and lateral wrapping.
fn advance_snow_particle(particle: &mut WeatherParticle, random: &mut PseudoRandomState) {
    let mut life = particle.life - 1;

    if life < 0 {
        life = random.bounded(WEATHER_SNOW_LIFETIME_RANGE) as i32 + WEATHER_SNOW_LIFETIME_MIN;
        particle.velocity_x = (random.next_unit() as f32 - 0.5) * WEATHER_VELOCITY_SCALE_RAW;
        particle.velocity_y = (random.next_unit() as f32 - 0.5) * WEATHER_VELOCITY_SCALE_RAW;
    }

    particle.life = life;
    particle.x += particle.velocity_x;
    particle.y += particle.velocity_y;
    wrap_lateral_particle(particle, 0, 1);
    wrap_lateral_particle(particle, 1, 2);
}

/// Wraps one lateral snow coordinate and toggles its matching bucket bit.
fn wrap_lateral_particle(particle: &mut WeatherParticle, coordinate: u8, toggle_bit: u8) {
    if coordinate == 0 {
        if particle.x < 0.0 {
            particle.x += WEATHER_SIDE_WRAP_RAW;
            particle.bucket ^= toggle_bit;
        } else if particle.x > WEATHER_SIDE_WRAP_RAW {
            particle.x -= WEATHER_SIDE_WRAP_RAW;
            particle.bucket ^= toggle_bit;
        }

        return;
    }

    if particle.y < 0.0 {
        particle.y += WEATHER_SIDE_WRAP_RAW;
        particle.bucket ^= toggle_bit;
    } else if particle.y > WEATHER_SIDE_WRAP_RAW {
        particle.y -= WEATHER_SIDE_WRAP_RAW;
        particle.bucket ^= toggle_bit;
    }
}

/// One weather particle sample converted to local cell metres.
struct WeatherParticleSample {
    /// Local horizontal X offset in metres.
    lateral_x: f32,

    /// Local height above the slab base in metres.
    height: f32,

    /// Local horizontal Z offset in metres.
    lateral_z: f32,
}

/// Converts one raw simulation particle into centred cell-local metres.
fn sample_from_particle(particle: &WeatherParticle) -> WeatherParticleSample {
    let half_side = WEATHER_SIDE_WRAP_RAW * 0.5;

    WeatherParticleSample {
        lateral_x: (particle.x - half_side) / RAW_UNITS_PER_METRE,
        height: (particle.z / RAW_UNITS_PER_METRE).clamp(0.0, SLAB_SPAN_METRES),
        lateral_z: (particle.y - half_side) / RAW_UNITS_PER_METRE,
    }
}

/// Geometry range for one recovered weather render bucket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct WeatherBucketRange {
    /// First vertex index in the combined weather batch buffers.
    pub(crate) vertex_start: usize,

    /// Number of vertices in this bucket.
    pub(crate) vertex_count: usize,

    /// First index in the combined triangle index buffer.
    pub(crate) index_start: usize,

    /// Number of triangle indices in this bucket.
    pub(crate) index_count: usize,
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

    /// Local cell mesh triangle indices (empty for rain line lists).
    pub(crate) indices: Vec<u32>,

    /// Vertex and index ranges for the recovered render buckets.
    pub(crate) buckets: Vec<WeatherBucketRange>,

    /// Whether the batch selects the snow texture instead of rain lines.
    pub(crate) uses_snow_texture: bool,

    /// Terrain cell slab placements sharing this local particle mesh.
    pub(crate) cells: Vec<WeatherCellPlacement>,

    /// Authored traceline probe band around the active camera.
    pub(crate) probe: WeatherProbeBand,

    /// Cell-placement counts assigned to each terrain-relative depth slab.
    pub(crate) slab_counts: WeatherSlabCounts,
}

impl WeatherBatch {
    /// Builds one local weather mesh and terrain-clipped cell grid using flat ground.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn flat(
        state: &WeatherState,
        camera: &WeatherCamera,
        time_seconds: f64,
    ) -> Option<Self> {
        Self::with_terrain(state, camera, time_seconds, |_, _, _| Some(0.0))
    }

    /// Builds one weather mesh using an optional per-corner collision height probe.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn with_terrain<F>(
        state: &WeatherState,
        camera: &WeatherCamera,
        time_seconds: f64,
        terrain_height: F,
    ) -> Option<Self>
    where
        F: Fn(f32, f32, WeatherProbeBand) -> Option<f32>,
    {
        let ticks = (time_seconds.max(0.0) * 30.0).round() as u32;
        let mut simulation = WeatherParticleSimulation::new();

        for _ in 0..ticks {
            simulation.step(state.overlay.is_rain);
        }

        Self::with_simulation(state, camera, &simulation, terrain_height)
    }

    /// Builds one weather mesh from an existing stateful particle simulation.
    #[must_use]
    pub(crate) fn with_simulation<F>(
        state: &WeatherState,
        camera: &WeatherCamera,
        simulation: &WeatherParticleSimulation,
        terrain_height: F,
    ) -> Option<Self>
    where
        F: Fn(f32, f32, WeatherProbeBand) -> Option<f32>,
    {
        let opacity = state.weather_opacity();

        if opacity <= 0.0 || state.overlay.fade <= 0.0 {
            return None;
        }

        let probe = WeatherProbeBand::from_state(state);
        let bucket_samples = simulation.bucket_samples();
        let bucket_heights: Vec<Vec<f32>> = bucket_samples
            .iter()
            .map(|samples| samples.iter().map(|sample| sample.height).collect())
            .collect();
        let cells = camera.cell_placements(probe, &bucket_heights, &terrain_height);

        if cells.is_empty() {
            return None;
        }

        let mut slab_counts = WeatherSlabCounts::default();

        for cell in &cells {
            slab_counts.record(cell.slab);
        }

        let mut batch = empty_weather_batch(state, probe, cells, slab_counts);

        for (bucket, samples) in bucket_samples.iter().enumerate() {
            build_bucket(&mut batch, state, camera, opacity, bucket, samples);
        }

        Some(batch)
    }
}

/// Creates an empty local weather batch with preallocated cell mesh buffers.
fn empty_weather_batch(
    state: &WeatherState,
    probe: WeatherProbeBand,
    cells: Vec<WeatherCellPlacement>,
    slab_counts: WeatherSlabCounts,
) -> WeatherBatch {
    let vertex_capacity = WEATHER_PARTICLE_CAPACITY * 4;
    let index_capacity = WEATHER_PARTICLE_CAPACITY * 6;

    WeatherBatch {
        positions: Vec::with_capacity(vertex_capacity),
        normals: Vec::with_capacity(vertex_capacity),
        uvs: Vec::with_capacity(vertex_capacity),
        colours: Vec::with_capacity(vertex_capacity),
        indices: Vec::with_capacity(index_capacity),
        buckets: vec![WeatherBucketRange::default(); 4],
        uses_snow_texture: !state.overlay.is_rain,
        cells,
        probe,
        slab_counts,
    }
}

/// Builds one recovered render bucket's local particle geometry.
fn build_bucket(
    batch: &mut WeatherBatch,
    state: &WeatherState,
    camera: &WeatherCamera,
    opacity: f32,
    bucket_index: usize,
    samples: &[WeatherParticleSample],
) {
    let vertex_start = batch.positions.len();
    let index_start = batch.indices.len();

    for sample in samples {
        let context = WeatherLocalParticle {
            state,
            camera,
            center: Vec3::new(sample.lateral_x, sample.height, sample.lateral_z),
            opacity,
        };

        if state.overlay.is_rain {
            push_rain_particle(batch, &context);
        } else {
            push_snow_particle(batch, &context);
        }
    }

    batch.buckets[bucket_index] = WeatherBucketRange {
        vertex_start,
        vertex_count: batch.positions.len() - vertex_start,
        index_start,
        index_count: batch.indices.len() - index_start,
    };
}

/// One weather particle vertex with its local position and colour.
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

/// Shared local particle inputs used by rain and snow builders.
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

/// Appends one vertical rain line segment with fade-scaled length.
fn push_rain_particle(batch: &mut WeatherBatch, particle: &WeatherLocalParticle<'_>) {
    let fade = particle.state.overlay.fade.clamp(0.0, 1.0);
    let line_length = WEATHER_RAIN_LINE_LENGTH_RAW / RAW_UNITS_PER_METRE * fade;
    let bottom = particle.center;
    let top = particle.center + Vec3::Y * line_length;
    let normal = -particle.camera.snapshot.forward;

    batch.positions.extend([top, bottom]);
    batch.normals.extend([normal, normal]);
    batch.uvs.extend([Vec2::ZERO, Vec2::ZERO]);
    batch
        .colours
        .extend([weather_colour(0.0), weather_colour(particle.opacity)]);
}

/// Appends one fade-scaled camera-facing snow card quad.
fn push_snow_particle(batch: &mut WeatherBatch, particle: &WeatherLocalParticle<'_>) {
    let fade = particle.state.overlay.fade.clamp(0.0, 1.0);
    let half_size = WEATHER_SNOW_QUAD_HALF_SIZE_RAW / RAW_UNITS_PER_METRE * fade;
    let right = particle.camera.snapshot.right * half_size;
    let up = particle.camera.snapshot.up * half_size;
    let center = particle.center;
    let colour = weather_colour(particle.opacity);
    let quad = WeatherQuad {
        min_u_min_v: weather_quad_vertex(center - right - up, colour),
        max_u_min_v: weather_quad_vertex(center + right - up, colour),
        max_u_max_v: weather_quad_vertex(center + right + up, colour),
        min_u_max_v: weather_quad_vertex(center - right + up, colour),
    };

    append_quad(batch, -particle.camera.snapshot.forward, quad);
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
    let uv = QuadUvCorners::standard();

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
