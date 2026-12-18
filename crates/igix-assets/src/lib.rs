#![deny(unsafe_code)]

//! Retail data-root validation, archive mounting and resource lookup.
//!
//! `DataRoot` validates a readable root with a `missions/` directory without
//! checking for `IGI.exe`. `ResourceStore` mounts ILFF `.res` archives in order
//! with first-mount-wins precedence, indexes logical resource names
//! case-insensitively, supports basename fallback for shared assets and returns
//! shared immutable payload buffers. Loose files resolve relative to the data
//! root with traversal checks.

mod error;
mod store;

pub use error::{AssetError, AssetErrorKind};
pub use store::{DataRoot, ResourceStore, SharedBytes};

#[cfg(test)]
mod tests;
