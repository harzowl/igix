//! Physics-object definition scripts and native `DefinePhysicsObjType` binding.

use igix_assets::DataRoot;
use igix_qvm::{BootstrapError, Value};

use crate::{
    error::{GameplayError, GameplayErrorKind},
    value::DataValue,
};

use super::definition_runtime;
use super::reader::ArgumentReader;
use super::script::{DefinitionRuntime, DefinitionRuntimeBindings, ScriptCall, list_script_files};

/// Maximum bone descriptors accepted from one physics-object definition.
const MAX_BONES: usize = 128;

/// One bone/mass descriptor inside a physics-object definition.
#[derive(Debug, Clone, PartialEq)]
pub struct PhysicsBone {
    /// First authored integer descriptor.
    pub kind: i32,

    /// Second authored integer descriptor.
    pub attachment: i32,

    /// Third authored integer descriptor.
    pub flags: i32,

    /// First authored float descriptor.
    pub x: f32,

    /// Second authored float descriptor.
    pub y: f32,

    /// Third authored float descriptor.
    pub z: f32,
}

/// Authored missile smoke-trail mode from the physics effect payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissileSmokeMode {
    /// Draw no trail smoke.
    None,

    /// Draw the normal continuous trail smoke.
    Normal,
}

impl MissileSmokeMode {
    /// Converts one authored `MISSILE_SMOKE_*` symbol.
    #[must_use]
    pub fn from_symbol(symbol: &str) -> Option<Self> {
        match symbol {
            "MISSILE_SMOKE_NONE" => Some(Self::None),
            "MISSILE_SMOKE_NORMAL" => Some(Self::Normal),
            _ => None,
        }
    }
}

/// Authored grenade detonation mode from the physics effect payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrenadeExplosionMode {
    /// Standard blast explosion.
    Normal,

    /// Flashbang effect variant.
    Flashbang,
}

impl GrenadeExplosionMode {
    /// Converts one authored `GRENADE_EXPLOSIONTYPE_*` symbol.
    #[must_use]
    pub fn from_symbol(symbol: &str) -> Option<Self> {
        match symbol {
            "GRENADE_EXPLOSIONTYPE_NORMAL" => Some(Self::Normal),
            "GRENADE_EXPLOSIONTYPE_FLASHBANG" => Some(Self::Flashbang),
            _ => None,
        }
    }
}

/// Named effect and steering payload entries carried by a physics definition.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PhysicsEffectPayload {
    /// Authored missile smoke-mode symbol such as `MISSILE_SMOKE_NORMAL`.
    pub smoke_mode: Option<String>,

    /// Authored missile steering/type symbol such as `MISSILE_TYPE_MISSILE_DIRECT`.
    pub missile_type: Option<String>,

    /// Authored grenade explosion-mode symbol such as `GRENADE_EXPLOSIONTYPE_NORMAL`.
    pub explosion_mode: Option<String>,

    /// Authored trailing smoke sprite file name.
    pub smoke_sprite: Option<String>,

    /// Authored trailing effect sound sample/definition name.
    pub sound_name: Option<String>,
}

impl PhysicsEffectPayload {
    /// Returns the validated authored missile smoke-trail mode.
    #[must_use]
    pub fn missile_smoke_mode(&self) -> Option<MissileSmokeMode> {
        self.smoke_mode
            .as_deref()
            .and_then(MissileSmokeMode::from_symbol)
    }

    /// Returns the validated authored grenade explosion mode.
    #[must_use]
    pub fn grenade_explosion_mode(&self) -> Option<GrenadeExplosionMode> {
        self.explosion_mode
            .as_deref()
            .and_then(GrenadeExplosionMode::from_symbol)
    }
}

/// Authored physics object identity, tuning values and bone payload.
#[derive(Debug, Clone, PartialEq)]
pub struct PhysicsObjectSpec {
    /// Authored physics variant/control code from argument one.
    pub variant: i32,

    /// First leading real tuning parameter from argument two.
    pub primary_tuning: f32,

    /// Second leading real tuning parameter from argument three.
    pub secondary_tuning: f32,

    /// Third leading real tuning parameter from argument four.
    pub tertiary_tuning: f32,

