//! Linked REND section parsing with vertex-span and index-range validation.

use crate::error::{MefError, MefErrorKind};
use crate::mesh::{GeometryCounts, RenderSection};
use crate::types::{MefChunk, MefFormat};

/// Defensive ceiling on REND sections parsed from one model.
const MAX_SECTIONS: usize = 1_048_576;

/// Raw fields decoded from one format-specific REND section header.
struct SectionHeader<'a> {
    /// Original header bytes preserving leading floats and opaque words.
    raw: &'a [u8],

    /// Number of u16 triangle-list indices following the header.
    index_count: usize,

    /// Next-section relative byte count or the `0xffff` terminator.
    next_word: u16,

    /// Material texture slot including the `0xffff` untextured marker.
    texture_slot: u16,

    /// Format-3 lightmap page selector, or `None` for non-format-3 sections.
    lightmap_page: Option<u16>,

    /// First model vertex in this section's contiguous span.
    vertex_base: u16,

    /// Number of consecutive model vertices in this section's span.
    vertex_count: u16,
}

/// One parsed REND section paired with the next chain step.
struct ParsedSection<'a> {
    /// Decoded section record with rebased indices.
    section: RenderSection<'a>,

    /// Where the linked section chain proceeds after this section.
    next: SectionNext,
}

/// Where the linked section chain proceeds after one parsed section.
enum SectionNext {
    /// A `0xffff` next word ended the chain after consuming the payload.
    Done,

    /// The next header starts at a payload-relative byte offset.
    At {
        /// Payload-relative offset of the following section header.
        position: usize,
    },
}

impl<'a> RenderSection<'a> {
    /// Decodes linked REND sections, validating chains, spans and index ranges.
    pub(crate) fn parse_all(
        chunk: &MefChunk<'a>,
        format: MefFormat,
        counts: &GeometryCounts<'a>,
    ) -> Result<Vec<Self>, MefError> {
        let payload = chunk.payload();
        let base = chunk.payload_offset();
        let header_size = format.section_header_size();
        let mut sections = Vec::new();
        let mut position = 0_usize;
        let mut expected_vertex_base = 0_u32;

        if payload.is_empty() {
            return finish_sections(sections, counts, base, 0, 0);
        }

        loop {
            if sections.len() >= MAX_SECTIONS {
                return Err(MefError::new(
                    MefErrorKind::InvalidRenderChain,
                    base + position,
                ));
            }

            let parsed = parse_section_at(
                payload,
                base,
                position,
                header_size,
                format,
                counts,
                expected_vertex_base,
            )?;
            let section = parsed.section;

            expected_vertex_base =
                u32::from(section.vertex_base()) + u32::from(section.vertex_count());
            sections.push(section);

            match parsed.next {
                SectionNext::Done => break,
                SectionNext::At {
                    position: next_position,
                } => position = next_position,
            }
        }

        let total_indices = sum_index_counts(&sections, base)?;

        finish_sections(sections, counts, base, expected_vertex_base, total_indices)
    }
}

/// Validates final span coverage and section totals before returning the list.
fn finish_sections<'a>(
    sections: Vec<RenderSection<'a>>,
    counts: &GeometryCounts<'a>,
    base: usize,
    expected_vertex_base: u32,
    total_indices: usize,
) -> Result<Vec<RenderSection<'a>>, MefError> {
    if expected_vertex_base != counts.base_vertex_count() {
        return Err(MefError::new(MefErrorKind::InvalidVertexSpan, base));
    }

    validate_section_totals(&sections, counts, total_indices, base)?;

    Ok(sections)
}

/// Parses one section and determines whether the chain continues.
fn parse_section_at<'a>(
    payload: &'a [u8],
    base: usize,
    position: usize,
    header_size: usize,
    format: MefFormat,
    counts: &GeometryCounts<'a>,
    expected_vertex_base: u32,
) -> Result<ParsedSection<'a>, MefError> {
    let header = parse_section_header(payload, base, position, header_size, format)?;
    let data_start = position + header_size;
    let data_end = data_start
        .checked_add(header.index_count * 2)
        .filter(|end| *end <= payload.len())
        .ok_or_else(|| MefError::new(MefErrorKind::InvalidRenderChain, base + position))?;
    let span_start = u32::from(header.vertex_base);
    let span_end = span_start
        .checked_add(u32::from(header.vertex_count))
        .ok_or_else(|| MefError::new(MefErrorKind::InvalidVertexSpan, base + position))?;

    if span_start != expected_vertex_base || span_end > counts.base_vertex_count() {
        return Err(MefError::new(
            MefErrorKind::InvalidVertexSpan,
            base + position,
        ));
    }

    let indices = parse_section_indices(
        payload,
        base,
        data_start,
        data_end,
        span_start,
        header.vertex_count,
    )?;
    let section = RenderSection::new(
        base + position,
        header.raw,
        header.texture_slot,
        header.lightmap_page,
        header.vertex_base,
        header.vertex_count,
        indices,
    );
    let next = section_next(&header, data_end, payload.len(), base + position + 0x0e)?;

    Ok(ParsedSection { section, next })
}

