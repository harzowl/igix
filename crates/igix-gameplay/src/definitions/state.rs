//! Persistent host state and accumulators for definition script bindings.

use std::collections::{HashMap, HashSet};

use crate::error::GameplayError;

use super::ammo::AmmoDefinition;
use super::anim_trigger::AnimTriggerDefinition;
use super::material::MaterialAccumulator;
use super::physics::PhysicsObjectDefinition;
use super::player::PlayerAccumulator;
use super::profile::PlayerProfileCatalog;
use super::sound::SoundAccumulator;
use super::subtitle::MovieSubtitleCatalog;
use super::weapon::WeaponConfigAccumulator;
use super::weapon_model::WeaponDefinition;

/// Native definition registries for weapons, ammo, materials, sounds, profiles and physics.
#[derive(Debug, Default)]
pub(crate) struct DefinitionCoreState {
    /// First domain error raised by a native definition handler.
    pub(crate) failure: Option<GameplayError>,

    /// Baseline weapon seeds in load order.
    pub(crate) weapon_seeds: Vec<WeaponDefinition>,

    /// Loaded weapon ids used for duplicate detection.
    pub(crate) weapon_ids: HashSet<i32>,

    /// Ammunition definitions in load order.
    pub(crate) ammo: Vec<AmmoDefinition>,

    /// Loaded ammo ids used for duplicate detection.
    pub(crate) ammo_ids: HashSet<i32>,

    /// Human-player callback parts accumulated before sealing.
    pub(crate) player: PlayerAccumulator,

    /// Active material callback accumulator.
    pub(crate) materials: MaterialAccumulator,

    /// Final weapon configuration records and nested TagItem extras.
    pub(crate) weapon_config: WeaponConfigAccumulator,

    /// Sound definition tree callback accumulator.
    pub(crate) sounds: SoundAccumulator,

    /// Nested TagItem extras keyed by parent callback frame id.
    pub(crate) pending_weapon_extras: HashMap<u64, Vec<super::weapon_model::WeaponExtra>>,

    /// Player profiles parsed from config scripts.
    pub(crate) profiles: PlayerProfileCatalog,

    /// Physics-object definitions loaded from `physicsobj/*.qvm`.
    pub(crate) physics_objects: Vec<PhysicsObjectDefinition>,
}

/// Presentation-only animation trigger and subtitle definitions.
#[derive(Debug, Default)]
pub(crate) struct DefinitionPresentationState {
    /// Animation-trigger definitions loaded from `animtrigger.qvm`.
    pub(crate) anim_triggers: Vec<AnimTriggerDefinition>,

    /// Movie subtitle definitions loaded from intro/outro scripts.
    pub(crate) subtitles: MovieSubtitleCatalog,
}

/// Mutable state owned by one gameplay-definition script runtime.
#[derive(Debug, Default)]
pub(crate) struct DefinitionState {
    /// Native definition registries for weapons, ammo, materials, sounds, profiles and physics.
    pub(crate) core_state: DefinitionCoreState,

    /// Presentation-only animation trigger and subtitle definitions.
    pub(crate) presentation_state: DefinitionPresentationState,
}

impl DefinitionState {
    /// Records one domain failure without overwriting an earlier one.
    pub(crate) fn record_failure(&mut self, error: GameplayError) {
        if self.core_state.failure.is_none() {
            self.core_state.failure = Some(error);
        }
    }

    /// Takes the first recorded failure for loader reporting.
    pub(crate) fn take_failure(&mut self) -> Option<GameplayError> {
        self.core_state.failure.take()
    }
}
