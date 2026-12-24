//! Surface material definitions and resolved material-response helpers.

mod parse;

pub(crate) use parse::{MaterialAccumulator, MaterialDefinitionBindings};

use super::types::TaskTypeRef;

/// One QMaterial component with direct real, scaled and raw integer forms.
#[derive(Debug, Clone, PartialEq)]
pub struct QMaterialComponent {
    /// Direct real script value in declaration order.
    pub real: f32,

    /// Fixed-point value converted by shifting twenty bits.
    pub scaled: f32,

    /// Raw integer script value before scaling.
    pub raw: i32,
}

/// Three numeric render/audio components from `DefineQMaterial`.
#[derive(Debug, Clone, PartialEq)]
pub struct QMaterialValues {
    /// First declared component pair.
    pub primary: QMaterialComponent,

    /// Second declared component pair.
    pub secondary: QMaterialComponent,

    /// Third declared component pair.
    pub tertiary: QMaterialComponent,
}

/// One primary or secondary bullet-impact parameter block.
#[derive(Debug, Clone, PartialEq)]
pub struct MaterialImpactBlock {
    /// First boolean feature flag.
    ///
    /// Recovered `GunShotEffect` parameter `impactData[0]` gates the concrete
    /// dust-particle burst.
    pub flag_a: bool,

    /// Second boolean feature flag.
    ///
    /// Recovered `GunShotEffect` parameter `impactData[1]` gates the secondary
    /// `Explosion0` burst.
    pub flag_b: bool,

    /// Primary bullet-hole texture resource name.
    pub primary_texture: String,

    /// Secondary dent texture resource name.
    pub secondary_texture: String,

    /// Decal scale in metres.
    pub decal_scale: f32,

    /// Particle or effect resource name attached to the impact.
    pub effect_resource: String,
}

/// Authored gameplay material responses, footstep sounds and impact sounds.
#[derive(Debug, Clone, PartialEq)]
pub struct GameMaterialSpec {
    /// Material name such as `Concrete` or `Flesh`.
    pub name: String,

    /// First response/footstep scalar in declaration order.
    pub response_primary: f32,

    /// Second response/footstep scalar in declaration order.
    pub response_secondary: f32,

    /// Third response/footstep scalar in declaration order.
    ///
    /// Unused metadata: `ScriptDefineGameMaterial` writes material record
    /// `+0x48`; no recovered runtime reader references that field.
    pub response_tertiary: f32,

    /// First boolean material flag.
    ///
    /// Unused metadata: `ScriptDefineGameMaterial` writes material record
    /// `+0x4c`; no recovered runtime reader references that byte.
    pub flag: bool,

    /// Stored tuning scalar.
    ///
    /// Unused metadata: `ScriptDefineGameMaterial` writes material record
    /// `+0x50`; no recovered runtime reader references that field.
    pub tuning_value: f32,

    /// Six footstep surface-sound names in declaration order.
    pub footstep_sounds: Vec<String>,

    /// Landing surface-sound name.
    pub landing_sound: String,

    /// Rain or wet-footstep surface-sound name.
    pub rain_sound: String,

    /// Six bullet-impact sound names in declaration order.
    pub impact_sounds: Vec<String>,

    /// First general hit sound name.
    ///
    /// Unused metadata: `ScriptDefineGameMaterial` writes record `+0x214`;
    /// no recovered runtime playback consumer references that string.
    pub hit_sound_a: String,

    /// Second general hit sound name.
    ///
    /// Unused metadata: `ScriptDefineGameMaterial` writes record `+0x234`;
    /// no recovered runtime playback consumer references that string.
    pub hit_sound_b: String,
}

/// Gameplay material definition from `DefineGameMaterial`.
#[derive(Debug, Clone, PartialEq)]
pub struct GameMaterialDefinition {
    /// Authored gameplay material responses, footstep sounds and impact sounds.
    pub spec: GameMaterialSpec,

    /// Task type referenced by the primary impact block.
    ///
    /// Unused metadata: the recovered material event dispatch routes this
    /// record `+0x254` task type to its registered callbacks; IGIX evaluates
    /// the parsed impact blocks directly while still validating the token.
    pub primary_task_type: TaskTypeRef,

    /// Primary impact-effect parameters.
    pub primary_impact: MaterialImpactBlock,

    /// Task type referenced by the secondary impact block.
    ///
    /// Unused metadata: the recovered material event dispatch routes this
    /// record `+0x25c` task type to its registered callbacks; IGIX evaluates
    /// the parsed impact blocks directly while still validating the token.
    pub secondary_task_type: TaskTypeRef,

    /// Secondary impact-effect parameters.
    pub secondary_impact: MaterialImpactBlock,
}

