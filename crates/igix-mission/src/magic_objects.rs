//! Global magic-object attachment definitions from `magicobj/magicobj.qvm`.

use igix_assets::{AssetErrorKind, DataRoot};
use igix_formats_qvm::QvmFile;
use igix_qvm::{BootstrapError, RecordedCall, ScriptRuntime, Value, VmArguments};

use crate::error::{MissionError, MissionErrorKind};
use crate::script::{FailureState, evaluate_call, fail_callback};
use crate::value::value_string;

/// Logical path of the global magic-object definition script.
const MAGIC_OBJECT_SCRIPT: &str = "magicobj/magicobj.qvm";

/// One `DefineMagicObj` attachment classification entry.
#[derive(Debug, Clone, PartialEq)]
pub struct MagicObjectDefinition {
    /// Attachment part name matched against MEF `ATTA` record names.
    pub part_name: String,

    /// Model stem instantiated for the attachment.
    pub model_name: String,

    /// Script task-type identifier describing attachment behavior.
    pub task_type: String,

    /// Lossless trailing script parameters retained for diagnostics.
    pub parameters: Vec<Value>,

    /// Typed authored behavior and parameter fields decoded by task type.
    pub behavior: MagicObjectParameters,
}

/// Authored rudder control channel selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum RudderChannel {
    /// `RUDDER_AILERON` roll control surface.
    Aileron = 0,

    /// `RUDDER_TAILERON_LEFT` combined pitch/roll surface.
    TaileronLeft = 1,

    /// `RUDDER_TAILERON_RIGHT` combined pitch/roll surface.
    TaileronRight = 2,

    /// `RUDDER_GAMMA` yaw control surface.
    Gamma = 3,
}

/// Ordered authored rudder channel symbols matching `RudderChannel` discriminants.
const RUDDER_CHANNEL_SYMBOLS: [&str; 4] = [
    "RUDDER_AILERON",
    "RUDDER_TAILERON_LEFT",
    "RUDDER_TAILERON_RIGHT",
    "RUDDER_GAMMA",
];

impl RudderChannel {
    /// Decodes one authored channel symbol.
    #[must_use]
    pub fn from_symbol(name: &str) -> Option<Self> {
        let name = name.trim();

        match name {
            "RUDDER_AILERON" => Some(Self::Aileron),
            "RUDDER_TAILERON_LEFT" => Some(Self::TaileronLeft),
            "RUDDER_TAILERON_RIGHT" => Some(Self::TaileronRight),
            "RUDDER_GAMMA" => Some(Self::Gamma),
            _ => None,
        }
    }

    /// Returns the authored channel symbol for runtime snapshots.
    #[must_use]
    pub fn symbol(self) -> &'static str {
        RUDDER_CHANNEL_SYMBOLS[self as usize]
    }
}

/// Typed authored parameters for one `DefineMagicObj` task family.
#[derive(Debug, Clone, PartialEq)]
pub enum MagicObjectParameters {
    /// Task type has no authored parameters beyond its model stem.
    None,

    /// `TASKTYPE_AISTATIONARYGUN` turret holder configuration.
    AiStationaryGun {
        /// Child gun model stem.
        child_model: String,

        /// Yaw sweep limit in degrees.
        yaw_limit_degrees: f32,

        /// Signed upper pitch bound in degrees.
        max_up_degrees: f32,

        /// Signed lower pitch bound in degrees.
        max_down_degrees: f32,

        /// Authored range scalar.
        range: i32,

        /// Authored pitch/elevation speed in degrees per second.
        pitch_speed_degrees_per_second: f32,

        /// Authored yaw/rotation speed in degrees per second.
        yaw_speed_degrees_per_second: f32,

        /// Authored turret sound definition name.
        sound_name: String,

        /// Authored per-fire yaw increment scalar.
        return_speed: f32,

        /// Authored firing distance scalar.
        return_scale: f32,
    },

    /// `TASKTYPE_CARDOOR` vehicle door opening configuration.
    CarDoor {
        /// Rotation axis selector authored in the script.
        axis: i32,

        /// Authored angular speed scalar.
        speed: f32,

        /// Authored door opening angle in degrees.
        open_angle_degrees: f32,
    },

    /// `TASKTYPE_HELIDOOR` helicopter door travel configuration.
    HeliDoor {
        /// Door mode/axis selector authored in the script.
        mode: i32,

        /// Authored travel speed scalar.
        speed: f32,

        /// Authored travel distance in metres.
        distance_metres: f32,
    },

    /// `TASKTYPE_HELIWHEEL` helicopter wheel travel configuration.
    HeliWheel {
        /// Authored first travel scalar.
        travel: f32,

        /// Authored second travel scalar.
        return_travel: f32,
    },

    /// `TASKTYPE_COCKPITSHIELD` shield opening angle.
    CockpitShield {
        /// Authored opening angle in degrees.
        angle_degrees: f32,
    },

