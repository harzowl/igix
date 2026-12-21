//! Billboard, decal, tracer and material builders for transient effects.

use bevy::math::Affine2;
use bevy::mesh::{Indices, Mesh};
use bevy::prelude::{
    AlphaMode, Color, Handle, Image, Quat, StandardMaterial, Transform, Vec2, Vec3,
};
use igix_gameplay::ColorRgb;
use igix_gameplay::player::WorldVector;
use igix_gameplay::systems::SmokeFadeMode;
use igix_render::EffectSpriteFrameScene;

use super::ENGINE_DECAL_SURFACE_OFFSET;
use crate::effect_mesh::empty_triangle_mesh;

/// Maps one authored smoke fade mode onto the matching Bevy alpha blend state.
#[must_use]
pub(crate) fn alpha_mode_for_fade(mode: SmokeFadeMode) -> AlphaMode {
    match mode {
        SmokeFadeMode::Alpha => AlphaMode::Blend,
        SmokeFadeMode::Additive => AlphaMode::Add,
        SmokeFadeMode::Darkening => AlphaMode::Multiply,
    }
}

/// Builds one unit-square quad in the XY plane with +Z normal and full UVs.
#[must_use]
pub(crate) fn unit_quad_mesh() -> Mesh {
    let mut mesh = empty_triangle_mesh();

    mesh.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        vec![
            [-0.5, -0.5, 0.0],
            [0.5, -0.5, 0.0],
            [0.5, 0.5, 0.0],
            [-0.5, 0.5, 0.0],
        ],
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 4]);
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
    );
    mesh.insert_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]));

    mesh
}

/// Builds one camera-facing billboard transform with screen-space rotation.
#[must_use]
pub(crate) fn billboard_transform(
    position: WorldVector,
    camera_rotation: Quat,
    rotation: f32,
    size: f32,
) -> Transform {
    let rotation = camera_rotation * Quat::from_rotation_z(rotation);
    let scale = size.max(0.0);

    Transform::from_translation(world_vec(position))
        .with_rotation(rotation)
        .with_scale(Vec3::splat(scale))
}

/// Builds one oriented surface decal transform offset along its hit normal.
#[must_use]
pub(crate) fn decal_transform(position: WorldVector, normal: WorldVector, size: f32) -> Transform {
    let direction = normalized_normal(normal);
    let rotation = Quat::from_rotation_arc(Vec3::Z, direction);
    let offset = direction * ENGINE_DECAL_SURFACE_OFFSET;
    let translation = world_vec(position) + offset;
    let scale = size.max(0.0);

    Transform::from_translation(translation)
        .with_rotation(rotation)
        .with_scale(Vec3::new(scale, scale, 1.0))
}

/// Builds one sprite material with an atlas frame UV transform.
#[must_use]
pub(crate) fn sprite_material(
    texture: Handle<Image>,
    frame: Option<&EffectSpriteFrameScene>,
    colour: ColorRgb,
    alpha: f32,
    alpha_mode: AlphaMode,
) -> StandardMaterial {
    let mut material = base_material(texture, colour, alpha, alpha_mode);

    if let Some(frame) = frame {
        material.uv_transform = frame_uv_transform(frame);
    }

    material
}

/// Builds one untextured fallback material using the shared white image handle.
#[must_use]
pub(crate) fn fallback_material(
    texture: Handle<Image>,
    colour: ColorRgb,
    alpha: f32,
    alpha_mode: AlphaMode,
) -> StandardMaterial {
    base_material(texture, colour, alpha, alpha_mode)
}

/// Builds the shared unlit effect material template.
fn base_material(
    texture: Handle<Image>,
    colour: ColorRgb,
    alpha: f32,
    alpha_mode: AlphaMode,
) -> StandardMaterial {
    let [red, green, blue, alpha] = clamped_rgba(colour, alpha);
    let mut material = unlit_material(alpha_mode);

    material.base_color = Color::srgba(red, green, blue, alpha);
    material.base_color_texture = Some(texture);

    material
}

