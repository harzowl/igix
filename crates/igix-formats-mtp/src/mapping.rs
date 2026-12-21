//! GTT material-table validation and INST-to-texture mapping resolution.

use igix_core::read_u32_le;

use crate::error::{MtpError, MtpErrorKind};
use crate::form::FormChunk;
use crate::names::read_count;

/// One GTT material-table entry pairing a texture and palette index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaterialTableEntry {
    /// Signed index into the TEXF table; observed values are nonnegative.
    texture_index: i32,

    /// Signed palette index; `-1` marks no palette.
    palette_index: i32,
}

impl MaterialTableEntry {
    /// Returns the signed TEXF index associated with this material entry.
    #[must_use]
    pub fn texture_index(&self) -> i32 {
        self.texture_index
    }

    /// Returns the signed palette index, with `-1` meaning unpaired.
    #[must_use]
    pub fn palette_index(&self) -> i32 {
        self.palette_index
    }
}

/// One model instance in INST order with its resolved ordered texture names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelMapping<'a> {
    /// Index into the MODS model-name table.
    model_index: u32,

    /// Model stem selected from MODS.
    model_name: &'a str,

    /// Instance name paired at the same VNAM position.
    instance_name: &'a str,

    /// Raw GTT material indices from the INST record.
    material_indices: Vec<u32>,

    /// Ordered TEXF texture names resolved through GTT.
    texture_names: Vec<&'a str>,
}

impl<'a> ModelMapping<'a> {
    /// Returns the record's model index into MODS.
    #[must_use]
    pub fn model_index(&self) -> u32 {
        self.model_index
    }

    /// Returns the model stem named by MODS for this record.
    #[must_use]
    pub fn model_name(&self) -> &'a str {
        self.model_name
    }

    /// Returns the VNAM instance name at the same record position.
    #[must_use]
    pub fn instance_name(&self) -> &'a str {
        self.instance_name
    }

    /// Returns the raw material-table slot numbers stored in INST.
    #[must_use]
    pub fn material_indices(&self) -> &[u32] {
        &self.material_indices
    }

    /// Returns the ordered TEXF texture names this model's REND slots index.
    #[must_use]
    pub fn texture_names(&self) -> &[&'a str] {
        &self.texture_names
    }
}

/// Decoded fields of one INST record before it is attached to its names.
struct ParsedRecord<'a> {
    /// Model index stored at the start of the INST record.
    model_index: u32,

    /// Raw material-table indices in record order.
    material_indices: Vec<u32>,

    /// TEXF names resolved through GTT for each material index.
    texture_names: Vec<&'a str>,

    /// Offset immediately after this record's material index list.
    record_end: usize,
}

impl FormChunk<'_> {
    /// Parses GTT pairs and validates every texture and palette index.
    pub(crate) fn parse_gtt(
        &self,
        texture_count: usize,
        palette_count: u32,
    ) -> Result<Vec<MaterialTableEntry>, MtpError> {
        let payload = self.payload();
        let base = self.payload_offset();
        let count = read_count(payload, base)? as usize;
        let required = count
            .checked_mul(8)
            .and_then(|value| value.checked_add(4))
            .ok_or_else(|| MtpError::invalid_list_header(base))?;

        if payload.len() != required {
            return Err(MtpError::invalid_list_header(base + 4));
        }

        let mut entries = Vec::with_capacity(count);

        for index in 0..count {
            entries.push(parse_gtt_entry(
                payload,
                base,
                4 + index * 8,
                texture_count,
                palette_count,
            )?);
        }

        Ok(entries)
    }
}

/// Validates and decodes one texture/palette pair from the GTT payload.
fn parse_gtt_entry(
    payload: &[u8],
    base: usize,
    offset: usize,
    texture_count: usize,
    palette_count: u32,
) -> Result<MaterialTableEntry, MtpError> {
    let texture_raw = read_u32_le(payload, offset)
        .ok_or_else(|| MtpError::new(MtpErrorKind::InvalidTextureIndex, base + offset))?;
    let palette_raw = read_u32_le(payload, offset + 4)
        .ok_or_else(|| MtpError::new(MtpErrorKind::InvalidPaletteIndex, base + offset))?;
    let texture_index = texture_raw as i32;
    let palette_index = palette_raw as i32;

    if texture_index < 0 || texture_index as usize >= texture_count {
        return Err(MtpError::new(
            MtpErrorKind::InvalidTextureIndex,
            base + offset,
        ));
    }

    if palette_index < -1 || (palette_index >= 0 && palette_index as u32 >= palette_count) {
        return Err(MtpError::new(
            MtpErrorKind::InvalidPaletteIndex,
            base + offset + 4,
        ));
    }

    Ok(MaterialTableEntry {
        texture_index,
        palette_index,
    })
}

