//! MTP package assembly with validated model-to-texture lookups.

use igix_core::read_u32_le;

use crate::error::{MtpError, MtpErrorKind};
use crate::form::{FormChunk, MtpForm};
use crate::mapping::{MaterialTableEntry, ModelMapping, parse_gtt, parse_instances};
use crate::names::{parse_name_list, parse_vnam};

/// Required chunk tag carrying model stems.
const TAG_MODS: &[u8; 4] = b"MODS";

/// Required chunk tag carrying instance names and offset table.
const TAG_VNAM: &[u8; 4] = b"VNAM";

/// Required chunk tag carrying per-model material table references.
const TAG_INST: &[u8; 4] = b"INST";

/// Required chunk tag carrying texture names.
const TAG_TEXF: &[u8; 4] = b"TEXF";

/// Required chunk tag carrying texture/palette index pairs.
const TAG_GTT: &[u8; 4] = b"GTT ";

/// Optional chunk tag carrying palette count metadata.
const TAG_PALF: &[u8; 4] = b"PALF";

/// Parsed MTP package with validated model-to-texture lookups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MtpPackage<'a> {
    /// Underlying FORM container retaining all original chunks.
    form: MtpForm<'a>,

    /// MODS model stems in table order.
    model_names: Vec<&'a str>,

    /// VNAM instance names in table order.
    instance_names: Vec<&'a str>,

    /// VNAM cumulative record offsets measured from INST payload start.
    vnam_offsets: Vec<u32>,

    /// TEXF texture names in material-index order.
    texture_names: Vec<&'a str>,

    /// GTT material table entries.
    material_table: Vec<MaterialTableEntry>,

    /// Number of palette table entries declared by PALF.
    palette_count: u32,

    /// Per-instance mappings resolved and validated against GTT and TEXF.
    models: Vec<ModelMapping<'a>>,
}

impl<'a> MtpPackage<'a> {
    /// Parses an MTP package and validates every resolved model/texture index.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, MtpError> {
        let form = MtpForm::parse(bytes)?;
        let mods_chunk = required_chunk(&form, TAG_MODS)?;
        let vnam_chunk = required_chunk(&form, TAG_VNAM)?;
        let inst_chunk = required_chunk(&form, TAG_INST)?;
        let texf_chunk = required_chunk(&form, TAG_TEXF)?;
        let gtt_chunk = required_chunk(&form, TAG_GTT)?;
        let palette_count = read_palette_count(&form)?;
        let model_names = parse_name_list(mods_chunk)?;
        let vnam = parse_vnam(vnam_chunk)?;
        let instance_names = vnam.names;
        let vnam_offsets = vnam.offsets;
        let texture_names = parse_name_list(texf_chunk)?;

        if instance_names.len() != model_names.len() {
            return Err(MtpError::new(
                MtpErrorKind::InvalidVnamTable,
                vnam_chunk.payload_offset(),
            ));
        }

        let material_table = parse_gtt(gtt_chunk, texture_names.len(), palette_count)?;
        let models = parse_instances(
            inst_chunk,
            vnam_chunk,
            &model_names,
            &instance_names,
            &vnam_offsets,
            &texture_names,
            &material_table,
        )?;

        Ok(Self {
            form,
            model_names,
            instance_names,
            vnam_offsets,
            texture_names,
            material_table,
            palette_count,
            models,
        })
    }

    /// Returns the underlying FORM container with every original chunk.
    #[must_use]
    pub fn form(&self) -> &MtpForm<'a> {
        &self.form
    }

    /// Returns the MODS model stems in table order.
    #[must_use]
    pub fn model_names(&self) -> &[&'a str] {
        &self.model_names
    }

    /// Returns the VNAM instance names in table order.
    #[must_use]
    pub fn instance_names(&self) -> &[&'a str] {
        &self.instance_names
    }

    /// Returns the VNAM u32 offset table in instance order.
    #[must_use]
    pub fn vnam_offsets(&self) -> &[u32] {
        &self.vnam_offsets
    }

    /// Returns the TEXF texture names in material-index order.
    #[must_use]
    pub fn texture_names(&self) -> &[&'a str] {
        &self.texture_names
    }

    /// Returns the GTT entries in material-table order.
    #[must_use]
    pub fn material_table(&self) -> &[MaterialTableEntry] {
        &self.material_table
    }

    /// Returns the palette count read from PALF, or zero when PALF is absent.
    #[must_use]
    pub fn palette_count(&self) -> u32 {
        self.palette_count
    }

    /// Returns every model mapping in INST record order.
    #[must_use]
    pub fn models(&self) -> &[ModelMapping<'a>] {
        &self.models
    }

    /// Finds a model mapping by VNAM instance name or MODS model stem.
    #[must_use]
    pub fn model(&self, name: &str) -> Option<&ModelMapping<'a>> {
        self.models
            .iter()
            .find(|entry| entry.instance_name() == name || entry.model_name() == name)
    }

    /// Resolves a model name to its ordered texture-name list.
    #[must_use]
    pub fn textures_for_model(&self, name: &str) -> Option<&[&'a str]> {
        self.model(name).map(ModelMapping::texture_names)
    }
}

/// Returns the unique chunk for a required tag or a structured error.
fn required_chunk<'a, 'b>(
    form: &'b MtpForm<'a>,
    tag: &[u8],
) -> Result<&'b FormChunk<'a>, MtpError> {
    let mut found = None;

    for chunk in form.chunks() {
        if chunk.tag().matches(tag) {
            if found.is_some() {
                return Err(MtpError::new(MtpErrorKind::DuplicateChunk, chunk.offset()));
            }

            found = Some(chunk);
        }
    }

    found.ok_or_else(|| MtpError::new(MtpErrorKind::MissingChunk, 0))
}

/// Reads the optional PALF count word without assuming palette entries are decoded.
fn read_palette_count(form: &MtpForm<'_>) -> Result<u32, MtpError> {
    let Some(chunk) = form.chunk_with_tag(TAG_PALF) else {
        return Ok(0);
    };

    if chunk.payload().len() < 4 {
        return Err(MtpError::new(
            MtpErrorKind::InvalidPaletteTable,
            chunk.payload_offset(),
        ));
    }

    read_u32_le(chunk.payload(), 0)
        .ok_or_else(|| MtpError::new(MtpErrorKind::InvalidPaletteTable, chunk.payload_offset()))
}
