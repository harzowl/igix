//! Host presentation of transient gameplay combat effects.

use bevy::prelude::{
    AlphaMode, Assets, Color, Commands, Cuboid, Entity, Handle, Mesh, Mesh3d, MeshMaterial3d, Res,
    ResMut, Resource, Sphere, StandardMaterial, Transform, Vec3, Visibility,
};
use igix_gameplay::systems::EffectDescriptor;

use crate::gameplay::ViewerGameplay;

/// Reusable meshes, materials and spawned entities for transient combat effects.
#[derive(Resource, Default)]
pub(crate) struct CombatEffectVisuals {
    /// Unit-radius sphere mesh shared by sprites, impacts and explosions.
    sphere: Option<Handle<Mesh>>,

    /// Unit cube mesh shared by tracer segments.
    cube: Option<Handle<Mesh>>,

    /// Unlit translucent material used by fired-shot tracer segments.
    tracer_material: Option<Handle<StandardMaterial>>,

    /// Unlit translucent material used by smoke sprite particles.
    smoke_material: Option<Handle<StandardMaterial>>,

    /// Unlit translucent material used by expanding explosion fireballs.
    explosion_material: Option<Handle<StandardMaterial>>,

    /// Unlit translucent material used by non-lethal hit impact flashes.
    impact_material: Option<Handle<StandardMaterial>>,

    /// Unlit translucent material used by lethal hit impact flashes.
    lethal_material: Option<Handle<StandardMaterial>>,

    /// Entities spawned for the previous frame's descriptors.
    entities: Vec<Entity>,
}

/// Rebuilds visible combat effect entities from gameplay effect descriptors.
pub(crate) fn update_combat_effects(
    gameplay: Option<Res<ViewerGameplay>>,
    mut visuals: ResMut<CombatEffectVisuals>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let _span = tracing::trace_span!("host_combat_effects").entered();
    let descriptors = gameplay
        .as_deref()
        .map_or_else(Vec::new, |gameplay| gameplay.session.effect_descriptors());
    let mut entities = std::mem::take(&mut visuals.entities);

    for entity in entities.drain(..) {
        commands.entity(entity).despawn();
    }

    ensure_visual_assets(&mut visuals, &mut meshes, &mut materials);

    for descriptor in descriptors {
        if let Some(entity) = spawn_effect_visual(&mut commands, &visuals, descriptor) {
            entities.push(entity);
        }
    }

    visuals.entities = entities;
}

/// Initializes shared primitive meshes and unlit effect materials once.
fn ensure_visual_assets(
    visuals: &mut CombatEffectVisuals,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    if visuals.sphere.is_some() {
        return;
    }

    visuals.sphere = Some(meshes.add(Sphere::new(1.0)));
    visuals.cube = Some(meshes.add(Cuboid::new(1.0, 1.0, 1.0)));
    visuals.tracer_material =
        Some(materials.add(effect_material(Color::srgba(1.0, 0.85, 0.25, 0.85))));
    visuals.smoke_material =
        Some(materials.add(effect_material(Color::srgba(0.35, 0.35, 0.35, 0.45))));
    visuals.explosion_material =
        Some(materials.add(effect_material(Color::srgba(1.0, 0.35, 0.05, 0.55))));
    visuals.impact_material =
        Some(materials.add(effect_material(Color::srgba(1.0, 0.8, 0.3, 0.8))));
    visuals.lethal_material =
        Some(materials.add(effect_material(Color::srgba(1.0, 0.12, 0.08, 0.85))));
}

/// Builds one unlit translucent material for a combat effect.
fn effect_material(color: Color) -> StandardMaterial {
    StandardMaterial {
        base_color: color,
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..StandardMaterial::default()
    }
}

