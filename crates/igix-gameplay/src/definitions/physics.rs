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

/// Maximum force records accepted in one missile vehicle-physics prefix.
const MAX_MISSILE_FORCE_RECORDS: i32 = 64;

/// Number of leading vehicle rigid-body header scalars before the force count.
const VEHICLE_HEADER_COUNT: usize = 10;

/// Number of trailing vehicle rigid-body scalars after the force records.
const VEHICLE_TRAILING_COUNT: usize = 3;

/// Number of scalars inside one rigid-body force record.
const VEHICLE_FORCE_RECORD_COUNT: usize = 7;

/// Degrees-to-turn conversion applied to the recovered missile `+0x124` field.
const MISSILE_ANGULAR_SCALE: f32 = 0.008_726_646;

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

    /// Converts one recovered integer missile smoke-mode code.
    #[must_use]
    pub fn from_code(code: i32) -> Option<Self> {
        match code {
            0 => Some(Self::None),
            1 => Some(Self::Normal),
            _ => None,
        }
    }
}

/// Authored missile steering/type mode from the physics payload `+0x11c` slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissileType {
    /// Direct-flight missile with no target steering.
    Direct,

    /// Hind helicopter rocket steering toward its stored target.
    HindHelicopter,

    /// Ballistic missile steering toward a point.
    Ballistic,

    /// Anti-tank missile steering toward a ground point.
    AntiTank,

    /// Keyboard-guided missile steering.
    Keyboard,

    /// Bomb-type payload.
    Bomb,
}

impl MissileType {
    /// Converts one authored `MISSILE_TYPE_*` symbol.
    #[must_use]
    pub fn from_symbol(symbol: &str) -> Option<Self> {
        match symbol {
            "MISSILE_TYPE_MISSILE_DIRECT" => Some(Self::Direct),
            "MISSILE_TYPE_HIND_HELICOPTER" => Some(Self::HindHelicopter),
            "MISSILE_TYPE_MISSILE_BALLISTIC" => Some(Self::Ballistic),
            "MISSILE_TYPE_MISSILE_ANTITANK" => Some(Self::AntiTank),
            "MISSILE_TYPE_MISSILE_KEYBOARD" => Some(Self::Keyboard),
            "MISSILE_TYPE_BOMB" => Some(Self::Bomb),
            _ => None,
        }
    }

    /// Converts one recovered integer missile steering/type code.
    #[must_use]
    pub fn from_code(code: i32) -> Option<Self> {
        match code {
            0 => Some(Self::Direct),
            1 => Some(Self::HindHelicopter),
            2 => Some(Self::Ballistic),
            3 => Some(Self::AntiTank),
            4 => Some(Self::Keyboard),
            5 => Some(Self::Bomb),
            _ => None,
        }
    }

    /// Returns whether this mode is the direct-flight player missile reader.
    #[must_use]
    pub fn is_direct(self) -> bool {
        matches!(self, Self::Direct)
    }
}

/// Resolves an authored enum token or recovered integer code.
fn enum_symbol_or_code<T>(
    value: &DataValue,
    from_symbol: fn(&str) -> Option<T>,
    from_code: fn(i32) -> Option<T>,
) -> Option<T> {
    if let Some(symbol) = value.as_symbol() {
        return from_symbol(symbol);
    }

    value.as_i32().and_then(from_code)
}

/// Positionally validated missile physics payload fields.
///
/// The leading vehicle-physics prefix is consumed using the recovered
/// `ReadRigidBodyForceSource` layout, followed by
/// `HandleMissilePhysicsDefinitionEventA` fields in stream order.
#[derive(Debug, Clone, PartialEq)]
pub struct MissilePhysicsPayload {
    /// Authored missile smoke mode written to physics `+0x118`.
    pub smoke_mode: MissileSmokeMode,

    /// Authored missile steering/type mode written to physics `+0x11c`.
    pub missile_type: MissileType,

    /// Trail emission lifetime in 30 Hz ticks written to physics `+0x120`.
    pub emission_ticks: f32,

    /// Parsed angular scalar written to `+0x124`; no recovered reader exists.
    pub angular_scale: f32,

    /// Parsed scalar written to `+0x128`; no recovered reader exists.
    pub unused_flight_scalar: f32,

    /// Base smoke billboard size in metres and per-tick sample spacing (`+0x12c`).
    pub smoke_size_metres: f32,

    /// Maximum smoke billboard size in metres (`+0x130`).
    pub max_smoke_size_metres: f32,

    /// Emission counter threshold written to physics `+0x134`.
    pub emit_threshold: f32,

    /// Per-particle trail lifetime scale in seconds (`+0x138`).
    pub trail_duration_seconds: f32,

    /// Authored smoke sprite file name from the `+0x13c` byte block.
    pub smoke_sprite: String,

    /// Authored sound definition name from the `+0x23c` byte block.
    pub sound_name: String,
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