    /// `TASKTYPE_GEAR` landing gear response configuration.
    Gear {
        /// Authored deployment angle in degrees.
        angle_degrees: f32,

        /// Authored response mode or axis selector.
        mode: i32,

        /// First authored response scalar.
        smoothing: f32,

        /// Second authored response scalar.
        threshold_a: f32,

        /// Third authored response scalar.
        threshold_b: f32,
    },

    /// `TASKTYPE_HATCH` hatch opening angle.
    Hatch {
        /// Authored opening angle in degrees.
        angle_degrees: f32,
    },

    /// `TASKTYPE_HITZONE` collision zone scalar pair.
    HitZone {
        /// First authored scalar value.
        first: f32,

        /// Second authored scalar value.
        second: f32,
    },

    /// `TASKTYPE_ROCKETPOD` randomized launch cooldown range.
    RocketPod {
        /// Authored cooldown range scalar converted to 30 Hz ticks.
        cooldown_seconds: i32,
    },

    /// `TASKTYPE_RADARDISH` sweep and sound configuration.
    RadarDish {
        /// Authored looped sweep sound definition name.
        sound_name: String,

        /// Authored sweep rate in degrees per second.
        rate_degrees_per_second: f32,

        /// Authored sweep rate change in degrees per second squared.
        acceleration_degrees_per_second_squared: f32,
    },

    /// `TASKTYPE_RUDDER` control channel and deflection limit.
    Rudder {
        /// Authored control channel symbol.
        channel: RudderChannel,

        /// Authored deflection limit in degrees.
        angle_degrees: f32,
    },

    /// `TASKTYPE_EXPLODEMAGICOBJ` destruction presentation and blast fields.
    ExplodeMagicObj {
        /// Destroyed presentation model stem.
        destroyed_model: String,

        /// Authored destruction sound name.
        sound_name: String,

        /// Authored real field stored at record offset `+0x10`.
        field10: f32,

        /// Authored integer field stored at record offset `+0x28`.
        field28: i32,

        /// Authored integer field stored at record offset `+0x24`.
        field24: i32,

        /// Authored real field stored at record offset `+0x20`.
        field20: f32,

        /// Authored real field stored at record offset `+0x18`.
        field18: f32,

        /// Authored real field stored at record offset `+0x1c`.
        field1c: f32,

        /// Authored real field stored at record offset `+0x14`.
        field14: f32,
    },
}

impl MagicObjectDefinition {
    /// Reports whether this definition contributes visible static geometry.
    ///
    /// Death zones, collision hit zones and security-camera view cones are
    /// gameplay volumes represented by authored sections, not rendered parts.
    #[must_use]
    pub fn has_visible_geometry(&self) -> bool {
        !matches!(
            self.task_type.as_str(),
            "TASKTYPE_DEATHZONE" | "TASKTYPE_HITZONE" | "TASKTYPE_SCAMERALENSVIEWCONE"
        )
    }
}

impl MagicObjectDefinition {
    /// Loads optional global magic-object definitions from the retail data root.
    ///
    /// A missing magic-object script returns an empty list so synthetic roots and
    /// missions without attachments remain valid; malformed present scripts fail
    /// with the normal mission diagnostic categories.
    pub fn load_config(root: &DataRoot) -> Result<Vec<Self>, MissionError> {
        let bytes = match root.read_relative(MAGIC_OBJECT_SCRIPT) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == AssetErrorKind::MissingFile => return Ok(Vec::new()),
            Err(error) => return Err(MissionError::from_asset(&error)),
        };

        load_magic_objects_bytes(MAGIC_OBJECT_SCRIPT, &bytes)
    }

    /// Loads magic-object definitions from one explicit logical script path.
    pub fn load_script(root: &DataRoot, logical_path: &str) -> Result<Vec<Self>, MissionError> {
        let bytes = root
            .read_relative(logical_path)
            .map_err(|error| MissionError::from_asset(&error))?;

        load_magic_objects_bytes(logical_path, &bytes)
    }
}

/// Decodes and runs magic-object definition script bytes.
fn load_magic_objects_bytes(
    logical_path: &str,
    bytes: &[u8],
) -> Result<Vec<MagicObjectDefinition>, MissionError> {
    let script =
        QvmFile::parse(bytes).map_err(|error| MissionError::from_qvm(logical_path, &error))?;
    let mut host = ScriptRuntime::new(MagicState::default());

    register_magic_binding(&mut host).map_err(|error| MissionError::from_bootstrap(&error))?;
    host.validate_calls(logical_path, &script)
        .map_err(|error| MissionError::from_bootstrap(&error))?;

    let result = host.run(logical_path, &script);

    if let Some(error) = host.state_mut().failure.take() {
        return Err(error);
    }

    result.map_err(|error| MissionError::from_bootstrap(&error))?;

    Ok(host.into_state().definitions)
}

/// Mutable state accumulated by the magic-object definition binding.
#[derive(Default)]
struct MagicState {
    /// Parsed definitions in callback order.
    definitions: Vec<MagicObjectDefinition>,

