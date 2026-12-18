//! MEF model mesh parsing, section conversion and texture binding.

use std::collections::HashMap;

use igix_assets::ResourceStore;
use igix_core::RenderPosition;
use igix_formats_mef::{MefFormat, MefModel, RenderSection, Vertex, VertexExtra};

use crate::error::{WorldError, WorldErrorKind};
use crate::geometry::{AxisAlignedBounds, SceneNormal, SceneRotation};
use crate::material::{MaterialDrawState, TextureSampler};
use crate::model::{ModelAttachment, ModelMesh, ModelMeshSection, ModelVertex};
use crate::texture::{SceneTexture, TextureCoordinate, decode_loop_texture};

/// Raw project units in one metre used for model vertex conversion.
const RAW_UNITS_PER_METRE: f32 = 4096.0;

/// Parses one rigid MEF model into shared sections and resolved textures.
pub(crate) fn parse_model_mesh(
    model_name: &str,
    bytes: &[u8],
    texture_names: &[String],
    store: &ResourceStore,
    textures: &mut Vec<SceneTexture>,
    texture_indices: &mut HashMap<String, usize>,
) -> Result<ModelMesh, WorldError> {
    let logical_model = format!("LOCAL:models/{model_name}.mef");
    let model =
        MefModel::parse(bytes).map_err(|error| WorldError::from_mef(&logical_model, &error))?;

    if model.mesh().format() == MefFormat::Format1 {
        return Err(WorldError::context(
            WorldErrorKind::UnsupportedModelFormat,
            model_name,
            "format-1 skinned models are outside the static rigid baseline",
        ));
    }

    let vertices: Vec<ModelVertex> = model.vertices().iter().map(convert_vertex).collect();
    let bounds = bounds_for_vertices(&vertices);
    let radius = bounding_radius_for_vertices(&vertices);
    let mut sections = Vec::with_capacity(model.sections().len());

    for section in model.sections() {
        sections.push(parse_section(
            model_name,
            &vertices,
            section,
            texture_names,
            store,
            textures,
            texture_indices,
        )?);
    }

    let attachments = model.attachments().iter().map(convert_attachment).collect();

    Ok(ModelMesh {
        model_name: model_name.to_owned(),
        sections,
        bounds,
        bounding_radius: radius,
        attachments,
    })
}

/// Converts one decoded MEF attachment into model-local engine coordinates.
fn convert_attachment(attachment: &igix_formats_mef::MefAttachment) -> ModelAttachment {
    let position = attachment.position;

    ModelAttachment {
        name: attachment.name.clone(),
        translation: RenderPosition {
            x: position.x / RAW_UNITS_PER_METRE,
            y: position.z / RAW_UNITS_PER_METRE,
            z: -position.y / RAW_UNITS_PER_METRE,
        },
        rotation: SceneRotation::from_raw_basis(attachment.rotation.as_array()),
    }
}

/// Converts one MEF section span into a section-local mesh with texture binding.
fn parse_section(
    model_name: &str,
    all_vertices: &[ModelVertex],
    section: &RenderSection<'_>,
    texture_names: &[String],
    store: &ResourceStore,
    textures: &mut Vec<SceneTexture>,
    texture_indices: &mut HashMap<String, usize>,
) -> Result<ModelMeshSection, WorldError> {
    let (span, indices) = section_span(model_name, all_vertices, section)?;
    let texture_name = resolve_texture_name(model_name, section.texture_slot(), texture_names)?;
    let texture_index = match &texture_name {
        Some(name) => Some(load_model_texture(name, store, textures, texture_indices)?),
        None => None,
    };
    let translucent = texture_index
        .and_then(|index| textures.get(index))
        .is_some_and(uses_alpha_blending);
    let draw_state = if translucent {
        MaterialDrawState::model_sprite()
    } else {
        MaterialDrawState::model_section()
    };

    Ok(ModelMeshSection {
        texture_slot: section.texture_slot(),
        texture_name,
        texture_index,
        vertices: span.to_vec(),
        indices,
        bounds: bounds_for_vertices(span),
        lightmap_page: section.lightmap_page(),
        raw_header: section.raw_header().to_vec(),
        draw_state,
    })
}

/// Reports whether a section texture contains transparent or translucent texels.
///
/// Any texture with alpha below full opacity uses soft alpha blending instead of
/// the opaque cutout mask, covering tree canopies, fences, wires and other
/// cutout or graded-alpha sprite sections alike.
fn uses_alpha_blending(texture: &SceneTexture) -> bool {
    texture.pixels.iter().any(|pixel| pixel.alpha < 255)
}