/// Validates the next-section word and returns the chain step.
fn section_next(
    header: &SectionHeader<'_>,
    data_end: usize,
    payload_len: usize,
    error_offset: usize,
) -> Result<SectionNext, MefError> {
    if header.next_word == u16::MAX {
        if data_end != payload_len {
            return Err(MefError::new(
                MefErrorKind::InvalidRenderChain,
                error_offset,
            ));
        }

        return Ok(SectionNext::Done);
    }

    if usize::from(header.next_word) != header.index_count * 2 {
        return Err(MefError::new(
            MefErrorKind::InvalidRenderChain,
            error_offset,
        ));
    }

    Ok(SectionNext::At { position: data_end })
}

/// Reads and validates one fixed-size REND section header.
fn parse_section_header<'a>(
    payload: &'a [u8],
    base: usize,
    position: usize,
    header_size: usize,
    format: MefFormat,
) -> Result<SectionHeader<'a>, MefError> {
    let header_end = position
        .checked_add(header_size)
        .filter(|end| *end <= payload.len())
        .ok_or_else(|| MefError::new(MefErrorKind::InvalidRenderHeader, base + position))?;
    let raw = &payload[position..header_end];
    let index_count = usize::from(read_u16_at(raw, 0x0c));

    if index_count % 3 != 0 {
        return Err(MefError::new(
            MefErrorKind::InvalidIndexCount,
            base + position + 0x0c,
        ));
    }

    let (lightmap_page, vertex_base, vertex_count) = match format {
        MefFormat::FormatCompact | MefFormat::FormatDefault => {
            (None, read_u16_at(raw, 0x12), read_u16_at(raw, 0x14))
        }
        MefFormat::FormatExtended => {
            let page = read_u16_at(raw, 0x12);
            let page = (page != u16::MAX).then_some(page);

            (page, read_u16_at(raw, 0x14), read_u16_at(raw, 0x16))
        }
    };

    Ok(SectionHeader {
        raw,
        index_count,
        next_word: read_u16_at(raw, 0x0e),
        texture_slot: read_u16_at(raw, 0x10),
        lightmap_page,
        vertex_base,
        vertex_count,
    })
}

/// Parses u16 local indices and rebases them by the section vertex base.
fn parse_section_indices(
    payload: &[u8],
    base: usize,
    data_start: usize,
    data_end: usize,
    span_start: u32,
    vertex_count: u16,
) -> Result<Vec<u32>, MefError> {
    let slice = &payload[data_start..data_end];
    let mut indices = Vec::with_capacity(slice.len() / 2);

    for (index, raw) in slice.as_chunks::<2>().0.iter().enumerate() {
        let local = u16::from_le_bytes(*raw);

        if local >= vertex_count {
            return Err(MefError::new(
                MefErrorKind::InvalidIndexRange,
                base + data_start + index * 2,
            ));
        }

        indices.push(span_start + u32::from(local));
    }

    Ok(indices)
}

/// Sums decoded index counts across sections with overflow protection.
fn sum_index_counts(sections: &[RenderSection<'_>], base: usize) -> Result<usize, MefError> {
    sections.iter().try_fold(0_usize, |total, section| {
        total
            .checked_add(section.indices().len())
            .ok_or_else(|| MefError::invalid_counts(base))
    })
}

/// Checks section count and total triangle index count against RD3D.
fn validate_section_totals(
    sections: &[RenderSection<'_>],
    counts: &GeometryCounts<'_>,
    total_indices: usize,
    offset: usize,
) -> Result<(), MefError> {
    if sections.len() != counts.section_count() as usize {
        return Err(MefError::new(MefErrorKind::InvalidSectionCount, offset));
    }

    let expected_indices = (counts.triangle_count() as usize)
        .checked_mul(3)
        .ok_or_else(|| MefError::invalid_counts(offset))?;

    if total_indices != expected_indices {
        return Err(MefError::new(MefErrorKind::InvalidIndexCount, offset));
    }

    Ok(())
}

/// Reads a little-endian `u16` from an already length-checked header.
fn read_u16_at(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}
