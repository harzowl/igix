//! Minimal big-endian EA IFF-85 chunk tree reader for animation sets.

/// Maximum IFF group nesting accepted while reading animation sets.
const MAX_IFF_DEPTH: usize = 32;

/// Four-byte IFF group identifier for `FORM`.
pub(super) const IFF_FORM: FourCc = FourCc::new(b'F', b'O', b'R', b'M');

/// Four-byte IFF group identifier for `LIST`.
pub(super) const IFF_LIST: FourCc = FourCc::new(b'L', b'I', b'S', b'T');

/// Four-byte IFF group identifier for `CAT `.
pub(super) const IFF_CATALOG: FourCc = FourCc::new(b'C', b'A', b'T', b' ');

/// Identifier for the outer `BOBJ` skeleton-root group.
pub(super) const IFF_BOBJ: FourCc = FourCc::new(b'B', b'O', b'B', b'J');

/// Identifier for the `BOBH` skeleton hierarchy group.
pub(super) const IFF_BOBH: FourCc = FourCc::new(b'B', b'O', b'B', b'H');

/// Identifier for the `BOAL` animation list group.
pub(super) const IFF_BOAL: FourCc = FourCc::new(b'B', b'O', b'A', b'L');

/// Identifier for the `BOSH` skeleton header chunk.
pub(super) const IFF_BOSH: FourCc = FourCc::new(b'B', b'O', b'S', b'H');

/// Identifier for the `PLST` parent-list chunk.
pub(super) const IFF_PLST: FourCc = FourCc::new(b'P', b'L', b'S', b'T');

/// Identifier for the `TLST` rest-translation list chunk.
pub(super) const IFF_TLST: FourCc = FourCc::new(b'T', b'L', b'S', b'T');

/// Identifier for the `BALH` animation-list header chunk.
pub(super) const IFF_BALH: FourCc = FourCc::new(b'B', b'A', b'L', b'H');

/// Identifier for one `BOAN` animation group.
pub(super) const IFF_BOAN: FourCc = FourCc::new(b'B', b'O', b'A', b'N');

/// Identifier for the `BOAH` clip header chunk.
pub(super) const IFF_BOAH: FourCc = FourCc::new(b'B', b'O', b'A', b'H');

/// Identifier for a `BORH` rotation-track header chunk.
pub(super) const IFF_BORH: FourCc = FourCc::new(b'B', b'O', b'R', b'H');

/// Identifier for a `BORD` rotation-track data chunk.
pub(super) const IFF_BORD: FourCc = FourCc::new(b'B', b'O', b'R', b'D');

/// Identifier for the `BOTH` root-translation header chunk.
pub(super) const IFF_BOTH: FourCc = FourCc::new(b'B', b'O', b'T', b'H');

/// Identifier for the `BOTD` root-translation data chunk.
pub(super) const IFF_BOTD: FourCc = FourCc::new(b'B', b'O', b'T', b'D');

/// Identifier for the `BOEH` event-list header chunk.
pub(super) const IFF_BOEH: FourCc = FourCc::new(b'B', b'O', b'E', b'H');

/// Identifier for the `BOED` event data chunk.
pub(super) const IFF_BOED: FourCc = FourCc::new(b'B', b'O', b'E', b'D');

/// Four-byte chunk identifier stored as individual byte fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct FourCc {
    /// First byte of the identifier in file order.
    first: u8,

    /// Second byte of the identifier in file order.
    second: u8,

    /// Third byte of the identifier in file order.
    third: u8,

    /// Fourth byte of the identifier in file order.
    fourth: u8,
}

impl FourCc {
    /// Builds a four-byte identifier from its ordered file bytes.
    pub(super) const fn new(first: u8, second: u8, third: u8, fourth: u8) -> Self {
        Self {
            first,
            second,
            third,
            fourth,
        }
    }
}

/// One borrowed EA IFF-85 chunk parsed for static skeleton lookup.
pub(super) struct IffChunk<'a> {
    /// Four-byte chunk identifier.
    id: FourCc,

    /// Four-byte group form type when this chunk is a group.
    form_type: Option<FourCc>,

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
    pub(super) fn has_form(&self, tag: FourCc) -> bool {
        self.form_type.as_ref() == Some(&tag)
    }

    /// Finds the first direct child carrying an identifier.
    pub(super) fn child(&self, id: FourCc) -> Option<&IffChunk<'a>> {
        self.children.iter().find(|child| child.id == id)
    }

    /// Finds the first direct group carrying a form type.
    pub(super) fn group(&self, form_type: FourCc) -> Option<&IffChunk<'a>> {
        self.children.iter().find(|child| child.has_form(form_type))
    }

    /// Returns direct group children carrying a form type in file order.
    pub(super) fn groups(&self, form_type: FourCc) -> Vec<&IffChunk<'a>> {
        self.children
            .iter()
            .filter(|child| child.has_form(form_type))
            .collect()
    }

    /// Returns direct children carrying a leaf identifier in file order.
    pub(super) fn children_with_id(&self, id: FourCc) -> Vec<&IffChunk<'a>> {
        self.children
            .iter()
            .filter(|child| child.id == id)
            .collect()
    }

    /// Parses a complete IFF file into its top-level chunks.
    pub(super) fn parse(bytes: &'a [u8]) -> Result<Vec<Self>, SkinParseError> {
        Ok(parse_range(bytes, 0, bytes.len(), 0)?.chunks)
    }
}

