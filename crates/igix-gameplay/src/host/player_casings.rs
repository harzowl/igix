//! Player ejected-gun-casing transient model instances.

use crate::error::{GameplayError, GameplayErrorKind};
use crate::player::{CameraPose, WorldVector};
use crate::systems::{ModelEffectBasis, ModelEffectDescriptor};

use super::GameplaySession;

/// Engine lifetime of one `GunCasing` task in 30 Hz ticks.
const ENGINE_CASING_LIFETIME_TICKS: i32 = 0x13;

/// Per-tick velocity damping applied by `GunCasingUpdateEvent`.
const ENGINE_CASING_VELOCITY_DAMPING: f64 = 0.985;

/// Gravity subtraction in raw units per tick squared.
const ENGINE_CASING_GRAVITY_RAW_PER_TICK_SQUARED: f64 = 44.600_887;

/// Conversion from raw units to metres.
const ENGINE_RAW_UNITS_PER_METRE: f64 = 4096.0;

/// Recovered casing speed scale per random scale unit.
const ENGINE_CASING_SPEED_SCALE: f64 = 4_096_000.0 / 108_000.0;

/// Recovered casing heading bound in degrees.
const ENGINE_CASING_HEADING_DEGREES: u32 = 0x1e;

/// Recovered casing random scale bound selection.
const ENGINE_CASING_SCALE_RANGE: u32 = 4;

/// One ejecting casing simulated per recovered `GunCasingUpdateEvent`.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PlayerCasing {
    /// Loaded weapon `Casing Model` stem.
    pub(super) model_name: String,

    /// Current render-local position in metres.
    pub(super) position: WorldVector,

    /// Current velocity in raw units per 30 Hz tick.
    pub(super) velocity: WorldVector,

    /// Current world model axis basis.
    pub(super) orientation: ModelEffectBasis,

    /// Fixed per-tick Euler spin angles in degrees.
    pub(super) spin: WorldVector,

    /// Remaining update ticks before task destruction.
    pub(super) remaining_ticks: i32,
}

impl PlayerCasing {
    /// Advances one recovered casing update tick.
    fn step_tick(&mut self) {
        if self.remaining_ticks <= 0 {
            return;
        }

        self.remaining_ticks -= 1;
        self.velocity = WorldVector::new(
            self.velocity.x * ENGINE_CASING_VELOCITY_DAMPING,
            (self.velocity.y - ENGINE_CASING_GRAVITY_RAW_PER_TICK_SQUARED)
                * ENGINE_CASING_VELOCITY_DAMPING,
            self.velocity.z * ENGINE_CASING_VELOCITY_DAMPING,
        );
        self.position = self.position.offset_by(WorldVector::new(
            self.velocity.x / ENGINE_RAW_UNITS_PER_METRE,
            self.velocity.y / ENGINE_RAW_UNITS_PER_METRE,
            self.velocity.z / ENGINE_RAW_UNITS_PER_METRE,
        ));
        self.orientation = self
            .orientation
            .rotated(self.spin.x, self.spin.y, self.spin.z);
    }

    /// Builds one renderer-facing transient model descriptor.
    fn descriptor(&self) -> ModelEffectDescriptor {
        ModelEffectDescriptor {
            model_name: self.model_name.clone(),
            position: self.position,
            basis: self.orientation,
            scale: 1.0,
        }
    }
}

impl GameplaySession {
    /// Spawns one loaded-model casing for a player gunshot.
    pub(super) fn spawn_player_casing(
        &mut self,
        weapon: &crate::definitions::WeaponDefinition,
        camera: &CameraPose,
    ) -> Result<(), GameplayError> {
        let model_name = weapon.presentation.casing_model.trim();

        if model_name.is_empty() {
            return Ok(());
        }

        let Some(anchor) = self
            .session_runtime
            .model_geometry
            .weapon_model_points
            .get(&weapon.identity.weapon_id)
            .copied()
        else {
            return Err(GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                weapon.identity.script_constant.as_str(),
                format!(
                    "weapon '{}' has Casing Model '{model_name}' but no loaded gun model point 3",
                    weapon.identity.script_constant
                ),
            ));
        };

        let camera_basis = ModelEffectBasis::from_direction(camera.direction);
        let position = camera.position.offset_by(camera_basis.rotate(anchor));
        let random = &mut self.session_runtime.combat_random;
        let heading = f64::from(random.bounded(ENGINE_CASING_HEADING_DEGREES));
        let scale_value =
            f64::from(i32::try_from(random.bounded(ENGINE_CASING_SCALE_RANGE)).unwrap_or(0) + 4);
        let random_scale = scale_value * ENGINE_CASING_SPEED_SCALE;
        let heading_basis = ModelEffectBasis::identity().rotated(0.0, -heading, 0.0);
        let local_velocity = heading_basis.rotate(WorldVector::X_AXIS.scale(random_scale));
        let velocity = camera_basis.rotate(local_velocity);
        let spin = WorldVector::new(
            f64::from(random.bounded(2)),
            f64::from(random.bounded(5)),
            f64::from(random.bounded(5)),
        );

        self.session_effects.casings.push(PlayerCasing {
            model_name: model_name.to_owned(),
            position,
            velocity,
            orientation: camera_basis,
            spin,
            remaining_ticks: ENGINE_CASING_LIFETIME_TICKS,
        });

        Ok(())
    }

    /// Advances active casings in fixed 30 Hz update ticks.
    pub(super) fn advance_player_casings(&mut self, delta_seconds: f64) {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return;
        }

        self.session_effects.casing_tick_remainder += delta_seconds * 30.0;

        let ticks = self.session_effects.casing_tick_remainder.floor() as u32;

        self.session_effects.casing_tick_remainder -= f64::from(ticks);

        for _ in 0..ticks {
            for casing in &mut self.session_effects.casings {
                casing.step_tick();
            }

            self.session_effects
                .casings
                .retain(|casing| casing.remaining_ticks > 0);
        }
    }

    /// Builds transient model descriptors for active casings.
    pub(super) fn casing_model_descriptors(&self) -> Vec<ModelEffectDescriptor> {
        self.session_effects
            .casings
            .iter()
            .map(PlayerCasing::descriptor)
            .collect()
    }
}
