//! Retail first-person hand and equipped weapon view-model meshes.

use std::sync::Arc;

use igix_core::RenderPosition;

use crate::geometry::{AxisAlignedBounds, SceneDirection, SceneNormal};
use crate::model::BonePoseTransform;
use crate::model::{AnimationSet, ModelMesh, ModelSkin, ModelVertex};

/// Recovered primary weapon attachment bone in the HumanView bone array.
const HUMAN_VIEW_WEAPON_BONE: usize = 3;

/// One posed view-model mesh section in model-local engine space.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ViewModelSectionPose {
    /// Posed section vertex positions.
    pub positions: Vec<RenderPosition>,

    /// Posed section vertex normals.
    pub normals: Vec<SceneNormal>,
}

/// Runtime posed hand and weapon sections for one animation clip sample.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ViewModelPose {
    /// Posed HumanView hand sections.
    pub hand: Vec<ViewModelSectionPose>,

    /// Posed attached weapon sections.
    pub weapon: Vec<ViewModelSectionPose>,
}

/// Runtime animation source retained for one first-person weapon variant.
#[derive(Debug, Clone, PartialEq)]
struct ViewModelAnimation {
    /// Raw skin bindings for the HumanView hand model.
    hand_skin: Arc<ModelSkin>,

    /// HumanView skeleton animation set.
    hand_set: Arc<AnimationSet>,

    /// Rigid weapon mesh before attachment to the HumanView weapon bone.
    weapon_base: ModelMesh,
}

/// One selectable first-person hand and weapon model variant.
#[derive(Debug, Clone, PartialEq, bon::Builder)]
#[builder(start_fn = new)]
pub struct ViewModelVariant {
    /// Authored weapon id selecting this variant.
    #[builder(start_fn)]
    pub weapon_id: i32,

    /// `005_01_1` HumanView arm/hand mesh posed with this weapon's stand clip.
    #[builder(start_fn)]
    pub hand: ModelMesh,

    /// Equipped weapon mesh attached at the recovered HumanView weapon bone.
    #[builder(start_fn)]
    pub weapon: ModelMesh,

    /// Runtime clip sampling source when the loaded models retained skin data.
    #[builder(skip = None)]
    animation: Option<ViewModelAnimation>,

    /// Initial authored stand clip used to pose the static meshes.
    #[builder(skip = -1)]
    stand_clip: i32,
}

impl ViewModelVariant {
    /// Builds one runtime-animated variant retaining the loaded HumanView skin.
    pub(crate) fn with_animation(
        weapon_id: i32,
        hand: ModelMesh,
        weapon: ModelMesh,
        hand_skin: Arc<ModelSkin>,
        hand_set: Arc<AnimationSet>,
        weapon_base: ModelMesh,
        stand_clip: i32,
    ) -> Self {
        let mut variant = ViewModelVariant::new(weapon_id, hand, weapon).build();

        variant.animation = Some(ViewModelAnimation {
            hand_skin,
            hand_set,
            weapon_base,
        });
        variant.stand_clip = stand_clip;

        variant
    }

    /// Returns the initial authored stand clip id, or `-1` when unavailable.
    #[must_use]
    pub fn stand_clip(&self) -> i32 {
        self.stand_clip
    }

    /// Returns all loaded clip ids available to this first-person skeleton.
    #[must_use]
    pub fn loaded_clip_ids(&self) -> Vec<i32> {
        let Some(animation) = self.animation.as_ref() else {
            return Vec::new();
        };
        let mut ids: Vec<i32> = animation.hand_set.clips.keys().copied().collect();

        ids.sort_unstable();

        ids
    }

    /// Returns whether this variant can sample the requested authored clip.
    #[must_use]
    pub fn has_clip(&self, clip_id: i32) -> bool {
        self.animation
            .as_ref()
            .is_some_and(|animation| clip_id >= 0 && animation.hand_set.clip(clip_id).is_some())
    }

    /// Returns one clip duration in seconds when the clip is loaded.
    #[must_use]
    pub fn clip_duration(&self, clip_id: i32) -> Option<f32> {
        self.animation
            .as_ref()
            .and_then(|animation| animation.hand_set.clip(clip_id))
            .map(|clip| clip.duration)
    }

    /// Returns whether one loaded clip is cyclic.
    #[must_use]
    pub fn clip_cyclic(&self, clip_id: i32) -> bool {
        self.animation
            .as_ref()
            .and_then(|animation| animation.hand_set.clip(clip_id))
            .is_some_and(|clip| clip.cyclic)
    }

    /// Samples the hand and attached weapon for one loaded clip at a time.
    ///
    /// Missing clip ids or variants without retained skin data fail closed
    /// with `None` so the caller keeps its last valid pose.
    #[must_use]
    pub fn pose(&self, clip_id: i32, time_seconds: f32) -> Option<ViewModelPose> {
        let animation = self.animation.as_ref()?;
        let clip = (clip_id >= 0)
            .then(|| animation.hand_set.clip(clip_id))
            .flatten()?;
        let time = if time_seconds.is_finite() {
            time_seconds
        } else {
            0.0
        };
        let _clip = clip;
        let posed = animation
            .hand_skin
            .pose_sections_and_normals_with_root_motion(&animation.hand_set, clip_id, time);
        let bone = animation.hand_set.pose_bone_transform_with_root_motion(
            clip_id,
            time,
            HUMAN_VIEW_WEAPON_BONE,
        )?;
        let hand = posed
            .positions
            .into_iter()
            .zip(posed.normals)
            .map(|(positions, normals)| ViewModelSectionPose { positions, normals })
            .collect();

        Some(ViewModelPose {
            hand,
            weapon: pose_rigid_sections(&animation.weapon_base, bone),
        })
    }
}

