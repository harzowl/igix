//! MEF model meshes, MTP model mappings and render-local static placements.

mod attachments;
mod breakable;
mod catalog;
mod collision;
mod grounding;
mod load;
mod mesh;
mod placement;
mod presentation;
mod section;
pub(crate) mod skin;
mod viewmodel;
mod weapons;
pub(crate) use skin::{
    AnimationClip, AnimationSet, BonePoseTransform, ModelSkin, PosedSections, RawVector,
};

#[cfg(test)]
pub(crate) use skin::{AnimationEvent, RootKey};

use igix_core::{RawPosition, RenderPosition};

use crate::geometry::{
    AxisAlignedBounds, SceneDirection, SceneNormal, SceneRotation, SceneTransform,
};
use crate::material::MaterialDrawState;
use crate::texture::{Rgba8, TextureCoordinate};

pub(crate) use catalog::MtpCatalog;
pub(crate) use grounding::ground_character_placements;
pub(crate) use load::{AttachmentPlacementKey, ModelLoad, ModelTables};
pub(crate) use viewmodel::load_view_model;
pub(crate) use weapons::weapon_bone;

/// Resolves a model while tolerating absent mappings or archive entries.
pub(crate) fn resolve_optional_model(
    tables: &mut ModelTables,
    model_name: &str,
    catalog: &MtpCatalog,
    store: &igix_assets::ResourceStore,
) -> Result<Option<usize>, crate::error::WorldError> {
    match tables.resolve_model_index(model_name, catalog, store) {
        Ok(index) => Ok(Some(index)),
        Err(error)
            if matches!(
                error.kind(),
                crate::error::WorldErrorKind::Asset
                    | crate::error::WorldErrorKind::MissingModelMapping
            ) =>
        {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

/// Placement category naming the mission task family that spawned a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlacementKind {
    /// Static `Building` task.
    Building,

    /// Static `EditRigidObj` task.
    RigidObject,

    /// Static `Door` task placed at its start position.
    Door,

    /// Static `Fence` task.
    Fence,

    /// Static `Switch` task initial state.
    Switch,

    /// Static `Terminal` task model.
    Terminal,

    /// Static `ExplodeObject` task intact model.
    ExplodeObject,

    /// Static `SCamera` holder or camera model.
    SecurityCamera,

    /// Generated linear `Wire` model.
    Wire,

    /// Generated static `SplineObj` segment model.
    SplineSegment,

    /// Static MEF `ATTA` attachment sub-model.
    Attachment,

    /// Weapon model carried in an enemy character's hand.
    EnemyWeapon,

    /// Static `Generator` task model.
    Generator,

    /// Static `AlarmControl` task model.
    AlarmControl,

    /// Static `AlarmLight` task model.
    AlarmLight,

    /// Static `Cabinet` task model.
    Cabinet,

    /// Static `Elevator` task model.
    Elevator,

    /// Static `GenericPickup` task model.
    GenericPickup,

    /// Static `GunPickup` task model derived from its weapon definition.
    GunPickup,

    /// Static `AmmoPickup` task model derived from its ammo definition.
    AmmoPickup,

    /// Static `GenericTBA` task model.
    GenericTba,

    /// Static `PlaceExplosiveTBA` task model.
    PlaceExplosiveTba,

    /// Static `Radio` task model.
    Radio,

    /// Static `RotatingObject` task model.
    RotatingObject,

    /// Static `SCameraControl` task model.
    CameraControl,

    /// Static `Siren` task model.
    Siren,

    /// Static `StationaryGun` task holder model.
    StationaryGun,

    /// Static `AIStationaryGunHolder` task holder model.
    AiStationaryGunHolder,

    /// Static `HumanSoldier` task model.
    HumanSoldier,

    /// Static `HumanSoldierFemale` task model.
    HumanSoldierFemale,

    /// Static `HumanSoldierRPG` task model.
    HumanSoldierRpg,

    /// Static `Car` task model.
    Car,

    /// Static `Heli` task model.
    Heli,

    /// Static `Plane` task model.
    Plane,

    /// Static `Train` task model placed along its railroad spline.
    Train,
}

impl PlacementKind {
    /// Reports whether a missing MTP model mapping leaves the placement unrendered.
    ///
    /// Primary buildings, rigid objects, doors and earlier static families keep
    /// failing closed on missing mappings; dynamic and character families skip
    /// unresolved script references because some levels name models their
    /// package does not ship.
    pub(crate) fn allows_absent_mapping(self) -> bool {
        matches!(
            self,
            Self::AiStationaryGunHolder
                | Self::HumanSoldier
                | Self::HumanSoldierFemale
                | Self::HumanSoldierRpg
                | Self::EnemyWeapon
                | Self::GunPickup
                | Self::AmmoPickup
                | Self::Car
                | Self::Heli
                | Self::Plane
                | Self::Train
        )
    }

    /// Reports whether the placement is a skinned humanoid character.
    pub(crate) fn is_character(self) -> bool {
        matches!(
            self,
            Self::HumanSoldier | Self::HumanSoldierFemale | Self::HumanSoldierRpg
        )
    }

    /// Reports whether the placement is a skinned human anchored at its feet.
    pub(crate) fn anchors_at_feet(self) -> bool {
        matches!(
            self,
            Self::HumanSoldier | Self::HumanSoldierFemale | Self::HumanSoldierRpg
        )
    }
}

/// Selectable model variants grouped for one presentation object task.
#[derive(Debug, Clone, PartialEq)]
pub struct PresentationObjectPlacement {
    /// Raw task index owning the object.
    pub raw_task_index: usize,

    /// Model instance index within the owning raw task.
    pub model_instance_index: usize,

    /// Authored attachment record path from the root model.
    pub attachment_path: Vec<usize>,

    /// Initial placement followed by alternate model variants.
    pub variants: Vec<ModelPlacement>,
}

/// One decoded MEF attachment transform in model-local engine coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelAttachment {
    /// Attachment part name matched against magic-object definitions.
    pub name: String,

    /// Model-local translation in engine metres.
    pub translation: RenderPosition,

    /// Model-local rotation in engine space.
    pub rotation: SceneRotation,
}

/// One model vertex converted into model-local engine metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelVertex {
    /// Model-local position in engine metres.
    pub position: RenderPosition,

    /// Normalized model-local engine normal.
    pub normal: SceneNormal,

    /// Primary texture coordinate set.
    pub uv: TextureCoordinate,

    /// Secondary format-3 texture coordinate set when present.
    pub secondary_uv: Option<TextureCoordinate>,

    /// White display-space vertex colour before legacy lighting.
    pub colour: igix_formats_loop::Rgba8,
}

