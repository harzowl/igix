//! Decoded retail ILFF bitmap fonts used by presentation overlays.

use igix_formats_ilff::{IlffFile, IlffForm, ResourceArchive};

use crate::sprites::archive_entry_body;

use crate::material::TextureSampler;
use crate::texture::{Rgba8, SceneTexture};

/// Number of bytes in one glyph record inside the `ANMF` chunk.
const GLYPH_RECORD_BYTES: usize = 0x28;

/// Number of bytes in one character-map entry inside the `TRAN` chunk.
const CHARACTER_MAP_STRIDE: usize = 2;

/// Number of byte-valued character slots in a font map.
const CHARACTER_COUNT: usize = 256;

/// Retail embedded font texture format code for BGRA8888 pixels.
const BGRA_FORMAT: u32 = 3;

/// One decoded glyph rectangle and advance from an ILFF font resource.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BitmapFontGlyph {
    /// Left texture coordinate in atlas-normalized units.
    pub min_u: f32,

    /// Top texture coordinate in atlas-normalized units.
    pub min_v: f32,

    /// Right texture coordinate in atlas-normalized units.
    pub max_u: f32,

    /// Bottom texture coordinate in atlas-normalized units.
    pub max_v: f32,

    /// Glyph cell width in source pixels.
    pub cell_width: u16,

    /// Glyph cell height in source pixels.
    pub cell_height: u16,

    /// Horizontal advance in source pixels.
    pub advance: i16,

    /// Horizontal bearing relative to the text pen in source pixels.
    pub bearing_x: i16,

    /// Vertical bearing relative to the text pen in source pixels.
    pub bearing_y: i16,
}

/// Decoded retail bitmap font atlas, glyph table and character map.
#[derive(Debug, Clone, PartialEq)]
pub struct BitmapFontScene {
    /// Display-space atlas texture containing all glyph cells.
    pub texture: SceneTexture,

    /// Glyph records in authored order.
    pub glyphs: Vec<BitmapFontGlyph>,

    /// Byte-to-glyph-index-plus-one map from the `TRAN` chunk.
    pub character_map: Vec<u8>,

    /// Advance used for characters without a mapped glyph in proportional mode.
    pub default_advance: i16,

    /// Default cell width used by fixed-width fonts.
    pub default_cell_width: u16,

    /// Default line height in pixels.
    pub default_cell_height: u16,

    /// Whether the font uses fixed-width cell advances instead of glyph advances.
    pub fixed_width: bool,
}

impl BitmapFontScene {
    /// Loads one named font resource from an ILFF resource archive.
    #[must_use]
    pub(crate) fn from_archive(archive: &ResourceArchive<'_>, file_name: &str) -> Option<Self> {
        let body = archive_entry_body(archive, file_name)?;

        Self::from_font_bytes(body)
    }