    /// First domain error raised by the native callback.
    failure: Option<MissionError>,
}

/// Registers the native `DefineMagicObj` callback.
fn register_magic_binding(runtime: &mut ScriptRuntime<MagicState>) -> Result<(), BootstrapError> {
    runtime
        .registry_mut()
        .register_function("DefineMagicObj", handle_define_magic)
}

/// Handles one `DefineMagicObj` callback into definition state.
fn handle_define_magic(
    runtime: &mut ScriptRuntime<MagicState>,
    arguments: &mut VmArguments<'_>,
) -> Result<Value, BootstrapError> {
    let result = evaluate_call(runtime, arguments).and_then(|call| parse_magic_object(&call));

    match result {
        Ok(definition) => {
            runtime.state_mut().definitions.push(definition);

            Ok(Value::Unit)
        }
        Err(error) => fail_callback(runtime, error),
    }
}

impl FailureState for MagicState {
    fn record_failure(&mut self, error: MissionError) {
        if self.failure.is_none() {
            self.failure = Some(error);
        }
    }
}

/// Validates and projects one `DefineMagicObj` callback.
fn parse_magic_object(call: &RecordedCall) -> Result<MagicObjectDefinition, MissionError> {
    if call.arguments.len() < 3 {
        return Err(MissionError::at(
            MissionErrorKind::MalformedCallback,
            &call.script,
            call.pc,
            format!(
                "DefineMagicObj expects at least 3 arguments, found {}",
                call.arguments.len()
            ),
        ));
    }

    let part_name = value_string(
        &call.arguments[0],
        &call.script,
        call.pc,
        "DefineMagicObj.partName",
    )?;
    let model_name = value_string(
        &call.arguments[1],
        &call.script,
        call.pc,
        "DefineMagicObj.modelName",
    )?;
    let task_type = task_type_name(&call.arguments[2], call)?;
    let parameters = call.arguments[3..].to_vec();
    let behavior = decode_magic_parameters(&task_type, &parameters, call)?;

    Ok(MagicObjectDefinition {
        part_name,
        model_name,
        task_type,
        parameters,
        behavior,
    })
}

/// Decodes one task type's authored trailing parameters with exact shape checks.
fn decode_magic_parameters(
    task_type: &str,
    parameters: &[Value],
    call: &RecordedCall,
) -> Result<MagicObjectParameters, MissionError> {
    match task_type {
        "TASKTYPE_MAGICOBJ"
        | "TASKTYPE_GLASS"
        | "TASKTYPE_CABARREL"
        | "TASKTYPE_CACLIP"
        | "TASKTYPE_GUNMOVINGPART"
        | "TASKTYPE_GUNCLIP"
        | "TASKTYPE_GUNX2"
        | "TASKTYPE_GUNFLAME"
        | "TASKTYPE_DRAWER"
        | "TASKTYPE_LADDER"
        | "TASKTYPE_ROTOR"
        | "TASKTYPE_WHEEL"
        | "TASKTYPE_DEATHZONE"
        | "TASKTYPE_AFTERBURNER"
        | "TASKTYPE_ALARMLIGHTREFLECTOR"
        | "TASKTYPE_SCAMERALENSVIEWCONE" => decode_parameterless(task_type, parameters, call),
        "TASKTYPE_AISTATIONARYGUN" => decode_ai_stationary_gun(parameters, call),
        "TASKTYPE_CARDOOR" => decode_car_door(parameters, call),
        "TASKTYPE_HELIDOOR" => decode_heli_door(parameters, call),
        "TASKTYPE_HELIWHEEL" => decode_heli_wheel(parameters, call),
        "TASKTYPE_COCKPITSHIELD" => decode_single_angle(task_type, parameters, call, true),
        "TASKTYPE_GEAR" => decode_gear(parameters, call),
        "TASKTYPE_HATCH" => decode_single_angle(task_type, parameters, call, false),
        "TASKTYPE_HITZONE" => decode_hit_zone(parameters, call),
        "TASKTYPE_ROCKETPOD" => decode_rocket_pod(parameters, call),
        "TASKTYPE_RADARDISH" => decode_radar_dish(parameters, call),
        "TASKTYPE_RUDDER" => decode_rudder(parameters, call),
        "TASKTYPE_EXPLODEMAGICOBJ" => decode_explode_magic_obj(parameters, call),
        other => Err(MissionError::at(
            MissionErrorKind::InvalidValue,
            &call.script,
            call.pc,
            format!("DefineMagicObj.taskType: unsupported magic-object task type '{other}'"),
        )),
    }
}

/// Decodes one parameterless magic-object task type.
fn decode_parameterless(
    task_type: &str,
    parameters: &[Value],
    call: &RecordedCall,
) -> Result<MagicObjectParameters, MissionError> {
    require_count(parameters, 0, task_type, call)?;

    Ok(MagicObjectParameters::None)
}

