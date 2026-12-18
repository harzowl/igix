#![deny(unsafe_code)]

//! Shared synthetic-fixture and opt-in corpus helpers for IGIX tests.
//!
//! The crate is a development dependency only. It never contains game assets
//! and never writes to the corpus; corpus helpers read only paths supplied by
//! the documented `IGIX_CORPUS_DIR` environment variable.

use std::path::{Path, PathBuf};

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