impl<'a> FormChunk<'a> {
    /// Parses INST records, validates the VNAM offset table, and resolves textures.
    pub(crate) fn parse_instances(
        &self,
        vnam_chunk: &FormChunk<'a>,
        model_names: &[&'a str],
        instance_names: &[&'a str],
        vnam_offsets: &[u32],
        texture_names: &[&'a str],
        material_table: &[MaterialTableEntry],
    ) -> Result<Vec<ModelMapping<'a>>, MtpError> {
        let payload = self.payload();
        let base = self.payload_offset();
        let mut models = Vec::with_capacity(instance_names.len());
        let mut position = 0_usize;
        let mut expected_offset = 0_u32;

        for (record_index, instance_name) in instance_names.iter().enumerate() {
            let table_entry_offset = vnam_chunk.payload_offset() + 4 + record_index * 4;

            validate_vnam_offset(
                vnam_offsets,
                record_index,
                expected_offset,
                table_entry_offset,
            )?;

            let record = parse_inst_record(
                payload,
                base,
                position,
                model_names,
                texture_names,
                material_table,
            )?;

            expected_offset = advance_vnam_offset(
                expected_offset,
                record.material_indices.len(),
                table_entry_offset,
            )?;

            let record_end = record.record_end;

            models.push(build_mapping(record, instance_name, model_names));
            position = record_end;
        }

        if position != payload.len() {
            return Err(MtpError::new(
                MtpErrorKind::InvalidInstance,
                base + position,
            ));
        }

        Ok(models)
    }
}

/// Byte bounds and model fields decoded from one INST record header.
struct InstRecordLayout {
    /// Model index stored at the start of the INST record.
    model_index: u32,

    /// Number of material-table indices following the header.
    material_count: usize,

    /// Offset of the first material index directly after the 8-byte header.
    header_end: usize,

    /// Offset immediately after this record's material index list.
    record_end: usize,
}

/// Validates one INST record header and computes its material payload bounds.
fn parse_inst_layout(
    payload: &[u8],
    base: usize,
    position: usize,
) -> Result<InstRecordLayout, MtpError> {
    let header_end = position
        .checked_add(8)
        .filter(|end| *end <= payload.len())
        .ok_or_else(|| MtpError::new(MtpErrorKind::InvalidInstance, base + position))?;
    let model_index = read_u32_le(payload, position)
        .ok_or_else(|| MtpError::new(MtpErrorKind::InvalidInstance, base + position))?;
    let material_count = read_u32_le(payload, position + 4)
        .ok_or_else(|| MtpError::new(MtpErrorKind::InvalidInstance, base + position + 4))?
        as usize;
    let material_bytes = material_count
        .checked_mul(4)
        .ok_or_else(|| MtpError::new(MtpErrorKind::InvalidInstance, base + header_end))?;
    let record_end = header_end
        .checked_add(material_bytes)
        .filter(|end| *end <= payload.len())
        .ok_or_else(|| MtpError::new(MtpErrorKind::InvalidInstance, base + header_end))?;

    Ok(InstRecordLayout {
        model_index,
        material_count,
        header_end,
        record_end,
    })
}

/// Parses one INST record and resolves its material slots to TEXF names.
fn parse_inst_record<'a>(
    payload: &[u8],
    base: usize,
    position: usize,
    model_names: &[&'a str],
    texture_names: &[&'a str],
    material_table: &[MaterialTableEntry],
) -> Result<ParsedRecord<'a>, MtpError> {
    let layout = parse_inst_layout(payload, base, position)?;
    let model_index = layout.model_index;
    let material_count = layout.material_count;
    let header_end = layout.header_end;
    let record_end = layout.record_end;

    if model_index as usize >= model_names.len() {
        return Err(MtpError::new(
            MtpErrorKind::InvalidModelIndex,
            base + position,
        ));
    }

    let mut material_indices = Vec::with_capacity(material_count);
    let mut names = Vec::with_capacity(material_count);

    for slot in 0..material_count {
        let entry_offset = header_end + slot * 4;
        let material_index = read_u32_le(payload, entry_offset).ok_or_else(|| {
            MtpError::new(MtpErrorKind::InvalidMaterialIndex, base + entry_offset)
        })?;
        let material = material_table.get(material_index as usize).ok_or_else(|| {
            MtpError::new(MtpErrorKind::InvalidMaterialIndex, base + entry_offset)
        })?;
        let texture_name = texture_names
            .get(material.texture_index() as usize)
            .ok_or_else(|| MtpError::new(MtpErrorKind::InvalidTextureIndex, base + entry_offset))?;

        material_indices.push(material_index);
        names.push(*texture_name);
    }

    Ok(ParsedRecord {
        model_index,
        material_indices,
        texture_names: names,
        record_end,
    })
}

/// Checks one VNAM table entry against the expected cumulative offset.
fn validate_vnam_offset(
    offsets: &[u32],
    record_index: usize,
    expected: u32,
    table_entry_offset: usize,
) -> Result<(), MtpError> {
    let stored = offsets
        .get(record_index)
        .copied()
        .ok_or_else(|| MtpError::invalid_vnam_table(table_entry_offset))?;

    if stored != expected {
        return Err(MtpError::new(
            MtpErrorKind::InvalidVnamTable,
            table_entry_offset,
        ));
    }

    Ok(())
}

/// Attaches MODS and VNAM names to one decoded INST record.
fn build_mapping<'a>(
    record: ParsedRecord<'a>,
    instance_name: &'a str,
    model_names: &[&'a str],
) -> ModelMapping<'a> {
    ModelMapping {
        model_index: record.model_index,
        model_name: model_names[record.model_index as usize],
        instance_name,
        material_indices: record.material_indices,
        texture_names: record.texture_names,
    }
}

/// Advances the measured VNAM cumulative offset using one record's material count.
fn advance_vnam_offset(
    current: u32,
    material_count: usize,
    table_entry_offset: usize,
) -> Result<u32, MtpError> {
    let step = 4_u32
        .checked_add(
            (material_count as u32)
                .checked_mul(4)
                .ok_or_else(|| MtpError::invalid_vnam_table(table_entry_offset))?,
        )
        .ok_or_else(|| MtpError::invalid_vnam_table(table_entry_offset))?;

    current
        .checked_add(step)
        .ok_or_else(|| MtpError::invalid_vnam_table(table_entry_offset))
}
