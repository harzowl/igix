//! Minimal big-endian EA IFF-85 chunk tree reader for animation sets.

/// Maximum IFF group nesting accepted while reading animation sets.
const MAX_IFF_DEPTH: usize = 32;

/// Four-byte IFF group identifier for `FORM`.
const IFF_FORM: [u8; 4] = *b"FORM";

/// Four-byte IFF group identifier for `LIST`.
const IFF_LIST: [u8; 4] = *b"LIST";

/// Four-byte IFF group identifier for `CAT `.
const IFF_CATALOG: [u8; 4] = *b"CAT ";

/// One borrowed EA IFF-85 chunk parsed for static skeleton lookup.
pub(super) struct IffChunk<'a> {
    /// Four-byte chunk identifier.
    id: [u8; 4],

    /// Four-byte group form type when this chunk is a group.
    form_type: Option<[u8; 4]>,

    /// Leaf payload bytes; empty for group nodes.
    payload: &'a [u8],

    /// Nested group or leaf chunks in file order.
    children: Vec<IffChunk<'a>>,
}

impl<'a> IffChunk<'a> {
    /// Returns the leaf payload bytes.
    pub(super) fn payload(&self) -> &'a [u8] {
        self.payload
    }

    /// Reports whether this group carries one form type.
    pub(super) fn has_form(&self, tag: &[u8; 4]) -> bool {
        self.form_type.as_ref() == Some(tag)
    }

    /// Finds the first direct child carrying an identifier.
    pub(super) fn child(&self, id: [u8; 4]) -> Option<&IffChunk<'a>> {
        self.children.iter().find(|child| child.id == id)
    }

    /// Finds the first direct group carrying a form type.
    pub(super) fn group(&self, form_type: [u8; 4]) -> Option<&IffChunk<'a>> {
        self.children
            .iter()
            .find(|child| child.has_form(&form_type))
    }

    /// Returns direct group children carrying a form type in file order.
    pub(super) fn groups(&self, form_type: [u8; 4]) -> Vec<&IffChunk<'a>> {
        self.children
            .iter()
            .filter(|child| child.has_form(&form_type))
            .collect()
    }

    /// Returns direct children carrying a leaf identifier in file order.
    pub(super) fn children_with_id(&self, id: [u8; 4]) -> Vec<&IffChunk<'a>> {
        self.children
            .iter()
            .filter(|child| child.id == id)
            .collect()
    }
}

/// Result of parsing one IFF byte range.
struct ParsedRange<'a> {
    /// Top-level chunks in the range.
    chunks: Vec<IffChunk<'a>>,

    /// Offset after the last chunk and its even-byte padding.
    consumed_to: usize,
}

/// Parsed IFF range helper with one byte offset and static reason.
pub(super) struct SkinParseError {
    /// Input byte offset of the malformed chunk.
    pub(super) offset: usize,

    /// Static diagnostic text explaining the rejected layout.
    pub(super) reason: &'static str,
}

impl SkinParseError {
    /// Creates one parse error at an input offset.
    fn new(offset: usize, reason: &'static str) -> Self {
        Self { offset, reason }
    }
}

/// Parses a complete IFF file into its top-level chunks.
pub(super) fn parse_iff(bytes: &[u8]) -> Result<Vec<IffChunk<'_>>, SkinParseError> {
    Ok(parse_range(bytes, 0, bytes.len(), 0)?.chunks)
}

/// Parses one IFF chunk range into a borrowed tree with size-patch recovery.
fn parse_range<'a>(
    bytes: &'a [u8],
    mut offset: usize,
    mut end: usize,
    depth: usize,
) -> Result<ParsedRange<'a>, SkinParseError> {
    if depth > MAX_IFF_DEPTH {
        return Err(SkinParseError::new(offset, "IFF nesting is too deep"));
    }

    let mut chunks = Vec::new();

    while offset.saturating_add(8) <= end && offset.saturating_add(8) <= bytes.len() {
        let (chunk, next_offset, adjusted_end) = parse_chunk(bytes, offset, end, depth)?;

        chunks.push(chunk);
        offset = next_offset;
        end = end.max(adjusted_end);
    }

    Ok(ParsedRange {
        chunks,
        consumed_to: offset,
    })
}

