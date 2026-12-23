//! Viewport weather rendering driven by authored `RainEffect` flow state.

pub(crate) mod geometry;
mod terrain;

use std::collections::HashMap;

use bevy::camera::Camera3d;
use bevy::ecs::system::SystemParam;
use bevy::mesh::{Indices, Mesh};
use bevy::prelude::{
    Assets, Commands, Entity, Handle, Mesh3d, MeshMaterial3d, Projection, Query, Res, ResMut,
    Resource, Time, Transform, Visibility, With,
};
use igix_gameplay::flow::WeatherState;
use igix_gameplay::player::{CollisionWorld, WorldVector};
use igix_render::{EffectArtHandles, EffectMaterial, EffectTint, EffectUvRect};

use crate::effect_mesh::empty_triangle_mesh;
use crate::effect_policy::{EffectRenderPolicy, active_effect_camera, weather_sort_bias};
use crate::gameplay::ViewerGameplay;

pub(crate) use geometry::{WeatherBatch, WeatherCamera};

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

/// Per-frame spawned weather meshes and owned GPU assets.
#[derive(Resource, Default)]
pub(crate) struct WeatherVisuals {
    /// Spawned weather entities.
    entities: Vec<Entity>,

    /// Weather materials created for the previous frame.
    materials: Vec<Handle<EffectMaterial>>,

    /// Weather meshes created for the previous frame.
    meshes: Vec<Handle<Mesh>>,
}

/// Rebuilds viewport weather geometry from active `RainEffect` states.
pub(crate) fn update_weather_effects(
    gameplay: Option<Res<ViewerGameplay>>,
    art: Option<Res<EffectArtHandles>>,
    time: Res<Time>,
    cameras: Query<&Transform, With<Camera3d>>,
    projections: Query<&Projection, With<Camera3d>>,
    mut visuals: ResMut<WeatherVisuals>,
    mut assets: WeatherDrawContext<'_, '_>,
) {
    let _span = tracing::trace_span!("host_weather_effects").entered();
    clear_weather(&mut visuals, &mut assets);

    let Some(gameplay) = gameplay else {
        return;
    };

    let states = gameplay.session.weather_states();

    if states.is_empty() {
        return;
    }

    let camera_transform = active_effect_camera(Some(&gameplay), &cameras);
    let projection = projections.iter().next();
    let Some(camera) = WeatherCamera::from_view(&camera_transform, projection) else {
        return;
    };
    let time_seconds = time.elapsed_secs_f64();
    let snow_image = art.as_deref().and_then(|art| art.snow.clone());
    let fallback_image = art
        .as_deref()
        .and_then(|art| art.fallback_image.clone())
        .unwrap_or_default();

    let frame = WeatherFrame {
        camera: &camera,
        time_seconds,
        camera_y: camera_transform.translation.y,
        collision: &gameplay.collision,
        snow_image: snow_image.as_ref(),
        fallback_image: &fallback_image,
    };

    for state in &states {
        spawn_weather_state(state, &frame, &mut visuals, &mut assets);
    }
}

/// Frame-level weather sampling inputs shared across active weather states.
struct WeatherFrame<'a> {
    /// Active camera snapshot for viewport projection.
    camera: &'a WeatherCamera,

    /// Current frame time in seconds.
    time_seconds: f64,

    /// Camera world height used for terrain probing.
    camera_y: f32,

    /// Collision world queried for terrain height probes.
    collision: &'a CollisionWorld,

    /// Optional snow texture handle from effect art.
    snow_image: Option<&'a Handle<bevy::image::Image>>,

    /// Fallback texture handle used when snow art is unavailable.
    fallback_image: &'a Handle<bevy::image::Image>,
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
    let Some(batch) =
        WeatherBatch::with_terrain(state, frame.camera, frame.time_seconds, terrain_probe)
    else {
        return;
    };
    let texture = if batch.uses_snow_texture {
        frame
            .snow_image
            .cloned()
            .unwrap_or_else(|| frame.fallback_image.clone())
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
    let mut meshes: HashMap<usize, Handle<Mesh>> = HashMap::new();
    let mut mesh_handles = Vec::new();
    let mut entities = Vec::with_capacity(batch.cells.len());

    for cell in &batch.cells {
        let mesh_handle = if let Some(handle) = meshes.get(&cell.particle_count) {
            handle.clone()
        } else {
            let handle = assets.meshes.add(weather_mesh(batch, cell.particle_count));

            meshes.insert(cell.particle_count, handle.clone());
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

/// Converts the leading particle prefix of one weather batch into an uploadable mesh.
fn weather_mesh(batch: &WeatherBatch, particle_count: usize) -> Mesh {
    let mut mesh = empty_triangle_mesh();
    let vertex_count = particle_count * 4;
    let index_count = particle_count * 6;

    mesh.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        batch.positions[..vertex_count]
            .iter()
            .map(|point| point.to_array())
            .collect::<Vec<_>>(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        batch.normals[..vertex_count]
            .iter()
            .map(|normal| normal.to_array())
            .collect::<Vec<_>>(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        batch.uvs[..vertex_count]
            .iter()
            .map(|uv| uv.to_array())
            .collect::<Vec<_>>(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_COLOR,
        batch.colours[..vertex_count]
            .iter()
            .map(|colour| colour.to_array())
            .collect::<Vec<_>>(),
    );
    mesh.insert_indices(Indices::U32(batch.indices[..index_count].to_vec()));

    mesh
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