    /// Decodes one standalone ILFF `FONT` container into glyph and atlas data.
    #[must_use]
    pub fn from_font_bytes(bytes: &[u8]) -> Option<Self> {
        let file = IlffFile::parse(bytes).ok()?;

        if file.form() != IlffForm::Font {
            return None;
        }

        let mut fnth = None;
        let mut anmf = None;
        let mut tran = None;
        let mut texture_header = None;
        let mut texture_body = None;
        let chunks = file.chunks();

        for (index, chunk) in chunks.iter().enumerate() {
            if chunk.tag().matches(b"FNTH") {
                fnth = Some(chunk.payload());
            } else if chunk.tag().matches(b"ANMF") {
                anmf = Some(chunk.payload());
            } else if chunk.tag().matches(b"TRAN") {
                tran = Some(chunk.payload());
            } else if chunk.tag().matches(b"TEXH") && texture_header.is_none() {
                let body = chunks.get(index + 1)?;

                if !body.tag().matches(b"BODY") {
                    return None;
                }

                texture_header = Some(chunk.payload());
                texture_body = Some(body.payload());
            }
        }

        let fnth = fnth?;
        let anmf = anmf?;
        let tran = tran?;
        let texture_header = texture_header?;
        let texture_body = texture_body?;

        if fnth.len() < 24 || tran.len() < CHARACTER_COUNT * CHARACTER_MAP_STRIDE {
            return None;
        }

        let header_words = (0..6)
            .map(|index| read_u32_le(fnth, index * 4))
            .collect::<Option<Vec<_>>>()?;
        let glyph_count = header_words[1] as usize;
        let fixed_width = header_words[0] == 0;
        let default_advance = header_words[3] as i16;
        let default_cell_width = header_words[4] as u16;
        let default_cell_height = header_words[5] as u16;

        if anmf.len() < glyph_count.checked_mul(GLYPH_RECORD_BYTES)? {
            return None;
        }

        let format = read_u32_le(texture_header, 0)?;
        let width = read_u16_le(texture_header, 0x0e)?;
        let height = read_u16_le(texture_header, 0x10)?;

        if format != BGRA_FORMAT || width == 0 || height == 0 {
            return None;
        }

        let pixel_bytes = usize::from(width)
            .checked_mul(usize::from(height))?
            .checked_mul(4)?;

        if texture_body.len() < pixel_bytes {
            return None;
        }

        let mut pixels = Vec::with_capacity(pixel_bytes / 4);

        for pixel in texture_body[..pixel_bytes].chunks_exact(4) {
            pixels.push(Rgba8 {
                red: pixel[2],
                green: pixel[1],
                blue: pixel[0],
                alpha: pixel[3],
            });
        }

        let texture = SceneTexture::new(
            "bitmap-font".to_owned(),
            u32::from(width),
            u32::from(height),
            pixels,
            TextureSampler::sprite(),
        )
        .has_alpha(true)
        .build();

        let mut glyphs = Vec::with_capacity(glyph_count);

        for index in 0..glyph_count {
            let record = &anmf[index * GLYPH_RECORD_BYTES..(index + 1) * GLYPH_RECORD_BYTES];
            let texture_index = read_u16_le(record, 0x14)?;

            if texture_index != 0 {
                return None;
            }

            glyphs.push(BitmapFontGlyph {
                min_u: f32::from_bits(read_u32_le(record, 4)?),
                min_v: f32::from_bits(read_u32_le(record, 8)?),
                max_u: f32::from_bits(read_u32_le(record, 0x0c)?),
                max_v: f32::from_bits(read_u32_le(record, 0x10)?),
                cell_width: read_u16_le(record, 0x16)?,
                cell_height: read_u16_le(record, 0x18)?,
                advance: read_u16_le(record, 0x1a)? as i16,
                bearing_x: read_u16_le(record, 0x22)? as i16,
                bearing_y: read_u16_le(record, 0x24)? as i16,
            });
        }

        let character_map = (0..CHARACTER_COUNT)
            .map(|index| tran.get(index * CHARACTER_MAP_STRIDE).copied())
            .collect::<Option<Vec<_>>>()?;

        Some(Self {
            texture,
            glyphs,
            character_map,
            default_advance,
            default_cell_width,
            default_cell_height,
            fixed_width,
        })
    }

    /// Returns the glyph mapped to one byte value.
    #[must_use]
    pub fn glyph_for_byte(&self, value: u8) -> Option<&BitmapFontGlyph> {
        let mapped = self.character_map.get(usize::from(value)).copied()?;

        if mapped == 0 {
            return None;
        }

        self.glyphs.get(usize::from(mapped - 1))
    }

    /// Returns the horizontal advance after one byte value in this font's metric mode.
    #[must_use]
    pub fn advance_for_byte(&self, value: u8) -> i16 {
        if self.fixed_width {
            return self.default_cell_width as i16;
        }

        self.glyph_for_byte(value)
            .map_or(self.default_advance, |glyph| glyph.advance)
    }
}

/// Reads one little-endian `u16` at `offset`, returning `None` past the end.
fn read_u16_le(bytes: &[u8], offset: usize) -> Option<u16> {
    let raw = bytes.get(offset..offset.checked_add(2)?)?;

    Some(u16::from_le_bytes([raw[0], raw[1]]))
}