/// One active material at its script-selected table index.
#[derive(Debug, Clone, PartialEq)]
pub struct MaterialDefinition {
    /// Active material table index selected by `SetActiveMaterial`.
    pub index: usize,

    /// Source script logical path.
    pub source_script: String,

    /// Numeric QMaterial render/audio values.
    pub q_material: QMaterialValues,

    /// Gameplay surface and impact-effect definition.
    pub game_material: GameMaterialDefinition,
}

/// Engine-carried footstep slot cycle used to select a material footstep sound.
///
/// The 12-step slot sequence is recovered engine behaviour rather than a QVM
/// field; per-material names still come from `DefineGameMaterial`.
const FOOTSTEP_SLOT_CYCLE: [usize; 12] = [0, 1, 2, 3, 4, 5, 3, 1, 4, 2, 3, 5];

/// One resolved material-driven impact effect ready for runtime consumption.
#[derive(Debug, Clone, PartialEq)]
pub struct MaterialImpactEffect {
    /// Resolved material table index.
    pub material_index: usize,

    /// Material display name such as `Concrete`.
    pub material_name: String,

    /// Selected primary decal texture resource name.
    pub decal_texture: String,

    /// Selected decal scale in metres.
    pub decal_scale: f32,

    /// Selected secondary dent/spall texture resource name.
    pub secondary_texture: String,

    /// Selected material fragment effect model name.
    pub effect_resource: String,

    /// Selected impact sound sample/definition name when the slot is non-empty.
    pub impact_sound: Option<String>,

    /// Whether penetration continued through the surface and selected the secondary block.
    pub passed_through: bool,

    /// Whether the recovered `GunShotEffect` dust-particle burst is enabled.
    pub dust_enabled: bool,

    /// Whether the recovered secondary `Explosion0` burst is enabled.
    pub secondary_explosion_enabled: bool,
}

/// Required penetration-power margin above the authored threshold.
///
/// Recovered `ProcessGunShotEntry` compares the positive difference against
/// `1.0` before continuing the shot.
const GUNSHOT_PENETRATION_MARGIN: f32 = 1.0;

/// Recovered equal-energy penetration probability.
///
/// When `penetration_power - response_primary == 0`, `ProcessGunShotEntry`
/// continues the ray with probability `0.6` against a target task.
const GUNSHOT_EQUAL_PENETRATION_CHANCE: f64 = 0.6;

/// Converts authored material response degrees to radians.
///
/// `ProcessGunShotEntry` multiplies `response_secondary` by
/// `0.01745329238474369`.
const GUNSHOT_DEGREES_TO_RADIANS: f32 = 0.017_453_292;

/// Right-angle offset used by the recovered ricochet-angle formula.
const GUNSHOT_RIGHT_ANGLE_RADIANS: f32 = std::f32::consts::FRAC_PI_2;

impl MaterialDefinition {
    /// Reports whether the recovered camera sweep skips this material.
    ///
    /// `UpdateHumanCameraAimSweep` and `TestHumanCameraSweepClear` read the
    /// `DefineQMaterial` first real at record `+0x00` and treat values above
    /// zero as pass-through surfaces while marching the camera occlusion ray.
    #[must_use]
    pub fn camera_pass_through(&self) -> bool {
        self.q_material.primary.real > 0.0
    }

    /// Returns the authored penetration threshold for this surface.
    ///
    /// Recovered `ProcessGunShotEntry` reads `response_primary` at material
    /// record `+0x40` and subtracts it from the shot's weapon penetration
    /// power. The value is used directly without an invented scaling formula.
    #[must_use]
    pub fn penetration_threshold(&self) -> f32 {
        self.game_material.spec.response_primary
    }

    /// Reports whether `penetration_power` guarantees passing through this surface.
    ///
    /// Recovered behavior continues the shot when the difference from the
    /// authored threshold is at least `1.0`; equality has a separate `0.6`
    /// probability covered by [`Self::penetrated_with_roll`].
    #[must_use]
    pub fn penetrated_by(&self, penetration_power: f32) -> bool {
        penetration_power - self.penetration_threshold() >= GUNSHOT_PENETRATION_MARGIN
    }

    /// Applies the recovered penetration threshold comparison and equal-case roll.
    ///
    /// `roll` is a uniform `0..1` sample used only when the penetration power
    /// exactly equals the authored threshold.
    #[must_use]
    pub fn penetrated_with_roll(&self, penetration_power: f32, roll: f64) -> bool {
        let delta = penetration_power - self.penetration_threshold();

        if delta == 0.0 {
            roll < GUNSHOT_EQUAL_PENETRATION_CHANCE
        } else {
            delta >= GUNSHOT_PENETRATION_MARGIN
        }
    }

