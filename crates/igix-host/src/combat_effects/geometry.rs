//! Billboard, decal, tracer and material builders for transient effects.

use bevy::mesh::{Indices, Mesh};
use bevy::prelude::{Handle, Image, Quat, Transform, Vec3};
use igix_gameplay::ColorRgb;
use igix_gameplay::player::WorldVector;
use igix_gameplay::systems::SmokeFadeMode;
use igix_render::{EffectMaterial, EffectSpriteFrameScene, EffectTint, EffectUvRect};

use super::ENGINE_DECAL_SURFACE_OFFSET;
use crate::effect_mesh::{empty_triangle_mesh, quad_uvs};
use crate::effect_policy::{EffectRenderPolicy, card_policy, tracer_policy};

/// Builds one unit-square quad in the XY plane with +Z normal, white vertex colour and full UVs.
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
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0, 1.0, 1.0, 1.0]; 4]);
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

/// Builds one sprite material with an atlas frame UV rectangle.
#[must_use]
pub(crate) fn sprite_material(
    texture: Handle<Image>,
    frame: Option<&EffectSpriteFrameScene>,
    colour: ColorRgb,
    alpha: f32,
    fade_mode: SmokeFadeMode,
) -> EffectMaterial {
    let uv_rect = frame.map_or(EffectUvRect::FULL, frame_uv_rect);

    material_for_policy(texture, colour, alpha, card_policy(fade_mode), uv_rect)
}

/// Builds one untextured fallback material using the shared white image handle.
#[must_use]
pub(crate) fn fallback_material(
    texture: Handle<Image>,
    colour: ColorRgb,
    alpha: f32,
    policy: EffectRenderPolicy,
) -> EffectMaterial {
    material_for_policy(texture, colour, alpha, policy, EffectUvRect::FULL)
}

/// Unwraps one display-space colour and alpha into a renderer tint.
#[must_use]
pub(crate) fn effect_tint(colour: ColorRgb, alpha: f32) -> EffectTint {
    clamped_tint(colour, alpha)
}

/// Builds one unlit effect material using the supplied explicit policy.
fn material_for_policy(
    texture: Handle<Image>,
    colour: ColorRgb,
    alpha: f32,
    policy: EffectRenderPolicy,
    uv_rect: EffectUvRect,
) -> EffectMaterial {
    policy.material(texture, effect_tint(colour, alpha), uv_rect)
}

/// Converts one atlas frame rectangle into normalized UV bounds.
fn frame_uv_rect(frame: &EffectSpriteFrameScene) -> EffectUvRect {
    EffectUvRect {
        min_u: frame.min_u,
        min_v: frame.min_v,
        max_u: frame.max_u,
        max_v: frame.max_v,
    }
}

/// Builds the unlit white-textured material used by vertex-coloured tracer ribbons.
#[must_use]
pub(crate) fn tracer_material(white_image: Handle<Image>) -> EffectMaterial {
    tracer_policy().material(
        white_image,
        EffectTint {
            red: 1.0,
            green: 1.0,
            blue: 1.0,
            alpha: 1.0,
        },
        EffectUvRect::FULL,
    )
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
    let start_tint = clamped_tint(start_colour, alpha);
    let end_tint = clamped_tint(end_colour, alpha);
    let start_rgba = [
        start_tint.red,
        start_tint.green,
        start_tint.blue,
        start_tint.alpha,
    ];
    let end_rgba = [end_tint.red, end_tint.green, end_tint.blue, end_tint.alpha];
    let colours = vec![start_rgba, start_rgba, end_rgba, end_rgba];
    let normals = vec![normal.to_array(); 4];
    let uv = quad_uvs();
    let uvs = vec![
        uv.min_u_min_v,
        uv.max_u_min_v,
        uv.max_u_max_v,
        uv.min_u_max_v,
    ];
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

/// Clamps one authored RGB colour plus alpha into display-space renderer channels.
fn clamped_tint(colour: ColorRgb, alpha: f32) -> EffectTint {
    EffectTint {
        red: colour.red.clamp(0.0, 1.0),
        green: colour.green.clamp(0.0, 1.0),
        blue: colour.blue.clamp(0.0, 1.0),
        alpha: alpha.clamp(0.0, 1.0),
    }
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
