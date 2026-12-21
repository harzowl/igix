#![deny(unsafe_code)]

//! Mission bootstrap script loading, explicit task schemas and typed extraction.
//!
//! The crate runs the mission, object and terrain bootstrap scripts through
//! `igix-qvm`, retains every `Task_New` record losslessly, validates present
//! `Task_DeclareParameters` prefixes against explicit Rust schemas and projects
//! confirmed manifest, placement, terrain-table, sky and lighting fields into
//! typed records. Pending manifest fields stay raw and unused; unsupported
//! task types and trailing arguments stay lossless and non-fatal.
//!
//! [`TaskType`] owns recognized task names, gameplay families and shared
//! placement metadata; [`FieldType`] and the derived task record declarations
//! own field types, schemas and extractor routes.

mod ai_graph;
mod builder;
mod effects;
mod environment;
mod error;
mod extractor;
mod gun;
mod lighting;
mod loader;
mod magic_objects;
mod patrol;
mod pickup;
mod placements;
mod schema;
mod script;
mod spline;
mod static_objects;
mod task_family;
mod task_placement;
mod task_tree;
mod task_type;
mod terrain;
mod value;

pub use ai_graph::{
    AiGraphFileRecord, AiGraphLinkRecord, AiGraphNearestNode, AiGraphNodeRecord, AiGraphPoint,
    AiGraphRecord, AiGraphRouteParams, AiGraphTaskRecord, AiNodeCriteria, AiRouteCell,
    load_ai_graphs, parse_ai_graph_file,
};
pub use effects::{MineFieldRecord, RainEffectRecord, SmokeRecord};
pub use environment::{
    FlatSky, FlatSkyLayer, HeightMapTask, TerrainDiscardTask, TerrainLightMapTask, TextureModifier,
};
pub use error::{MissionError, MissionErrorKind};
pub use extractor::{MissionData, MissionManifest, RawTask, ScriptTaskCatalog, extract_manifest};
pub use gun::{AddAmmoRecord, GunRecord, find_primary_gun};
pub use lighting::{
    DirlightKeyframeRecord, DirlightRecord, GlobalLightKeyframeRecord, GlobalLightRecord,
    LightCategoryState, LightmapInfoRecord,
};
pub use loader::{load_mission, load_task_script, parse_mission_manifest};
pub use magic_objects::{
    MagicObjectDefinition, load_magic_object_config, load_magic_object_script,
};
pub use patrol::{HumanAiRecord, PatrolPathCommandRecord, PatrolPathRecord};
pub use pickup::{AmmoPickupRecord, GunPickupRecord};
pub use placements::{Building, Door, EditRigidObj, HumanPlayerSpawn};
pub use schema::{
    DeclaredField, FieldType, TaskDeclaration, TaskFieldSpec, declared_type_width,
    task_field_names, task_fields,
};
pub use spline::{
    SplineChord, SplinePoint, SplineSegmentChord, clamped_segment_samples, object_position_point,
    ordered_spline_waypoints, spline_segment_chord,
};
pub use static_objects::{
    CharacterRig, ExplodeObjectRecord, FenceRecord, MotionAxes, RotatingObjectMotion,
    SecurityCameraRecord, SplineObjRecord, SplineObjWaypointRecord, StaticModelKind,
    StaticModelMotion, StaticModelRecord, SwitchRecord, TerminalRecord, TrainRecord, TurretMotion,
    VehicleMotion, WireRecord,
};
pub use task_family::TaskFamily;
pub use task_placement::TaskPlacement;
pub use task_tree::TaskTree;
pub use task_type::{TaskType, all_task_types};
pub use terrain::{TerrainMaterial, TerrainMaterialLevel, TerrainTables, TerrainTileMap};
pub use value::{ColorRgb, ObjectPosition, OrientationAngles, TaskHeader};

#[cfg(test)]
mod tests;
