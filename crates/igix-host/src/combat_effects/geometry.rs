//! Billboard, decal, tracer and material builders for transient effects.

use bevy::mesh::{Indices, Mesh};
use bevy::prelude::{Handle, Image, Quat, Transform, Vec3};
use igix_gameplay::ColorRgb;
use igix_gameplay::player::WorldVector;
use igix_gameplay::systems::SmokeFadeMode;
use igix_render::{EffectMaterial, EffectSpriteFrameScene, EffectTint, EffectUvRect};

use crate::effect_mesh::{QuadUvCorners, empty_triangle_mesh};
use crate::effect_policy::{EffectRenderPolicy, camera_view_distance};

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

/// Projection and transform inputs for effect screen-size limits.
#[derive(Debug, Clone, Copy)]
pub(crate) struct EffectCameraView {
    /// Active camera transform in world space.
    pub(crate) transform: Transform,

    /// Tangent of half the vertical perspective field of view.
    pub(crate) tan_half_fov_y: Option<f32>,

    /// Logical viewport height in screen pixels.
    pub(crate) viewport_height: Option<f32>,
}

impl Default for EffectCameraView {
    fn default() -> Self {
        Self {
            transform: Transform::IDENTITY,
            tan_half_fov_y: None,
            viewport_height: None,
        }
    }
}

impl EffectCameraView {
    /// Returns the active camera rotation.
    pub(crate) fn rotation(&self) -> Quat {
        self.transform.rotation
    }
}

/// Expands a billboard side length to satisfy an optional minimum screen size.
pub(crate) fn min_screen_billboard_size(
    size: f32,
    min_half_pixels: Option<f32>,
    position: WorldVector,
    camera: &EffectCameraView,
) -> f32 {
    let Some(min_half_pixels) = min_half_pixels else {
        return size;
    };
    let (Some(tan_half_fov_y), Some(viewport_height)) =
        (camera.tan_half_fov_y, camera.viewport_height)
    else {
        return size;
    };

    if viewport_height <= 0.0 || tan_half_fov_y <= 0.0 || min_half_pixels <= 0.0 {
        return size;
    }

    let depth = (-camera_view_distance(&camera.transform, world_vec(position))).max(1.0e-4);

    // The projected billboard spans `size`; a half-extent of `min_half_pixels`
    // requires a full side of `4 * half_pixels * depth * tan(fov/2) / height`.
    let minimum_side = 4.0 * min_half_pixels * depth * tan_half_fov_y / viewport_height;

    size.max(minimum_side)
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

/// Recovered bullet-hole decal depth offset in metres (`12.288` raw units).
pub(crate) const DECAL_SURFACE_OFFSET_METRES: f32 = 12.288 / 4096.0;

/// Builds one oriented surface decal transform offset along its hit normal.
#[must_use]
pub(crate) fn decal_transform(position: WorldVector, normal: WorldVector, size: f32) -> Transform {
    let direction = normalized_normal(normal);
    let rotation = Quat::from_rotation_arc(Vec3::Z, direction);
    let offset = direction * DECAL_SURFACE_OFFSET_METRES;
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

    material_for_policy(
        texture,
        colour,
        alpha,
        EffectRenderPolicy::card(fade_mode),
        uv_rect,
    )
}

/// Builds one unlit white-textured material for an authored surface decal.
#[must_use]
pub(crate) fn decal_material(texture: Handle<Image>, alpha: f32) -> EffectMaterial {
    material_for_policy(
        texture,
        ColorRgb::WHITE,
        alpha,
        EffectRenderPolicy::decal(),
        EffectUvRect::FULL,
    )
}

/// Builds one unlit effect material using the supplied explicit policy.
fn material_for_policy(
    texture: Handle<Image>,
    colour: ColorRgb,
    alpha: f32,
    policy: EffectRenderPolicy,
    uv_rect: EffectUvRect,
) -> EffectMaterial {
    policy.material(texture, EffectTint::from_colour(colour, alpha), uv_rect)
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
    EffectRenderPolicy::tracer().material(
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
    let positions = ribbon_corner_positions(start_vec, end_vec, side, half);
    let colours = ribbon_corner_colours(start_colour, end_colour, alpha);

    Some(ribbon_mesh(positions, normal, colours))
}

/// Builds the four camera-facing corner positions of one tracer ribbon quad.
fn ribbon_corner_positions(start: Vec3, end: Vec3, side: Vec3, half: f32) -> Vec<Vec3> {
    vec![
        start - side * half,
        start + side * half,
        end + side * half,
        end - side * half,
    ]
}

/// Builds per-corner start and end tint colours for one tracer ribbon.
fn ribbon_corner_colours(
    start_colour: ColorRgb,
    end_colour: ColorRgb,
    alpha: f32,
) -> Vec<EffectTint> {
    let start_tint = EffectTint::from_colour(start_colour, alpha);
    let end_tint = EffectTint::from_colour(end_colour, alpha);

    vec![start_tint, start_tint, end_tint, end_tint]
}

/// Assembles one quad mesh from tracer ribbon corner attributes.
fn ribbon_mesh(positions: Vec<Vec3>, normal: Vec3, colours: Vec<EffectTint>) -> Mesh {
    let positions: Vec<[f32; 3]> = positions
        .iter()
        .map(|position| position.to_array())
        .collect();
    let colours: Vec<[f32; 4]> = colours
        .iter()
        .map(|tint| [tint.red, tint.green, tint.blue, tint.alpha])
        .collect();
    let normals = vec![normal.to_array(); 4];
    let uv = QuadUvCorners::standard();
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

    mesh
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