    /// Fourth leading real tuning parameter from argument five.
    pub quaternary_tuning: f32,

    /// Short definition name.
    pub name: String,

    /// Long definition description.
    pub description: String,

    /// Model stem bound to the physics definition.
    pub model: String,

    /// Authored bone descriptors in order.
    pub bones: Vec<PhysicsBone>,

    /// Recovered parser-slot `PhysicsObjModelData.restSpeedThreshold` at `+0x2cc`.
    ///
    /// Stored from the token before the two trailing real fields in the
    /// definition script. `CheckPhysicsObjSettled` compares body speed against
    /// this threshold in raw engine speed units per tick.
    pub penultimate_tuning: f32,

    /// Recovered parser-slot `PhysicsObjModelData.restEnergyThreshold` at `+0x2d0`.
    ///
    /// `CheckPhysicsObjSettled` compares squared contact velocity against this
    /// threshold before treating a physics object as resting.
    pub final_tuning: f32,

    /// Type-specific trailing arguments preserved losslessly.
    pub payload: Vec<DataValue>,
}

/// One `DefinePhysicsObjType` definition loaded from `physicsobj/*.qvm`.
#[derive(Debug, Clone, PartialEq)]
pub struct PhysicsObjectDefinition {
    /// Engine task type token from argument zero, preserved as authored.
    pub task_type: DataValue,

    /// Authored physics object identity, tuning values and bone payload.
    pub spec: PhysicsObjectSpec,
}

impl PhysicsObjectDefinition {
    /// Extracts named effect and steering payload entries from the trailing values.
    #[must_use]
    pub fn effect_payload(&self) -> PhysicsEffectPayload {
        let mut payload = PhysicsEffectPayload::default();

        for value in &self.spec.payload {
            let Some(symbol) = value.as_symbol() else {
                continue;
            };

            if symbol.starts_with("MISSILE_SMOKE_") && payload.smoke_mode.is_none() {
                payload.smoke_mode = Some(symbol.to_owned());
            } else if symbol.starts_with("MISSILE_TYPE_") && payload.missile_type.is_none() {
                payload.missile_type = Some(symbol.to_owned());
            } else if symbol.starts_with("GRENADE_EXPLOSIONTYPE_")
                && payload.explosion_mode.is_none()
            {
                payload.explosion_mode = Some(symbol.to_owned());
            }
        }

        let texts: Vec<&str> = self
            .spec
            .payload
            .iter()
            .filter_map(|value| value.as_text())
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .collect();

        if let Some(sound) = texts.last() {
            payload.sound_name = Some((*sound).to_owned());
        }

        if let Some(sprite) = texts
            .iter()
            .rev()
            .nth(1)
            .filter(|text| text.to_ascii_lowercase().ends_with(".spr"))
        {
            payload.smoke_sprite = Some((*sprite).to_owned());
        }

        payload
    }

    /// Returns the authored grenade fuse time in seconds from the first payload value.
    ///
    /// The recovered `Grenade` physics-type callback reads the leading payload
    /// float into `+0x2d4[0]`, and player grenade draw state converts it to
    /// 30 Hz fuse ticks. Missing, non-numeric, non-finite or non-positive fuse
    /// values fail closed instead of substituting a fixed fuse duration.
    #[must_use]
    pub fn grenade_fuse_seconds(&self) -> Option<f64> {
        self.spec
            .payload
            .first()?
            .as_f32()
            .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
            .map(f64::from)
    }
}

/// Binds physics-object definition callbacks onto a definition runtime.
pub(crate) trait PhysicsDefinitionBindings {
    /// Registers the native `DefinePhysicsObjType` callback.
    fn register_physics_definitions(&mut self) -> Result<(), BootstrapError>;

    /// Runs every physics-object definition script on one shared definition runtime.
    fn load_physics_objects(
        &mut self,
        root: &DataRoot,
    ) -> Result<Vec<PhysicsObjectDefinition>, GameplayError>;
}

impl PhysicsDefinitionBindings for DefinitionRuntime {
    fn register_physics_definitions(&mut self) -> Result<(), BootstrapError> {
        self.bind_runtime_value("DefinePhysicsObjType", handle_definition)
    }