/// Parses one chunk and returns its next offset plus the adjusted range end.
fn parse_chunk<'a>(
    bytes: &'a [u8],
    offset: usize,
    end: usize,
    depth: usize,
) -> Result<(IffChunk<'a>, usize, usize), SkinParseError> {
    let id = four_cc(bytes, offset)?;
    let raw_size = read_u32_be(bytes, offset + 4)?;
    let body = offset + 8;
    let mut size = usize::try_from(raw_size)
        .map_err(|_| SkinParseError::new(offset + 4, "IFF chunk size is too large"))?;
    let mut adjusted_end = end;

    if size > end.saturating_sub(body) {
        if size > bytes.len().saturating_sub(body) {
            return Err(SkinParseError::new(
                offset + 4,
                "IFF chunk extends past the input",
            ));
        }

        adjusted_end = body + size;
    }

    let is_group = id == IFF_FORM || id == IFF_LIST || id == IFF_CATALOG;
    let chunk = if is_group {
        let group = parse_group(bytes, offset, body, size, depth, id)?;

        size = group.1;

        group.0
    } else {
        if body + size > bytes.len() {
            return Err(SkinParseError::new(
                offset + 4,
                "IFF leaf extends past the input",
            ));
        }

        IffChunk {
            id,
            form_type: None,
            payload: &bytes[body..body + size],
            children: Vec::new(),
        }
    };
    let next_offset = body + size + (size & 1);

    Ok((chunk, next_offset, adjusted_end.max(next_offset)))
}

/// Parses one group chunk and returns it with its corrected payload size.
fn parse_group<'a>(
    bytes: &'a [u8],
    offset: usize,
    body: usize,
    size: usize,
    depth: usize,
    id: [u8; 4],
) -> Result<(IffChunk<'a>, usize), SkinParseError> {
    if size < 4 || body + 4 > bytes.len() {
        return Err(SkinParseError::new(
            offset,
            "IFF group has no four-byte form type",
        ));
    }

    let form_type = four_cc(bytes, body)?;
    let children = parse_range(bytes, body + 4, body + size, depth + 1)?;
    let corrected_size = size.max(children.consumed_to.saturating_sub(body));

    if body + corrected_size > bytes.len() {
        return Err(SkinParseError::new(
            offset + 4,
            "IFF group extends past the input",
        ));
    }

    Ok((
        IffChunk {
            id,
            form_type: Some(form_type),
            payload: &[],
            children: children.chunks,
        },
        corrected_size,
    ))
}

/// Reads one fixed-size byte array at an offset when it fits.
fn read_array<const SIZE: usize>(bytes: &[u8], offset: usize) -> Option<[u8; SIZE]> {
    let end = offset.checked_add(SIZE)?;

    bytes.get(offset..end)?.try_into().ok()
}

/// Reads four bytes at an offset as a chunk identifier.
fn four_cc(bytes: &[u8], offset: usize) -> Result<[u8; 4], SkinParseError> {
    read_array::<4>(bytes, offset)
        .ok_or_else(|| SkinParseError::new(offset, "truncated IFF identifier"))
}

/// Reads one little-endian signed 32-bit integer when four bytes are present.
pub(super) fn read_i32_le(bytes: &[u8], offset: usize) -> Option<i32> {
    read_array::<4>(bytes, offset).map(i32::from_le_bytes)
}

/// Reads one big-endian unsigned 32-bit integer or reports a parse error.
fn read_u32_be(bytes: &[u8], offset: usize) -> Result<u32, SkinParseError> {
    read_array::<4>(bytes, offset)
        .map(u32::from_be_bytes)
        .ok_or_else(|| SkinParseError::new(offset, "truncated IFF size word"))
}

/// Reads one little-endian float when four bytes are present.
pub(super) fn read_f32_le(bytes: &[u8], offset: usize) -> Option<f32> {
    read_array::<4>(bytes, offset).map(f32::from_le_bytes)
}