    /// Parses and validates the positional `TASKTYPE_MISSILE` physics payload.
    ///
    /// Returns a diagnostic string when the vehicle-physics prefix, required
    /// trail fields, sprite/sound blocks or numeric ranges are malformed.
    pub fn missile_payload(&self) -> Result<MissilePhysicsPayload, String> {
        let mut cursor = MissilePayloadCursor::new(&self.spec.payload);

        cursor.skip_vehicle_physics_prefix()?;

        let smoke_mode = cursor.missile_smoke_mode()?;
        let missile_type = cursor.missile_type()?;
        let emission_ticks = cursor.non_negative("missile trail emission ticks")?;
        let angular_scale = cursor.finite("missile angular scale")? * MISSILE_ANGULAR_SCALE;
        let unused_flight_scalar = cursor.finite("missile field 0x128")?;
        let smoke_size_metres = cursor.positive("missile smoke base size")?;
        let max_smoke_size_metres = cursor.positive("missile smoke max size")?;
        let emit_threshold = cursor.positive("missile smoke emission threshold")?;
        let trail_duration_seconds = cursor.positive("missile trail duration seconds")?;
        let smoke_sprite = cursor.required_text("missile smoke sprite")?;
        let sound_name = cursor.required_text("missile sound name")?;

        cursor.finish()?;

        Ok(MissilePhysicsPayload {
            smoke_mode,
            missile_type,
            emission_ticks,
            angular_scale,
            unused_flight_scalar,
            smoke_size_metres,
            max_smoke_size_metres,
            emit_threshold,
            trail_duration_seconds,
            smoke_sprite,
            sound_name,
        })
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

/// Cursor over one missile physics payload with fail-closed validation.
struct MissilePayloadCursor<'a> {
    /// Raw trailing physics argument values.
    payload: &'a [DataValue],

    /// Next payload index to consume.
    index: usize,
}

impl<'a> MissilePayloadCursor<'a> {
    /// Creates a cursor at the start of one physics payload.
    fn new(payload: &'a [DataValue]) -> Self {
        Self { payload, index: 0 }
    }

    /// Consumes one value or reports a truncated payload.
    fn next(&mut self, name: &str) -> Result<&'a DataValue, String> {
        let value = self
            .payload
            .get(self.index)
            .ok_or_else(|| format!("missile physics payload is truncated before {name}"))?;

        self.index += 1;

        Ok(value)
    }

    /// Consumes one required finite scalar.
    fn finite(&mut self, name: &str) -> Result<f32, String> {
        let value = self.next(name)?;
        let number = value
            .as_f32()
            .filter(|number| number.is_finite())
            .ok_or_else(|| format!("missile physics payload {name} is not a finite scalar"))?;

        Ok(number)
    }

    /// Consumes one required non-negative finite scalar.
    fn non_negative(&mut self, name: &str) -> Result<f32, String> {
        let number = self.finite(name)?;

        if number < 0.0 {
            return Err(format!("missile physics payload {name} is negative"));
        }

        Ok(number)
    }

    /// Consumes one required positive finite scalar.
    fn positive(&mut self, name: &str) -> Result<f32, String> {
        let number = self.finite(name)?;

        if number <= 0.0 {
            return Err(format!("missile physics payload {name} is not positive"));
        }

        Ok(number)
    }

    /// Consumes one required non-empty text block.
    fn required_text(&mut self, name: &str) -> Result<String, String> {
        let value = self.next(name)?;
        let text = value
            .as_text()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .ok_or_else(|| format!("missile physics payload {name} is missing text"))?;

        Ok(text.to_owned())
    }

    /// Consumes one smoke-mode token and validates its symbol or integer code.
    fn missile_smoke_mode(&mut self) -> Result<MissileSmokeMode, String> {
        let token = self.next("missile smoke mode")?;
        let mode = enum_symbol_or_code(
            token,
            MissileSmokeMode::from_symbol,
            MissileSmokeMode::from_code,
        )
        .ok_or_else(|| "missile physics payload has an unknown smoke mode".to_owned())?;

        Ok(mode)
    }

    /// Consumes one missile steering/type token and validates it.
    fn missile_type(&mut self) -> Result<MissileType, String> {
        let token = self.next("missile type")?;
        let missile_type =
            enum_symbol_or_code(token, MissileType::from_symbol, MissileType::from_code)
                .ok_or_else(|| "missile physics payload has an unknown missile type".to_owned())?;

        Ok(missile_type)
    }

    /// Validates and consumes the recovered `ReadRigidBodyForceSource` prefix.
    fn skip_vehicle_physics_prefix(&mut self) -> Result<(), String> {
        for index in 0..VEHICLE_HEADER_COUNT {
            self.finite(&format!("vehicle header[{index}]"))?;
        }

        let count_value = self.next("vehicle force record count")?;
        let count = count_value
            .as_i32()
            .filter(|count| (0..=MAX_MISSILE_FORCE_RECORDS).contains(count))
            .ok_or_else(|| {
                "missile physics payload has an invalid force record count".to_owned()
            })?;
        let scalar_count = (count as usize) * VEHICLE_FORCE_RECORD_COUNT;

        if self.payload.len().saturating_sub(self.index) < scalar_count {
            return Err("missile physics payload is truncated inside force records".to_owned());
        }

        for index in 0..scalar_count {
            self.finite(&format!("vehicle force scalar[{index}]"))?;
        }

        for index in 0..VEHICLE_TRAILING_COUNT {
            self.finite(&format!("vehicle trailing scalar[{index}]"))?;
        }

        Ok(())
    }

    /// Rejects unexpected trailing values after the missile payload fields.
    fn finish(&self) -> Result<(), String> {
        if self.index != self.payload.len() {
            return Err(format!(
                "missile physics payload has {} unexpected trailing value(s)",
                self.payload.len() - self.index
            ));
        }

        Ok(())
    }
}

impl PhysicsObjectDefinition {
    /// Loads every physics-object definition script under `physicsobj`.
    pub fn load_all(root: &DataRoot) -> Result<Vec<Self>, GameplayError> {
        let mut runtime = definition_runtime()?;

        runtime.load_physics_objects(root)
    }
}
