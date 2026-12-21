#![deny(unsafe_code)]

//! Shared synthetic-fixture and opt-in corpus helpers for IGIX tests.
//!
//! The crate is a development dependency only. It never contains game assets
//! and never writes to the corpus; corpus helpers read only paths supplied by
//! the documented `IGIX_CORPUS_DIR` environment variable.

use std::path::{Path, PathBuf};

pub mod fixtures;
pub mod hostile;

/// Writes a little-endian `u16` into a synthetic fixture buffer.
///
/// The caller must provide a slice large enough for the two bytes starting at
/// `offset`. This helper is intended for tests that build format fixtures.
pub fn write_u16_le(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

/// Writes a little-endian `u32` into a synthetic fixture buffer.
///
/// The caller must provide a slice large enough for the four bytes starting at
/// `offset`. This helper is intended for tests that build format fixtures.
pub fn write_u32_le(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

/// One synthetic ILFF chunk with its stored tag and payload bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IlffChunkFixture<'a> {
    /// Four stored tag bytes copied unchanged into the chunk header.
    pub tag: &'a [u8],

    /// Chunk payload bytes placed after the header.
    pub payload: &'a [u8],
}

impl<'a> IlffChunkFixture<'a> {
    /// Creates one synthetic chunk fixture from tag bytes and a payload slice.
    #[must_use]
    pub const fn new(tag: &'a [u8], payload: &'a [u8]) -> Self {
        Self { tag, payload }
    }
}

/// One synthetic ILFF resource entry pairing a logical name with a value chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IlffArchiveEntry<'a> {
    /// Logical resource name written as NUL-terminated UTF-8.
    pub name: &'a str,

    /// Four-byte value-chunk tag copied unchanged into the value header.
    pub tag: &'a [u8],

    /// Value payload bytes placed after the value chunk header.
    pub payload: &'a [u8],
}

impl<'a> IlffArchiveEntry<'a> {
    /// Creates one archive entry from its logical name, value tag and payload.
    #[must_use]
    pub const fn new(name: &'a str, tag: &'a [u8], payload: &'a [u8]) -> Self {
        Self { name, tag, payload }
    }
}

/// One offset table and matching NUL-terminated data block for a QVM fixture.
struct QvmTableFixture {
    /// Little-endian u32 offsets measured from the data block start.
    table: Vec<u8>,

    /// NUL-terminated entry bytes referenced by the offset table.
    data: Vec<u8>,
}

