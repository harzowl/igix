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

pub mod ai_graph;
pub(crate) mod builder;
pub(crate) mod effects;
pub mod environment;
pub(crate) mod error;
pub mod extractor;
pub(crate) mod gun;
pub mod lighting;
pub(crate) mod loader;
pub mod lod;
pub(crate) mod magic_objects;
pub(crate) mod patrol;
pub(crate) mod pickup;
pub mod placements;
pub(crate) mod schema;
pub(crate) mod script;
pub(crate) mod spline;
pub mod static_objects;
pub(crate) mod task_family;
pub(crate) mod task_placement;
pub(crate) mod task_tree;
pub(crate) mod task_type;
pub(crate) mod terrain;
pub(crate) mod value;

pub use ai_graph::{
    AiGraphFileRecord, AiGraphLinkRecord, AiGraphNearestNode, AiGraphNodeRecord, AiGraphPoint,
    AiGraphRecord, AiGraphRouteParams, AiGraphTaskRecord, AiNodeCriteria, AiRouteCell,
    load_ai_graphs,
};
pub use effects::{MineFieldRecord, RainEffectRecord, SmokeRecord};
pub use environment::{
    FlatSky, FlatSkyLayer, HeightMapTask, TerrainDiscardTask, TerrainLightMapTask, TextureModifier,
};
pub use error::{MissionError, MissionErrorKind};
pub use extractor::{MissionData, MissionManifest, RawTask, ScriptTaskCatalog};
pub use gun::{AddAmmoRecord, GunRecord};
pub use lighting::{
    DirlightKeyframeRecord, DirlightRecord, GlobalLightKeyframeRecord, GlobalLightRecord,
    LightCategoryState, LightmapInfoRecord, MipMapControlRecord,
};
pub use lod::{LodSettingsRecord, ModelLodSettingsRecord};

pub use magic_objects::{MagicObjectDefinition, MagicObjectParameters, RudderChannel};
pub use patrol::{HumanAiRecord, PatrolPathCommandRecord, PatrolPathRecord};
pub use pickup::{AmmoPickupRecord, GunPickupRecord};
pub use placements::{Building, Door, EditRigidObj, HumanPlayerSpawn};
pub use schema::{
    DeclaredField, FieldType, TaskDeclaration, TaskFieldSpec, declared_type_width,
    task_field_names, task_fields,
};
pub use spline::{
    SplineChord, SplinePoint, SplineSegmentChord, clamped_segment_samples, ordered_spline_waypoints,
};
pub use static_objects::{
    CharacterRig, ExplodeObjectRecord, FenceRecord, MotionAxes, RotatingObjectMotion,
    SecurityCameraRecord, SplineObjRecord, SplineObjWaypointRecord, StaticModelKind,
    StaticModelMotion, StaticModelRecord, SwitchRecord, TbaActivation, TerminalRecord,
    TrainParameters, TrainRecord, TurretMotion, VehicleMotion, VehicleOptions, WireRecord,
};
pub use task_family::TaskFamily;
pub use task_placement::TaskPlacement;
pub use task_tree::TaskTree;
pub use task_type::{TaskType, all_task_types};
pub use terrain::{TerrainMaterial, TerrainMaterialLevel, TerrainTables, TerrainTileMap};
pub use value::{ColorRgb, ObjectPosition, OrientationAngles, TaskHeader};

#[cfg(test)]
pub(crate) mod tests;
