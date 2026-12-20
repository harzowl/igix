//! Persistent host state and accumulators for definition script bindings.

use std::collections::{HashMap, HashSet};

use crate::error::GameplayError;

use super::ammo::AmmoDefinition;
use super::material::MaterialAccumulator;
use super::player::PlayerAccumulator;
use super::sound::SoundAccumulator;
use super::weapon::WeaponConfigAccumulator;
use super::weapon_model::WeaponDefinition;

/// Mutable state owned by one gameplay-definition script runtime.
#[derive(Debug, Default)]
pub(crate) struct DefinitionState {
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
}

impl DefinitionState {
    /// Records one domain failure without overwriting an earlier one.
    pub(crate) fn record_failure(&mut self, error: GameplayError) {
        if self.failure.is_none() {
            self.failure = Some(error);
        }
    }

    /// Takes the first recorded failure for loader reporting.
    pub(crate) fn take_failure(&mut self) -> Option<GameplayError> {
        self.failure.take()
    }
}