    fn load_physics_objects(
        &mut self,
        root: &DataRoot,
    ) -> Result<Vec<PhysicsObjectDefinition>, GameplayError> {
        for logical in list_script_files(root, "physicsobj")? {
            self.run_definition_script(root, &logical)?;
        }

        Ok(std::mem::take(
            &mut self.state_mut().core_state.physics_objects,
        ))
    }
}

/// Handles one physics-object definition directly into definition state.
fn handle_definition(
    runtime: &mut DefinitionRuntime,
    call: &ScriptCall,
) -> Result<Value, GameplayError> {
    let definition = parse_definition(call)?;

    if runtime
        .state()
        .core_state
        .physics_objects
        .iter()
        .any(|existing| existing.spec.model == definition.spec.model)
    {
        return Err(GameplayError::at(
            GameplayErrorKind::DuplicateDefinition,
            &call.script,
            call.pc,
            format!(
                "physics object model '{}' is defined twice",
                definition.spec.model
            ),
        ));
    }

    runtime
        .state_mut()
        .core_state
        .physics_objects
        .push(definition);

    Ok(Value::int(1))
}

/// Parses one `DefinePhysicsObjType` argument list.
fn parse_definition(call: &ScriptCall) -> Result<PhysicsObjectDefinition, GameplayError> {
    let task_type = definition_task_type(call)?;
    let mut reader = call.reader("DefinePhysicsObjType", 1);
    let variant = reader.int("variant")?;
    let primary_tuning = reader.float("primary tuning")?;
    let secondary_tuning = reader.float("secondary tuning")?;
    let tertiary_tuning = reader.float("tertiary tuning")?;
    let quaternary_tuning = reader.float("quaternary tuning")?;
    let name = reader.text("name")?;
    let description = reader.text("description")?;
    let model = reader.text("model")?;
    let bone_count = reader.int("bone count")?;

    if !(0..=MAX_BONES as i32).contains(&bone_count) {
        return Err(GameplayError::malformed(
            &call.script,
            call.pc,
            format!("physics object has invalid bone count {bone_count}"),
        ));
    }

    let bones = parse_bones(&mut reader, call, bone_count)?;
    let penultimate_tuning = reader.float("penultimate tuning")?;
    let final_tuning = reader.float("final tuning")?;
    let payload = reader.remaining().to_vec();

    Ok(PhysicsObjectDefinition {
        task_type,
        spec: PhysicsObjectSpec {
            variant,
            primary_tuning,
            secondary_tuning,
            tertiary_tuning,
            quaternary_tuning,
            name,
            description,
            model,
            bones,
            penultimate_tuning,
            final_tuning,
            payload,
        },
    })
}

/// Reads the required task type token from one physics definition call.
fn definition_task_type(call: &ScriptCall) -> Result<DataValue, GameplayError> {
    call.values().first().cloned().ok_or_else(|| {
        GameplayError::malformed(
            &call.script,
            call.pc,
            "DefinePhysicsObjType missing task type argument",
        )
    })
}

/// Reads one physics object's ordered bone descriptors.
fn parse_bones(
    reader: &mut ArgumentReader<'_>,
    call: &ScriptCall,
    bone_count: i32,
) -> Result<Vec<PhysicsBone>, GameplayError> {
    let mut bones = Vec::with_capacity(bone_count as usize);

    for index in 0..bone_count {
        bones.push(PhysicsBone {
            kind: reader.int(&format!("bone[{index}].kind"))?,
            attachment: reader.int(&format!("bone[{index}].attachment"))?,
            flags: reader.int(&format!("bone[{index}].flags"))?,
            x: reader.float(&format!("bone[{index}].x"))?,
            y: reader.float(&format!("bone[{index}].y"))?,
            z: reader.float(&format!("bone[{index}].z"))?,
        });
    }

    if bones.len() > MAX_BONES {
        return Err(GameplayError::malformed(
            &call.script,
            call.pc,
            "physics object bone limit exceeded",
        ));
    }

    Ok(bones)
}

impl PhysicsObjectDefinition {
    /// Loads every physics-object definition script under `physicsobj`.
    pub fn load_all(root: &DataRoot) -> Result<Vec<Self>, GameplayError> {
        let mut runtime = definition_runtime()?;

        runtime.load_physics_objects(root)
    }
}