/// One per-material REND section mesh shared across model placements.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelMeshSection {
    /// Material slot index, or `None` for the `0xffff` untextured sentinel.
    pub texture_slot: Option<u16>,

    /// Texture stem resolved through the model's MTP material list.
    pub texture_name: Option<String>,

    /// Index into the scene model texture table when textured.
    pub texture_index: Option<usize>,

    /// Section-local vertices in model-local engine metres.
    pub vertices: Vec<ModelVertex>,

    /// Triangle indices relative to this section's vertex vector.
    pub indices: Vec<u32>,

    /// Section-local bounds, or `None` for an empty section.
    pub bounds: Option<AxisAlignedBounds>,

    /// Format-3 lightmap page selector from the REND header.
    pub lightmap_page: Option<u16>,

    /// Original REND section header bytes preserved for opaque state words.
    pub raw_header: Vec<u8>,

    /// Baseline legacy draw state for this material section.
    pub draw_state: MaterialDrawState,
}

/// One decoded collision material record from a model's `CMAT` chunk.
pub use igix_formats_mef::MefCollisionMaterial as ModelCollisionMaterial;

/// One model-local collision triangle indexing a collision part vertex list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelCollisionTriangle {
    /// First collision vertex index.
    pub first: u32,

    /// Second collision vertex index.
    pub second: u32,

    /// Third collision vertex index.
    pub third: u32,

    /// Material index into the owning part's material list.
    pub material: u16,
}

/// One decoded model collision part in model-local engine metres.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelCollisionPart {
    /// Recovered collision mesh level this part belongs to.
    pub layer: igix_formats_mef::MefCollisionLayer,

    /// Collision vertices converted to model-local engine metres.
    pub vertices: Vec<RenderPosition>,

    /// Collision triangles indexing `vertices`.
    pub triangles: Vec<ModelCollisionTriangle>,

    /// Collision material records indexed by triangle material words.
    pub materials: Vec<ModelCollisionMaterial>,
}

