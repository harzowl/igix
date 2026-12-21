#![deny(unsafe_code)]

//! Big-endian FORM/MTP package parsing and model-to-texture mapping.
//!
//! MTP packages frame chunks as big-endian IFF data while their count words,
//! names and index tables use little-endian payload integers. The crate keeps
//! every chunk and original byte slice available so unknown metadata and
//! padding stay lossless, and resolves each INST material slot through GTT to
//! its TEXF texture name.

mod error;
mod form;
mod mapping;
mod names;
mod package;

pub use error::{MtpError, MtpErrorKind};
pub use form::{FormChunk, FormChunkTag, MtpForm, MtpFormType};
pub use mapping::{MaterialTableEntry, ModelMapping};
pub use package::MtpPackage;

#[cfg(test)]
mod tests;
