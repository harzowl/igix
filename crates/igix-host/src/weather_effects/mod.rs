//! Viewport weather rendering driven by authored `RainEffect` flow state.

pub(crate) mod geometry;
mod terrain;

use std::collections::HashMap;

use bevy::ecs::system::SystemParam;
use bevy::mesh::{Indices, Mesh};
use bevy::prelude::{
    Assets, Commands, Entity, Handle, Mesh3d, MeshMaterial3d, Projection, Query, Res, ResMut,
    Resource, Time, Transform, Visibility,
};
use igix_gameplay::flow::WeatherState;
use igix_gameplay::player::{CollisionWorld, WorldVector};
use igix_render::{EffectArtHandles, EffectMaterial, EffectTint, EffectUvRect};

use crate::effect_mesh::{empty_line_list_mesh, empty_triangle_mesh};
use crate::effect_policy::{
    ActiveCameraFilter, EffectRenderPolicy, active_effect_camera, weather_sort_bias,
};
use crate::gameplay::ViewerGameplay;

pub(crate) use geometry::{WeatherBatch, WeatherCamera, WeatherParticleSimulation};

/// Host-local viewport visibility adapter for authored weather state.
pub(crate) trait WeatherOpacity {
    /// Returns the effective weather opacity from authored alpha and active fade.
    fn weather_opacity(&self) -> f32;
}

impl WeatherOpacity for WeatherState {
    fn weather_opacity(&self) -> f32 {
        (self.overlay.rain_alpha.clamp(0.0, 1.0) * self.overlay.fade.clamp(0.0, 1.0))
            .clamp(0.0, 1.0)
    }
}

pub(crate) use terrain::WeatherProbeBand;

#[cfg(test)]
pub(crate) use terrain::WeatherCellPlacement;

#[cfg(test)]
pub(crate) use terrain::WeatherTracelineProbeRaw;

#[cfg(test)]
pub(crate) use terrain::weather_cell_pitch;

/// Mutable ECS command and asset bundle used while spawning weather meshes.
#[derive(SystemParam)]
pub(crate) struct WeatherDrawContext<'w, 's> {
    /// Entity command queue for spawned weather meshes.
    commands: Commands<'w, 's>,

    /// Mesh asset collection receiving generated weather geometry.
    meshes: ResMut<'w, Assets<Mesh>>,

    /// Material asset collection receiving weather materials.
    materials: ResMut<'w, Assets<EffectMaterial>>,
}

/// One task's persistent weather particle simulation and tick accumulator.
#[derive(Default)]
struct WeatherSimulationState {
    /// Recovered stateful weather particle simulation.
    particles: WeatherParticleSimulation,

    /// Fractional 30 Hz task ticks pending the next simulation step.
    tick_accumulator: f64,
}

/// Per-frame spawned weather meshes, persistent simulations and owned GPU assets.
#[derive(Resource, Default)]
pub(crate) struct WeatherVisuals {
    /// Spawned weather entities.
    entities: Vec<Entity>,

    /// Weather materials created for the previous frame.
    materials: Vec<Handle<EffectMaterial>>,

    /// Weather meshes created for the previous frame.
    meshes: Vec<Handle<Mesh>>,

    /// Persistent particle simulations keyed by authored `RainEffect` task id.
    simulations: HashMap<i32, WeatherSimulationState>,

    /// Last observed gameplay mission revision for simulation resets.
    mission_revision: Option<u64>,
}

/// Clears persistent weather simulations when a new mission run begins.
fn sync_mission_revision(visuals: &mut WeatherVisuals, mission_revision: u64) {
    if visuals.mission_revision == Some(mission_revision) {
        return;
    }

    visuals.mission_revision = Some(mission_revision);
    visuals.simulations.clear();
}

/// Rebuilds viewport weather geometry from active `RainEffect` states.
pub(crate) fn update_weather_effects(
    gameplay: Option<Res<ViewerGameplay>>,
    art: Option<Res<EffectArtHandles>>,
    time: Res<Time>,
    cameras: Query<&Transform, ActiveCameraFilter>,
    projections: Query<&Projection, ActiveCameraFilter>,
    mut visuals: ResMut<WeatherVisuals>,
    mut assets: WeatherDrawContext<'_, '_>,
) {
    let _span = tracing::trace_span!("host_weather_effects").entered();
    clear_weather(&mut visuals, &mut assets);

    let Some(gameplay) = gameplay else {
        visuals.mission_revision = None;

        return;
    };

    sync_mission_revision(&mut visuals, gameplay.session.mission_revision());

    let states = gameplay.session.weather_states();

    if states.is_empty() {
        return;
    }

    spawn_weather_states(
        &gameplay,
        &states,
        art.as_deref(),
        time.delta_secs_f64(),
        &cameras,
        &projections,
        &mut visuals,
        &mut assets,
    );
}

