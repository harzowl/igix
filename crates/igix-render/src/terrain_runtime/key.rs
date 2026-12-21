//! Terrain batch key and spawned slot records.

use bevy::mesh::Mesh;
use bevy::prelude::{Entity, Handle};
use igix_world::TerrainPass;

/// Ordered terrain batch key identifying one pass and global texture image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct TerrainDrawKey {
    /// Pass order: zero for base, one for additive and two for lightmap.
    order: u8,

    /// Global texture image index bound by the batch.
    texture_index: usize,
}

impl TerrainDrawKey {
    /// Maps one terrain pass and global texture index onto its batch key.
    pub(crate) fn new(pass: TerrainPass, texture_index: usize) -> Self {
        let order = match pass {
            TerrainPass::Base => 0,
            TerrainPass::Additive => 1,
            TerrainPass::Lightmap => 2,
        };

        Self {
            order,
            texture_index,
        }
    }
}

/// Spawned entity and reusable mesh handle for one terrain batch.
#[derive(Debug, Clone)]
pub(crate) struct TerrainDrawSlot {
    /// Terrain draw entity displaying the mesh.
    pub(crate) entity: Entity,

    /// Reusable mesh asset handle updated in place on camera movement.
    pub(crate) mesh: Handle<Mesh>,

    /// Content fingerprint of the mesh currently stored in `mesh`.
    pub(crate) fingerprint: u64,
}
