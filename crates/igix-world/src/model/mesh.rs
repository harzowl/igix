//! MEF model mesh parsing, section conversion and texture binding.

use std::collections::HashMap;
use std::sync::Arc;

use igix_assets::ResourceStore;
use igix_core::RenderPosition;
use igix_formats_mef::{MefChunkKind, MefFormat, MefModel, RenderSection, Vertex, VertexExtra};
use igix_mission::CharacterRig;

use crate::error::{WorldError, WorldErrorKind};
use crate::geometry::{
    AxisAlignedBounds, RawVector as GeometryVector, RotationMatrix, SceneRotation,
};
use crate::material::TextureSampler;
use crate::model::collision::convert_collision_part;
use crate::model::section::section_draw_state;
use crate::model::skin::{
    AnimationSet, ModelSkin, PosedSkinnedVertex, RawVector, convert_raw_vertex,
};
use crate::model::{ModelAttachment, ModelMesh, ModelMeshSection, ModelVertex};
use crate::texture::{SceneTexture, TextureCoordinate, decode_loop_texture};

/// Raw project units in one metre used for model vertex conversion.
pub(super) const RAW_UNITS_PER_METRE: f32 = 4096.0;

/// Fixed byte stride of one MEF `MVTX` magic anchor record.
const MAGIC_VERTEX_STRIDE: usize = 16;

/// Character binding and animation-set cache passed into model loading.
pub(crate) struct ModelSkinContext<'a> {
    /// Skeleton and stand clip bound to the model being parsed, if any.
    pub character_rig: Option<CharacterRig>,

    /// Parsed skeleton animation sets cached by skeleton identifier.
    pub animation_sets: &'a mut HashMap<i32, Arc<AnimationSet>>,
}

/// Parsed mesh plus retained raw format-1 skin data for runtime animation.
pub(crate) struct ParsedModel {
    /// Shared model mesh with initial posed vertices.
    pub(crate) mesh: ModelMesh,

    /// Raw skin bindings retained when the model uses format 1.
    pub(crate) skin: Option<ModelSkin>,
}

/// Parses one MEF model into shared sections and resolved textures.
pub(crate) fn parse_model_mesh(
    model_name: &str,
    bytes: &[u8],
    texture_names: &[String],
    store: &ResourceStore,
    textures: &mut Vec<SceneTexture>,
    texture_indices: &mut HashMap<String, usize>,
    skin: ModelSkinContext<'_>,
) -> Result<ParsedModel, WorldError> {
    let logical_model = format!("LOCAL:models/{model_name}.mef");
    let model =
        MefModel::parse(bytes).map_err(|error| WorldError::from_mef(&logical_model, &error))?;
    let base_count = usize::try_from(model.geometry_counts().base_vertex_count())
        .unwrap_or(model.vertices().len())
        .min(model.vertices().len());
    let raw_skin = if model.mesh().format() == MefFormat::Format1 {
        Some(ModelSkin::from_model(&model, model_name)?)
    } else {
        None
    };
    let vertices = parse_mesh_vertices(model_name, &model, base_count, store, skin)?;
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
    let magic_vertices = parse_magic_vertices(&model);
    let collision_parts = model
        .collision_parts()
        .iter()
        .map(convert_collision_part)
        .collect();

    Ok(ParsedModel {
        mesh: ModelMesh {
            model_name: model_name.to_owned(),
            sections,
            bounds,
            bounding_radius: radius,
            attachments,
            magic_vertices,
            collision_parts,
        },
        skin: raw_skin,
    })
}

/// Decodes `MVTX` magic anchor positions into model-local engine metres.
fn parse_magic_vertices(model: &MefModel<'_>) -> Vec<RenderPosition> {
    let Some(chunk) = model.chunk(MefChunkKind::Mvtx) else {
        return Vec::new();
    };
    let payload = chunk.payload();
    let mut vertices = Vec::with_capacity(payload.len() / MAGIC_VERTEX_STRIDE);

    for record in payload.as_chunks::<MAGIC_VERTEX_STRIDE>().0 {
        let x = read_f32_le(&record[0..4]);
        let y = read_f32_le(&record[4..8]);
        let z = read_f32_le(&record[8..12]);

        vertices.push(RenderPosition {
            x: x / RAW_UNITS_PER_METRE,
            y: z / RAW_UNITS_PER_METRE,
            z: -y / RAW_UNITS_PER_METRE,
        });
    }

    vertices
}

