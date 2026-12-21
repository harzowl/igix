//! ILFF resource archive (`NAME` plus value chunk) parsing.

use std::fmt;

use igix_core::pack_four_byte_code;

use crate::container::{ChunkTag, IlffFile, IlffForm};

/// Kind of resource-archive validation failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceArchiveErrorKind {
    /// The underlying ILFF container was malformed.
    Container,

    /// Root form is not the resource archive form `IRES`.
    NotResourceArchive,

    /// A `NAME` payload has no NUL terminator.
    MissingTerminator,

    /// A `NAME` payload is empty before its terminator.
    EmptyName,

    /// A `NAME` payload is not valid UTF-8 text.
    InvalidUtfEncoding,

    /// A value chunk appeared without a preceding `NAME` chunk.
    MissingName,

    /// A `NAME` chunk was followed by another `NAME` or the end of the chain.
    NameWithoutValue,
}

impl fmt::Display for ResourceArchiveErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Container => "invalid ILFF container",
            Self::NotResourceArchive => "root form is not IRES",
            Self::MissingTerminator => "resource name has no NUL terminator",
            Self::EmptyName => "resource name is empty",
            Self::InvalidUtfEncoding => "resource name is not valid UTF-8",
            Self::MissingName => "value chunk has no preceding name",
            Self::NameWithoutValue => "name chunk has no following value",
        };

        formatter.write_str(text)
    }
}

/// Resource-archive failure with kind and input offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceArchiveError {
    /// Classification of the archive failure.
    kind: ResourceArchiveErrorKind,

    /// Byte offset in the input where validation failed.
    offset: usize,

    /// Underlying container error when `kind` is `Container`.
    container: Option<crate::IlffError>,
}

impl ResourceArchiveError {
    /// Creates a non-container archive error.
    fn new(kind: ResourceArchiveErrorKind, offset: usize) -> Self {
        Self {
            kind,
            offset,
            container: None,
        }
    }

    /// Wraps a container parse failure.
    fn from_container(error: crate::IlffError) -> Self {
        Self {
            offset: error.offset(),
            container: Some(error),
            kind: ResourceArchiveErrorKind::Container,
        }
    }

    /// Returns the archive failure classification.
    #[must_use]
    pub fn kind(&self) -> ResourceArchiveErrorKind {
        self.kind
    }

    /// Returns the byte offset where validation failed.
    #[must_use]
    pub fn offset(&self) -> usize {
        self.offset
    }

    /// Returns the underlying ILFF error for container failures.
    #[must_use]
    pub fn container_error(&self) -> Option<&crate::IlffError> {
        self.container.as_ref()
    }
}

impl fmt::Display for ResourceArchiveError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(error) = &self.container {
            return write!(formatter, "{error}");
        }

        write!(
            formatter,
            "ILFF archive {} at byte {}",
            self.kind, self.offset
        )
    }
}

impl std::error::Error for ResourceArchiveError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.container
            .as_ref()
            .map(|error| error as &(dyn std::error::Error + 'static))
    }
}

/// Value carried by one resource entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveValue<'a> {
    /// Binary payload from a `BODY` chunk.
    Body {
        /// Borrowed payload bytes.
        data: &'a [u8],
    },

    /// Inline text payload from a `CSTR` chunk.
    CStr {
        /// Borrowed payload bytes.
        data: &'a [u8],
    },

    /// Semicolon-separated path-list payload from a `PATH` chunk.
    PathList {
        /// Borrowed payload bytes.
        data: &'a [u8],
    },

    /// Unrecognised value chunk preserved losslessly.
    Other {
        /// Four-byte value tag captured from the chunk header before payload preservation.
        tag: ChunkTag,

        /// Borrowed payload bytes.
        data: &'a [u8],
    },
}

impl<'a> ArchiveValue<'a> {
    /// Returns the payload bytes regardless of value tag.
    #[must_use]
    pub fn raw_bytes(&self) -> &'a [u8] {
        match self {
            Self::Body { data } | Self::CStr { data } | Self::PathList { data } => data,
            Self::Other { data, .. } => data,
        }
    }

    /// Returns the binary payload when this is a `BODY` value.
    #[must_use]
    pub fn as_body(&self) -> Option<&'a [u8]> {
        match self {
            Self::Body { data } => Some(data),
            Self::CStr { .. } | Self::PathList { .. } | Self::Other { .. } => None,
        }
    }

    /// Returns the stored value-chunk tag for matching without allocating.
    #[must_use]
    pub fn tag(&self) -> ChunkTag {
        match self {
            Self::Body { .. } => ChunkTag {
                bits: pack_four_byte_code(b'B', b'O', b'D', b'Y'),
            },
            Self::CStr { .. } => ChunkTag {
                bits: pack_four_byte_code(b'C', b'S', b'T', b'R'),
            },
            Self::PathList { .. } => ChunkTag {
                bits: pack_four_byte_code(b'P', b'A', b'T', b'H'),
            },
            Self::Other { tag, .. } => *tag,
        }
    }
}

