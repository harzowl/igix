//! Billboard, decal, tracer and material builders for transient effects.

use bevy::mesh::{Indices, Mesh};
use bevy::prelude::{Handle, Image, Quat, Transform, Vec2, Vec3};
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

    /// Builds one recovered screen-width tracer line as a camera-facing quad.
    ///
    /// Retail projects the world segment after clipping against its `409.6` raw
    /// near plane and submits a two-vertex line strip whose endpoints carry the
    /// shot-range colour gradient and depth-attenuated alpha. Bevy's 3D pipeline
    /// has no fixed one-pixel 3D line primitive, so this emits the equivalent
    /// one-pixel-wide screen-space ribbon in world coordinates.
    #[must_use]
    pub(crate) fn tracer_line_mesh(
        &self,
        start: WorldVector,
        end: WorldVector,
        start_colour: ColorRgb,
        end_colour: ColorRgb,
        start_fraction: f32,
        end_fraction: f32,
        alpha: f32,
    ) -> Option<Mesh> {
        let tan_half_fov_y = self.tan_half_fov_y?;
        let viewport_height = self.viewport_height?;

        if tan_half_fov_y <= 0.0 || viewport_height <= 0.0 {
            return None;
        }

        let clipped = self.clip_tracer_view_segment(start, end)?;
        let (start_view, end_view) = (clipped.start_view, clipped.end_view);
        let (start_depth, end_depth) = (clipped.start_depth, clipped.end_depth);
        let projected_delta = Vec2::new(
            end_view.x / end_depth - start_view.x / start_depth,
            end_view.y / end_depth - start_view.y / start_depth,
        );

        if projected_delta.length_squared() <= 1.0e-12 {
            return None;
        }

        let side = Vec2::new(-projected_delta.y, projected_delta.x).normalize();
        let pixel_ratio = tan_half_fov_y * RECOVERED_TRACER_WIDTH_PIXELS / viewport_height;
        let start_offset = tracer_view_offset(side, start_depth * pixel_ratio);
        let end_offset = tracer_view_offset(side, end_depth * pixel_ratio);
        let start_world = self.transform.translation + self.transform.rotation * start_view;
        let end_world = self.transform.translation + self.transform.rotation * end_view;
        let start_side = self.transform.rotation * start_offset;
        let end_side = self.transform.rotation * end_offset;
        let start_fraction = start_fraction.clamp(0.0, 1.0);
        let end_fraction = end_fraction.clamp(0.0, 1.0);
        let start_tint =
            tracer_endpoint_tint(start_colour, end_colour, start_fraction, start_depth, alpha);
        let end_tint =
            tracer_endpoint_tint(start_colour, end_colour, end_fraction, end_depth, alpha);
        let positions = vec![
            start_world - start_side,
            start_world + start_side,
            end_world + end_side,
            end_world - end_side,
        ];

        Some(tracer_mesh(
            positions,
            self.transform.rotation * Vec3::NEG_Z,
            vec![start_tint, start_tint, end_tint, end_tint],
        ))
    }

    /// Clips one tracer segment against the recovered near plane in camera space.
    fn clip_tracer_view_segment(
        &self,
        start: WorldVector,
        end: WorldVector,
    ) -> Option<ClippedTracerSegment> {
        let inverse_rotation = self.transform.rotation.inverse();
        let near = RECOVERED_TRACER_NEAR_PLANE_METRES;
        let mut start_view = inverse_rotation * (world_vec(start) - self.transform.translation);
        let mut end_view = inverse_rotation * (world_vec(end) - self.transform.translation);
        let mut start_depth = -start_view.z;
        let mut end_depth = -end_view.z;

        if start_depth <= near && end_depth <= near {
            return None;
        }

        if start_depth <= near {
            let fraction = (near - start_depth) / (end_depth - start_depth);

            start_view = start_view.lerp(end_view, fraction);
            start_depth = near;
        } else if end_depth <= near {
            let fraction = (near - end_depth) / (start_depth - end_depth);

            end_view = end_view.lerp(start_view, fraction);
            end_depth = near;
        }

        Some(ClippedTracerSegment {
            start_view,
            end_view,
            start_depth,
            end_depth,
        })
    }
}

/// Clipped camera-space tracer segment and positive endpoint depths.
struct ClippedTracerSegment {
    /// Clipped start position in camera space.
    start_view: Vec3,

    /// Clipped end position in camera space.
    end_view: Vec3,

    /// Positive start camera depth in metres.
    start_depth: f32,

    /// Positive end camera depth in metres.
    end_depth: f32,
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

/// Recovered tracer near-plane clip distance in metres (`409.6` raw units).
pub(crate) const RECOVERED_TRACER_NEAR_PLANE_METRES: f32 = 409.6 / 4096.0;

/// Recovered tracer depth-attenuation factor (`4.8828127e-7 * 0.1`).
pub(crate) const RECOVERED_TRACER_DEPTH_ATTENUATION: f32 =
    4.882_812_7e-7 * 0.100_000_001_490_116_12;

/// Recovered minimum tracer endpoint alpha.
pub(crate) const RECOVERED_TRACER_MIN_ALPHA: f32 = 0.2;

/// Recovered fixed-function line width in screen pixels.
pub(crate) const RECOVERED_TRACER_WIDTH_PIXELS: f32 = 1.0;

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

/// Builds the unlit white-textured material used by vertex-coloured tracer lines.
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

/// Builds the camera-space perpendicular offset for one tracer endpoint.
fn tracer_view_offset(side: Vec2, depth_scaled_ratio: f32) -> Vec3 {
    Vec3::new(
        side.x * depth_scaled_ratio,
        side.y * depth_scaled_ratio,
        0.0,
    )
}

/// Builds one endpoint tint from its shot-range gradient fraction and depth alpha.
fn tracer_endpoint_tint(
    start: ColorRgb,
    end: ColorRgb,
    fraction: f32,
    depth_metres: f32,
    alpha: f32,
) -> EffectTint {
    EffectTint::from_colour(
        interpolate_tracer_colour(start, end, fraction),
        tracer_endpoint_alpha(depth_metres, fraction, alpha),
    )
}

/// Interpolates one authored tracer gradient endpoint at a shot-range fraction.
fn interpolate_tracer_colour(start: ColorRgb, end: ColorRgb, fraction: f32) -> ColorRgb {
    ColorRgb {
        red: start.red + (end.red - start.red) * fraction,
        green: start.green + (end.green - start.green) * fraction,
        blue: start.blue + (end.blue - start.blue) * fraction,
    }
}

/// Applies recovered camera-depth attenuation and minimum alpha to one endpoint.
fn tracer_endpoint_alpha(depth_metres: f32, fraction: f32, alpha: f32) -> f32 {
    let depth_factor = 1.0 - depth_metres * 4096.0 * RECOVERED_TRACER_DEPTH_ATTENUATION;

    (depth_factor * fraction * alpha).clamp(RECOVERED_TRACER_MIN_ALPHA, 1.0)
}

/// Assembles one two-triangle quad mesh from tracer line corner attributes.
fn tracer_mesh(positions: Vec<Vec3>, normal: Vec3, colours: Vec<EffectTint>) -> Mesh {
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
