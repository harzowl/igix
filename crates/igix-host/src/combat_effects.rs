//! Host presentation of transient gameplay combat effects.
//!
//! Geometry and colours come from gameplay effect descriptors where authored;
//! primitive meshes and fallback colours remain explicitly labelled engine
//! fallbacks until the LOOP sprite-card effect pass is ported.

use bevy::prelude::{
    AlphaMode, Assets, Color, Commands, Cuboid, Entity, Handle, Mesh, Mesh3d, MeshMaterial3d, Res,
    ResMut, Resource, Sphere, StandardMaterial, Transform, Vec3, Visibility,
};
use igix_gameplay::ColorRgb;
use igix_gameplay::player::WorldVector;
use igix_gameplay::systems::EffectDescriptor;

use crate::gameplay::ViewerGameplay;

/// Engine fallback explosion tint until authored effect colour data is wired.
const ENGINE_EXPLOSION_FALLBACK_COLOUR: Color = Color::srgba(1.0, 0.35, 0.05, 0.55);

/// Engine fallback minimum explosion flash scale in metres.
const ENGINE_EXPLOSION_MIN_SCALE: f32 = 0.05;

/// Engine fallback minimum impact flash scale in metres.
const ENGINE_IMPACT_MIN_SCALE: f32 = 0.03;

/// Engine fallback tracer cross-section thickness in metres.
const ENGINE_TRACER_THICKNESS: f32 = 0.025;

/// Engine fallback decal thickness in metres.
const ENGINE_DECAL_THICKNESS: f32 = 0.01;

/// Reusable meshes, materials and spawned entities for transient combat effects.
#[derive(Resource, Default)]
pub(crate) struct CombatEffectVisuals {
    /// Unit-radius sphere mesh shared by sprite and flash fallbacks.
    sphere: Option<Handle<Mesh>>,

    /// Unit cube mesh shared by tracer and decal fallbacks.
    cube: Option<Handle<Mesh>>,

    /// Entities spawned for the previous frame's descriptors.
    entities: Vec<Entity>,

    /// Per-descriptor materials created for the previous frame.
    owned_materials: Vec<Handle<StandardMaterial>>,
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
    let owned_materials = std::mem::take(&mut visuals.owned_materials);

    for entity in entities.drain(..) {
        commands.entity(entity).despawn();
    }

    for material in owned_materials {
        materials.remove(&material);
    }

    ensure_visual_assets(&mut visuals, &mut meshes);

    for descriptor in descriptors {
        if let Some((entity, material)) =
            spawn_effect_visual(&mut commands, &visuals, &mut materials, descriptor)
        {
            entities.push(entity);
            visuals.owned_materials.push(material);
        }
    }

    visuals.entities = entities;
}

