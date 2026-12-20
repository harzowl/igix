#![deny(unsafe_code)]

//! Mission bootstrap script loading, explicit task schemas and typed extraction.
//!
//! The crate runs the mission, object and terrain bootstrap scripts through
//! `igix-qvm`, retains every `Task_New` record losslessly, validates present
//! `Task_DeclareParameters` prefixes against explicit Rust schemas and projects
//! confirmed manifest, placement, terrain-table, sky and lighting fields into
//! typed records. Pending manifest fields stay raw and unused; unsupported
//! task types and trailing arguments stay lossless and non-fatal.

mod ai_graph;
mod builder;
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
mod task_tree;
mod terrain;
mod value;

pub use ai_graph::{
    AiGraphFileRecord, AiGraphLinkRecord, AiGraphNodeRecord, AiGraphPoint, AiGraphRecord,
    AiGraphRouteParams, AiGraphTaskRecord, AiNodeCriteria, AiRouteCell, load_ai_graphs,
    parse_ai_graph_file,
};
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
pub use schema::{DeclaredField, TaskDeclaration, declared_type_width};
pub use spline::{
    clamped_segment_samples, object_position_point, ordered_spline_waypoints, spline_segment_chord,
};
pub use static_objects::{
    CharacterRig, ExplodeObjectRecord, FenceRecord, MotionAxes, RotatingObjectMotion,
    SecurityCameraRecord, SplineObjRecord, SplineObjWaypointRecord, StaticModelKind,
    StaticModelMotion, StaticModelRecord, SwitchRecord, TerminalRecord, TrainRecord, TurretMotion,
    VehicleMotion, WireRecord,
};
pub use task_tree::TaskTree;
pub use terrain::{TerrainMaterial, TerrainMaterialLevel, TerrainTables, TerrainTileMap};
pub use value::{ColorRgb, ObjectPosition, OrientationAngles, TaskHeader};

#[cfg(test)]
mod tests;
