//! Data-root validation, archive mounting and shared resource lookup.

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use igix_formats_ilff::ResourceArchive;

use crate::error::{AssetError, AssetErrorKind};

/// Shared immutable bytes returned for archive resources and loose files.
pub type SharedBytes = Arc<[u8]>;

/// Validated read-only retail data root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataRoot {
    /// Root directory containing `missions/` and `common/`.
    root: PathBuf,
}

impl DataRoot {
    /// Validates that a readable directory with a `missions/` child exists.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, AssetError> {
        let path = path.as_ref();
        let metadata = fs::metadata(path).map_err(|error| {
            AssetError::new(
                AssetErrorKind::RootUnreadable,
                "data-root",
                format!("cannot stat data root: {}", error.kind()),
            )
        })?;

        if !metadata.is_dir() {
            return Err(AssetError::new(
                AssetErrorKind::RootNotDirectory,
                "data-root",
                "path is not a directory",
            ));
        }

        fs::read_dir(path).map_err(|error| {
            AssetError::new(
                AssetErrorKind::RootUnreadable,
                "data-root",
                format!("cannot read data root: {}", error.kind()),
            )
        })?;

        let missions = path.join("missions");
        let missions_metadata = fs::metadata(&missions).map_err(|error| {
            AssetError::new(
                AssetErrorKind::MissingMissionsDirectory,
                "missions",
                format!("cannot access missions directory: {}", error.kind()),
            )
        })?;

        if !missions_metadata.is_dir() {
            return Err(AssetError::new(
                AssetErrorKind::MissingMissionsDirectory,
                "missions",
                "missions path is not a directory",
            ));
        }

        fs::read_dir(&missions).map_err(|error| {
            AssetError::new(
                AssetErrorKind::MissingMissionsDirectory,
                "missions",
                format!("cannot read missions directory: {}", error.kind()),
            )
        })?;

        Ok(Self {
            root: path.to_path_buf(),
        })
    }

    /// Returns the validated filesystem root path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.root
    }

    /// Reads a file by a safe relative logical path without archive lookup.
    pub fn read_relative(&self, relative_path: &str) -> Result<SharedBytes, AssetError> {
        validate_relative_path(relative_path)?;

        let path = self.root.join(relative_path);
        let bytes = fs::read(&path).map_err(|error| {
            let kind = match error.kind() {
                std::io::ErrorKind::NotFound => AssetErrorKind::MissingFile,
                _ => AssetErrorKind::ReadFailed,
            };

            AssetError::new(
                kind,
                relative_path,
                format!("read failed: {}", error.kind()),
            )
        })?;

        Ok(Arc::from(bytes.into_boxed_slice()))
    }

    /// Writes a loose file at a safe relative logical path without archive lookup.
    pub fn write_relative(&self, relative_path: &str, bytes: &[u8]) -> Result<(), AssetError> {
        validate_relative_path(relative_path)?;

        let path = self.root.join(relative_path);

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| {
                AssetError::new(
                    AssetErrorKind::WriteFailed,
                    relative_path,
                    format!("create directory failed: {}", error.kind()),
                )
            })?;
        }

        write_durable(&path, bytes).map_err(|error| {
            AssetError::new(
                AssetErrorKind::WriteFailed,
                relative_path,
                format!("write failed: {}", error.kind()),
            )
        })
    }
}

/// Writes bytes through a sibling temporary file and durable rename.
fn write_durable(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut temporary = path.as_os_str().to_os_string();

    temporary.push(".tmp");

    let temporary = PathBuf::from(temporary);
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&temporary)?;

    file.write_all(bytes)?;
    file.sync_all()?;

    fs::rename(&temporary, path)
}

/// Mounted archive resources plus loose-file fallback under one data root.
#[derive(Debug, Clone)]
pub struct ResourceStore {
    /// Validated root used for archive reads and loose files.
    root: DataRoot,

    /// First-mounted resources keyed by normalized logical name.
    resources: HashMap<String, SharedBytes>,

    /// First-mounted resources keyed by normalized basename.
    basenames: HashMap<String, SharedBytes>,
}

impl ResourceStore {
    /// Creates an empty store over one validated data root.
    #[must_use]
    pub fn new(root: DataRoot) -> Self {
        Self {
            root,
            resources: HashMap::new(),
            basenames: HashMap::new(),
        }
    }

    /// Returns the data root backing loose files and archive mounts.
    #[must_use]
    pub fn root(&self) -> &DataRoot {
        &self.root
    }

