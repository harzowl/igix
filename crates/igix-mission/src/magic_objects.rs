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

    /// Trailing script parameters retained losslessly after the three fixed fields.
    pub parameters: Vec<Value>,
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

    Ok(MagicObjectDefinition {
        part_name,
        model_name,
        task_type,
        parameters: call.arguments[3..].to_vec(),
    })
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

    /// Builds one synthetic DefineMagicObj callback record.
    fn magic_call(arguments: Vec<Value>) -> RecordedCall {
        RecordedCall {
            script: MAGIC_OBJECT_SCRIPT.to_owned(),
            pc: 4,
            name: "DefineMagicObj".to_owned(),
            arguments,
        }
    }

    #[test]
    fn magic_object_calls_preserve_parameters_and_reject_bad_fields() {
        let valid = magic_call(vec![
            Value::String {
                text: "400_17_1".to_owned(),
            },
            Value::String {
                text: "400_17_1".to_owned(),
            },
            Value::Identifier {
                name: "TASKTYPE_LADDER".to_owned(),
            },
            Value::int(3),
        ]);
        let extracted = [parse_magic_object(&valid).expect("valid definition")];

        assert_eq!(extracted.len(), 1);
        assert_eq!(extracted[0].part_name, "400_17_1");
        assert_eq!(extracted[0].model_name, "400_17_1");
        assert_eq!(extracted[0].task_type, "TASKTYPE_LADDER");
        assert_eq!(extracted[0].parameters, vec![Value::int(3)]);

        let short = magic_call(vec![Value::String {
            text: "only".to_owned(),
        }]);
        assert_eq!(
            parse_magic_object(&short)
                .expect_err("short callback")
                .kind(),
            MissionErrorKind::MalformedCallback
        );

        let bad_type = magic_call(vec![
            Value::String {
                text: "part".to_owned(),
            },
            Value::String {
                text: "model".to_owned(),
            },
            Value::Float { value: 1.0 },
        ]);
        assert_eq!(
            parse_magic_object(&bad_type)
                .expect_err("bad task type")
                .kind(),
            MissionErrorKind::InvalidValue
        );
    }
}
