//! Host presentation of transient gameplay combat effects.
//!
//! Smoke, explosions, impacts, decals and tracers consume gameplay descriptors
//! and decoded LOOP effect art. Untextured white-quad fallbacks remain for
//! missing-art fixtures, synthetic roots and engine-only presentation values.

pub(crate) mod geometry;
mod parts;

use bevy::camera::Camera3d;
use bevy::ecs::query::QueryData;
use bevy::ecs::system::SystemParam;
use bevy::mesh::Mesh;
use bevy::prelude::{
    Assets, Camera, Commands, Entity, Handle, Image, Mesh3d, MeshMaterial3d, Projection, Query,
    Res, ResMut, Resource, Transform, Visibility, With,
};
use igix_gameplay::ColorRgb;
use igix_render::{EffectArtHandles, EffectMaterial};

use crate::effect_policy::{effect_sort_bias, order_effect_descriptors};
use geometry::{EffectCameraView, unit_quad_mesh};
use parts::EffectParts;

use crate::gameplay::ViewerGameplay;

/// Engine fallback explosion tint when no authored fireball texture resolves.
pub(crate) const ENGINE_EXPLOSION_FALLBACK_COLOUR: ColorRgb = ColorRgb {
    red: 1.0,
    green: 0.35,
    blue: 0.05,
};

/// Engine fallback explosion alpha without authored descriptor opacity.
pub(crate) const ENGINE_EXPLOSION_FALLBACK_ALPHA: f32 = 0.55;

/// Engine fallback minimum explosion card size in metres.
pub(crate) const ENGINE_EXPLOSION_MIN_SCALE: f32 = 0.05;

/// Engine fallback minimum impact card size in metres.
pub(crate) const ENGINE_IMPACT_MIN_SCALE: f32 = 0.03;

/// Engine fallback lethal impact flash alpha.
pub(crate) const ENGINE_IMPACT_LETHAL_ALPHA: f32 = 0.9;

/// Engine fallback non-lethal impact flash alpha.
pub(crate) const ENGINE_IMPACT_FLASH_ALPHA: f32 = 0.75;

/// Engine fallback decal tint when no authored decal texture resolves.
pub(crate) const ENGINE_DECAL_FALLBACK_COLOUR: ColorRgb = ColorRgb {
    red: 0.12,
    green: 0.12,
    blue: 0.12,
};

/// Engine fallback decal alpha multiplier for translucent bullet holes.
pub(crate) const ENGINE_DECAL_FALLBACK_ALPHA: f32 = 0.85;

/// Engine fallback surface offset preventing decal z-fighting in metres.
pub(crate) const ENGINE_DECAL_SURFACE_OFFSET: f32 = 0.01;

/// Engine fallback tracer cross-section thickness in metres.
pub(crate) const ENGINE_TRACER_THICKNESS: f32 = 0.025;

/// Converts a unit billboard half-extent into its full card side length.
const ENGINE_BILLBOARD_DIAMETER_SCALE: f32 = 2.0;

/// Active camera components used for effect screen-size projection.
#[derive(QueryData)]
pub(crate) struct EffectCameraQuery {
    /// Active camera transform.
    pub transform: &'static Transform,

    /// Optional active camera projection.
    pub projection: Option<&'static Projection>,

    /// Optional active camera component carrying viewport dimensions.
    pub camera: Option<&'static Camera>,
}

/// Mutable ECS command and asset bundle used while spawning effect visuals.
#[derive(SystemParam)]
pub(crate) struct EffectDrawContext<'w, 's> {
    /// Entity command queue for spawned effect visuals.
    commands: Commands<'w, 's>,

    /// Mesh asset collection receiving tracer ribbon meshes.
    meshes: ResMut<'w, Assets<Mesh>>,

    /// Material asset collection receiving descriptor effect materials.
    materials: ResMut<'w, Assets<EffectMaterial>>,
}

/// Reusable meshes, materials and spawned entities for transient effects.
#[derive(Resource, Default)]
pub(crate) struct CombatEffectVisuals {
    /// Shared unit quad mesh used by billboard cards and decal quads.
    quad_mesh: Option<Handle<Mesh>>,

    /// Entities spawned for the previous frame's descriptors.
    entities: Vec<Entity>,

    /// Per-descriptor materials created for the previous frame.
    owned_materials: Vec<Handle<EffectMaterial>>,

    /// Per-descriptor dynamic meshes created for the previous frame.
    owned_meshes: Vec<Handle<Mesh>>,
}

/// Per-frame spawned effect entities and their owned GPU assets.
struct SpawnedEffectFrame {
    /// Entities created for the current descriptor set, in emission order.
    entities: Vec<Entity>,

    /// Materials created for descriptors that produced a visible effect.
    owned_materials: Vec<Handle<EffectMaterial>>,

    /// Dynamic tracer mesh handles created for the current frame.
    owned_meshes: Vec<Handle<Mesh>>,
}

/// One spawned effect entity and its per-frame owned assets.
struct SpawnedEffect {
    /// Spawned ECS entity.
    entity: Entity,

    /// Material created for this descriptor.
    material: Handle<EffectMaterial>,

    /// Dynamic mesh created for a tracer ribbon when required.
    mesh: Option<Handle<Mesh>>,
}

