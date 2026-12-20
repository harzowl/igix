//! Global magic-object attachment definitions from `magicobj/magicobj.qvm`.

use igix_assets::{AssetErrorKind, DataRoot};
use igix_formats_qvm::QvmFile;
use igix_qvm::{RecordedCall, ScriptRuntime, Value};

use crate::error::{MissionError, MissionErrorKind};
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

/// Loads optional global magic-object definitions from the retail data root.
///
/// A missing magic-object script returns an empty list so synthetic roots and
/// missions without attachments remain valid; malformed present scripts fail
/// with the normal mission diagnostic categories.
pub fn load_magic_object_config(
    root: &DataRoot,
) -> Result<Vec<MagicObjectDefinition>, MissionError> {
    let bytes = match root.read_relative(MAGIC_OBJECT_SCRIPT) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == AssetErrorKind::MissingFile => return Ok(Vec::new()),
        Err(error) => return Err(MissionError::from_asset(&error)),
    };
    let script = QvmFile::parse(&bytes)
        .map_err(|error| MissionError::from_qvm(MAGIC_OBJECT_SCRIPT, &error))?;
    let mut host = ScriptRuntime::new(());

    host.registry_mut()
        .register_recording_function("DefineMagicObj")
        .map_err(|error| MissionError::from_bootstrap(&error))?;
    host.run(MAGIC_OBJECT_SCRIPT, &script)
        .map_err(|error| MissionError::from_bootstrap(&error))?;

    extract_magic_objects(host.recorded_calls())
}

/// Extracts all `DefineMagicObj` calls in recording order.
fn extract_magic_objects(
    calls: &[RecordedCall],
) -> Result<Vec<MagicObjectDefinition>, MissionError> {
    let mut definitions = Vec::new();

    for call in calls {
        if call.name == "DefineMagicObj" {
            definitions.push(parse_magic_object(call)?);
        }
    }

    Ok(definitions)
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
            Value::Int { value: 3 },
        ]);
        let extracted = extract_magic_objects(&[valid]).expect("valid definition");

        assert_eq!(extracted.len(), 1);
        assert_eq!(extracted[0].part_name, "400_17_1");
        assert_eq!(extracted[0].model_name, "400_17_1");
        assert_eq!(extracted[0].task_type, "TASKTYPE_LADDER");
        assert_eq!(extracted[0].parameters, vec![Value::Int { value: 3 }]);

        let short = magic_call(vec![Value::String {
            text: "only".to_owned(),
        }]);
        assert_eq!(
            extract_magic_objects(&[short])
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
            extract_magic_objects(&[bad_type])
                .expect_err("bad task type")
                .kind(),
            MissionErrorKind::InvalidValue
        );
    }
}