/// Builds a synthetic ILFF container with four-byte chunk alignment.
///
/// Tags are copied exactly as supplied, so callers constructing inner MEF
/// containers must pass already reversed stored tags. The returned slice is
/// aligned to the supplied alignment and contains zeroed padding between chunks.
#[must_use]
pub fn build_ilff_container(
    alignment: u32,
    form: &[u8],
    chunks: &[IlffChunkFixture<'_>],
) -> Vec<u8> {
    let alignment = alignment as usize;
    let start = (20 + alignment - 1) & !(alignment - 1);
    let mut positions = Vec::with_capacity(chunks.len());
    let mut position = start;

    for chunk in chunks {
        position = (position + 3) & !3;
        positions.push(position);
        position = (position + 16 + chunk.payload.len() + 3) & !3;
    }

    let root_size = position.max(start);
    let mut bytes = vec![0_u8; root_size];

    bytes[0..4].copy_from_slice(b"ILFF");
    write_u32_le(&mut bytes, 4, root_size as u32);
    write_u32_le(&mut bytes, 8, alignment as u32);
    bytes[16..20].copy_from_slice(form);

    for (index, chunk) in chunks.iter().enumerate() {
        let chunk_start = positions[index];
        let payload_offset = chunk_start + 16;
        let next_offset = positions
            .get(index + 1)
            .map_or(0, |next| (next - chunk_start) as u32);

        bytes[chunk_start..chunk_start + 4].copy_from_slice(chunk.tag);
        write_u32_le(&mut bytes, chunk_start + 4, chunk.payload.len() as u32);
        write_u32_le(&mut bytes, chunk_start + 8, 4);
        write_u32_le(&mut bytes, chunk_start + 12, next_offset);
        bytes[payload_offset..payload_offset + chunk.payload.len()].copy_from_slice(chunk.payload);
    }

    bytes
}

/// Builds a synthetic ILFF resource archive from logical entries.
///
/// Each name is written as NUL-terminated UTF-8 followed by its value chunk.
/// The helper is shared by format and asset tests so fixtures stay consistent.
#[must_use]
pub fn build_ilff_archive(entries: &[IlffArchiveEntry<'_>]) -> Vec<u8> {
    let names: Vec<Vec<u8>> = entries
        .iter()
        .map(|entry| {
            let mut bytes = entry.name.as_bytes().to_vec();

            bytes.push(0);

            bytes
        })
        .collect();
    let mut chunks: Vec<IlffChunkFixture<'_>> = Vec::new();

    for (index, entry) in entries.iter().enumerate() {
        chunks.push(IlffChunkFixture::new(b"NAME", names[index].as_slice()));
        chunks.push(IlffChunkFixture::new(entry.tag, entry.payload));
    }

    build_ilff_container(4, b"IRES", &chunks)
}

/// Builds a synthetic QVM v8 container from raw table entry bytes.
///
/// The identifier and string tables are placed contiguously after the 60-byte
/// header, followed by the code slice. Header layout field 2 is set to five.
#[must_use]
pub fn build_qvm_raw(code: &[u8], identifiers: &[&[u8]], strings: &[&[u8]]) -> Vec<u8> {
    let identifier_fixture = qvm_table(identifiers);
    let identifier_table = identifier_fixture.table;
    let identifier_data = identifier_fixture.data;
    let string_fixture = qvm_table(strings);
    let string_table = string_fixture.table;
    let string_data = string_fixture.data;
    let identifier_table_offset = 60_usize;
    let identifier_data_offset = identifier_table_offset + identifier_table.len();
    let string_table_offset = identifier_data_offset + identifier_data.len();
    let string_data_offset = string_table_offset + string_table.len();
    let code_offset = string_data_offset + string_data.len();
    let mut bytes = vec![0_u8; code_offset];

    bytes[0..4].copy_from_slice(b"LOOP");
    write_u32_le(&mut bytes, 4, 8);
    write_u32_le(&mut bytes, 8, 5);
    write_u32_le(&mut bytes, 12, identifier_table_offset as u32);
    write_u32_le(&mut bytes, 16, identifier_data_offset as u32);
    write_u32_le(&mut bytes, 20, identifier_table.len() as u32);
    write_u32_le(&mut bytes, 24, identifier_data.len() as u32);
    write_u32_le(&mut bytes, 28, string_table_offset as u32);
    write_u32_le(&mut bytes, 32, string_data_offset as u32);
    write_u32_le(&mut bytes, 36, string_table.len() as u32);
    write_u32_le(&mut bytes, 40, string_data.len() as u32);
    write_u32_le(&mut bytes, 44, code_offset as u32);
    write_u32_le(&mut bytes, 48, code.len() as u32);
    bytes[identifier_table_offset..identifier_data_offset].copy_from_slice(&identifier_table);
    bytes[identifier_data_offset..string_table_offset].copy_from_slice(&identifier_data);
    bytes[string_table_offset..string_data_offset].copy_from_slice(&string_table);
    bytes[string_data_offset..code_offset].copy_from_slice(&string_data);
    bytes.extend_from_slice(code);

    bytes
}

/// Builds a synthetic QVM v8 container from UTF-8 identifier and string entries.
#[must_use]
pub fn build_qvm_file(code: &[u8], identifiers: &[&str], strings: &[&str]) -> Vec<u8> {
    let identifiers: Vec<&[u8]> = identifiers.iter().map(|entry| entry.as_bytes()).collect();
    let strings: Vec<&[u8]> = strings.iter().map(|entry| entry.as_bytes()).collect();

    build_qvm_raw(code, &identifiers, &strings)
}

/// Builds one QVM offset table and its NUL-terminated data block.
fn qvm_table(entries: &[&[u8]]) -> QvmTableFixture {
    let mut table = Vec::with_capacity(entries.len() * 4);
    let mut data = Vec::new();

    for entry in entries {
        table.extend_from_slice(&(data.len() as u32).to_le_bytes());
        data.extend_from_slice(entry);
        data.push(0);
    }

    QvmTableFixture { table, data }
}

/// Returns the retail corpus root, requiring `IGIX_CORPUS_DIR`.
///
/// Ignored corpus tests call this only when the maintainer explicitly runs
/// them; a missing variable fails with the required setup instruction instead
/// of silently skipping assertions.
#[must_use]
pub fn corpus_root() -> PathBuf {
    let value = std::env::var_os("IGIX_CORPUS_DIR")
        .expect("set IGIX_CORPUS_DIR to the retail data root before running ignored corpus tests");

    PathBuf::from(value)
}

/// Reads one corpus file by relative logical path and panics with that path.
///
/// Opt-in corpus tests use this helper so a missing or unreadable maintainer
/// file reports a portable logical path rather than the local corpus root.
#[must_use]
pub fn corpus_read(relative_path: &str) -> Vec<u8> {
    let path = corpus_root().join(relative_path);

    std::fs::read(&path).unwrap_or_else(|error| {
        panic!(
            "{relative_path}: cannot read corpus file ({})",
            error.kind()
        )
    })
}

/// Read-only file inventory of the retail corpus for one extension.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorpusFiles {
    /// Corpus root supplied through `IGIX_CORPUS_DIR`.
    root: PathBuf,

    /// Files below the root with the requested extension.
    files: Vec<PathBuf>,
}

impl CorpusFiles {
    /// Collects every corpus file with the given extension.
    ///
    /// The root is read only. The file list preserves filesystem enumeration
    /// order, and callers compare counts or named logical paths.
    #[must_use]
    pub fn with_extension(extension: &str) -> Self {
        let root = corpus_root();
        let mut files = Vec::new();

        collect_corpus_files(&root, &mut files);
        files.retain(|path| path.extension().and_then(|value| value.to_str()) == Some(extension));

        Self { root, files }
    }

    /// Returns the corpus root path.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Returns the collected file paths in discovery order.
    #[must_use]
    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    /// Returns a corpus-relative display label for one collected file.
    ///
    /// The label omits the local root so failure messages stay portable.
    #[must_use]
    pub fn relative(&self, path: &Path) -> String {
        relative_display(&self.root, path)
    }
}

/// Recursively collects files below a corpus directory for read-only tests.
///
/// Directories are traversed in filesystem enumeration order; tests sort or
/// count entries rather than relying on that order.
fn collect_corpus_files(directory: &Path, files: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("cannot read corpus directory: {error}"));

    for entry in entries {
        let path = entry
            .unwrap_or_else(|error| panic!("cannot read corpus entry: {error}"))
            .path();

        if path.is_dir() {
            collect_corpus_files(&path, files);
        } else {
            files.push(path);
        }
    }
}

/// Returns a corpus-relative display path that excludes the local root prefix.
///
/// Assertions use this label so a failing opt-in corpus test names the logical
/// corpus file without printing the maintainer's local filesystem location.
#[must_use]
pub fn relative_display(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests;
