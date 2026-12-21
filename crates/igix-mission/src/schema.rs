//! Field-type metadata, declaration validation and task-schema registry.

use igix_mission_derive::TaskFieldType;
use igix_qvm::RecordedCall;

use crate::TaskType;
use crate::builder::Builder;
use crate::error::{MissionError, MissionErrorKind};
use crate::value::{TaskHeader, value_string};

/// One declared task field name and primitive type name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredField {
    /// Field display name as declared by the script.
    pub name: String,

    /// Primitive or composite type name as declared by the script.
    pub type_name: String,
}

impl DeclaredField {
    /// Resolves the declared type spelling to the canonical field type.
    #[must_use]
    pub fn field_type(&self) -> Option<FieldType> {
        FieldType::from_name(&self.type_name)
    }
}

/// One parsed `Task_DeclareParameters` metadata record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskDeclaration {
    /// Declared task type name.
    pub type_name: String,

    /// Ordered declared fields after the type name.
    pub fields: Vec<DeclaredField>,
}

impl TaskDeclaration {
    /// Resolves the declared task name to the canonical task type.
    #[must_use]
    pub fn task_type(&self) -> Option<TaskType> {
        TaskType::from_name(&self.type_name)
    }
}

/// Script task field types with their flattened runtime value widths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, TaskFieldType)]
pub enum FieldType {
    /// Three-float object position (`ObjectPos`).
    #[field(width = 3)]
    ObjectPos,

    /// Three-float colour (`RGB`).
    #[field(name = "RGB", width = 3)]
    Rgb,

    /// Three-float vector (`Real32x3`).
    #[field(name = "Real32x3", width = 3)]
    RealSingleTriple,

    /// Nine-value orientation matrix (`Real32x9`).
    #[field(name = "Real32x9", width = 3)]
    RealSingleNineAxis,

    /// Three-double vector (`Real64x3`).
    #[field(name = "Real64x3", width = 3)]
    RealDoubleTriple,

    /// Script expression source string (`VarString`).
    VarString,

    /// Boolean stored as an eight-bit script flag (`bool8`).
    #[field(name = "bool8")]
    BoolByte,

    /// Signed 16-bit integer (`Int16`).
    #[field(name = "Int16")]
    IntHalfword,

    /// Signed 32-bit integer (`Int32`).
    #[field(name = "Int32")]
    IntWord,

    /// 32-bit floating-point value (`Real32`).
    #[field(name = "Real32")]
    RealSingle,

    /// 64-bit floating-point value (`Real64`).
    #[field(name = "Real64")]
    RealDouble,

    /// Rotation angle serialized as an `Angle` field.
    Angle,

    /// Degree-angle value (`Degrees`).
    Degrees,

    /// Real scalar (`Real`).
    Real,

    /// Float scalar (`Float`).
    Float,

    /// Fixed 16-character string (`String16`).
    #[field(name = "String16")]
    StringShort,

    /// Fixed 32-character string (`String32`).
    #[field(name = "String32")]
    StringMedium,

    /// Fixed 256-character string (`String256`).
    #[field(name = "String256")]
    StringLong,

    /// UI button or boolean control (`PushButton`).
    PushButton,

    /// UI dropdown-combo control (`DropDownCombo`).
    DropDownCombo,

    /// Enumeration serialized as a 32-character string (`EnumString32`).
    #[field(name = "EnumString32")]
    MediumStringEnum,
}

/// One generated schema field descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskFieldSpec {
    /// Field display name expected in declarations.
    pub name: &'static str,

    /// Canonical field type expected in declarations.
    pub field_type: FieldType,
}

impl TaskFieldSpec {
    /// Creates one generated schema field descriptor.
    pub(crate) const fn new(name: &'static str, field_type: FieldType) -> Self {
        Self { name, field_type }
    }

    /// Placeholder used to size generated static schema arrays.
    pub(crate) const EMPTY: Self = Self::new("", FieldType::ObjectPos);
}

/// Static field schema implemented by one task record declaration.
pub(crate) trait TaskSchema {
    /// Ordered declared fields owned by the record.
    const FIELDS: &'static [TaskFieldSpec];
}

/// Composable schema fragment read within one task record declaration.
pub(crate) trait TaskFragment: TaskSchema + Sized {
    /// Reads this fragment from the parent record's field reader.
    fn extract_fragment(
        reader: &mut crate::value::FieldReader<'_>,
    ) -> Result<Self, crate::MissionError>;
}

/// Typed extractor implemented by one task record declaration.
pub(crate) trait TaskExtract: TaskSchema + Sized {
    /// Reads the record from one validated `Task_New` call.
    fn extract(
        call: &RecordedCall,
        header: TaskHeader,
        task_type: TaskType,
    ) -> Result<Self, MissionError>;
}

/// Function signature used to extract and store one registered task.
pub(crate) type TaskExtractFn =
    fn(&RecordedCall, TaskHeader, TaskType, &mut Builder) -> Result<(), MissionError>;

/// Inventory entry registered by each task record declaration.
pub struct TaskRegistration {
    /// Task type owned by the declaration.
    task_type: TaskType,

    /// Ordered field schema owned by the declaration.
    fields: &'static [TaskFieldSpec],

    /// Extraction and builder-storage function.
    extract: TaskExtractFn,
}