/// Initializes shared primitive meshes once.
fn ensure_visual_assets(visuals: &mut CombatEffectVisuals, meshes: &mut Assets<Mesh>) {
    if visuals.sphere.is_some() {
        return;
    }

    visuals.sphere = Some(meshes.add(Sphere::new(1.0)));
    visuals.cube = Some(meshes.add(Cuboid::new(1.0, 1.0, 1.0)));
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

/// Builds primitive mesh, colour and transform for one effect descriptor.
fn descriptor_visual(
    visuals: &CombatEffectVisuals,
    descriptor: EffectDescriptor,
) -> Option<(Handle<Mesh>, Color, Transform)> {
    match descriptor {
        EffectDescriptor::Sprite {
            position,
            size,
            rotation,
            colour,
            alpha,
            ..
        } => sprite_visual(visuals, position, size, rotation, colour, alpha),
        EffectDescriptor::Explosion {
            position,
            expansion,
            radius,
            ..
        } => flash_visual(
            visuals,
            position,
            expansion,
            radius,
            ENGINE_EXPLOSION_MIN_SCALE,
            ENGINE_EXPLOSION_FALLBACK_COLOUR,
        ),
        EffectDescriptor::Tracer {
            start,
            end,
            start_colour,
            alpha,
            ..
        } => tracer_visual(visuals, start, end, start_colour, alpha),
        EffectDescriptor::Impact {
            position,
            lethal,
            colour,
            expansion,
            radius,
            ..
        } => impact_visual(visuals, position, lethal, colour, expansion, radius),
        EffectDescriptor::Decal {
            position,
            normal,
            scale,
            alpha,
            ..
        } => decal_visual(visuals, position, normal, scale, alpha),
    }
}

/// Builds one impact flash fallback descriptor visual.
fn impact_visual(
    visuals: &CombatEffectVisuals,
    position: WorldVector,
    lethal: bool,
    colour: ColorRgb,
    expansion: f32,
    radius: f32,
) -> Option<(Handle<Mesh>, Color, Transform)> {
    let alpha = if lethal { 0.9 } else { 0.75 };

    flash_visual(
        visuals,
        position,
        expansion,
        radius,
        ENGINE_IMPACT_MIN_SCALE,
        srgb_colour(colour, alpha),
    )
}

/// Spawns one visible entity for a gameplay effect descriptor.
fn spawn_effect_visual(
    commands: &mut Commands,
    visuals: &CombatEffectVisuals,
    materials: &mut Assets<StandardMaterial>,
    descriptor: EffectDescriptor,
) -> Option<(Entity, Handle<StandardMaterial>)> {
    let (mesh, colour, transform) = descriptor_visual(visuals, descriptor)?;
    let material = materials.add(effect_material(colour));
    let entity = commands
        .spawn((
            Mesh3d(mesh),
            MeshMaterial3d(material.clone()),
            transform,
            Visibility::default(),
        ))
        .id();

    Some((entity, material))
}

/// Converts authored RGB channels plus alpha into a Bevy display-space colour.
fn srgb_colour(colour: ColorRgb, alpha: f32) -> Color {
    Color::srgba(
        colour.red.clamp(0.0, 1.0),
        colour.green.clamp(0.0, 1.0),
        colour.blue.clamp(0.0, 1.0),
        alpha.clamp(0.0, 1.0),
    )
}

/// Builds mesh, material and transform for one smoke particle fallback.
fn sprite_visual(
    visuals: &CombatEffectVisuals,
    position: WorldVector,
    size: f32,
    rotation: f32,
    colour: ColorRgb,
    alpha: f32,
) -> Option<(Handle<Mesh>, Color, Transform)> {
    let radius = (size * alpha.max(0.1) * 0.5).max(0.01);
    let transform = Transform::from_translation(world_vec(position))
        .with_rotation(bevy::prelude::Quat::from_rotation_z(rotation))
        .with_scale(Vec3::splat(radius));

    Some((
        visuals.sphere.clone()?,
        srgb_colour(colour, alpha.max(0.05)),
        transform,
    ))
}

/// Builds mesh, colour and transform for a sphere flash fallback.
fn flash_visual(
    visuals: &CombatEffectVisuals,
    position: WorldVector,
    expansion: f32,
    radius: f32,
    minimum: f32,
    colour: Color,
) -> Option<(Handle<Mesh>, Color, Transform)> {
    let scale = (radius * (0.25 + 0.75 * expansion)).max(minimum);
    let transform = Transform::from_translation(world_vec(position)).with_scale(Vec3::splat(scale));

    Some((visuals.sphere.clone()?, colour, transform))
}

/// Builds mesh, colour and transform for one tracer segment fallback.
fn tracer_visual(
    visuals: &CombatEffectVisuals,
    start: WorldVector,
    end: WorldVector,
    colour: ColorRgb,
    alpha: f32,
) -> Option<(Handle<Mesh>, Color, Transform)> {
    let transform = tracer_transform(world_vec(start), world_vec(end))?;

    Some((visuals.cube.clone()?, srgb_colour(colour, alpha), transform))
}

/// Builds mesh, colour and transform for one flat decal fallback.
fn decal_visual(
    visuals: &CombatEffectVisuals,
    position: WorldVector,
    normal: WorldVector,
    scale: f32,
    alpha: f32,
) -> Option<(Handle<Mesh>, Color, Transform)> {
    let origin = world_vec(position);
    let direction = Vec3::new(normal.x as f32, normal.y as f32, normal.z as f32);
    let direction = if direction.length() <= 1.0e-5 {
        Vec3::Y
    } else {
        direction.normalize()
    };
    let up = if direction.y.abs() > 0.95 {
        Vec3::X
    } else {
        Vec3::Y
    };
    let size = (scale * 2.0).max(0.01);
    let transform = Transform::from_translation(origin)
        .looking_at(origin + direction, up)
        .with_scale(Vec3::new(size, size, ENGINE_DECAL_THICKNESS));
    let colour = Color::srgba(0.12, 0.12, 0.12, (alpha * 0.85).clamp(0.0, 1.0));

    Some((visuals.cube.clone()?, colour, transform))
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
    let scale = Vec3::new(ENGINE_TRACER_THICKNESS, ENGINE_TRACER_THICKNESS, length);

    Some(
        Transform::from_translation(midpoint)
            .looking_at(end, up)
            .with_scale(scale),
    )
}

/// Converts one gameplay world point into a Bevy vector.
fn world_vec(position: WorldVector) -> Vec3 {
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