impl ModelVertex {
    /// Applies one rigid transform to a vertex position and normal.
    pub(crate) fn apply_rigid_transform(&mut self, transform: SceneTransform) {
        let normal = transform.rotation.rotate_direction(SceneDirection {
            x: self.normal.x,
            y: self.normal.y,
            z: self.normal.z,
        });

        self.position = transform.transform_point(self.position);
        self.normal = SceneNormal {
            x: normal.x,
            y: normal.y,
            z: normal.z,
        };
    }
}

/// One decoded shared model mesh with its material sections.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelMesh {
    /// Model stem matching the placement task string.
    pub model_name: String,

    /// Per-material sections in REND chain order.
    pub sections: Vec<ModelMeshSection>,

    /// Bounds covering all model-local vertices.
    pub bounds: Option<AxisAlignedBounds>,

    /// Maximum distance from the model origin to any vertex.
    pub bounding_radius: f32,

    /// Static `ATTA` attachment sub-models in record order.
    pub attachments: Vec<ModelAttachment>,

    /// Decoded `MVTX` magic anchor points in model-local engine metres.
    ///
    /// Index order follows the stored sixteen-byte records; each record's
    /// fourth word is a bone selector not retained here. Models without an
    /// `MVTX` chunk or with a trailing partial record yield fewer points.
    pub magic_vertices: Vec<RenderPosition>,

    /// Decoded collision parts from optional `CMSH` collision chunks.
    pub collision_parts: Vec<ModelCollisionPart>,
}

impl ModelMesh {
    /// Creates an empty model shell with no sections or auxiliary records.
    #[must_use]
    pub(crate) fn empty(model_name: String) -> Self {
        Self {
            model_name,
            sections: Vec::new(),
            bounds: None,
            bounding_radius: 0.0,
            attachments: Vec::new(),
            magic_vertices: Vec::new(),
            collision_parts: Vec::new(),
        }
    }

    /// Reports whether solid collision triangles reference one material id.
    #[must_use]
    pub fn uses_collision_material(&self, material_id: i16) -> bool {
        self.collision_parts.iter().any(|part| {
            part.triangles.iter().any(|triangle| {
                part.materials
                    .get(usize::from(triangle.material))
                    .is_some_and(|material| {
                        material.portal == 0xffff && material.material_id == material_id
                    })
            })
        })
    }
}

/// Object lightmap page textures bound to one placement's LOD-0 model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelLightmapBinding {
    /// Logical `.olm` object stem such as `obj00000`.
    pub logical_name: String,

    /// Ref index within the logical lightmap set.
    pub ref_index: u32,

    /// Indices into `WorldScene::object_lightmap_textures`, one per `.olm` page.
    pub page_texture_indices: Vec<usize>,
}

/// One static model placement in render-local space.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelPlacement {
    /// Mission task family that produced this placement.
    pub kind: PlacementKind,

    /// Model stem copied from the placement task.
    pub model_name: String,

    /// Index into the scene model mesh table.
    pub mesh_index: usize,

    /// Typed task's stable raw task index.
    pub raw_task_index: usize,

    /// Model instance index within the owning raw task.
    pub model_instance_index: usize,

    /// Model-local bounding radius preserved as scene metadata.
    pub local_radius: f32,

    /// Baked object lightmap binding for LOD 0 when one was resolved.
    pub lightmap: Option<ModelLightmapBinding>,

    /// Baked terrain-lightmap vertex colours for placements without `.olm` pages.
    ///
    /// One display-space colour per vertex, flattened across model sections in
    /// section and vertex order.
    pub baked_vertex_colours: Option<Vec<Rgba8>>,

    /// Index chain through `ATTA` records from the owning task model.
    pub attachment_path: Vec<usize>,

    /// Render-local translation and rotation applied to the shared model mesh.
    pub transform: SceneTransform,

    /// Source raw placement position before origin rebasing.
    pub source_position: RawPosition,

    /// Render-local axis-aligned bounds used for culling and fog inputs.
    pub render_bounds: AxisAlignedBounds,
}

/// Empty baked-lighting fields for newly generated model placements.
pub(crate) struct UnbakedPlacementLighting {
    /// Object lightmap binding when a placement resolves one.
    pub(crate) lightmap: Option<ModelLightmapBinding>,

    /// Per-vertex terrain-baked colours when no object lightmap applies.
    pub(crate) baked_vertex_colours: Option<Vec<Rgba8>>,
}

impl UnbakedPlacementLighting {
    /// Returns empty baked-lighting fields for newly generated model placements.
    pub(crate) fn empty() -> Self {
        Self {
            lightmap: None,
            baked_vertex_colours: None,
        }
    }
}
