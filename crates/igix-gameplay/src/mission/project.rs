//! Mission task declaration validation and typed gameplay projection.

use std::collections::HashMap;

use igix_mission::{MissionData, RawTask, TaskDeclaration, TaskHeader, TaskType};
use igix_qvm::Value;

use crate::error::{GameplayError, GameplayErrorKind};
use crate::value::DataValue;

use super::fields::field_width;
use super::types::{GameplayField, GameplayTaskFamily, GameplayTaskRecord, MissionGameplayData};

impl MissionGameplayData {
    /// Projects all mission task records into typed gameplay fields.
    pub fn project(data: &MissionData) -> Result<Self, GameplayError> {
        let declarations = declaration_index(&data.world_state.declarations)?;
        let mut tasks = Vec::with_capacity(data.world_state.raw_tasks.len());

        for (index, task) in data.world_state.raw_tasks.iter().enumerate() {
            tasks.push(project_task(index, task, &declarations)?);
        }

        Ok(Self { tasks })
    }
}

/// Indexes declarations by type and rejects conflicting duplicates.
fn declaration_index(
    declarations: &[TaskDeclaration],
) -> Result<HashMap<&str, &TaskDeclaration>, GameplayError> {
    let mut index = HashMap::new();

    for declaration in declarations {
        let name = declaration.type_name.as_str();

        if let Some(existing) = index.get(name)
            && *existing != declaration
        {
            return Err(GameplayError::without_offset(
                GameplayErrorKind::InvalidDeclaration,
                name,
                "conflicting declarations share one task type name",
            ));
        }

        index.insert(name, declaration);
    }

    Ok(index)
}

/// Projects one raw task using its matching declaration when available.
fn project_task(
    index: usize,
    task: &RawTask,
    declarations: &HashMap<&str, &TaskDeclaration>,
) -> Result<GameplayTaskRecord, GameplayError> {
    let type_name = type_name(task)?;
    let header = TaskHeader {
        raw_task_index: index,
        task_id: task.task_id,
        script_name: task.script_name.clone(),
    };
    let family =
        TaskType::from_name(&type_name).map_or(GameplayTaskFamily::Unknown, TaskType::family);

    if let Some(declaration) = declarations.get(type_name.as_str()) {
        let projected = project_declared_fields(task, declaration)?;

        return Ok(GameplayTaskRecord {
            header,
            type_name,
            script_name: task.script_name.clone(),
            family,
            fields: projected.fields,
            trailing: projected.trailing,
        });
    }

    Ok(GameplayTaskRecord {
        header,
        type_name,
        script_name: task.script_name.clone(),
        family,
        fields: Vec::new(),
        trailing: task.arguments[3..]
            .iter()
            .map(DataValue::from_qvm)
            .collect(),
    })
}

/// Reads the task type name from the raw task header argument.
fn type_name(task: &RawTask) -> Result<String, GameplayError> {
    if task.arguments.len() < 3 {
        return Err(GameplayError::at(
            GameplayErrorKind::MalformedCallback,
            &task.script,
            task.pc,
            "Task_New has fewer than three header arguments",
        ));
    }

    match &task.arguments[1] {
        Value::String { text } => Ok(text.clone()),
        other => Err(GameplayError::at(
            GameplayErrorKind::InvalidValue,
            &task.script,
            task.pc,
            format!("Task_New type name is not a string: {}", other.kind_name()),
        )),
    }
}

/// Projected declared fields and remaining unconsumed callback arguments.
struct ProjectedFields {
    /// Typed fields projected in declaration order.
    fields: Vec<super::types::GameplayField>,

    /// Trailing callback arguments left after all declared fields were read.
    trailing: Vec<DataValue>,
}

/// Projects declared fields from flattened trailing Task_New arguments.
fn project_declared_fields(
    task: &RawTask,
    declaration: &TaskDeclaration,
) -> Result<ProjectedFields, GameplayError> {
    let values = &task.arguments[3..];
    let mut cursor = 0_usize;
    let mut fields = Vec::with_capacity(declaration.fields.len());

    for field in &declaration.fields {
        let width = field_width(&field.type_name);
        let end = cursor + width;

        if end > values.len() {
            return Err(GameplayError::at(
                GameplayErrorKind::MalformedCallback,
                &task.script,
                task.pc,
                format!(
                    "{} fields end before declared field '{}'",
                    declaration.type_name, field.name
                ),
            ));
        }

        fields.push(GameplayField::project(
            &field.name,
            &field.type_name,
            &values[cursor..end],
            &task.script,
            task.pc,
        )?);
        cursor = end;
    }

    let trailing = values[cursor..].iter().map(DataValue::from_qvm).collect();

    Ok(ProjectedFields { fields, trailing })
}