/// Decodes `TASKTYPE_AISTATIONARYGUN` parameters.
fn decode_ai_stationary_gun(
    parameters: &[Value],
    call: &RecordedCall,
) -> Result<MagicObjectParameters, MissionError> {
    require_count(parameters, 10, "TASKTYPE_AISTATIONARYGUN", call)?;

    let child_model = param_text(&parameters[0], call, "child model")?;
    let yaw_limit_degrees = param_number(&parameters[1], call, "yaw limit")?;
    let max_up_degrees = param_number(&parameters[2], call, "max up angle")?;
    let max_down_degrees = param_number(&parameters[3], call, "max down angle")?;

    if yaw_limit_degrees < 0.0 || max_down_degrees > max_up_degrees {
        return Err(MissionError::at(
            MissionErrorKind::InvalidValue,
            &call.script,
            call.pc,
            "DefineMagicObj TASKTYPE_AISTATIONARYGUN: invalid yaw or pitch bounds".to_owned(),
        ));
    }

    let range = param_int(&parameters[4], call, "range")?;
    let pitch_speed_degrees_per_second = param_number(&parameters[5], call, "pitch speed")?;
    let yaw_speed_degrees_per_second = param_number(&parameters[6], call, "yaw speed")?;

    if pitch_speed_degrees_per_second < 0.0 || yaw_speed_degrees_per_second < 0.0 {
        return Err(MissionError::at(
            MissionErrorKind::InvalidValue,
            &call.script,
            call.pc,
            "DefineMagicObj TASKTYPE_AISTATIONARYGUN: negative turret speed".to_owned(),
        ));
    }

    Ok(MagicObjectParameters::AiStationaryGun {
        child_model,
        yaw_limit_degrees,
        max_up_degrees,
        max_down_degrees,
        range,
        pitch_speed_degrees_per_second,
        yaw_speed_degrees_per_second,
        sound_name: param_text(&parameters[7], call, "sound name")?,
        return_speed: param_number(&parameters[8], call, "return speed")?,
        return_scale: param_number(&parameters[9], call, "return scale")?,
    })
}

/// Decodes `TASKTYPE_CARDOOR` parameters.
fn decode_car_door(
    parameters: &[Value],
    call: &RecordedCall,
) -> Result<MagicObjectParameters, MissionError> {
    require_count(parameters, 3, "TASKTYPE_CARDOOR", call)?;

    Ok(MagicObjectParameters::CarDoor {
        axis: param_axis(&parameters[0], call, "axis")?,
        speed: param_positive_number(&parameters[1], call, "speed")?,
        open_angle_degrees: param_number(&parameters[2], call, "open angle")?,
    })
}

/// Decodes `TASKTYPE_HELIDOOR` parameters.
fn decode_heli_door(
    parameters: &[Value],
    call: &RecordedCall,
) -> Result<MagicObjectParameters, MissionError> {
    require_count(parameters, 3, "TASKTYPE_HELIDOOR", call)?;

    Ok(MagicObjectParameters::HeliDoor {
        mode: param_axis(&parameters[0], call, "mode")?,
        speed: param_positive_number(&parameters[1], call, "speed")?,
        distance_metres: param_number(&parameters[2], call, "distance")?,
    })
}

/// Reads one raw coordinate axis selector in the `0..=2` range.
fn param_axis(value: &Value, call: &RecordedCall, label: &str) -> Result<i32, MissionError> {
    let axis = param_int(value, call, label)?;

    if (0..=2).contains(&axis) {
        return Ok(axis);
    }

    Err(MissionError::at(
        MissionErrorKind::InvalidValue,
        &call.script,
        call.pc,
        format!("DefineMagicObj {label}: expected axis 0..=2, found {axis}"),
    ))
}

/// Reads one finite strictly positive motion speed parameter.
fn param_positive_number(
    value: &Value,
    call: &RecordedCall,
    label: &str,
) -> Result<f32, MissionError> {
    let speed = param_number(value, call, label)?;

    if speed > 0.0 {
        return Ok(speed);
    }

    Err(MissionError::at(
        MissionErrorKind::InvalidValue,
        &call.script,
        call.pc,
        format!("DefineMagicObj {label}: expected positive speed, found {speed}"),
    ))
}

/// Reads one finite non-negative numeric parameter.
fn param_non_negative_number(
    value: &Value,
    call: &RecordedCall,
    label: &str,
) -> Result<f32, MissionError> {
    let number = param_number(value, call, label)?;

    if number >= 0.0 {
        return Ok(number);
    }

    Err(MissionError::at(
        MissionErrorKind::InvalidValue,
        &call.script,
        call.pc,
        format!("DefineMagicObj {label}: expected non-negative value, found {number}"),
    ))
}

/// Decodes `TASKTYPE_HELIWHEEL` parameters.
fn decode_heli_wheel(
    parameters: &[Value],
    call: &RecordedCall,
) -> Result<MagicObjectParameters, MissionError> {
    require_count(parameters, 2, "TASKTYPE_HELIWHEEL", call)?;

    Ok(MagicObjectParameters::HeliWheel {
        travel: param_number(&parameters[0], call, "travel")?,
        return_travel: param_number(&parameters[1], call, "return")?,
    })
}

