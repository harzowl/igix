#![deny(unsafe_code)]

//! ILFF container and resource-archive parsing.
//!
//! The crate parses Project IGI `.res` and `.fnt` ILFF files while borrowing
//! the input bytes. Unknown chunks and padding stay available through chunk
//! slices and the original input; parsing never copies or modifies payloads.

mod archive;
mod container;
mod error;

pub use archive::{
    ArchiveEntry, ArchiveValue, ResourceArchive, ResourceArchiveError, ResourceArchiveErrorKind,
};
pub use container::{Chunk, ChunkTag, FormTag, IlffContainer, IlffFile, IlffForm};
pub use error::{IlffError, IlffErrorKind};

#[cfg(test)]
mod tests;