/// Builds one unlit double-sided material with the selected blend mode.
fn unlit_material(alpha_mode: AlphaMode) -> StandardMaterial {
    StandardMaterial {
        unlit: true,
        alpha_mode,
        cull_mode: None,
        double_sided: true,
        ..StandardMaterial::default()
    }
}

/// Converts one atlas frame rectangle into a texture UV transform.
fn frame_uv_transform(frame: &EffectSpriteFrameScene) -> Affine2 {
    Affine2::from_scale_angle_translation(
        Vec2::new(frame.max_u - frame.min_u, frame.max_v - frame.min_v),
        0.0,
        Vec2::new(frame.min_u, frame.min_v),
    )
}

/// Builds the material used by vertex-coloured tracer ribbon meshes.
#[must_use]
pub(crate) fn tracer_material() -> StandardMaterial {
    let mut material = unlit_material(AlphaMode::Blend);

    material.base_color = Color::WHITE;

    material
}

/// Builds one camera-facing tracer ribbon mesh with start/end vertex colours.
#[must_use]
pub(crate) fn tracer_ribbon_mesh(
    start: WorldVector,
    end: WorldVector,
    start_colour: ColorRgb,
    end_colour: ColorRgb,
    alpha: f32,
    camera_rotation: Quat,
    thickness: f32,
) -> Option<Mesh> {
    let start_vec = world_vec(start);
    let end_vec = world_vec(end);
    let delta = end_vec - start_vec;
    let length = delta.length();

    if length <= 1.0e-4 {
        return None;
    }

    let direction = delta / length;
    let camera_forward = camera_rotation * Vec3::NEG_Z;
    let side = ribbon_side(direction, camera_forward);
    let half = thickness.max(0.0) * 0.5;
    let normal = side.cross(direction).normalize_or_zero();
    let positions = vec![
        (start_vec - side * half).to_array(),
        (start_vec + side * half).to_array(),
        (end_vec + side * half).to_array(),
        (end_vec - side * half).to_array(),
    ];
    let start_rgba = clamped_rgba(start_colour, alpha);
    let end_rgba = clamped_rgba(end_colour, alpha);
    let colours = vec![start_rgba, start_rgba, end_rgba, end_rgba];
    let normals = vec![normal.to_array(); 4];
    let uvs = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let mut mesh = empty_triangle_mesh();

    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colours);
    mesh.insert_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]));

    Some(mesh)
}

/// Picks the perpendicular ribbon side facing the active camera.
fn ribbon_side(direction: Vec3, camera_forward: Vec3) -> Vec3 {
    let side = direction.cross(camera_forward);

    if side.length_squared() > 1.0e-6 {
        return side.normalize();
    }

    let fallback = direction.cross(Vec3::Y);

    if fallback.length_squared() > 1.0e-6 {
        fallback.normalize()
    } else {
        Vec3::X
    }
}

/// Clamps one authored RGB colour plus alpha into display-space channels.
fn clamped_rgba(colour: ColorRgb, alpha: f32) -> [f32; 4] {
    [
        colour.red.clamp(0.0, 1.0),
        colour.green.clamp(0.0, 1.0),
        colour.blue.clamp(0.0, 1.0),
        alpha.clamp(0.0, 1.0),
    ]
}

/// Normalizes one gameplay normal, falling back upward for zero vectors.
fn normalized_normal(normal: WorldVector) -> Vec3 {
    let direction = Vec3::new(normal.x as f32, normal.y as f32, normal.z as f32);

    if direction.length_squared() <= 1.0e-10 {
        Vec3::Y
    } else {
        direction.normalize()
    }
}

/// Converts one gameplay world point into a Bevy vector.
#[must_use]
pub(crate) fn world_vec(position: WorldVector) -> Vec3 {
    Vec3::new(position.x as f32, position.y as f32, position.z as f32)
}
