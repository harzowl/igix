//! Explicit Rust task schemas and declaration-prefix validation.

use igix_qvm::RecordedCall;

use crate::error::{MissionError, MissionErrorKind};
use crate::value::value_string;

/// One declared task field name and primitive type name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredField {
    /// Field display name as declared by the script.
    pub name: String,

    /// Primitive or composite type name as declared by the script.
    pub type_name: String,
}

/// One parsed `Task_DeclareParameters` metadata record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskDeclaration {
    /// Declared task type name.
    pub type_name: String,

    /// Ordered declared fields after the type name.
    pub fields: Vec<DeclaredField>,
}

/// Internally supported typed mission task categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TaskKind {
    /// `Building` placement.
    Building,

    /// `EditRigidObj` placement.
    EditRigidObj,

    /// `Door` placement.
    Door,

    /// `HumanPlayer` spawn.
    HumanPlayer,

    /// `FlatSky` sky configuration.
    FlatSky,

    /// `FlatSkyLayer` cloud layer.
    FlatSkyLayer,

    /// `TextureModifier` material mask.
    TextureModifier,

    /// `HeightMap` displacement grid.
    HeightMap,

    /// `DiscardTerrain` underground-access terrain hole.
    DiscardTerrain,

    /// `TerrainLightMap` tile.
    TerrainLightMap,

    /// `GlobalLight` record.
    GlobalLight,

    /// Directional-light task category.
    Dirlight,

    /// `GlobalLightKeyframe` record.
    GlobalLightKeyframe,

    /// `DirlightKeyframe` record.
    DirlightKeyframe,

    /// `LightmapInfo` record.
    LightmapInfo,
}

/// Static schema field description.
struct FieldSpec {
    /// Field display name expected in declarations.
    name: &'static str,

    /// Type name expected in declarations.
    type_name: &'static str,
}

/// Creates one static field specification entry.
const fn field(name: &'static str, type_name: &'static str) -> FieldSpec {
    FieldSpec { name, type_name }
}

/// Declared fields of the Building task schema.
const BUILDING_SCHEMA: &[FieldSpec] = &[
    field("Position", "ObjectPos"),
    field("Orientation", "Real32x9"),
    field("Model", "String16"),
];

/// Declared fields of the EditRigidObj task schema.
const EDIT_RIGID_SCHEMA: &[FieldSpec] = &[
    field("Position", "ObjectPos"),
    field("Orientation", "Real32x9"),
    field("Model", "String16"),
    field("Dirlight Angular Effect", "RGB"),
    field("Dirlight Ambient Effect", "RGB"),
];

/// Declared fields of the Door task schema.
const DOOR_SCHEMA: &[FieldSpec] = &[
    field("Position start", "ObjectPos"),
    field("Position stop X", "Real32"),
    field("Position stop Y", "Real32"),
    field("Position slider", "Real32"),
    field("Orientation", "Real32x9"),
    field("Model", "String16"),
    field("Max angle", "Real32"),
    field("Open time", "Real32"),
    field("Pickable", "bool8"),
    field("Pick lock time (s)", "Real32"),
    field("Locked expression", "VarString"),
    field("Open door expression", "VarString"),
    field("Close door expression", "VarString"),
    field("Open sound", "String16"),
    field("Close sound", "String16"),
    field("Move sound", "String16"),
];

/// Declared fields of the HumanPlayer task schema.
const HUMAN_PLAYER_SCHEMA: &[FieldSpec] = &[
    field("Position", "ObjectPos"),
    field("Gamma", "Angle"),
    field("Model", "String16"),
    field("Team", "Int32"),
];

/// Declared fields of the FlatSky task schema.
const FLAT_SKY_SCHEMA: &[FieldSpec] = &[
    field("Fog Amount", "Real32"),
    field("Z Pos", "Real32"),
    field("Distance", "Real32"),
    field("Fog Color", "RGB"),
    field("SkyDome Snap Colours", "bool8"),
    field("SkyDome Angle", "Degrees"),
    field("SkyDome Top Colour", "RGB"),
    field("SkyDome Middle Colour 1", "RGB"),
    field("SkyDome Middle Colour 2", "RGB"),
    field("SkyDome Bottom Colour 1", "RGB"),
    field("SkyDome Bottom Colour 2", "RGB"),
];

