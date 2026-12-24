//! Destructible world-object descriptors supplied by the host world scene.

use igix_core::RenderPosition;

use crate::player::WorldVector;

use super::effects::ModelEffectBasis;

/// Static world object family that can be destroyed by player hitscan fire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakableKind {
    /// Shatterable glass pane attachment.
    Glass,

    /// Destructible fence placement.
    Fence,
}

/// One precomputed shard model emitted when a breakable object is destroyed.
#[derive(Debug, Clone, PartialEq)]
pub struct BreakableShard {
    /// Loaded effect model stem for this shard mesh.
    pub model_name: String,

    /// Shard mesh-centroid offset in the owning placement's local space.
    pub local_offset: RenderPosition,
}

/// Shared placement identity, shard models and effects source for a breakable object.
#[derive(Debug, Clone, PartialEq)]
pub struct BreakableSource {
    /// Raw mission task index owning the placement.
    pub raw_task_index: usize,

    /// Model instance index within the owning raw task.
    pub model_instance_index: usize,

    /// Authored attachment record path from the root model.
    pub attachment_path: Vec<usize>,

    /// Precomputed effect-model shards emitted when the object breaks.
    pub shards: Vec<BreakableShard>,
}

/// One destructible static placement with render and collision identity.
#[derive(Debug, Clone, PartialEq)]
pub struct BreakableObject {
    /// Collision placement tag shared with `CollisionWorld` query results.
    pub placement_tag: u32,

    /// Breakable object family controlling destruction effects.
    pub kind: BreakableKind,

    /// Shared placement identity and shatter shard models.
    pub source: BreakableSource,

    /// Placement origin in gameplay world coordinates.
    pub position: WorldVector,

    /// Placement rotation axes in gameplay world coordinates.
    pub basis: ModelEffectBasis,
}