/// Reads one little-endian `u32` at `offset`, returning `None` past the end.
fn read_u32_le(bytes: &[u8], offset: usize) -> Option<u32> {
    let raw = bytes.get(offset..offset.checked_add(4)?)?;

    Some(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Appends one aligned ILFF chunk to a test container.
    fn push_chunk(out: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8], more: bool) {
        let header_offset = out.len();
        let payload_offset = (header_offset + 16 + 3) & !3;
        let next = if more {
            payload_offset + payload.len() - header_offset
        } else {
            0
        };
        out.extend_from_slice(tag);
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&4_u32.to_le_bytes());
        out.extend_from_slice(&(next as u32).to_le_bytes());
        out.resize(payload_offset, 0);
        out.extend_from_slice(payload);
    }

    /// Builds a minimal ILFF FONT file with one glyph mapped to `A`.
    fn synthetic_font_file() -> Vec<u8> {
        let fnth = synthetic_font_header();
        let anmf = synthetic_glyph_record();
        let tran = synthetic_character_map();
        let texh = synthetic_texture_header();
        let body = synthetic_pixel_body();
        let mut out = Vec::new();

        out.extend_from_slice(b"ILFF");
        out.extend_from_slice(&0_u32.to_le_bytes());
        out.extend_from_slice(&4_u32.to_le_bytes());
        out.extend_from_slice(&0_u32.to_le_bytes());
        out.extend_from_slice(b"FONT");
        push_chunk(&mut out, b"FNTH", &fnth, true);
        push_chunk(&mut out, b"ANMF", &anmf, true);
        push_chunk(&mut out, b"TRAN", &tran, true);
        push_chunk(&mut out, b"TEXH", &texh, true);
        push_chunk(&mut out, b"BODY", &body, false);

        let size = out.len() as u32;

        out[4..8].copy_from_slice(&size.to_le_bytes());

        out
    }

    /// Builds the FNTH word table for the synthetic font header.
    fn synthetic_font_header() -> Vec<u8> {
        let mut fnth = Vec::new();

        for word in [1_u32, 1, 32, 2, 2, 2] {
            fnth.extend_from_slice(&word.to_le_bytes());
        }

        fnth
    }

    /// Builds one synthetic glyph record covering a 2x2 cell.
    fn synthetic_glyph_record() -> Vec<u8> {
        let mut anmf = vec![0_u8; GLYPH_RECORD_BYTES];

        anmf[0x0c..0x10].copy_from_slice(&0.5_f32.to_bits().to_le_bytes());
        anmf[0x10..0x14].copy_from_slice(&0.5_f32.to_bits().to_le_bytes());
        anmf[0x16..0x18].copy_from_slice(&2_u16.to_le_bytes());
        anmf[0x18..0x1a].copy_from_slice(&2_u16.to_le_bytes());
        anmf[0x1a..0x1c].copy_from_slice(&3_u16.to_le_bytes());

        anmf
    }

    /// Builds the synthetic character map with uppercase A mapped to glyph one.
    fn synthetic_character_map() -> Vec<u8> {
        let mut tran = vec![0_u8; CHARACTER_COUNT * CHARACTER_MAP_STRIDE];

        tran[usize::from(b'A') * CHARACTER_MAP_STRIDE] = 1;

        tran
    }

    /// Builds the texture header for a 4x4 BGRA atlas.
    fn synthetic_texture_header() -> Vec<u8> {
        let mut texh = vec![0_u8; 24];

        texh[0..4].copy_from_slice(&BGRA_FORMAT.to_le_bytes());
        texh[0x0e..0x10].copy_from_slice(&4_u16.to_le_bytes());
        texh[0x10..0x12].copy_from_slice(&4_u16.to_le_bytes());

        texh
    }

    /// Builds four white pixels followed by transparent black pixels.
    fn synthetic_pixel_body() -> Vec<u8> {
        let mut body = vec![0_u8; 64];

        for index in 0..4 {
            body[index * 4..index * 4 + 4].copy_from_slice(&[255; 4]);
        }

        body
    }

    #[test]
    fn ilff_font_decodes_glyph_metrics_character_map_and_bgra_atlas() {
        let bytes = synthetic_font_file();
        let font = BitmapFontScene::from_font_bytes(&bytes).expect("decode synthetic font");
        let glyph = font.glyph_for_byte(b'A').expect("mapped glyph");

        assert_eq!((font.texture.width, font.texture.height), (4, 4));
        assert_eq!(font.texture.pixel(0, 0), Some(Rgba8::opaque(255, 255, 255)));
        assert_eq!(
            font.texture.pixel(3, 3),
            Some(Rgba8 {
                red: 0,
                green: 0,
                blue: 0,
                alpha: 0,
            })
        );
        assert!(font.glyph_for_byte(b'B').is_none());
        assert_eq!(font.advance_for_byte(b'A'), 3);
        assert_eq!(font.advance_for_byte(b'B'), 2);
        assert_eq!((glyph.min_u, glyph.max_u), (0.0, 0.5));
        assert_eq!(
            (glyph.cell_width, glyph.cell_height, glyph.advance),
            (2, 2, 3)
        );
        assert!(!font.fixed_width);
    }
}