/// Declared fields of the FlatSkyLayer task schema.
const FLAT_SKY_LAYER_SCHEMA: &[FieldSpec] = &[
    field("Texture File Name", "String256"),
    field("Scale", "Real32"),
    field("X Speed", "Real32"),
    field("Y Speed", "Real32"),
    field("Alpha", "Real32"),
    field("Color", "RGB"),
];

/// Declared fields of the TextureModifier task schema.
const TEXTURE_MODIFIER_SCHEMA: &[FieldSpec] = &[
    field("Position", "ObjectPos"),
    field("Level", "Int32"),
    field("Material Index", "Int32"),
    field("Bitmap ID", "Int32"),
    field("Size", "Int32"),
    field("isEdit", "bool8"),
];

/// Declared fields of the HeightMap task schema.
const HEIGHT_MAP_SCHEMA: &[FieldSpec] = &[
    field("Position", "ObjectPos"),
    field("Level", "Int32"),
    field("Size", "Int32"),
    field("isEdit", "bool8"),
    field("Bitmap ID", "Int32"),
    field("NORMALSMOOTH", "Int32"),
    field("BLURSMOOTH", "Int32"),
];

/// Declared fields of the DiscardTerrain task schema.
const DISCARD_TERRAIN_SCHEMA: &[FieldSpec] =
    &[field("Position", "ObjectPos"), field("Level", "Int32")];

/// Declared fields of the TerrainLightMap task schema.
const TERRAIN_LIGHTMAP_SCHEMA: &[FieldSpec] = &[
    field("Position", "ObjectPos"),
    field("Level", "Int32"),
    field("Size", "Int32"),
    field("TextureIndex", "Int32"),
    field("GeneratedWhenCreated", "bool8"),
];

/// Declared fields of the GlobalLight task schema.
const GLOBAL_LIGHT_SCHEMA: &[FieldSpec] = &[
    field("Radiosity intensity", "Real32"),
    field("Texture filter ambient colour", "RGB"),
    field("Texture filter scale", "RGB"),
    field("Texture filter gamma", "Real32"),
];

/// Declared fields of the Dirlight task schema.
const DIR_LIGHT_SCHEMA: &[FieldSpec] = &[
    field("Affects terrain", "bool8"),
    field("Affects objects", "bool8"),
    field("Radiosity intensity", "Real32"),
];

/// Declared fields of the GlobalLightKeyframe task schema.
const GLOBAL_LIGHT_KEYFRAME_SCHEMA: &[FieldSpec] = &[
    field("Link All Sliders", "PushButton"),
    field("Ambient color terrain", "RGB"),
    field("Fog color terrain", "RGB"),
    field("Fog density terrain", "Real32"),
    field("Link setting terrain", "Int32"),
    field("Ambient color object category 1", "RGB"),
    field("Fog color object category 1", "RGB"),
    field("Fog density object category 1", "Real32"),
    field("Link setting object category 1", "Int32"),
    field("Ambient color object category 2", "RGB"),
    field("Fog color object category 2", "RGB"),
    field("Fog density object category 2", "Real32"),
    field("Link setting object category 2", "Int32"),
    field("Ambient color object category 3", "RGB"),
    field("Fog color object category 3", "RGB"),
    field("Fog density object category 3", "Real32"),
    field("Link setting object category 3", "Int32"),
    field("Ambient color object category 4", "RGB"),
    field("Fog color object category 4", "RGB"),
    field("Fog density object category 4", "Real32"),
    field("Link setting object category 4", "Int32"),
    field("Sky color", "RGB"),
    field("Water ambient", "RGB"),
    field("Water color", "RGB"),
    field("Time", "Real32"),
];

/// Declared fields of the DirlightKeyframe task schema.
const DIR_LIGHT_KEYFRAME_SCHEMA: &[FieldSpec] = &[
    field("Beta", "Angle"),
    field("Gamma", "Angle"),
    field("Front Color", "RGB"),
    field("Back Color", "RGB"),
    field("Time", "Real32"),
];

/// Declared fields of the LightmapInfo task schema.
const LIGHTMAP_INFO_SCHEMA: &[FieldSpec] = &[
    field("Texture scale", "Real32"),
    field("Passes", "Int32"),
    field("Hemicube resolution", "Int32"),
    field("Dirlight resolution", "Int32"),
    field("Gamma", "Real32"),
    field("Max radiosity per square meter", "Real32"),
    field("Indoors ambient light", "RGB"),
    field("Filename", "String16"),
];

