//! Destructible glass and fence world-object state and shatter effects.

use crate::player::WorldVector;
use crate::systems::{BreakableKind, BreakableObject};

use super::GameplaySession;
use super::session_parts::GlassDamageState;

/// Minimum randomized glass shatter threshold in loaded weapon damage units.
const GLASS_BREAK_THRESHOLD_MIN: f64 = 0.75;

/// Width of the randomized glass shatter threshold range.
const GLASS_BREAK_THRESHOLD_RANGE: f64 = 0.75;

impl GameplaySession {
    /// Installs host-resolved destructible world-object descriptors.
    pub fn set_breakable_objects(&mut self, objects: Vec<BreakableObject>) {
        self.session_runtime.model_geometry.breakable_objects = objects
            .into_iter()
            .map(|object| (object.placement_tag, object))
            .collect();
        self.reset_breakable_state();
    }

    /// Resets breakable damage state and randomizes loaded glass break thresholds.
    pub(super) fn reset_breakable_state(&mut self) {
        self.state.dynamic_state.broken_world_objects.clear();
        self.state
            .dynamic_state
            .runtime_trackers
            .glass_damage
            .clear();

        let glass_tags: Vec<u32> = self
            .session_runtime
            .model_geometry
            .breakable_objects
            .iter()
            .filter_map(|(tag, object)| (object.kind == BreakableKind::Glass).then_some(*tag))
            .collect();

        for tag in glass_tags {
            let threshold = self.next_glass_break_threshold();

            self.state
                .dynamic_state
                .runtime_trackers
                .glass_damage
                .insert(
                    tag,
                    GlassDamageState {
                        accumulated: 0.0,
                        threshold,
                    },
                );
        }
    }

    /// Draws one glass shatter threshold from the shared engine random stream.
    fn next_glass_break_threshold(&mut self) -> f32 {
        (GLASS_BREAK_THRESHOLD_MIN
            + self.session_runtime.combat_random.next_unit() * GLASS_BREAK_THRESHOLD_RANGE)
            as f32
    }

    /// Returns broken destructible placement tags in ascending order.
    #[must_use]
    pub fn broken_world_object_tags(&self) -> Vec<u32> {
        self.state
            .dynamic_state
            .broken_world_objects
            .iter()
            .copied()
            .collect()
    }

    /// Iterates destructible placements destroyed in this mission attempt.
    fn broken_breakable_objects(&self) -> impl Iterator<Item = &BreakableObject> {
        self.state
            .dynamic_state
            .broken_world_objects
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

    /// Applies weapon damage and destroys the placement once its durability is spent.
    pub(super) fn break_world_object(
        &mut self,
        placement_tag: u32,
        hit_point: WorldVector,
        direction: WorldVector,
        damage: f32,
    ) {
        if self
            .state
            .dynamic_state
            .broken_world_objects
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

        if object.kind == BreakableKind::Glass {
            let threshold = self
                .state
                .dynamic_state
                .runtime_trackers
                .glass_damage
                .get(&placement_tag)
                .map(|state| state.threshold);
            let threshold = match threshold {
                Some(threshold) => threshold,
                None => self.next_glass_break_threshold(),
            };
            let state = self
                .state
                .dynamic_state
                .runtime_trackers
                .glass_damage
                .entry(placement_tag)
                .or_insert(GlassDamageState {
                    accumulated: 0.0,
                    threshold,
                });

            state.accumulated += damage;

            if state.accumulated < state.threshold {
                return;
            }
        }

        self.state
            .dynamic_state
            .broken_world_objects
            .insert(placement_tag);
        self.state
            .dynamic_state
            .runtime_trackers
            .glass_damage
            .remove(&placement_tag);
        self.spawn_world_object_break(&object, hit_point, direction);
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
