//! Physics-object definition scripts and native `DefinePhysicsObjType` binding.

use igix_assets::DataRoot;
use igix_qvm::{BootstrapError, Value};

use crate::error::{GameplayError, GameplayErrorKind};
use crate::value::{DataValue, malformed};

use super::definition_runtime;
use super::reader::ArgumentReader;
use super::script::{
    DefinitionRuntime, ScriptCall, bind_runtime_value, list_script_files, run_definition_script,
};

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

/// One `DefinePhysicsObjType` definition loaded from `physicsobj/*.qvm`.
#[derive(Debug, Clone, PartialEq)]
pub struct PhysicsObjectDefinition {
    /// Engine task type token from argument zero, preserved as authored.
    pub task_type: DataValue,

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

    /// First trailing real tuning parameter before type-specific payload.
    pub penultimate_tuning: f32,

    /// Second trailing real tuning parameter before type-specific payload.
    pub final_tuning: f32,

    /// Type-specific trailing arguments preserved losslessly.
    pub payload: Vec<DataValue>,
}

/// Registers the native `DefinePhysicsObjType` callback.
pub(crate) fn register(runtime: &mut DefinitionRuntime) -> Result<(), BootstrapError> {
    bind_runtime_value(runtime, "DefinePhysicsObjType", handle_definition)
}

/// Handles one physics-object definition directly into definition state.
fn handle_definition(
    runtime: &mut DefinitionRuntime,
    call: &ScriptCall,
) -> Result<Value, GameplayError> {
    let definition = parse_definition(call)?;

    if runtime
        .state()
        .physics_objects
        .iter()
        .any(|existing| existing.model == definition.model)
    {
        return Err(GameplayError::at(
            GameplayErrorKind::DuplicateDefinition,
            &call.script,
            call.pc,
            format!(
                "physics object model '{}' is defined twice",
                definition.model
            ),
        ));
    }

    runtime.state_mut().physics_objects.push(definition);

    Ok(Value::Int { value: 1 })
}

/// Parses one `DefinePhysicsObjType` argument list.
fn parse_definition(call: &ScriptCall) -> Result<PhysicsObjectDefinition, GameplayError> {
    let Some(task_type) = call.values().first().cloned() else {
        return Err(malformed(
            &call.script,
            call.pc,
            "DefinePhysicsObjType missing task type argument",
        ));
    };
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
        return Err(malformed(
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
        return Err(malformed(
            &call.script,
            call.pc,
            "physics object bone limit exceeded",
        ));
    }

    Ok(bones)
}

/// Runs every physics-object definition script on one shared definition runtime.
pub(crate) fn load_physics_objects(
    runtime: &mut DefinitionRuntime,
    root: &DataRoot,
) -> Result<Vec<PhysicsObjectDefinition>, GameplayError> {
    for logical in list_script_files(root, "physicsobj")? {
        run_definition_script(runtime, root, &logical)?;
    }

    Ok(std::mem::take(&mut runtime.state_mut().physics_objects))
}

/// Loads every physics-object definition script under `physicsobj`.
pub fn load_physics_definitions(
    root: &DataRoot,
) -> Result<Vec<PhysicsObjectDefinition>, GameplayError> {
    let mut runtime = definition_runtime()?;

    load_physics_objects(&mut runtime, root)
}