/// Maps one script task type name to the internal typed task category.
pub(crate) fn task_kind(type_name: &str) -> Option<TaskKind> {
    match type_name {
        "Building" => Some(TaskKind::Building),
        "EditRigidObj" => Some(TaskKind::EditRigidObj),
        "Door" => Some(TaskKind::Door),
        "HumanPlayer" => Some(TaskKind::HumanPlayer),
        "FlatSky" => Some(TaskKind::FlatSky),
        "FlatSkyLayer" => Some(TaskKind::FlatSkyLayer),
        "TextureModifier" => Some(TaskKind::TextureModifier),
        "HeightMap" => Some(TaskKind::HeightMap),
        "DiscardTerrain" => Some(TaskKind::DiscardTerrain),
        "TerrainLightMap" => Some(TaskKind::TerrainLightMap),
        "GlobalLight" => Some(TaskKind::GlobalLight),
        "Dirlight" => Some(TaskKind::Dirlight),
        "GlobalLightKeyframe" => Some(TaskKind::GlobalLightKeyframe),
        "DirlightKeyframe" => Some(TaskKind::DirlightKeyframe),
        "LightmapInfo" => Some(TaskKind::LightmapInfo),
        _ => None,
    }
}

/// Returns explicit schema fields for one internal task category.
fn schema_for(kind: TaskKind) -> &'static [FieldSpec] {
    match kind {
        TaskKind::Building => BUILDING_SCHEMA,
        TaskKind::EditRigidObj => EDIT_RIGID_SCHEMA,
        TaskKind::Door => DOOR_SCHEMA,
        TaskKind::HumanPlayer => HUMAN_PLAYER_SCHEMA,
        TaskKind::FlatSky => FLAT_SKY_SCHEMA,
        TaskKind::FlatSkyLayer => FLAT_SKY_LAYER_SCHEMA,
        TaskKind::TextureModifier => TEXTURE_MODIFIER_SCHEMA,
        TaskKind::HeightMap => HEIGHT_MAP_SCHEMA,
        TaskKind::DiscardTerrain => DISCARD_TERRAIN_SCHEMA,
        TaskKind::TerrainLightMap => TERRAIN_LIGHTMAP_SCHEMA,
        TaskKind::GlobalLight => GLOBAL_LIGHT_SCHEMA,
        TaskKind::Dirlight => DIR_LIGHT_SCHEMA,
        TaskKind::GlobalLightKeyframe => GLOBAL_LIGHT_KEYFRAME_SCHEMA,
        TaskKind::DirlightKeyframe => DIR_LIGHT_KEYFRAME_SCHEMA,
        TaskKind::LightmapInfo => LIGHTMAP_INFO_SCHEMA,
    }
}

/// Returns how many flattened runtime values one declared type consumes.
#[must_use]
pub fn declared_type_width(type_name: &str) -> usize {
    match type_name {
        "ObjectPos" | "Real32x3" | "RGB" | "Real32x9" | "Real64x3" => 3,
        _ => 1,
    }
}

/// Parses one `Task_DeclareParameters` callback into declaration metadata.
pub(crate) fn parse_declaration(call: &RecordedCall) -> Result<TaskDeclaration, MissionError> {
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
        let field_type = value_string(&pair[1], &call.script, call.pc, "declaration field type")?;

        fields.push(DeclaredField {
            name,
            type_name: field_type,
        });
    }

    let declaration = TaskDeclaration { type_name, fields };

    validate_declaration(&declaration, &call.script, call.pc)?;

    Ok(declaration)
}

/// Validates a declaration against the schema when the type is supported.
fn validate_declaration(
    declaration: &TaskDeclaration,
    script: &str,
    pc: usize,
) -> Result<(), MissionError> {
    let Some(kind) = task_kind(&declaration.type_name) else {
        return Ok(());
    };
    let schema = schema_for(kind);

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

    for (index, (declared, expected)) in declaration.fields.iter().zip(schema.iter()).enumerate() {
        if declared.name != expected.name || declared.type_name != expected.type_name {
            return Err(schema_drift(
                script,
                pc,
                &declaration.type_name,
                format!(
                    "field {index} expected ({}, {}), found ({}, {})",
                    expected.name, expected.type_name, declared.name, declared.type_name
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

/// Returns flattened field count required by one supported task category.
pub(crate) fn schema_value_count(kind: TaskKind) -> usize {
    schema_for(kind)
        .iter()
        .map(|field| declared_type_width(field.type_name))
        .sum()
}