/// Decodes one single-angle cockpit shield or hatch task.
fn decode_single_angle(
    task_type: &str,
    parameters: &[Value],
    call: &RecordedCall,
    shield: bool,
) -> Result<MagicObjectParameters, MissionError> {
    require_count(parameters, 1, task_type, call)?;

    let angle = param_number(&parameters[0], call, "angle")?;

    if shield {
        return Ok(MagicObjectParameters::CockpitShield {
            angle_degrees: angle,
        });
    }

    Ok(MagicObjectParameters::Hatch {
        angle_degrees: angle,
    })
}

/// Decodes `TASKTYPE_GEAR` parameters.
fn decode_gear(
    parameters: &[Value],
    call: &RecordedCall,
) -> Result<MagicObjectParameters, MissionError> {
    require_count(parameters, 5, "TASKTYPE_GEAR", call)?;

    Ok(MagicObjectParameters::Gear {
        angle_degrees: param_number(&parameters[0], call, "angle")?,
        mode: param_int(&parameters[1], call, "mode")?,
        smoothing: param_number(&parameters[2], call, "smoothing")?,
        threshold_a: param_number(&parameters[3], call, "threshold a")?,
        threshold_b: param_number(&parameters[4], call, "threshold b")?,
    })
}

/// Decodes `TASKTYPE_HITZONE` parameters.
fn decode_hit_zone(
    parameters: &[Value],
    call: &RecordedCall,
) -> Result<MagicObjectParameters, MissionError> {
    require_count(parameters, 2, "TASKTYPE_HITZONE", call)?;

    Ok(MagicObjectParameters::HitZone {
        first: param_number(&parameters[0], call, "first")?,
        second: param_number(&parameters[1], call, "second")?,
    })
}

/// Decodes `TASKTYPE_ROCKETPOD` parameters.
fn decode_rocket_pod(
    parameters: &[Value],
    call: &RecordedCall,
) -> Result<MagicObjectParameters, MissionError> {
    require_count(parameters, 1, "TASKTYPE_ROCKETPOD", call)?;

    let cooldown_seconds = param_int(&parameters[0], call, "cooldown")?;

    if cooldown_seconds <= 0 {
        return Err(MissionError::at(
            MissionErrorKind::InvalidValue,
            &call.script,
            call.pc,
            format!("TASKTYPE_ROCKETPOD cooldown must be positive, found {cooldown_seconds}"),
        ));
    }

    Ok(MagicObjectParameters::RocketPod { cooldown_seconds })
}

/// Decodes `TASKTYPE_RADARDISH` parameters.
fn decode_radar_dish(
    parameters: &[Value],
    call: &RecordedCall,
) -> Result<MagicObjectParameters, MissionError> {
    require_count(parameters, 3, "TASKTYPE_RADARDISH", call)?;

    Ok(MagicObjectParameters::RadarDish {
        sound_name: param_text(&parameters[0], call, "sound name")?,
        rate_degrees_per_second: param_positive_number(&parameters[1], call, "sweep rate")?,
        acceleration_degrees_per_second_squared: param_non_negative_number(
            &parameters[2],
            call,
            "sweep acceleration",
        )?,
    })
}

/// Decodes `TASKTYPE_RUDDER` parameters.
fn decode_rudder(
    parameters: &[Value],
    call: &RecordedCall,
) -> Result<MagicObjectParameters, MissionError> {
    require_count(parameters, 2, "TASKTYPE_RUDDER", call)?;

    let channel_name = param_symbol_or_text(&parameters[0], call, "channel")?;
    let channel = RudderChannel::from_symbol(&channel_name).ok_or_else(|| {
        MissionError::at(
            MissionErrorKind::InvalidValue,
            &call.script,
            call.pc,
            format!("DefineMagicObj channel: unknown rudder channel {channel_name}"),
        )
    })?;

    Ok(MagicObjectParameters::Rudder {
        channel,
        angle_degrees: param_number(&parameters[1], call, "angle")?,
    })
}

/// Decodes `TASKTYPE_EXPLODEMAGICOBJ` parameters.
fn decode_explode_magic_obj(
    parameters: &[Value],
    call: &RecordedCall,
) -> Result<MagicObjectParameters, MissionError> {
    require_count(parameters, 9, "TASKTYPE_EXPLODEMAGICOBJ", call)?;

    Ok(MagicObjectParameters::ExplodeMagicObj {
        destroyed_model: param_text(&parameters[0], call, "destroyed model")?,
        sound_name: param_text(&parameters[1], call, "sound name")?,
        field10: param_number(&parameters[2], call, "field10")?,
        field28: param_int(&parameters[3], call, "field28")?,
        field24: param_int(&parameters[4], call, "field24")?,
        field20: param_number(&parameters[5], call, "field20")?,
        field18: param_number(&parameters[6], call, "field18")?,
        field1c: param_number(&parameters[7], call, "field1c")?,
        field14: param_number(&parameters[8], call, "field14")?,
    })
}