/// Rebuilds visible combat effect entities from gameplay descriptors.
pub(crate) fn update_combat_effects(
    gameplay: Option<Res<ViewerGameplay>>,
    art: Option<Res<EffectArtHandles>>,
    mut visuals: ResMut<CombatEffectVisuals>,
    cameras: Query<EffectCameraQuery, With<Camera3d>>,
    mut assets: EffectDrawContext<'_, '_>,
) {
    let _span = tracing::trace_span!("host_combat_effects").entered();
    let camera = active_effect_view(gameplay.as_deref(), &cameras);
    let descriptors = gameplay
        .as_deref()
        .map_or_else(Vec::new, |gameplay| gameplay.session.effect_descriptors());
    let descriptors = order_effect_descriptors(descriptors);
    let entities = std::mem::take(&mut visuals.entities);
    let materials = std::mem::take(&mut visuals.owned_materials);
    let meshes = std::mem::take(&mut visuals.owned_meshes);

    despawn_visuals(&mut assets, entities, materials, meshes);
    ensure_visual_assets(&mut visuals, &mut assets);

    let Some(quad_mesh) = visuals.quad_mesh.clone() else {
        return;
    };
    let Some(fallback_image) = art.as_deref().and_then(|art| art.fallback_image.clone()) else {
        return;
    };
    let frame = spawn_effect_descriptors(
        descriptors,
        art.as_deref(),
        &camera,
        &quad_mesh,
        fallback_image,
        &mut assets,
    );

    visuals.entities = frame.entities;
    visuals.owned_materials = frame.owned_materials;
    visuals.owned_meshes = frame.owned_meshes;
}

/// Builds and spawns one frame of effect entities in descriptor emission order.
fn spawn_effect_descriptors(
    descriptors: Vec<igix_gameplay::systems::EffectDescriptor>,
    art: Option<&EffectArtHandles>,
    camera: &EffectCameraView,
    quad_mesh: &Handle<Mesh>,
    fallback_image: Handle<Image>,
    assets: &mut EffectDrawContext<'_, '_>,
) -> SpawnedEffectFrame {
    let mut entities = Vec::with_capacity(descriptors.len());
    let mut owned_materials = Vec::with_capacity(descriptors.len());
    let mut owned_meshes = Vec::new();

    for (order_index, descriptor) in descriptors.into_iter().enumerate() {
        let Some(mut parts) = EffectParts::build(descriptor, art, camera, fallback_image.clone())
        else {
            continue;
        };
        let sort_bias = effect_sort_bias(&camera.transform, parts.sort_center, order_index);

        parts.material.set_sort_bias(sort_bias);

        let Some(spawned) = spawn_effect(assets, quad_mesh, parts) else {
            continue;
        };

        entities.push(spawned.entity);
        owned_materials.push(spawned.material);

        if let Some(mesh) = spawned.mesh {
            owned_meshes.push(mesh);
        }
    }

    SpawnedEffectFrame {
        entities,
        owned_materials,
        owned_meshes,
    }
}

/// Resolves the active camera transform, vertical tangent and viewport height.
fn active_effect_view(
    gameplay: Option<&ViewerGameplay>,
    cameras: &Query<EffectCameraQuery, With<Camera3d>>,
) -> EffectCameraView {
    let selected = cameras.iter().next();
    let transform = gameplay.filter(|gameplay| !gameplay.free_fly).map_or_else(
        || {
            selected
                .as_ref()
                .map_or(Transform::IDENTITY, |view| *view.transform)
        },
        |gameplay| gameplay.render_camera().transform,
    );
    let tan_half_fov_y = selected.as_ref().and_then(|view| match view.projection {
        Some(Projection::Perspective(perspective)) => Some((perspective.fov * 0.5).tan().max(0.01)),
        _ => None,
    });
    let viewport_height = selected.as_ref().and_then(|view| {
        view.camera
            .and_then(Camera::logical_viewport_size)
            .map(|size| size.y)
            .filter(|height| *height > 0.0)
    });

    EffectCameraView {
        transform,
        tan_half_fov_y,
        viewport_height,
    }
}

/// Removes entities and owned assets from the previous frame.
fn despawn_visuals(
    assets: &mut EffectDrawContext<'_, '_>,
    entities: Vec<Entity>,
    materials: Vec<Handle<EffectMaterial>>,
    meshes: Vec<Handle<Mesh>>,
) {
    for entity in entities {
        assets.commands.entity(entity).despawn();
    }

    for material in materials {
        assets.materials.remove(&material);
    }

    for mesh in meshes {
        assets.meshes.remove(&mesh);
    }
}

/// Ensures shared quad and fallback image assets exist.
fn ensure_visual_assets(visuals: &mut CombatEffectVisuals, assets: &mut EffectDrawContext<'_, '_>) {
    if visuals.quad_mesh.is_none() {
        visuals.quad_mesh = Some(assets.meshes.add(unit_quad_mesh()));
    }
}

/// Creates one effect entity from built descriptor parts.
fn spawn_effect(
    assets: &mut EffectDrawContext<'_, '_>,
    quad_mesh: &Handle<Mesh>,
    parts: EffectParts,
) -> Option<SpawnedEffect> {
    let (mesh, owned_mesh) = if let Some(mesh) = parts.mesh {
        let handle = assets.meshes.add(mesh);

        (handle.clone(), Some(handle))
    } else {
        (quad_mesh.clone(), None)
    };
    let material = assets.materials.add(parts.material);
    let entity = assets
        .commands
        .spawn((
            Mesh3d(mesh),
            MeshMaterial3d(material.clone()),
            parts.transform,
            Visibility::default(),
        ))
        .id();

    Some(SpawnedEffect {
        entity,
        material,
        mesh: owned_mesh,
    })
}
