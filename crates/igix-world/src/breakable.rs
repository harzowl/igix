//! Destructible world placements and their precomputed effect shards.

pub use igix_gameplay::systems::{BreakableKind, BreakableShard, BreakableSource};

/// One destructible static placement with render and collision identity.
#[derive(Debug, Clone, PartialEq)]
pub struct BreakableObject {
    /// Index into `WorldGeometry::placements`.
    pub placement_index: usize,

    /// Breakable object family controlling destruction effects.
    pub kind: BreakableKind,

    /// Shared placement identity and shatter shard models.
    pub source: BreakableSource,
}