impl TaskRegistration {
    /// Creates one registration submitted by a derived task declaration.
    pub(crate) const fn new(
        task_type: TaskType,
        fields: &'static [TaskFieldSpec],
        extract: TaskExtractFn,
    ) -> Self {
        Self {
            task_type,
            fields,
            extract,
        }
    }
}

inventory::collect!(TaskRegistration);

/// Returns the ordered schema fields registered for one task type.
///
/// Known task types without a typed record declaration return `None`.
#[must_use]
pub fn task_fields(task_type: TaskType) -> Option<&'static [TaskFieldSpec]> {
    TaskRegistration::for_type(task_type).map(|registration| registration.fields())
}

/// Returns every distinct field name declared by a registered task schema.
#[must_use]
pub fn task_field_names() -> Vec<&'static str> {
    let mut names = Vec::new();

    for registration in inventory::iter::<TaskRegistration> {
        for field in registration.fields() {
            if !names.contains(&field.name) {
                names.push(field.name);
            }
        }
    }

    names
}

impl TaskRegistration {
    /// Finds the inventory entry registered for one task type, if any.
    pub(crate) fn for_type(task_type: TaskType) -> Option<&'static Self> {
        inventory::iter::<TaskRegistration>
            .into_iter()
            .find(|registration| registration.task_type() == task_type)
    }
}

impl TaskRegistration {
    /// Returns the task type owned by this registration.
    pub(crate) const fn task_type(&self) -> TaskType {
        self.task_type
    }

    /// Returns the ordered field schema owned by this registration.
    pub(crate) const fn fields(&self) -> &'static [TaskFieldSpec] {
        self.fields
    }

    /// Runs extraction into the builder store.
    pub(crate) fn extract(
        &self,
        call: &RecordedCall,
        header: TaskHeader,
        task_type: TaskType,
        builder: &mut Builder,
    ) -> Result<(), MissionError> {
        (self.extract)(call, header, task_type, builder)
    }
}

/// Returns how many flattened runtime values one declared type consumes.
#[must_use]
pub fn declared_type_width(type_name: &str) -> usize {
    FieldType::from_name(type_name).map_or(1, FieldType::width)
}

/// Returns the first schema field not covered by the available value count.
pub(crate) fn missing_schema_field(
    task_type: TaskType,
    available_values: usize,
) -> Option<&'static str> {
    let fields = task_fields(task_type)?;
    let mut consumed = 0;

    for field in fields {
        consumed += field.field_type.width();

        if available_values < consumed {
            return Some(field.name);
        }
    }

    None
}

impl TaskDeclaration {
    /// Parses one `Task_DeclareParameters` callback into declaration metadata.
    pub(crate) fn parse(call: &RecordedCall) -> Result<Self, MissionError> {
        if call.arguments.is_empty() || !(call.arguments.len() - 1).is_multiple_of(2) {
            return Err(MissionError::at(
                MissionErrorKind::InvalidDeclaration,
                &call.script,
                call.pc,
                "declaration must contain a type name and name/type pairs",
            ));
        }

        let type_name = value_string(
            &call.arguments[0],
            &call.script,
            call.pc,
            "Task_DeclareParameters.type",
        )?;
        let mut fields = Vec::with_capacity((call.arguments.len() - 1) / 2);

        for pair in call.arguments[1..].as_chunks::<2>().0 {
            let name = value_string(&pair[0], &call.script, call.pc, "declaration field name")?;
            let field_type =
                value_string(&pair[1], &call.script, call.pc, "declaration field type")?;

            fields.push(DeclaredField {
                name,
                type_name: field_type,
            });
        }

        let declaration = Self { type_name, fields };

        validate_declaration(&declaration, &call.script, call.pc)?;

        Ok(declaration)
    }
}

/// Validates a declaration against the generated schema for its task type.
fn validate_declaration(
    declaration: &TaskDeclaration,
    script: &str,
    pc: usize,
) -> Result<(), MissionError> {
    let Some(task_type) = declaration.task_type() else {
        return Ok(());
    };
    let Some(schema) = task_fields(task_type) else {
        return Ok(());
    };

    if declaration.fields.len() != schema.len() {
        return Err(schema_drift(
            script,
            pc,
            &declaration.type_name,
            format!(
                "expected {} declared fields, found {}",
                schema.len(),
                declaration.fields.len()
            ),
        ));
    }

    for (index, (declared, expected)) in declaration.fields.iter().zip(schema).enumerate() {
        let matches_type = declared.field_type() == Some(expected.field_type);

        if declared.name != expected.name || !matches_type {
            return Err(schema_drift(
                script,
                pc,
                &declaration.type_name,
                format!(
                    "field {index} expected ({}, {}), found ({}, {})",
                    expected.name,
                    expected.field_type.as_str(),
                    declared.name,
                    declared.type_name
                ),
            ));
        }
    }

    Ok(())
}

/// Builds one schema-drift error for a supported type.
fn schema_drift(
    script: &str,
    pc: usize,
    type_name: &str,
    detail: impl Into<String>,
) -> MissionError {
    MissionError::at(
        MissionErrorKind::SchemaDrift,
        script,
        pc,
        format!("{type_name}: {}", detail.into()),
    )
}