/// Camera-relative first-person hand and weapon variants decoded from retail models.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ViewModelScene {
    /// Loaded weapon variants in authored cycle order.
    pub variants: Vec<ViewModelVariant>,
}

impl ViewModelScene {
    /// Reports whether any first-person hand and weapon variant was loaded.
    #[must_use]
    pub fn is_loaded(&self) -> bool {
        !self.variants.is_empty()
    }

    /// Returns the first loaded variant weapon id used before gameplay sync.
    #[must_use]
    pub fn initial_weapon_id(&self) -> Option<i32> {
        self.variants.first().map(|variant| variant.weapon_id)
    }

    /// Finds the loaded variant matching one authored weapon id.
    #[must_use]
    pub fn variant(&self, weapon_id: i32) -> Option<&ViewModelVariant> {
        self.variants
            .iter()
            .find(|variant| variant.weapon_id == weapon_id)
    }
}

impl ModelMesh {
    /// Transforms every vertex and normal of a rigid mesh into one bone's frame.
    ///
    /// Retail attaches the weapon model at HumanView skeleton-5 bone 3, using the
    /// bone's posed translation and rotation as the rigid model transform.
    pub(crate) fn attach_to_bone(&mut self, bone: BonePoseTransform) {
        for section in &mut self.sections {
            for vertex in &mut section.vertices {
                transform_vertex(vertex, bone);
            }

            section.bounds = bounds_for_vertices(section.vertices.iter());
        }

        for point in &mut self.magic_vertices {
            *point = transform_point(*point, bone);
        }

        self.bounds =
            bounds_for_vertices(self.sections.iter().flat_map(|section| &section.vertices));
        self.bounding_radius = self.bounds.map_or(0.0, radius_for_bounds);
    }
}

/// Poses every rigid weapon section through one HumanView bone transform.
fn pose_rigid_sections(mesh: &ModelMesh, bone: BonePoseTransform) -> Vec<ViewModelSectionPose> {
    mesh.sections
        .iter()
        .map(|section| {
            let positions = section
                .vertices
                .iter()
                .map(|vertex| transform_point(vertex.position, bone))
                .collect();
            let normals = section
                .vertices
                .iter()
                .map(|vertex| {
                    let normal = bone.rotation.rotate_direction(SceneDirection {
                        x: vertex.normal.x,
                        y: vertex.normal.y,
                        z: vertex.normal.z,
                    });

                    SceneNormal {
                        x: normal.x,
                        y: normal.y,
                        z: normal.z,
                    }
                })
                .collect();

            ViewModelSectionPose { positions, normals }
        })
        .collect()
}

/// Applies one bone rotation and translation to a point.
fn transform_point(point: RenderPosition, bone: BonePoseTransform) -> RenderPosition {
    let rotated = bone.rotation.rotate_position(point);

    RenderPosition {
        x: rotated.x + bone.position.x,
        y: rotated.y + bone.position.y,
        z: rotated.z + bone.position.z,
    }
}

/// Applies one bone rotation and translation to a vertex position and normal.
fn transform_vertex(vertex: &mut ModelVertex, bone: BonePoseTransform) {
    let normal = bone.rotation.rotate_direction(SceneDirection {
        x: vertex.normal.x,
        y: vertex.normal.y,
        z: vertex.normal.z,
    });

    vertex.position = transform_point(vertex.position, bone);
    vertex.normal = SceneNormal {
        x: normal.x,
        y: normal.y,
        z: normal.z,
    };
}

/// Computes bounds for a vertex iterator in model-local engine metres.
fn bounds_for_vertices<'a>(
    vertices: impl Iterator<Item = &'a ModelVertex>,
) -> Option<AxisAlignedBounds> {
    let positions: Vec<RenderPosition> = vertices.map(|vertex| vertex.position).collect();

    AxisAlignedBounds::from_positions(&positions)
}

/// Computes a bounding radius covering all eight bounds corners.
fn radius_for_bounds(bounds: AxisAlignedBounds) -> f32 {
    let corners = [
        bounds.min,
        bounds.max,
        RenderPosition {
            x: bounds.min.x,
            y: bounds.max.y,
            z: bounds.min.z,
        },
        RenderPosition {
            x: bounds.max.x,
            y: bounds.min.y,
            z: bounds.max.z,
        },
        RenderPosition {
            x: bounds.min.x,
            y: bounds.min.y,
            z: bounds.max.z,
        },
        RenderPosition {
            x: bounds.max.x,
            y: bounds.max.y,
            z: bounds.min.z,
        },
        RenderPosition {
            x: bounds.min.x,
            y: bounds.max.y,
            z: bounds.max.z,
        },
        RenderPosition {
            x: bounds.max.x,
            y: bounds.min.y,
            z: bounds.min.z,
        },
    ];

    corners
        .into_iter()
        .map(|point| (point.x * point.x + point.y * point.y + point.z * point.z).sqrt())
        .fold(0.0_f32, f32::max)
}
