//! Baked lighting fallback for model placements without `.olm` pages.

use igix_core::{RawPosition, RenderPosition};

use crate::geometry::SceneTransform;
use crate::lighting::LightingScene;
use crate::model::{ModelMesh, ModelPlacement};
use crate::terrain::{TerrainScene, find_covering_placement, lightmap_uv};
use crate::texture::{Rgba8, SceneTexture};

/// Raw project units per metre used to reconstruct raw world coordinates.
const RAW_UNITS_PER_METRE: f64 = 4096.0;

/// Smallest finite light fallback used when the mission lighting is empty.
const WHITE: Rgba8 = Rgba8 {
    red: 255,
    green: 255,
    blue: 255,
    alpha: 255,
};

/// Applies terrain-lightmap baked lighting to placements without `.olm` pages.
pub(crate) fn bake_unbound_lighting(
    placements: &mut [ModelPlacement],
    models: &mut [ModelMesh],
    terrain: &TerrainScene,
    lightmap_textures: &[SceneTexture],
    lighting: &LightingScene,
    origin_raw: RawPosition,
) {
    let usage = mesh_usage(placements, models.len());
    let sampler = LightmapSampler {
        terrain,
        textures: lightmap_textures,
        origin_raw,
        fallback: fallback_colour(lighting),
    };

    for placement in placements.iter_mut() {
        if placement.lightmap.is_some() {
            continue;
        }

        let mesh_index = placement.mesh_index;

        if usage.get(mesh_index).copied().unwrap_or(0) == 1 {
            let transform = placement.transform;

            bake_mesh_vertices(&mut models[mesh_index], &transform, &sampler);
            placement.baked_light = None;
        } else {
            let centre = bounds_centre(placement.render_bounds);

            placement.baked_light = Some(sampler.sample(centre));
        }
    }
}

/// Counts how many placements reference each shared model mesh index.
fn mesh_usage(placements: &[ModelPlacement], model_count: usize) -> Vec<usize> {
    let mut usage = vec![0_usize; model_count];

    for placement in placements {
        if let Some(count) = usage.get_mut(placement.mesh_index) {
            *count += 1;
        }
    }

    usage
}

/// Returns the centre point of a render-local bounding box.
fn bounds_centre(bounds: crate::geometry::AxisAlignedBounds) -> RenderPosition {
    RenderPosition {
        x: (bounds.min.x + bounds.max.x) * 0.5,
        y: (bounds.min.y + bounds.max.y) * 0.5,
        z: (bounds.min.z + bounds.max.z) * 0.5,
    }
}

/// Bakes sampled terrain light into every vertex colour of one unique mesh.
fn bake_mesh_vertices(
    mesh: &mut ModelMesh,
    transform: &SceneTransform,
    sampler: &LightmapSampler<'_>,
) {
    for section in &mut mesh.sections {
        section.draw_state.lighting_enabled = false;

        for vertex in &mut section.vertices {
            let world = transform.transform_point(vertex.position);
            let sampled = sampler.sample(world);
            let alpha = vertex.colour.alpha;

            vertex.colour = Rgba8 {
                red: sampled.red,
                green: sampled.green,
                blue: sampled.blue,
                alpha,
            };
        }
    }
}

/// Terrain-lightmap projection sampler for baked unbound model placement light.
struct LightmapSampler<'a> {
    /// Terrain lightmap placements and their snapped world coverage.
    terrain: &'a TerrainScene,

    /// Decoded lightmap chunk textures indexed by placement chunk index.
    textures: &'a [SceneTexture],

    /// Player spawn raw origin used to map render-local points to raw XY.
    origin_raw: RawPosition,

    /// Constant colour used when no lightmap covers a sampled point.
    fallback: Rgba8,
}

impl LightmapSampler<'_> {
    /// Samples clamped from the terrain lightmap covering a render-local point.
    fn sample(&self, position: RenderPosition) -> Rgba8 {
        let raw_x = self.origin_raw.x + f64::from(position.x) * RAW_UNITS_PER_METRE;
        let raw_y = self.origin_raw.y - f64::from(position.z) * RAW_UNITS_PER_METRE;
        let query = RawPosition {
            x: raw_x,
            y: raw_y,
            z: 0.0,
        };
        let Some(placement) = find_covering_placement(&self.terrain.lightmaps, query) else {
            return self.fallback;
        };
        let Some(texture) = self.textures.get(placement.chunk_index) else {
            return self.fallback;
        };
        let uv = lightmap_uv(placement, raw_x, raw_y);

        sample_bilinear(texture, uv.u, uv.v).unwrap_or(self.fallback)
    }
}

/// Samples one texture at a clamped UV with bilinear display-byte filtering.
fn sample_bilinear(texture: &SceneTexture, u: f32, v: f32) -> Option<Rgba8> {
    if texture.width == 0 || texture.height == 0 || texture.pixels.is_empty() {
        return None;
    }

    let u = clamp_unit(u) * texture.width as f32 - 0.5;
    let v = clamp_unit(v) * texture.height as f32 - 0.5;
    let x0 = u.floor().max(0.0) as u32;
    let y0 = v.floor().max(0.0) as u32;
    let x1 = (x0 + 1).min(texture.width - 1);
    let y1 = (y0 + 1).min(texture.height - 1);
    let fx = (u - u.floor()).clamp(0.0, 1.0);
    let fy = (v - v.floor()).clamp(0.0, 1.0);
    let pixels = [
        texture.pixel(x0.min(texture.width - 1), y0.min(texture.height - 1))?,
        texture.pixel(x1, y0.min(texture.height - 1))?,
        texture.pixel(x0.min(texture.width - 1), y1)?,
        texture.pixel(x1, y1)?,
    ];
    let top = mix_rgba(pixels[0], pixels[1], fx);
    let bottom = mix_rgba(pixels[2], pixels[3], fx);

    Some(mix_rgba(top, bottom, fy))
}

/// Clamps a texture coordinate into the unit interval, defaulting NaN to zero.
fn clamp_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Interpolates two RGBA pixels by a clamped weight.
fn mix_rgba(left: Rgba8, right: Rgba8, weight: f32) -> Rgba8 {
    let mix = |a: u8, b: u8| -> u8 {
        (f32::from(a) + (f32::from(b) - f32::from(a)) * weight)
            .round()
            .clamp(0.0, 255.0) as u8
    };

    Rgba8 {
        red: mix(left.red, right.red),
        green: mix(left.green, right.green),
        blue: mix(left.blue, right.blue),
        alpha: 255,
    }
}

/// Computes a constant baked light colour from category ambient and directional front.
fn fallback_colour(lighting: &LightingScene) -> Rgba8 {
    let ambient = lighting.object_category_one.ambient_colour.clamped();
    let front = lighting.dirlight.front_colour.clamped();
    let red = (ambient.red + front.red * 0.5).clamp(0.0, 1.0);
    let green = (ambient.green + front.green * 0.5).clamp(0.0, 1.0);
    let blue = (ambient.blue + front.blue * 0.5).clamp(0.0, 1.0);

    if red == 0.0 && green == 0.0 && blue == 0.0 {
        return WHITE;
    }

    Rgba8 {
        red: (red * 255.0).round() as u8,
        green: (green * 255.0).round() as u8,
        blue: (blue * 255.0).round() as u8,
        alpha: 255,
    }
}