/// Spawns one visible entity for a gameplay effect descriptor.
fn spawn_effect_visual(
    commands: &mut Commands,
    visuals: &CombatEffectVisuals,
    descriptor: EffectDescriptor,
) -> Option<Entity> {
    let (mesh, material, transform) = match descriptor {
        EffectDescriptor::Sprite {
            position,
            size,
            alpha,
            ..
        } => sprite_visual(visuals, position, size, alpha)?,
        EffectDescriptor::Explosion {
            position,
            expansion,
            radius,
        } => flash_visual(visuals, position, expansion, radius, 0.05, None)?,
        EffectDescriptor::Tracer { start, end, .. } => tracer_visual(visuals, start, end)?,
        EffectDescriptor::Impact {
            position,
            lethal,
            expansion,
            radius,
        } => flash_visual(visuals, position, expansion, radius, 0.03, Some(lethal))?,
    };

    Some(
        commands
            .spawn((
                Mesh3d(mesh),
                MeshMaterial3d(material),
                transform,
                Visibility::default(),
            ))
            .id(),
    )
}

/// Builds mesh, material and transform for one smoke particle.
fn sprite_visual(
    visuals: &CombatEffectVisuals,
    position: igix_gameplay::player::WorldVector,
    size: f32,
    alpha: f32,
) -> Option<(Handle<Mesh>, Handle<StandardMaterial>, Transform)> {
    let radius = (size * alpha.max(0.1) * 0.5).max(0.01);
    let transform =
        Transform::from_translation(world_vec(position)).with_scale(Vec3::splat(radius));

    Some((
        visuals.sphere.clone()?,
        visuals.smoke_material.clone()?,
        transform,
    ))
}

/// Builds mesh, material and transform for a sphere flash effect.
fn flash_visual(
    visuals: &CombatEffectVisuals,
    position: igix_gameplay::player::WorldVector,
    expansion: f32,
    radius: f32,
    minimum: f32,
    lethal: Option<bool>,
) -> Option<(Handle<Mesh>, Handle<StandardMaterial>, Transform)> {
    let scale = (radius * (0.25 + 0.75 * expansion)).max(minimum);
    let transform = Transform::from_translation(world_vec(position)).with_scale(Vec3::splat(scale));
    let material = match lethal {
        Some(true) => visuals.lethal_material.clone()?,
        Some(false) => visuals.impact_material.clone()?,
        None => visuals.explosion_material.clone()?,
    };

    Some((visuals.sphere.clone()?, material, transform))
}

/// Builds mesh, material and transform for one tracer segment.
fn tracer_visual(
    visuals: &CombatEffectVisuals,
    start: igix_gameplay::player::WorldVector,
    end: igix_gameplay::player::WorldVector,
) -> Option<(Handle<Mesh>, Handle<StandardMaterial>, Transform)> {
    let transform = tracer_transform(world_vec(start), world_vec(end))?;

    Some((
        visuals.cube.clone()?,
        visuals.tracer_material.clone()?,
        transform,
    ))
}

/// Builds a stretched cube transform spanning a tracer segment.
fn tracer_transform(start: Vec3, end: Vec3) -> Option<Transform> {
    let delta = end - start;
    let length = delta.length();

    if length <= 1.0e-4 {
        return None;
    }

    let direction = delta / length;
    let up = if direction.y.abs() > 0.95 {
        Vec3::X
    } else {
        Vec3::Y
    };
    let midpoint = (start + end) * 0.5;
    let scale = Vec3::new(0.025, 0.025, length);

    Some(
        Transform::from_translation(midpoint)
            .looking_at(end, up)
            .with_scale(scale),
    )
}

/// Converts one gameplay world point into a Bevy vector.
fn world_vec(position: igix_gameplay::player::WorldVector) -> Vec3 {
    Vec3::new(position.x as f32, position.y as f32, position.z as f32)
}

#[cfg(test)]
mod tests {
    use super::{effect_material, tracer_transform};
    use bevy::prelude::{AlphaMode, Color, Vec3};

    #[test]
    fn tracer_transform_spans_between_endpoints() {
        let start = Vec3::new(0.0, 1.0, 0.0);
        let end = Vec3::new(0.0, 1.0, -4.0);
        let transform = tracer_transform(start, end).expect("tracer transform");

        assert!((transform.translation.z + 2.0).abs() < 1.0e-5);
        assert!((transform.scale.z - 4.0).abs() < 1.0e-5);
        assert!(tracer_transform(start, start).is_none());
    }

    #[test]
    fn effect_materials_stay_unlit_and_blended() {
        let material = effect_material(Color::srgba(1.0, 0.5, 0.25, 0.5));

        assert!(material.unlit);
        assert_eq!(material.alpha_mode, AlphaMode::Blend);
    }
}
