//! Viewport weather rendering driven by authored `RainEffect` flow state.

pub(crate) mod geometry;

use bevy::camera::Camera3d;
use bevy::ecs::system::SystemParam;
use bevy::mesh::{Indices, Mesh};
use bevy::prelude::{
    AlphaMode, Assets, Color, Commands, Entity, Handle, Mesh3d, MeshMaterial3d, Projection, Query,
    Res, ResMut, Resource, StandardMaterial, Time, Transform, Visibility, With,
};
use igix_render::EffectArtHandles;

use crate::effect_mesh::empty_triangle_mesh;
use crate::gameplay::ViewerGameplay;

pub(crate) use geometry::{WeatherBatch, WeatherCamera, build_weather_batch};

/// Mutable ECS command and asset bundle used while spawning weather meshes.
#[derive(SystemParam)]
pub(crate) struct WeatherDrawContext<'w, 's> {
    /// Entity command queue for spawned weather meshes.
    commands: Commands<'w, 's>,

    /// Mesh asset collection receiving generated weather geometry.
    meshes: ResMut<'w, Assets<Mesh>>,

    /// Material asset collection receiving weather materials.
    materials: ResMut<'w, Assets<StandardMaterial>>,
}

/// Per-frame spawned weather meshes and owned GPU assets.
#[derive(Resource, Default)]
pub(crate) struct WeatherVisuals {
    /// Spawned weather entities.
    entities: Vec<Entity>,

    /// Weather materials created for the previous frame.
    materials: Vec<Handle<StandardMaterial>>,

    /// Weather meshes created for the previous frame.
    meshes: Vec<Handle<Mesh>>,
}

/// Rebuilds viewport weather geometry from active `RainEffect` states.
pub(crate) fn update_weather_effects(
    gameplay: Option<Res<ViewerGameplay>>,
    art: Option<Res<EffectArtHandles>>,
    time: Res<Time>,
    cameras: Query<(&Transform, Option<&Projection>), With<Camera3d>>,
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

    let camera = weather_camera(&gameplay, &cameras);
    let time_seconds = time.elapsed_secs_f64();
    let snow_image = art.as_deref().and_then(|art| art.snow.clone());

    for state in &states {
        let Some(batch) = build_weather_batch(state, &camera, time_seconds) else {
            continue;
        };
        let mesh = weather_mesh(&batch);
        let mesh_handle = assets.meshes.add(mesh);
        let material_handle = assets
            .materials
            .add(weather_material(if batch.uses_snow_texture {
                snow_image.clone()
            } else {
                None
            }));
        let entity = assets
            .commands
            .spawn((
                Mesh3d(mesh_handle.clone()),
                MeshMaterial3d(material_handle.clone()),
                Transform::default(),
                Visibility::default(),
            ))
            .id();

        visuals.entities.push(entity);
        visuals.materials.push(material_handle);
        visuals.meshes.push(mesh_handle);
    }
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

/// Builds the active weather camera from gameplay or the viewer camera query.
fn weather_camera(
    gameplay: &ViewerGameplay,
    cameras: &Query<(&Transform, Option<&Projection>), With<Camera3d>>,
) -> WeatherCamera {
    if !gameplay.free_fly {
        let transform = gameplay.render_camera().transform;
        let projection = cameras.iter().find_map(|(_, projection)| projection);

        return WeatherCamera::from_transform(&transform, projection);
    }

    cameras
        .iter()
        .next()
        .map(|(transform, projection)| WeatherCamera::from_transform(transform, projection))
        .unwrap_or_else(|| WeatherCamera::from_transform(&Transform::IDENTITY, None))
}

/// Converts one weather geometry batch into an uploadable Bevy mesh.
fn weather_mesh(batch: &WeatherBatch) -> Mesh {
    let mut mesh = empty_triangle_mesh();

    mesh.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        batch
            .positions
            .iter()
            .map(|point| point.to_array())
            .collect::<Vec<_>>(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        batch
            .normals
            .iter()
            .map(|normal| normal.to_array())
            .collect::<Vec<_>>(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        batch.uvs.iter().map(|uv| uv.to_array()).collect::<Vec<_>>(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_COLOR,
        batch
            .colours
            .iter()
            .map(|colour| colour.to_array())
            .collect::<Vec<_>>(),
    );
    mesh.insert_indices(Indices::U32(batch.indices.clone()));

    mesh
}

/// Builds the unlit weather material selecting optional snow texture sampling.
fn weather_material(snow_image: Option<Handle<bevy::image::Image>>) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: snow_image,
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        double_sided: true,
        ..StandardMaterial::default()
    }
}
