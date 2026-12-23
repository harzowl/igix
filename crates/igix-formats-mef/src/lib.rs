#![deny(unsafe_code)]

//! Inner-ILFF MEF static-model geometry parsing.
//!
//! A MEF model payload is an ILFF container whose form and chunk tags are
//! stored byte-reversed. The crate normalizes those logical tags, decodes
//! `MESH`, `RD3D`, `VRTX` and `REND` geometry for formats 0, 1 and 3, rebases
//! section indices into model vertex space, and keeps every opaque header byte,
//! unknown chunk and original input slice available losslessly.

mod attachments;
mod collision;
mod error;
mod geometry;
mod mesh;
mod model;
mod sections;
mod types;
mod vertices;

pub use attachments::{ATTACHMENT_RECORD_SIZE, MefAttachment, MefAttachmentRotation};
pub use collision::{
    MefCollisionLayer, MefCollisionMaterial, MefCollisionPart, MefCollisionTriangle,
    MefCollisionVertex,
};
pub use error::{MefError, MefErrorKind};
pub use mesh::{GeometryCounts, MeshHeader, RenderSection};
pub use model::MefModel;
pub use types::{
    MefChunk, MefChunkKind, MefFormat, TextureUv, Vertex, VertexExtra, VertexNormal, VertexPosition,
};

#[cfg(test)]
mod tests;