/// Spawns active weather geometry from the current camera and mission state.
fn spawn_weather_states(
    gameplay: &ViewerGameplay,
    states: &[WeatherState],
    art: Option<&EffectArtHandles>,
    delta_seconds: f64,
    cameras: &Query<&Transform, ActiveCameraFilter>,
    projections: &Query<&Projection, ActiveCameraFilter>,
    visuals: &mut WeatherVisuals,
    assets: &mut WeatherDrawContext<'_, '_>,
) {
    let camera_transform = active_effect_camera(Some(gameplay), cameras);
    let projection = projections.iter().next();
    let Some(camera) = WeatherCamera::from_view(&camera_transform, projection) else {
        return;
    };
    let snow_image = art.and_then(|art| art.snow.clone());
    let fallback_image = art
        .and_then(|art| art.fallback_image.clone())
        .unwrap_or_default();
    let frame = WeatherFrame {
        camera: &camera,
        delta_seconds,
        camera_y: camera_transform.translation.y,
        collision: &gameplay.collision,
        snow_image: snow_image.as_ref(),
        fallback_image: &fallback_image,
    };

    prune_inactive_simulations(&mut visuals.simulations, states);

    for state in states {
        spawn_weather_state(state, &frame, visuals, assets);
    }
}

/// Drops simulations for weather tasks that no longer exist.
fn prune_inactive_simulations(
    simulations: &mut HashMap<i32, WeatherSimulationState>,
    states: &[WeatherState],
) {
    simulations.retain(|task_id, _| states.iter().any(|state| state.task_id == *task_id));
}

/// Frame-level weather sampling inputs shared across active weather states.
struct WeatherFrame<'a> {
    /// Active camera snapshot for viewport projection.
    camera: &'a WeatherCamera,

    /// Real elapsed frame time in seconds.
    delta_seconds: f64,

    /// Camera world height used for terrain probing.
    camera_y: f32,

    /// Collision world queried for terrain height probes.
    collision: &'a CollisionWorld,

    /// Optional snow texture handle from effect art.
    snow_image: Option<&'a Handle<bevy::image::Image>>,

    /// Fallback texture handle used when snow art is unavailable.
    fallback_image: &'a Handle<bevy::image::Image>,
}

/// Advances one task simulation by real frame time in recovered 30 Hz ticks.
fn advance_simulation(
    state: &WeatherState,
    delta_seconds: f64,
    simulations: &mut HashMap<i32, WeatherSimulationState>,
) -> WeatherParticleSimulation {
    let entry = simulations.entry(state.task_id).or_default();

    if state.weather_opacity() > 0.0 && state.overlay.fade > 0.0 {
        entry.tick_accumulator += delta_seconds.max(0.0) * 30.0;

        let ticks = entry.tick_accumulator.floor() as u32;

        entry.tick_accumulator -= f64::from(ticks);

        for _ in 0..ticks {
            entry.particles.step(state.overlay.is_rain);
        }
    }

    entry.particles.clone()
}

/// Spawns one authored weather state batch and records its owned visual assets.
fn spawn_weather_state(
    state: &WeatherState,
    frame: &WeatherFrame<'_>,
    visuals: &mut WeatherVisuals,
    assets: &mut WeatherDrawContext<'_, '_>,
) {
    let terrain_probe = |x: f32, z: f32, band: WeatherProbeBand| {
        collision_terrain_height(frame.collision, x, z, band, frame.camera_y)
    };
    let simulation = advance_simulation(state, frame.delta_seconds, &mut visuals.simulations);
    let Some(batch) =
        WeatherBatch::with_simulation(state, frame.camera, &simulation, terrain_probe)
    else {
        return;
    };
    let texture = if batch.uses_snow_texture {
        let Some(snow) = frame.snow_image else {
            tracing::warn!("viewport weather skipped: missing authored snow texture");

            return;
        };

        snow.clone()
    } else {
        frame.fallback_image.clone()
    };
    let spawned = spawn_weather_batch(&batch, texture, assets);

    visuals.entities.extend(spawned.entities);
    visuals.materials.push(spawned.material);
    visuals.meshes.extend(spawned.meshes);
}

/// Spawned weather cell entities sharing one local mesh and material.
struct SpawnedWeather {
    /// Spawned ECS entities for all terrain cell slabs.
    entities: Vec<Entity>,

    /// Material created for this batch.
    material: Handle<EffectMaterial>,

    /// Prefix meshes created for this batch.
    meshes: Vec<Handle<Mesh>>,
}

