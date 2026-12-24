//! Destructible glass and fence world-object state and shatter effects.

use crate::player::WorldVector;
use crate::systems::{BreakableKind, BreakableObject};

use super::GameplaySession;

/// Number of player hits required to destroy one breakable world object.
fn breakable_hit_points(kind: BreakableKind) -> u32 {
    match kind {
        BreakableKind::Glass => 1,
        BreakableKind::Fence => 3,
    }
}

impl GameplaySession {
    /// Installs host-resolved destructible world-object descriptors.
    pub fn set_breakable_objects(&mut self, objects: Vec<BreakableObject>) {
        self.session_runtime.model_geometry.breakable_objects = objects
            .into_iter()
            .map(|object| (object.placement_tag, object))
            .collect();
    }

    /// Returns broken destructible placement tags in ascending order.
    #[must_use]
    pub fn broken_world_object_tags(&self) -> Vec<u32> {
        self.state
            .dynamic_state
            .breakables
            .broken_objects
            .iter()
            .copied()
            .collect()
    }

    /// Iterates destructible placements destroyed in this mission attempt.
    fn broken_breakable_objects(&self) -> impl Iterator<Item = &BreakableObject> {
        self.state
            .dynamic_state
            .breakables
            .broken_objects
            .iter()
            .filter_map(|tag| {
                self.session_runtime
                    .model_geometry
                    .breakable_objects
                    .get(tag)
            })
    }

    /// Reports whether one destructible placement has been destroyed.
    #[must_use]
    pub fn world_object_destroyed(
        &self,
        raw_task_index: usize,
        model_instance_index: usize,
        attachment_path: &[usize],
    ) -> bool {
        self.broken_breakable_objects().any(|object| {
            object.source.raw_task_index == raw_task_index
                && object.source.model_instance_index == model_instance_index
                && object.source.attachment_path == attachment_path
        })
    }

    /// Reports whether one fence task's breakable placement has been destroyed.
    pub(super) fn fence_destroyed(&self, raw_task_index: usize) -> bool {
        self.broken_breakable_objects().any(|object| {
            object.kind == BreakableKind::Fence && object.source.raw_task_index == raw_task_index
        })
    }

    /// Applies one player hit and destroys the placement at zero health.
    pub(super) fn break_world_object(
        &mut self,
        placement_tag: u32,
        hit_point: WorldVector,
        direction: WorldVector,
    ) {
        if self
            .state
            .dynamic_state
            .breakables
            .broken_objects
            .contains(&placement_tag)
        {
            return;
        }

        let Some(object) = self
            .session_runtime
            .model_geometry
            .breakable_objects
            .get(&placement_tag)
            .cloned()
        else {
            return;
        };

        if self.remaining_world_object_health(placement_tag, breakable_hit_points(object.kind)) > 0
        {
            return;
        }

        self.state
            .dynamic_state
            .breakables
            .health
            .remove(&placement_tag);
        self.state
            .dynamic_state
            .breakables
            .broken_objects
            .insert(placement_tag);
        self.spawn_world_object_break(&object, hit_point, direction);
    }

    /// Decrements and returns one damaged placement's remaining hit points.
    fn remaining_world_object_health(&mut self, placement_tag: u32, max_hits: u32) -> u32 {
        let remaining = self
            .state
            .dynamic_state
            .breakables
            .health
            .entry(placement_tag)
            .or_insert(max_hits);

        *remaining = remaining.saturating_sub(1);

        *remaining
    }

    /// Emits shard fragments and authored shatter sound for one broken object.
    fn spawn_world_object_break(
        &mut self,
        object: &BreakableObject,
        hit_point: WorldVector,
        direction: WorldVector,
    ) {
        self.session_effects.effects.spawn_breakable_shards(
            &object.source.shards,
            object.position,
            object.basis,
            hit_point,
            direction,
        );

        if object.kind == BreakableKind::Glass {
            let sound = format!(
                "glass_crush_{}",
                self.session_runtime.combat_random.bounded(3) + 1
            );

            self.queue_effect_sound(&sound, hit_point, false);
        }
    }
}