/// Extracts one section's contiguous vertex span and section-local indices.
fn section_span<'a>(
    model_name: &str,
    all_vertices: &'a [ModelVertex],
    section: &RenderSection<'_>,
) -> Result<(&'a [ModelVertex], Vec<u32>), WorldError> {
    let start = usize::from(section.vertex_base());
    let count = usize::from(section.vertex_count());
    let end = start.checked_add(count).ok_or_else(|| {
        WorldError::context(
            WorldErrorKind::InvalidScene,
            model_name,
            "section vertex span overflows",
        )
    })?;
    let span = all_vertices.get(start..end).ok_or_else(|| {
        WorldError::context(
            WorldErrorKind::InvalidScene,
            model_name,
            "section vertex span is outside the model vertex buffer",
        )
    })?;
    let mut indices = Vec::with_capacity(section.indices().len());

    for index in section.indices() {
        let local = index
            .checked_sub(section.vertex_base().into())
            .filter(|local| *local < section.vertex_count().into())
            .ok_or_else(|| {
                WorldError::context(
                    WorldErrorKind::InvalidScene,
                    model_name,
                    "section index lies outside its vertex span",
                )
            })?;

        indices.push(local);
    }

    Ok((span, indices))
}

/// Resolves one section material slot against the model's MTP texture list.
fn resolve_texture_name(
    model_name: &str,
    slot: Option<u16>,
    texture_names: &[String],
) -> Result<Option<String>, WorldError> {
    let Some(slot) = slot else {
        return Ok(None);
    };
    let name = texture_names.get(usize::from(slot)).ok_or_else(|| {
        WorldError::context(
            WorldErrorKind::InvalidScene,
            model_name,
            format!(
                "section texture slot {slot} exceeds the {} MTP materials",
                texture_names.len()
            ),
        )
    })?;

    Ok(Some(name.clone()))
}

/// Loads or reuses one LOOP v11 model texture by its material texture stem.
fn load_model_texture(
    texture_name: &str,
    store: &ResourceStore,
    textures: &mut Vec<SceneTexture>,
    texture_indices: &mut HashMap<String, usize>,
) -> Result<usize, WorldError> {
    let key = texture_name.to_ascii_uppercase();

    if let Some(index) = texture_indices.get(&key) {
        return Ok(*index);
    }

    let logical = format!("LOCAL:textures/{texture_name}.tex");
    let bytes = store
        .read_archive(&logical)
        .map_err(|error| WorldError::from_asset(&error))?;
    let texture = decode_loop_texture(&bytes, texture_name, &logical, TextureSampler::model())?;
    let index = textures.len();

    textures.push(texture);
    texture_indices.insert(key, index);

    Ok(index)
}

/// Converts one decoded MEF vertex into model-local engine metres.
fn convert_vertex(vertex: &Vertex) -> ModelVertex {
    let position = vertex.position;
    let normal = vertex.normal;
    let secondary_uv = match vertex.extra {
        VertexExtra::SecondaryUv { u, v } => Some(TextureCoordinate { u, v }),
        VertexExtra::None | VertexExtra::Skin { .. } => None,
    };

    ModelVertex {
        position: RenderPosition {
            x: position.x / RAW_UNITS_PER_METRE,
            y: position.z / RAW_UNITS_PER_METRE,
            z: -position.y / RAW_UNITS_PER_METRE,
        },
        normal: SceneNormal {
            x: normal.x,
            y: normal.z,
            z: -normal.y,
        }
        .normalized(),
        uv: TextureCoordinate {
            u: vertex.uv.u,
            v: vertex.uv.v,
        },
        secondary_uv,
        colour: igix_formats_loop::Rgba8 {
            red: 255,
            green: 255,
            blue: 255,
            alpha: 255,
        },
    }
}

/// Computes model-local bounds from converted vertex positions.
fn bounds_for_vertices(vertices: &[ModelVertex]) -> Option<AxisAlignedBounds> {
    let positions: Vec<RenderPosition> = vertices.iter().map(|vertex| vertex.position).collect();

    AxisAlignedBounds::from_positions(&positions)
}

/// Returns the largest origin-to-vertex distance in model-local metres.
fn bounding_radius_for_vertices(vertices: &[ModelVertex]) -> f32 {
    vertices
        .iter()
        .map(|vertex| {
            let position = vertex.position;

            (position.x * position.x + position.y * position.y + position.z * position.z).sqrt()
        })
        .fold(0.0_f32, f32::max)
}

#[cfg(test)]
mod tests {
    use igix_formats_loop::Rgba8;

    use super::uses_alpha_blending;
    use crate::material::TextureSampler;
    use crate::texture::SceneTexture;

    /// Builds a one-row texture from alpha bytes for sprite classification.
    fn alpha_texture(alphas: &[u8]) -> SceneTexture {
        SceneTexture {
            name: "alpha".to_owned(),
            width: alphas.len() as u32,
            height: 1,
            pixels: alphas
                .iter()
                .map(|alpha| Rgba8 {
                    red: 0,
                    green: 0,
                    blue: 0,
                    alpha: *alpha,
                })
                .collect(),
            sampler: TextureSampler::model(),
            has_alpha: true,
        }
    }

    #[test]
    fn transparent_textures_use_sprite_blending() {
        assert!(uses_alpha_blending(&alpha_texture(&[0, 127, 255, 255])));
        assert!(uses_alpha_blending(&alpha_texture(&[0, 0, 255, 255])));
        assert!(uses_alpha_blending(&alpha_texture(&[254, 255, 255, 255])));
        assert!(!uses_alpha_blending(&alpha_texture(&[255, 255, 255, 255])));
        assert!(!uses_alpha_blending(&alpha_texture(&[])));
    }
}