/// Requires an exact trailing parameter count for one magic-object task type.
fn require_count(
    parameters: &[Value],
    expected: usize,
    task_type: &str,
    call: &RecordedCall,
) -> Result<(), MissionError> {
    if parameters.len() == expected {
        return Ok(());
    }

    Err(MissionError::at(
        MissionErrorKind::MalformedCallback,
        &call.script,
        call.pc,
        format!(
            "DefineMagicObj {task_type} expects {expected} parameters, found {}",
            parameters.len()
        ),
    ))
}

/// Reads one required parameter string.
fn param_text(value: &Value, call: &RecordedCall, label: &str) -> Result<String, MissionError> {
    match value {
        Value::String { text } => Ok(text.clone()),
        other => Err(param_error(call, label, "string", other)),
    }
}

/// Reads one required parameter symbol or string.
fn param_symbol_or_text(
    value: &Value,
    call: &RecordedCall,
    label: &str,
) -> Result<String, MissionError> {
    match value {
        Value::String { text } => Ok(text.clone()),
        Value::Identifier { name } => Ok(name.clone()),
        other => Err(param_error(call, label, "identifier or string", other)),
    }
}

/// Reads one integer parameter.
fn param_int(value: &Value, call: &RecordedCall, label: &str) -> Result<i32, MissionError> {
    match value {
        Value::Int { value } => Ok(*value),
        other => Err(param_error(call, label, "integer", other)),
    }
}

/// Reads one numeric parameter accepting integer or floating literals.
fn param_number(value: &Value, call: &RecordedCall, label: &str) -> Result<f32, MissionError> {
    match value {
        Value::Float { value } if value.is_finite() => Ok(*value as f32),
        Value::Int { value } => Ok(*value as f32),
        other => Err(param_error(call, label, "number", other)),
    }
}

/// Builds one malformed magic-object parameter diagnostic.
fn param_error(call: &RecordedCall, label: &str, expected: &str, found: &Value) -> MissionError {
    MissionError::at(
        MissionErrorKind::InvalidValue,
        &call.script,
        call.pc,
        format!(
            "DefineMagicObj {label}: expected {expected}, found {}",
            found.kind_name()
        ),
    )
}