/// Uploads prefix meshes and spawns one translated entity per visible cell slab.
fn spawn_weather_batch(
    batch: &WeatherBatch,
    texture: Handle<bevy::image::Image>,
    assets: &mut WeatherDrawContext<'_, '_>,
) -> SpawnedWeather {
    let mut material = weather_material(texture);

    material.set_sort_bias(weather_sort_bias());

    let material_handle = assets.materials.add(material);
    let mut meshes: HashMap<(usize, usize), Handle<Mesh>> = HashMap::new();
    let mut mesh_handles = Vec::new();
    let mut entities = Vec::with_capacity(batch.cells.len());

    for cell in &batch.cells {
        let key = (cell.bucket, cell.particle_count);
        let mesh_handle = if let Some(handle) = meshes.get(&key) {
            handle.clone()
        } else {
            let handle = assets
                .meshes
                .add(weather_mesh(batch, cell.bucket, cell.particle_count));

            meshes.insert(key, handle.clone());
            mesh_handles.push(handle.clone());

            handle
        };
        let entity = assets
            .commands
            .spawn((
                Mesh3d(mesh_handle),
                MeshMaterial3d(material_handle.clone()),
                Transform::from_translation(cell.translation),
                Visibility::default(),
            ))
            .id();

        entities.push(entity);
    }

    SpawnedWeather {
        entities,
        material: material_handle,
        meshes: mesh_handles,
    }
}

/// Probes terrain height in one world column inside the authored traceline band.
#[must_use]
pub(crate) fn collision_terrain_height(
    collision: &CollisionWorld,
    x: f32,
    z: f32,
    band: WeatherProbeBand,
    camera_y: f32,
) -> Option<f32> {
    let start = WorldVector::new(
        f64::from(x),
        f64::from(camera_y + band.above_camera),
        f64::from(z),
    );
    let end = WorldVector::new(
        f64::from(x),
        f64::from(camera_y - band.below_camera),
        f64::from(z),
    );

    collision
        .segment_hit(start, end)
        .map(|hit| hit.point.y as f32)
}

/// Despawns previous weather entities and removes their owned assets.
fn clear_weather(visuals: &mut WeatherVisuals, assets: &mut WeatherDrawContext<'_, '_>) {
    for entity in std::mem::take(&mut visuals.entities) {
        assets.commands.entity(entity).despawn();
    }

    for material in std::mem::take(&mut visuals.materials) {
        assets.materials.remove(&material);
    }

    for mesh in std::mem::take(&mut visuals.meshes) {
        assets.meshes.remove(&mesh);
    }
}

/// Converts one bucket's leading particle prefix into an uploadable mesh.
pub(crate) fn weather_mesh(batch: &WeatherBatch, bucket: usize, particle_count: usize) -> Mesh {
    let range = batch.buckets.get(bucket).copied().unwrap_or_default();
    let vertices_per_particle = if batch.uses_snow_texture { 4 } else { 2 };
    let vertex_count = particle_count * vertices_per_particle;
    let vertex_end = (range.vertex_start + vertex_count).min(batch.positions.len());
    let mut mesh = if batch.uses_snow_texture {
        empty_triangle_mesh()
    } else {
        empty_line_list_mesh()
    };

    insert_weather_attributes(&mut mesh, batch, range.vertex_start, vertex_end);

    if batch.uses_snow_texture {
        let index_count = particle_count * 6;
        let index_end = (range.index_start + index_count).min(batch.indices.len());
        let index_slice = range.index_start..index_end;

        mesh.insert_indices(Indices::U32(batch.indices[index_slice].to_vec()));
    }

    mesh
}

/// Inserts weather vertex position, normal, UV and colour attributes.
fn insert_weather_attributes(mesh: &mut Mesh, batch: &WeatherBatch, start: usize, end: usize) {
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        batch.positions[start..end]
            .iter()
            .map(|point| point.to_array())
            .collect::<Vec<_>>(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        batch.normals[start..end]
            .iter()
            .map(|normal| normal.to_array())
            .collect::<Vec<_>>(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        batch.uvs[start..end]
            .iter()
            .map(|uv| uv.to_array())
            .collect::<Vec<_>>(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_COLOR,
        batch.colours[start..end]
            .iter()
            .map(|colour| colour.to_array())
            .collect::<Vec<_>>(),
    );
}

/// Builds the unlit weather material using the explicit weather render policy.
fn weather_material(texture: Handle<bevy::image::Image>) -> EffectMaterial {
    EffectRenderPolicy::weather().material(
        texture,
        EffectTint {
            red: 1.0,
            green: 1.0,
            blue: 1.0,
            alpha: 1.0,
        },
        EffectUvRect::FULL,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mission_revision_clears_persistent_weather_simulations() {
        let mut visuals = WeatherVisuals::default();

        sync_mission_revision(&mut visuals, 1);
        visuals
            .simulations
            .insert(7, WeatherSimulationState::default());
        sync_mission_revision(&mut visuals, 1);
        assert!(visuals.simulations.contains_key(&7));
        sync_mission_revision(&mut visuals, 2);
        assert!(visuals.simulations.is_empty());
    }
}