/// One resource entry pairing a logical name with its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArchiveEntry<'a> {
    /// Logical resource name without trailing NUL padding.
    name: &'a str,

    /// Input offset of the `NAME` chunk header.
    name_offset: usize,

    /// Parsed value chunk.
    value: ArchiveValue<'a>,
}

impl<'a> ArchiveEntry<'a> {
    /// Returns the logical resource name.
    #[must_use]
    pub fn name(&self) -> &'a str {
        self.name
    }

    /// Returns the input offset of the entry's `NAME` chunk header.
    #[must_use]
    pub fn name_offset(&self) -> usize {
        self.name_offset
    }

    /// Returns the parsed value paired with this name in chain order.
    #[must_use]
    pub fn value(&self) -> ArchiveValue<'a> {
        self.value
    }
}

/// Parsed ILFF resource archive preserving input and unknown chunks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceArchive<'a> {
    /// Underlying parsed ILFF container.
    file: IlffFile<'a>,

    /// Resource entries in chain order.
    entries: Vec<ArchiveEntry<'a>>,
}

impl<'a> ResourceArchive<'a> {
    /// Parses a resource archive and pairs `NAME` chunks with value chunks.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, ResourceArchiveError> {
        let file = IlffFile::parse(bytes).map_err(ResourceArchiveError::from_container)?;

        if file.form() != IlffForm::Resources {
            return Err(ResourceArchiveError::new(
                ResourceArchiveErrorKind::NotResourceArchive,
                16,
            ));
        }

        let mut entries = Vec::new();
        let mut pending_name: Option<(usize, &'a str)> = None;

        for chunk in file.chunks() {
            if chunk.tag().matches(b"NAME") {
                if let Some((offset, _)) = pending_name {
                    return Err(ResourceArchiveError::new(
                        ResourceArchiveErrorKind::NameWithoutValue,
                        offset,
                    ));
                }

                let name = parse_name(chunk.payload(), chunk.header_offset())?;

                pending_name = Some((chunk.header_offset(), name));
            } else {
                let Some((name_offset, name)) = pending_name.take() else {
                    return Err(ResourceArchiveError::new(
                        ResourceArchiveErrorKind::MissingName,
                        chunk.header_offset(),
                    ));
                };
                let tag = chunk.tag();
                let value = if tag.matches(b"BODY") {
                    ArchiveValue::Body {
                        data: chunk.payload(),
                    }
                } else if tag.matches(b"CSTR") {
                    ArchiveValue::CStr {
                        data: chunk.payload(),
                    }
                } else if tag.matches(b"PATH") {
                    ArchiveValue::PathList {
                        data: chunk.payload(),
                    }
                } else {
                    ArchiveValue::Other {
                        tag,
                        data: chunk.payload(),
                    }
                };

                entries.push(ArchiveEntry {
                    name,
                    name_offset,
                    value,
                });
            }
        }

        if let Some((offset, _)) = pending_name {
            return Err(ResourceArchiveError::new(
                ResourceArchiveErrorKind::NameWithoutValue,
                offset,
            ));
        }

        Ok(Self { file, entries })
    }

    /// Returns the complete original input bytes.
    #[must_use]
    pub fn bytes(&self) -> &'a [u8] {
        self.file.bytes()
    }

    /// Returns the underlying ILFF container.
    #[must_use]
    pub fn file(&self) -> &IlffFile<'a> {
        &self.file
    }

    /// Returns all archive entries in chain order.
    #[must_use]
    pub fn entries(&self) -> &[ArchiveEntry<'a>] {
        &self.entries
    }

    /// Returns the first entry with the requested exact logical name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&ArchiveEntry<'a>> {
        self.entries.iter().find(|entry| entry.name == name)
    }
}

/// Parses a `NAME` payload up to its first NUL byte.
fn parse_name(payload: &[u8], offset: usize) -> Result<&str, ResourceArchiveError> {
    let terminator = payload.iter().position(|byte| *byte == 0).ok_or_else(|| {
        ResourceArchiveError::new(ResourceArchiveErrorKind::MissingTerminator, offset)
    })?;
    let name_bytes = &payload[..terminator];

    if name_bytes.is_empty() {
        return Err(ResourceArchiveError::new(
            ResourceArchiveErrorKind::EmptyName,
            offset,
        ));
    }

    std::str::from_utf8(name_bytes).map_err(|_| {
        ResourceArchiveError::new(ResourceArchiveErrorKind::InvalidUtfEncoding, offset)
    })
}