    /// Returns the authored ricochet angle threshold in degrees.
    ///
    /// Recovered `ProcessGunShotEntry` reads `response_secondary` at material
    /// record `+0x44` and converts it from degrees to radians.
    #[must_use]
    pub fn ricochet_angle_degrees(&self) -> f32 {
        self.game_material.spec.response_secondary
    }

    /// Computes the recovered ricochet probability for one surface angle.
    ///
    /// `angle_radians` is the angle between the reversed incoming direction
    /// and the surface normal. The executable computes
    /// `(threshold - (PI / 2 - angle)) / threshold`, with a zero threshold
    /// disabling ricochets. An already bounced shot never ricochets again.
    #[must_use]
    pub fn ricochet_chance(&self, angle_radians: f32, already_bounced: bool) -> f32 {
        if already_bounced || self.ricochet_angle_degrees() == 0.0 {
            return 0.0;
        }

        let threshold = self.ricochet_angle_degrees() * GUNSHOT_DEGREES_TO_RADIANS;

        if threshold == 0.0 {
            return 0.0;
        }

        (threshold - (GUNSHOT_RIGHT_ANGLE_RADIANS - angle_radians)) / threshold
    }

    /// Selects one of the authored bullet-impact sound slots.
    #[must_use]
    pub fn impact_sound(&self, selector: u64) -> Option<String> {
        let sounds = &self.game_material.spec.impact_sounds;

        if sounds.is_empty() {
            return None;
        }

        let index = (selector as usize) % sounds.len();
        let sound = sounds[index].trim();

        (!sound.is_empty()).then(|| sound.to_owned())
    }

    /// Selects one authored footstep sound for a deterministic step counter.
    #[must_use]
    pub fn footstep_sound(&self, step_index: u64) -> Option<String> {
        let slot = FOOTSTEP_SLOT_CYCLE[(step_index as usize) % FOOTSTEP_SLOT_CYCLE.len()];
        let sound = self.game_material.spec.footstep_sounds.get(slot)?.trim();

        (!sound.is_empty()).then(|| sound.to_owned())
    }

    /// Selects the recovered wet-weather footstep sound for a step counter.
    ///
    /// Walking in active rain layers the authored `walk_rain_1..6` one-shot
    /// sample matching the current footstep slot rather than the looping
    /// ambient `rain_sound` bed.
    #[must_use]
    pub fn wet_footstep_sound(&self, step_index: u64) -> String {
        let slot = FOOTSTEP_SLOT_CYCLE[(step_index as usize) % FOOTSTEP_SLOT_CYCLE.len()];

        format!("walk_rain_{}", slot + 1)
    }

    /// Returns the authored landing sound when non-empty.
    #[must_use]
    pub fn landing_sound(&self) -> Option<String> {
        let sound = self.game_material.spec.landing_sound.trim();

        (!sound.is_empty()).then(|| sound.to_owned())
    }

    /// Returns the authored wet/rain footstep sound when non-empty.
    #[must_use]
    pub fn rain_sound(&self) -> Option<String> {
        let sound = self.game_material.spec.rain_sound.trim();

        (!sound.is_empty()).then(|| sound.to_owned())
    }

    /// Resolves the primary or secondary impact block for one shot result.
    #[must_use]
    pub fn impact_effect(&self, passed_through: bool, selector: u64) -> MaterialImpactEffect {
        let block = if passed_through {
            &self.game_material.secondary_impact
        } else {
            &self.game_material.primary_impact
        };

        self.effect_from_block(block, passed_through, selector)
    }

    /// Resolves the front or back surface impact block for one ray hit.
    #[must_use]
    pub fn surface_impact_effect(&self, back_face: bool, selector: u64) -> MaterialImpactEffect {
        let block = if back_face {
            &self.game_material.secondary_impact
        } else {
            &self.game_material.primary_impact
        };

        self.effect_from_block(block, false, selector)
    }

    /// Builds one resolved effect from an authored impact parameter block.
    fn effect_from_block(
        &self,
        block: &MaterialImpactBlock,
        passed_through: bool,
        selector: u64,
    ) -> MaterialImpactEffect {
        MaterialImpactEffect {
            material_index: self.index,
            material_name: self.game_material.spec.name.clone(),
            decal_texture: block.primary_texture.trim().to_owned(),
            decal_scale: block.decal_scale.max(0.0),
            secondary_texture: block.secondary_texture.trim().to_owned(),
            effect_resource: block.effect_resource.trim().to_owned(),
            impact_sound: self.impact_sound(selector),
            passed_through,
            dust_enabled: block.flag_a,
            secondary_explosion_enabled: block.flag_b,
        }
    }
}