/// Result of parsing one IFF byte range.
struct ParsedRange<'a> {
    /// Top-level chunks in the range.
    chunks: Vec<IffChunk<'a>>,

    /// Offset after the last chunk and its even-byte padding.
    consumed_to: usize,
}

/// One parsed chunk together with the offsets needed by its parent range.
struct ParsedChunk<'a> {
    /// Parsed chunk node and its nested children.
    chunk: IffChunk<'a>,

    /// Offset immediately after this chunk's padded payload.
    next_offset: usize,

    /// Parent range end extended to cover this chunk when size-patched.
    adjusted_end: usize,
}

/// One parsed group chunk together with its corrected payload size.
struct ParsedGroup<'a> {
    /// Parsed group node with form type and children.
    chunk: IffChunk<'a>,

    /// Payload size after accounting for consumed child bytes.
    corrected_size: usize,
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
        let parsed = parse_chunk(bytes, offset, end, depth)?;

        chunks.push(parsed.chunk);
        offset = parsed.next_offset;
        end = end.max(parsed.adjusted_end);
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
) -> Result<ParsedChunk<'a>, SkinParseError> {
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

        size = group.corrected_size;

        group.chunk
    } else {
        parse_leaf_chunk(bytes, offset, body, size, id)?
    };
    let next_offset = body + size + (size & 1);

    Ok(ParsedChunk {
        chunk,
        next_offset,
        adjusted_end: adjusted_end.max(next_offset),
    })
}

/// Parses one non-group leaf chunk after its bounds have been recovered.
fn parse_leaf_chunk<'a>(
    bytes: &'a [u8],
    offset: usize,
    body: usize,
    size: usize,
    id: FourCc,
) -> Result<IffChunk<'a>, SkinParseError> {
    if body + size > bytes.len() {
        return Err(SkinParseError::new(
            offset + 4,
            "IFF leaf extends past the input",
        ));
    }

    Ok(IffChunk {
        id,
        form_type: None,
        payload: &bytes[body..body + size],
        children: Vec::new(),
    })
}

/// Parses one group chunk and returns it with its corrected payload size.
fn parse_group<'a>(
    bytes: &'a [u8],
    offset: usize,
    body: usize,
    size: usize,
    depth: usize,
    id: FourCc,
) -> Result<ParsedGroup<'a>, SkinParseError> {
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

    Ok(ParsedGroup {
        chunk: IffChunk {
            id,
            form_type: Some(form_type),
            payload: &[],
            children: children.chunks,
        },
        corrected_size,
    })
}

/// Reads four bytes at an offset as an IFF chunk identifier.
fn four_cc(bytes: &[u8], offset: usize) -> Result<FourCc, SkinParseError> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| SkinParseError::new(offset, "truncated IFF identifier"))?;
    let Some(slice) = bytes.get(offset..end) else {
        return Err(SkinParseError::new(offset, "truncated IFF identifier"));
    };

    Ok(FourCc::new(slice[0], slice[1], slice[2], slice[3]))
}

/// Reads one little-endian signed 32-bit integer when four bytes are present.
pub(super) fn read_i32_le(bytes: &[u8], offset: usize) -> Option<i32> {
    let end = offset.checked_add(4)?;
    let slice = bytes.get(offset..end)?;

    Some(i32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// Reads one big-endian unsigned 32-bit integer or reports a parse error.
fn read_u32_be(bytes: &[u8], offset: usize) -> Result<u32, SkinParseError> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| SkinParseError::new(offset, "truncated IFF size word"))?;
    let Some(slice) = bytes.get(offset..end) else {
        return Err(SkinParseError::new(offset, "truncated IFF size word"));
    };

    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// Reads one little-endian float when four bytes are present.
pub(super) fn read_f32_le(bytes: &[u8], offset: usize) -> Option<f32> {
    let end = offset.checked_add(4)?;
    let slice = bytes.get(offset..end)?;

    Some(f32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}