    /// Mounts one ILFF resource archive with first-mount-wins precedence.
    ///
    /// Returns the number of unique resource names inserted by this archive.
    pub fn mount_archive(&mut self, relative_path: &str) -> Result<usize, AssetError> {
        let bytes = self.root.read_relative(relative_path)?;
        let archive = ResourceArchive::parse(&bytes).map_err(|error| {
            AssetError::new(
                AssetErrorKind::ArchiveParse,
                relative_path,
                error.to_string(),
            )
            .with_offset(error.offset())
        })?;
        let mut inserted = 0_usize;

        for entry in archive.entries() {
            let key = normalize_logical_name(entry.name());

            if self.resources.contains_key(&key) {
                continue;
            }

            let data: SharedBytes = Arc::from(entry.value().raw_bytes());
            let basename = basename_of(&key).map(str::to_owned);

            self.resources.insert(key, Arc::clone(&data));

            if let Some(basename) = basename {
                self.basenames.entry(basename).or_insert(data);
            }

            inserted += 1;
        }

        Ok(inserted)
    }

    /// Mounts archive paths in order, so earlier archives win duplicate names.
    pub fn mount_archives<'a, I>(&mut self, paths: I) -> Result<(), AssetError>
    where
        I: IntoIterator<Item = &'a str>,
    {
        for path in paths {
            self.mount_archive(path)?;
        }

        Ok(())
    }

    /// Returns how many unique archive resources are currently mounted.
    #[must_use]
    pub fn resource_count(&self) -> usize {
        self.resources.len()
    }

    /// Reports whether an archive resource resolves by exact or basename key.
    #[must_use]
    pub fn contains_archive(&self, logical_name: &str) -> bool {
        self.lookup_archive(logical_name).is_some()
    }

    /// Resolves a logical resource from mounted archives only.
    pub fn read_archive(&self, logical_name: &str) -> Result<SharedBytes, AssetError> {
        self.lookup_archive(logical_name).ok_or_else(|| {
            AssetError::new(
                AssetErrorKind::MissingResource,
                logical_name,
                "not present in mounted archives",
            )
        })
    }

    /// Resolves a resource from archives first, then as a loose data-root file.
    pub fn read(&self, logical_name: &str) -> Result<SharedBytes, AssetError> {
        if let Some(bytes) = self.lookup_archive(logical_name) {
            return Ok(bytes);
        }

        match self.root.read_relative(logical_name) {
            Ok(bytes) => Ok(bytes),
            Err(error) => {
                if logical_name.contains(':') && error.kind() == AssetErrorKind::InvalidLogicalPath
                {
                    return Err(AssetError::new(
                        AssetErrorKind::MissingResource,
                        logical_name,
                        "not present in mounted archives",
                    ));
                }

                Err(error)
            }
        }
    }

    /// Reads a loose file relative to the data root, bypassing archive mounts.
    pub fn read_loose(&self, relative_path: &str) -> Result<SharedBytes, AssetError> {
        self.root.read_relative(relative_path)
    }

    /// Reads a loose file when present, returning `None` for a missing file.
    ///
    /// Other path-validation or read failures are returned unchanged.
    pub fn read_loose_optional(
        &self,
        relative_path: &str,
    ) -> Result<Option<SharedBytes>, AssetError> {
        match self.root.read_relative(relative_path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == AssetErrorKind::MissingFile => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Looks up exact normalized names first, then unique basenames.
    fn lookup_archive(&self, logical_name: &str) -> Option<SharedBytes> {
        let normalized = normalize_logical_name(logical_name);

        if let Some(bytes) = self.resources.get(&normalized) {
            return Some(Arc::clone(bytes));
        }

        basename_of(&normalized)
            .and_then(|basename| self.basenames.get(basename))
            .cloned()
    }
}

/// Normalizes logical resource names to uppercase forward-slash form.
fn normalize_logical_name(name: &str) -> String {
    name.trim_matches('\0')
        .replace('\\', "/")
        .to_ascii_uppercase()
}

/// Returns the normalized final path segment, if any.
fn basename_of(normalized: &str) -> Option<&str> {
    normalized
        .rsplit('/')
        .next()
        .filter(|segment| !segment.is_empty())
}

/// Rejects absolute paths, backslashes, colons and traversal segments.
fn validate_relative_path(relative_path: &str) -> Result<(), AssetError> {
    if relative_path.is_empty()
        || relative_path.starts_with('/')
        || relative_path.contains('\\')
        || relative_path.contains(':')
        || relative_path.contains('\0')
    {
        return Err(invalid_path(
            relative_path,
            "path is not a safe relative path",
        ));
    }

    for segment in relative_path.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(invalid_path(
                relative_path,
                "path contains an empty or dot segment",
            ));
        }
    }

    Ok(())
}

/// Builds the standard invalid-logical-path error.
fn invalid_path(relative_path: &str, reason: &str) -> AssetError {
    AssetError::new(AssetErrorKind::InvalidLogicalPath, relative_path, reason)
}