/// Reads one little-endian float from a four-byte slice.
fn read_f32_le(bytes: &[u8]) -> f32 {
    f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// Converts rigid or skinned base vertices into model-local mesh vertices.
fn parse_mesh_vertices(
    model_name: &str,
    model: &MefModel<'_>,
    base_count: usize,
    store: &ResourceStore,
    skin: ModelSkinContext<'_>,
) -> Result<Vec<ModelVertex>, WorldError> {
    if model.mesh().format() != MefFormat::Format1 {
        return Ok(model.vertices()[..base_count]
            .iter()
            .map(convert_vertex)
            .collect());
    }

    let rig = skin.character_rig.ok_or_else(|| {
        WorldError::context(
            WorldErrorKind::UnsupportedModelFormat,
            model_name,
            "format-1 skinned models require a character skeleton binding",
        )
    })?;
    let animation_set =
        super::skin::load_animation_set(store, skin.animation_sets, rig.skeleton_id)?;
    let posed =
        super::skin::pose_skinned_vertices(model, &animation_set, rig.stand_animation, model_name)?;

    Ok(posed
        .iter()
        .zip(&model.vertices()[..base_count])
        .map(|(posed, source)| convert_posed_vertex(posed, source))
        .collect())
}

/// Converts one posed skinned base vertex into a model-local mesh vertex.
fn convert_posed_vertex(posed: &PosedSkinnedVertex, source: &Vertex) -> ModelVertex {
    ModelVertex {
        position: posed.position,
        normal: posed.normal,
        uv: TextureCoordinate {
            u: source.uv.u,
            v: source.uv.v,
        },
        secondary_uv: None,
        colour: igix_formats_loop::Rgba8::opaque(255, 255, 255),
    }
}

/// Converts one decoded MEF attachment into model-local engine coordinates.
fn convert_attachment(attachment: &igix_formats_mef::MefAttachment) -> ModelAttachment {
    let position = attachment.position;
    let translation = RenderPosition {
        x: position.x / RAW_UNITS_PER_METRE,
        y: position.z / RAW_UNITS_PER_METRE,
        z: -position.y / RAW_UNITS_PER_METRE,
    };
    let rotation = attachment.rotation;
    let basis = RotationMatrix {
        first_row: GeometryVector {
            x: rotation.first.x,
            y: rotation.first.y,
            z: rotation.first.z,
        },
        second_row: GeometryVector {
            x: rotation.second.x,
            y: rotation.second.y,
            z: rotation.second.z,
        },
        third_row: GeometryVector {
            x: rotation.third.x,
            y: rotation.third.y,
            z: rotation.third.z,
        },
    };

    ModelAttachment {
        name: attachment.name.clone(),
        translation,
        rotation: SceneRotation::from_raw_basis(basis),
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
    let section_data = section_span(model_name, all_vertices, section)?;
    let texture_name = resolve_texture_name(model_name, section.texture_slot(), texture_names)?;
    let texture_index = match &texture_name {
        Some(name) => Some(load_model_texture(name, store, textures, texture_indices)?),
        None => None,
    };
    let draw_state = section_draw_state(
        texture_index.and_then(|index| textures.get(index)),
        section.raw_header(),
    );

    Ok(ModelMeshSection {
        texture_slot: section.texture_slot(),
        texture_name,
        texture_index,
        vertices: section_data.span.to_vec(),
        indices: section_data.indices,
        bounds: bounds_for_vertices(section_data.span),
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
pub(super) fn uses_alpha_blending(texture: &SceneTexture) -> bool {
    texture.pixels.iter().any(|pixel| pixel.alpha < 255)
}

/// One section's contiguous vertex slice and section-local index buffer.
struct SectionSpanData<'a> {
    /// Slice of model vertices referenced by the section.
    span: &'a [ModelVertex],

    /// Section-local indices relative to the section's first vertex.
    indices: Vec<u32>,
}

/// Extracts one section's contiguous vertex span and section-local indices.
fn section_span<'a>(
    model_name: &str,
    all_vertices: &'a [ModelVertex],
    section: &RenderSection<'_>,
) -> Result<SectionSpanData<'a>, WorldError> {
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

    Ok(SectionSpanData { span, indices })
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
    let converted = convert_raw_vertex(
        RawVector {
            x: position.x,
            y: position.y,
            z: position.z,
        },
        RawVector {
            x: normal.x,
            y: normal.y,
            z: normal.z,
        },
    );
    let secondary_uv = match vertex.extra {
        VertexExtra::SecondaryUv { u, v } => Some(TextureCoordinate { u, v }),
        VertexExtra::None | VertexExtra::Skin { .. } => None,
    };

    ModelVertex {
        position: converted.position,
        normal: converted.normal,
        uv: TextureCoordinate {
            u: vertex.uv.u,
            v: vertex.uv.v,
        },
        secondary_uv,
        colour: igix_formats_loop::Rgba8::opaque(255, 255, 255),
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
    use super::uses_alpha_blending;
    use crate::model::section::alpha_texture;

    #[test]
    fn transparent_textures_use_sprite_blending() {
        assert!(uses_alpha_blending(&alpha_texture(&[0, 127, 255, 255])));
        assert!(uses_alpha_blending(&alpha_texture(&[0, 0, 255, 255])));
        assert!(uses_alpha_blending(&alpha_texture(&[254, 255, 255, 255])));
        assert!(!uses_alpha_blending(&alpha_texture(&[255, 255, 255, 255])));
        assert!(!uses_alpha_blending(&alpha_texture(&[])));
    }
}