/// Reads the task-type identifier or string from the third callback argument.
fn task_type_name(value: &Value, call: &RecordedCall) -> Result<String, MissionError> {
    match value {
        Value::Identifier { name } => Ok(name.clone()),
        Value::String { text } => Ok(text.clone()),
        other => Err(MissionError::at(
            MissionErrorKind::InvalidValue,
            &call.script,
            call.pc,
            format!(
                "DefineMagicObj.taskType: expected identifier or string, found {}",
                other.kind_name()
            ),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds one string script value.
    fn text(value: &str) -> Value {
        Value::String {
            text: value.to_owned(),
        }
    }

    /// Builds one identifier script value.
    fn symbol(name: &str) -> Value {
        Value::Identifier {
            name: name.to_owned(),
        }
    }

    /// Builds one synthetic DefineMagicObj callback record.
    fn magic_call(
        part: &str,
        model: &str,
        task_type: &str,
        parameters: Vec<Value>,
    ) -> RecordedCall {
        let mut arguments = vec![text(part), text(model), symbol(task_type)];

        arguments.extend(parameters);

        RecordedCall {
            script: MAGIC_OBJECT_SCRIPT.to_owned(),
            pc: 4,
            name: "DefineMagicObj".to_owned(),
            arguments,
        }
    }

    /// Parses one synthetic magic-object definition.
    fn parse(
        task_type: &str,
        parameters: Vec<Value>,
    ) -> Result<MagicObjectDefinition, MissionError> {
        parse_magic_object(&magic_call("part", "model", task_type, parameters))
    }

    /// Asserts one malformed definition error kind.
    fn assert_error_kind(
        result: Result<MagicObjectDefinition, MissionError>,
        expected: MissionErrorKind,
    ) {
        assert_eq!(result.expect_err("invalid definition").kind(), expected);
    }

    #[test]
    fn magic_object_calls_preserve_parameters_and_reject_bad_fields() {
        let valid = magic_call(
            "400_17_1",
            "400_17_1",
            "TASKTYPE_HATCH",
            vec![Value::int(90)],
        );
        let extracted = parse_magic_object(&valid).expect("valid definition");

        assert_eq!(extracted.part_name, "400_17_1");
        assert_eq!(extracted.model_name, "400_17_1");
        assert_eq!(extracted.task_type, "TASKTYPE_HATCH");
        assert_eq!(extracted.parameters, vec![Value::int(90)]);
        assert_eq!(
            extracted.behavior,
            MagicObjectParameters::Hatch {
                angle_degrees: 90.0
            }
        );
        assert!(extracted.has_visible_geometry());

        let short = magic_call("only", "model", "TASKTYPE_HATCH", Vec::new());
        assert_eq!(
            parse_magic_object(&short)
                .expect_err("short callback")
                .kind(),
            MissionErrorKind::MalformedCallback
        );

        let mut bad_type = magic_call("part", "model", "TASKTYPE_HATCH", Vec::new());
        bad_type.arguments[2] = Value::Float { value: 1.0 };
        assert_eq!(
            parse_magic_object(&bad_type)
                .expect_err("bad task type")
                .kind(),
            MissionErrorKind::InvalidValue
        );
    }

    #[test]
    fn magic_object_behavior_rejects_bad_parameter_shapes() {
        assert_error_kind(
            parse("TASKTYPE_ROCKETPOD", Vec::new()),
            MissionErrorKind::MalformedCallback,
        );
        assert_error_kind(
            parse("TASKTYPE_ROCKETPOD", vec![text("not an int")]),
            MissionErrorKind::InvalidValue,
        );
        assert_error_kind(
            parse("TASKTYPE_ROCKETPOD", vec![Value::int(0)]),
            MissionErrorKind::InvalidValue,
        );
        assert_error_kind(
            parse("TASKTYPE_ROCKETPOD", vec![Value::int(-5)]),
            MissionErrorKind::InvalidValue,
        );
        assert_error_kind(
            parse("TASKTYPE_UNKNOWN", Vec::new()),
            MissionErrorKind::InvalidValue,
        );
    }

    #[test]
    fn magic_object_decodes_radar_and_hit_zone_families() {
        let radar = parse(
            "TASKTYPE_RADARDISH",
            vec![
                text("radar_loop"),
                Value::Float { value: 180.0 },
                Value::int(45),
            ],
        )
        .expect("radar definition");

        assert_eq!(
            radar.behavior,
            MagicObjectParameters::RadarDish {
                sound_name: "radar_loop".to_owned(),
                rate_degrees_per_second: 180.0,
                acceleration_degrees_per_second_squared: 45.0,
            }
        );

        let hit_zone = parse(
            "TASKTYPE_HITZONE",
            vec![Value::Float { value: 1.5 }, Value::Float { value: 2.25 }],
        )
        .expect("hit zone definition");

        assert_eq!(
            hit_zone.behavior,
            MagicObjectParameters::HitZone {
                first: 1.5,
                second: 2.25,
            }
        );
        assert!(!hit_zone.has_visible_geometry());
    }

    #[test]
    fn magic_object_radar_dish_rejects_invalid_rate_and_acceleration() {
        assert_error_kind(
            parse(
                "TASKTYPE_RADARDISH",
                vec![
                    text("radar_loop"),
                    Value::Float { value: 0.0 },
                    Value::int(15),
                ],
            ),
            MissionErrorKind::InvalidValue,
        );
        assert_error_kind(
            parse(
                "TASKTYPE_RADARDISH",
                vec![
                    text("radar_loop"),
                    Value::Float { value: 90.0 },
                    Value::Float { value: -1.0 },
                ],
            ),
            MissionErrorKind::InvalidValue,
        );
        assert_error_kind(
            parse("TASKTYPE_RADARDISH", vec![text("radar_loop")]),
            MissionErrorKind::MalformedCallback,
        );
        assert_error_kind(
            parse(
                "TASKTYPE_RADARDISH",
                vec![Value::int(1), Value::int(90), Value::int(15)],
            ),
            MissionErrorKind::InvalidValue,
        );
    }

    #[test]
    fn magic_object_car_door_rejects_invalid_axis() {
        let valid = parse(
            "TASKTYPE_CARDOOR",
            vec![Value::int(1), Value::Float { value: 30.0 }, Value::int(-90)],
        )
        .expect("valid car door");

        assert_eq!(
            valid.behavior,
            MagicObjectParameters::CarDoor {
                axis: 1,
                speed: 30.0,
                open_angle_degrees: -90.0,
            }
        );
        assert_error_kind(
            parse(
                "TASKTYPE_CARDOOR",
                vec![Value::int(3), Value::int(30), Value::int(-90)],
            ),
            MissionErrorKind::InvalidValue,
        );
    }

    #[test]
    fn magic_object_heli_door_rejects_bad_mode_and_speed() {
        let heli = parse(
            "TASKTYPE_HELIDOOR",
            vec![
                Value::int(1),
                Value::Float { value: 0.6 },
                Value::Float { value: 2.65 },
            ],
        )
        .expect("valid heli door");

        assert_eq!(
            heli.behavior,
            MagicObjectParameters::HeliDoor {
                mode: 1,
                speed: 0.6,
                distance_metres: 2.65,
            }
        );
        assert_error_kind(
            parse(
                "TASKTYPE_HELIDOOR",
                vec![Value::int(1), Value::int(0), Value::int(2)],
            ),
            MissionErrorKind::InvalidValue,
        );
        assert_error_kind(
            parse(
                "TASKTYPE_HELIDOOR",
                vec![Value::int(-1), Value::Float { value: 0.6 }, Value::int(2)],
            ),
            MissionErrorKind::InvalidValue,
        );
    }

    #[test]
    fn magic_object_rudder_validates_channel_and_decodes_angle() {
        let valid = parse(
            "TASKTYPE_RUDDER",
            vec![symbol("RUDDER_TAILERON_LEFT"), Value::int(10)],
        )
        .expect("valid rudder");

        assert_eq!(
            valid.behavior,
            MagicObjectParameters::Rudder {
                channel: RudderChannel::TaileronLeft,
                angle_degrees: 10.0,
            }
        );
        assert_error_kind(
            parse(
                "TASKTYPE_RUDDER",
                vec![symbol("RUDDER_UNKNOWN"), Value::int(10)],
            ),
            MissionErrorKind::InvalidValue,
        );
    }

    #[test]
    fn magic_object_gear_decodes_and_rejects_bad_shapes() {
        let gear = parse(
            "TASKTYPE_GEAR",
            vec![
                Value::Float { value: 90.0 },
                Value::int(1),
                Value::Float { value: 0.98 },
                Value::Float { value: 0.1 },
                Value::Float { value: 0.5 },
            ],
        )
        .expect("gear definition");

        assert_eq!(
            gear.behavior,
            MagicObjectParameters::Gear {
                angle_degrees: 90.0,
                mode: 1,
                smoothing: 0.98,
                threshold_a: 0.1,
                threshold_b: 0.5,
            }
        );
        assert_error_kind(
            parse("TASKTYPE_GEAR", vec![Value::int(90)]),
            MissionErrorKind::MalformedCallback,
        );
        assert_error_kind(
            parse(
                "TASKTYPE_GEAR",
                vec![
                    Value::int(90),
                    text("bad mode"),
                    Value::int(0),
                    Value::int(0),
                    Value::int(0),
                ],
            ),
            MissionErrorKind::InvalidValue,
        );
    }

    #[test]
    fn magic_object_cockpit_and_hatch_decode_and_reject_bad_shapes() {
        let cockpit =
            parse("TASKTYPE_COCKPITSHIELD", vec![Value::int(60)]).expect("cockpit shield");
        let hatch = parse("TASKTYPE_HATCH", vec![Value::Float { value: 90.0 }]).expect("hatch");

        assert_eq!(
            cockpit.behavior,
            MagicObjectParameters::CockpitShield {
                angle_degrees: 60.0
            }
        );
        assert_eq!(
            hatch.behavior,
            MagicObjectParameters::Hatch {
                angle_degrees: 90.0
            }
        );
        assert_error_kind(
            parse("TASKTYPE_COCKPITSHIELD", Vec::new()),
            MissionErrorKind::MalformedCallback,
        );
        assert_error_kind(
            parse("TASKTYPE_HATCH", vec![text("bad angle")]),
            MissionErrorKind::InvalidValue,
        );
    }

    #[test]
    fn magic_object_ai_gun_decodes_signed_limits_and_speeds() {
        let params = vec![
            text("456_13_1"),
            Value::int(361),
            Value::int(-10),
            Value::int(-90),
            Value::int(10000),
            Value::int(60),
            Value::int(20),
            text("tank_turret"),
            Value::int(45),
            Value::Float { value: 0.2 },
        ];
        let gun = parse("TASKTYPE_AISTATIONARYGUN", params.clone()).expect("AI gun");

        assert_eq!(
            gun.behavior,
            MagicObjectParameters::AiStationaryGun {
                child_model: "456_13_1".to_owned(),
                yaw_limit_degrees: 361.0,
                max_up_degrees: -10.0,
                max_down_degrees: -90.0,
                range: 10000,
                pitch_speed_degrees_per_second: 60.0,
                yaw_speed_degrees_per_second: 20.0,
                sound_name: "tank_turret".to_owned(),
                return_speed: 45.0,
                return_scale: 0.2,
            }
        );

        let mut inverted = params.clone();

        inverted[2] = Value::int(-80);
        inverted[3] = Value::int(-10);
        assert_error_kind(
            parse("TASKTYPE_AISTATIONARYGUN", inverted),
            MissionErrorKind::InvalidValue,
        );

        let mut negative_speed = params;

        negative_speed[5] = Value::int(-1);
        assert_error_kind(
            parse("TASKTYPE_AISTATIONARYGUN", negative_speed),
            MissionErrorKind::InvalidValue,
        );
    }

    #[test]
    fn magic_object_visibility_filters_gameplay_volumes() {
        for task_type in ["TASKTYPE_DEATHZONE", "TASKTYPE_SCAMERALENSVIEWCONE"] {
            let hidden = parse(task_type, Vec::new()).expect("hidden zone");

            assert!(!hidden.has_visible_geometry(), "{task_type}");
        }

        let visible = parse("TASKTYPE_MAGICOBJ", Vec::new()).expect("visible part");

        assert!(visible.has_visible_geometry());
    }
}
