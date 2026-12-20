//! Baked lighting fallback for model placements without `.olm` pages.

use igix_core::{EnginePosition, RawPosition, RenderPosition};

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
    models: &[ModelMesh],
    terrain: &TerrainScene,
    lightmap_textures: &[SceneTexture],
    lighting: &LightingScene,
    origin_raw: RawPosition,
) {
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

        let Some(mesh) = models.get(placement.mesh_index) else {
            continue;
        };

        placement.baked_vertex_colours = Some(bake_placement(mesh, &placement.transform, &sampler));
    }
}

/// Samples terrain lightmap lighting at every vertex of one unbound placement.
fn bake_placement(
    mesh: &ModelMesh,
    transform: &SceneTransform,
    sampler: &LightmapSampler<'_>,
) -> Vec<Rgba8> {
    let vertex_count: usize = mesh
        .sections
        .iter()
        .map(|section| section.vertices.len())
        .sum();
    let mut colours = Vec::with_capacity(vertex_count);

    for section in &mesh.sections {
        for vertex in &section.vertices {
            let world = transform.transform_point(vertex.position);
            let sampled = sampler.sample(world);

            colours.push(modulate_colour(vertex.colour, sampled));
        }
    }

    colours
}

/// Multiplies one sampled display light colour into a source vertex colour.
fn modulate_colour(base: Rgba8, sampled: Rgba8) -> Rgba8 {
    let scale =
        |left: u8, right: u8| -> u8 { ((u16::from(left) * u16::from(right) + 127) / 255) as u8 };

    Rgba8 {
        red: scale(base.red, sampled.red),
        green: scale(base.green, sampled.green),
        blue: scale(base.blue, sampled.blue),
        alpha: base.alpha,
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

/// Grounds character placements and bakes unbound placement vertex lighting.
pub(crate) fn finish_model_lighting(
    models: &mut crate::model::ModelLoad,
    terrain: &crate::terrain::TerrainLoad,
    lighting: &LightingScene,
    origin_raw: RawPosition,
    origin_engine: EnginePosition,
) {
    crate::model::ground_character_placements(
        &mut models.placements,
        &models.models,
        &terrain.scene,
        origin_engine,
    );
    crate::baked_light::bake_unbound_lighting(
        &mut models.placements,
        &models.models,
        &terrain.scene,
        &terrain.lightmap_textures,
        lighting,
        origin_raw,
    );

    let meshes = &models.models;

    for object in &mut models.presentation_objects {
        for variant in &mut object.variants {
            if variant.lightmap.is_none() {
                crate::baked_light::bake_unbound_lighting(
                    std::slice::from_mut(variant),
                    meshes,
                    &terrain.scene,
                    &terrain.lightmap_textures,
                    lighting,
                    origin_raw,
                );
            }
        }
    }
}

/// Copies each presentation object's initial lightmap binding onto its variants.
pub(crate) fn bind_presentation_lightmaps(models: &mut crate::model::ModelLoad) {
    for object in &mut models.presentation_objects {
        let binding = models
            .placements
            .iter()
            .find(|placement| {
                placement.raw_task_index == object.raw_task_index
                    && placement.attachment_path.is_empty()
                    && placement.kind == object.variants[0].kind
            })
            .and_then(|placement| placement.lightmap.clone());

        for variant in &mut object.variants {
            variant.lightmap = binding.clone();
        }
    }
}
