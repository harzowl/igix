//! `.olm` header, page table and BGRA pixel decoding.

use crate::error::WorldError;
use crate::material::TextureSampler;
use crate::texture::{Rgba8, SceneTexture};

/// Magic header word stored at `.olm` offset zero.
pub(super) const OLM_MAGIC: u32 = 0x3df5_c28f;

/// Fixed `.olm` file header size in bytes.
pub(super) const OLM_HEADER_SIZE: usize = 60;

/// Fixed `.olm` page-record size in bytes.
pub(super) const OLM_PAGE_RECORD_SIZE: usize = 44;

/// Page width field offset inside one `.olm` page record.
pub(super) const OLM_PAGE_WIDTH_OFFSET: usize = 40;

/// Page height field offset inside one `.olm` page record.
pub(super) const OLM_PAGE_HEIGHT_OFFSET: usize = 42;

/// Decoded width and height of one object-lightmap page in texels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PageDimensions {
    /// Page extent along the horizontal texel axis.
    pub(super) width: u32,

    /// Page extent along the vertical texel axis.
    pub(super) height: u32,
}

impl PageDimensions {
    /// Builds one page size record from its texel width and height.
    pub(super) fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    /// Parses `.olm` header and page records into page dimensions only.
    pub(super) fn parse_all(raw: &[u8], input: &str) -> Result<Vec<Self>, WorldError> {
        let pages = OlmPage::parse_all(raw, input)?;

        Ok(pages
            .iter()
            .map(|page| Self::new(page.width, page.height))
            .collect())
    }
}

/// One parsed `.olm` page borrowed from archive bytes.
pub(super) struct OlmPage<'a> {
    /// Page width in texels.
    pub(super) width: u32,

    /// Page height in texels.
    pub(super) height: u32,

    /// BGRA display-order pixel bytes for this page.
    pub(super) pixels: &'a [u8],
}

impl<'a> OlmPage<'a> {
    /// Parses one `.olm` file including all page pixel slices.
    pub(super) fn parse_all(raw: &'a [u8], input: &str) -> Result<Vec<Self>, WorldError> {
        validate_header(raw, input)?;

        let count = u32::from_le_bytes([raw[44], raw[45], raw[46], raw[47]]) as usize;

        if count == 0 {
            return Err(WorldError::format(input, Some(44), "empty .olm page count"));
        }

        let records_end = page_table_end(raw, count, input)?;
        let mut pages = Vec::with_capacity(count);
        let mut offset = records_end;

        for index in 0..count {
            let dimensions = page_dimensions(raw, index, input)?;
            let width = dimensions.width;
            let height = dimensions.height;
            let pixel_end = page_pixel_end(raw, offset, width, height, input)?;
            let pixels = &raw[offset..pixel_end];

            pages.push(Self {
                width,
                height,
                pixels,
            });
            offset = pixel_end;
        }

        if offset != raw.len() {
            return Err(WorldError::format(
                input,
                Some(offset),
                "trailing .olm bytes",
            ));
        }

        Ok(pages)
    }
}

/// Validates the fixed `.olm` header length and magic word.
fn validate_header(raw: &[u8], input: &str) -> Result<(), WorldError> {
    if raw.len() < OLM_HEADER_SIZE {
        return Err(WorldError::format(input, None, "truncated .olm header"));
    }

    let magic = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);

    if magic != OLM_MAGIC {
        return Err(WorldError::format(input, Some(0), "invalid .olm magic"));
    }

    Ok(())
}

/// Computes the byte offset ending the fixed-size page record table.
fn page_table_end(raw: &[u8], count: usize, input: &str) -> Result<usize, WorldError> {
    let table_size = count
        .checked_mul(OLM_PAGE_RECORD_SIZE)
        .ok_or_else(|| WorldError::format(input, Some(44), ".olm page table overflows"))?;
    let end = OLM_HEADER_SIZE
        .checked_add(table_size)
        .ok_or_else(|| WorldError::format(input, Some(44), ".olm page table overflows"))?;

    if end > raw.len() {
        return Err(WorldError::format(
            input,
            Some(44),
            "truncated .olm page table",
        ));
    }

    Ok(end)
}

/// Reads and validates one page record's width and height.
fn page_dimensions(raw: &[u8], index: usize, input: &str) -> Result<PageDimensions, WorldError> {
    let record = OLM_HEADER_SIZE + index * OLM_PAGE_RECORD_SIZE;
    let width = u32::from(u16::from_le_bytes([
        raw[record + OLM_PAGE_WIDTH_OFFSET],
        raw[record + OLM_PAGE_WIDTH_OFFSET + 1],
    ]));
    let height = u32::from(u16::from_le_bytes([
        raw[record + OLM_PAGE_HEIGHT_OFFSET],
        raw[record + OLM_PAGE_HEIGHT_OFFSET + 1],
    ]));

    if width == 0 || height == 0 {
        return Err(WorldError::format(
            input,
            Some(record + OLM_PAGE_WIDTH_OFFSET),
            ".olm page has zero dimensions",
        ));
    }

    Ok(PageDimensions::new(width, height))
}

/// Computes the end offset of one page's pixel payload.
fn page_pixel_end(
    raw: &[u8],
    offset: usize,
    width: u32,
    height: u32,
    input: &str,
) -> Result<usize, WorldError> {
    let byte_count = usize::try_from(u64::from(width) * u64::from(height) * 4)
        .ok()
        .and_then(|size| offset.checked_add(size))
        .filter(|end| *end <= raw.len())
        .ok_or_else(|| WorldError::format(input, Some(offset), "truncated .olm page pixels"))?;

    Ok(byte_count)
}

impl SceneTexture {
    /// Converts one OLM BGRA page into a clamp-sampled display-space texture.
    pub(super) fn from_olm_page(
        logical_name: &str,
        ref_index: usize,
        page_index: usize,
        page: &OlmPage<'_>,
    ) -> Self {
        let mut pixels = Vec::with_capacity((page.width * page.height) as usize);

        for pixel in page.pixels.as_chunks::<4>().0 {
            pixels.push(Rgba8::opaque(pixel[2], pixel[1], pixel[0]));
        }

        Self::builder()
            .name(format!("{logical_name}_{ref_index:05}/page{page_index}"))
            .width(page.width)
            .height(page.height)
            .pixels(pixels)
            .sampler(TextureSampler::terrain())
            .build()
    }
}
