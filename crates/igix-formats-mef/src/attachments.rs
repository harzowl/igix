//! MEF `ATTA` attachment records with local model-space transforms.

use crate::error::{MefError, MefErrorKind};
use crate::types::{MefChunk, VertexPosition};

/// Fixed byte size of one `ATTA` attachment record.
pub const ATTACHMENT_RECORD_SIZE: usize = 68;

/// Three stored rotation-basis rows from one attachment record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MefAttachmentRotation {
    /// First stored basis row.
    pub first: VertexPosition,

    /// Second stored basis row.
    pub second: VertexPosition,

    /// Third stored basis row.
    pub third: VertexPosition,
}

/// One named sub-model attachment stored in a parent MEF model.
#[derive(Debug, Clone, PartialEq)]
pub struct MefAttachment {
    /// Null-terminated child model name from the leading 16 bytes.
    pub name: String,

    /// Parent bone index, or `-1` when the attachment is not bone-bound.
    pub bone_index: i32,

    /// Local attachment position in raw model units.
    pub position: VertexPosition,

    /// Stored rotation-basis rows in file order.
    pub rotation: MefAttachmentRotation,
}

impl MefAttachment {
    /// Parses all fixed-size attachment records from an optional `ATTA` chunk.
    pub(crate) fn parse_all(chunk: Option<&MefChunk<'_>>) -> Result<Vec<Self>, MefError> {
        let Some(chunk) = chunk else {
            return Ok(Vec::new());
        };
        let payload = chunk.payload();

        if payload.len() % ATTACHMENT_RECORD_SIZE != 0 {
            return Err(MefError::new(
                MefErrorKind::InvalidAttachment,
                chunk.payload_offset(),
            ));
        }

        Ok(payload
            .as_chunks::<ATTACHMENT_RECORD_SIZE>()
            .0
            .iter()
            .map(|record| parse_attachment(record))
            .collect())
    }
}

/// Decodes one 68-byte attachment record in file order.
fn parse_attachment(record: &[u8]) -> MefAttachment {
    let name_bytes = &record[..16];
    let end = name_bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(name_bytes.len());
    let name = String::from_utf8_lossy(&name_bytes[..end]).into_owned();
    let float = |offset: usize| -> f32 {
        f32::from_le_bytes([
            record[offset],
            record[offset + 1],
            record[offset + 2],
            record[offset + 3],
        ])
    };
    let row = |offset: usize| VertexPosition {
        x: float(offset),
        y: float(offset + 4),
        z: float(offset + 8),
    };

    MefAttachment {
        name,
        bone_index: i32::from_le_bytes([record[64], record[65], record[66], record[67]]),
        position: VertexPosition {
            x: float(16),
            y: float(20),
            z: float(24),
        },
        rotation: MefAttachmentRotation {
            first: row(28),
            second: row(40),
            third: row(52),
        },
    }
}
