//! Retail first-person hand and equipped weapon view-model meshes.

use std::sync::Arc;

use igix_core::RenderPosition;

use crate::geometry::{AxisAlignedBounds, SceneDirection, SceneNormal};
use crate::model::BonePoseTransform;
use crate::model::{AnimationSet, ModelMesh, ModelSkin, ModelVertex, PosedSections};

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

/// Recovered HumanView event-slot bones driving dynamic weapon attachments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewModelWeaponPartRole {
    /// Gun-clip family synced through gun event slot four on skeleton bone 52.
    Clip,

    /// Gun-moving-part family synced through gun event slot five on skeleton bone 55.
    MovingPart,
}

impl ViewModelWeaponPartRole {
    /// Returns the HumanView skeleton bone index carrying this attachment.
    #[must_use]
    pub const fn bone_index(self) -> usize {
        match self {
            Self::Clip => 52,
            Self::MovingPart => 55,
        }
    }
}

/// One posed dynamic weapon attachment rendered independently from the weapon body.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewModelWeaponPart {
    /// Recovered attachment bone family.
    pub role: ViewModelWeaponPartRole,

    /// Child attachment mesh posed at its stand-clip bone for initial display.
    pub mesh: ModelMesh,
}

/// Runtime posed dynamic weapon attachment for one animation clip sample.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewModelWeaponPartPose {
    /// Recovered attachment bone family.
    pub role: ViewModelWeaponPartRole,

    /// Posed attachment mesh sections.
    pub sections: Vec<ViewModelSectionPose>,
}

/// Runtime posed hand, weapon and dynamic attachment sections for one clip sample.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ViewModelPose {
    /// Posed HumanView hand sections.
    pub hand: Vec<ViewModelSectionPose>,

    /// Posed attached weapon body sections.
    pub weapon: Vec<ViewModelSectionPose>,

    /// Posed dynamic weapon attachment sections in variant part order.
    pub parts: Vec<ViewModelWeaponPartPose>,
}

/// Raw child attachment mesh retained for per-frame skeleton-bone posing.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ViewModelWeaponPartSource {
    /// Recovered attachment bone family.
    pub(crate) role: ViewModelWeaponPartRole,

    /// Child attachment mesh in its own local space before bone attachment.
    pub(crate) mesh: ModelMesh,
}

/// Runtime animation inputs retained before converting to the public variant.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ViewModelAnimationSource {
    /// Raw skin bindings for the HumanView hand model.
    pub(crate) hand_skin: Arc<ModelSkin>,

    /// HumanView skeleton animation set.
    pub(crate) hand_set: Arc<AnimationSet>,

    /// Rigid weapon body mesh before attachment to the HumanView weapon bone.
    pub(crate) weapon_base: ModelMesh,

    /// Dynamic child attachments placed by recovered HumanView skeleton bones.
    pub(crate) weapon_parts: Vec<ViewModelWeaponPartSource>,

    /// Initial authored stand clip id.
    pub(crate) stand_clip: i32,
}

/// Runtime animation source retained for one first-person weapon variant.
#[derive(Debug, Clone, PartialEq)]
struct ViewModelAnimation {
    /// Raw skin bindings for the HumanView hand model.
    hand_skin: Arc<ModelSkin>,

    /// HumanView skeleton animation set.
    hand_set: Arc<AnimationSet>,

    /// Rigid weapon body mesh before attachment to the HumanView weapon bone.
    weapon_base: ModelMesh,

    /// Dynamic child attachments placed by recovered HumanView skeleton bones.
    weapon_parts: Vec<ViewModelWeaponPartSource>,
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

    /// Equipped weapon body mesh attached at the recovered HumanView weapon bone.
    #[builder(start_fn)]
    pub weapon: ModelMesh,

    /// Dynamic weapon attachments posed independently by skeleton bones.
    #[builder(skip = Vec::new())]
    pub parts: Vec<ViewModelWeaponPart>,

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
        parts: Vec<ViewModelWeaponPart>,
        source: ViewModelAnimationSource,
    ) -> Self {
        let mut variant = ViewModelVariant::new(weapon_id, hand, weapon).build();
        let stand_clip = source.stand_clip;

        variant.parts = parts;
        variant.animation = Some(ViewModelAnimation {
            hand_skin: source.hand_skin,
            hand_set: source.hand_set,
            weapon_base: source.weapon_base,
            weapon_parts: source.weapon_parts,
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

    /// Returns the attached weapon model's unattached base magic vertices.
    ///
    /// These `MVTX` points remain in the weapon model's own local space rather
    /// than the HumanView hand-bone space used for rendering.
    #[must_use]
    pub fn weapon_base_magic_vertices(&self) -> Option<&[RenderPosition]> {
        self.animation
            .as_ref()
            .map(|animation| animation.weapon_base.magic_vertices.as_slice())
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

    /// Collects authored clip event trigger ids in one interval.
    #[must_use]
    pub fn clip_event_triggers_between(
        &self,
        clip_id: i32,
        start_seconds: f32,
        end_seconds: f32,
    ) -> Vec<i32> {
        let Some(animation) = self.animation.as_ref() else {
            return Vec::new();
        };
        let Some(clip) = animation.hand_set.clip(clip_id) else {
            return Vec::new();
        };

        clip.events_between(start_seconds, end_seconds)
            .into_iter()
            .map(|event| event.trigger_id)
            .collect()
    }

    /// Samples the hand, weapon body and dynamic attachments for one loaded clip.
    ///
    /// Missing clip ids or variants without retained skin data fail closed
    /// with `None` so the caller keeps its last valid pose.
    #[must_use]
    pub fn pose(&self, clip_id: i32, time_seconds: f32) -> Option<ViewModelPose> {
        let animation = self.animation.as_ref()?;

        if clip_id < 0 || animation.hand_set.clip(clip_id).is_none() {
            return None;
        }

        let time = finite_time(time_seconds);
        let posed = animation
            .hand_skin
            .pose_sections_and_normals_with_root_motion(&animation.hand_set, clip_id, time);

        build_view_model_pose(animation, posed, |bone_index| {
            animation
                .hand_set
                .pose_bone_transform_with_root_motion(clip_id, time, bone_index)
        })
    }

    /// Samples a blended pose between an outgoing clip time and an incoming clip time.
    ///
    /// `from_weight` is the outgoing clip share matching the recovered bone blend
    /// tree (1 for the outgoing clip, 0 for the incoming clip).
    #[must_use]
    pub fn pose_blended(
        &self,
        from_clip_id: i32,
        from_time_seconds: f32,
        to_clip_id: i32,
        to_time_seconds: f32,
        from_weight: f32,
    ) -> Option<ViewModelPose> {
        let animation = self.animation.as_ref()?;

        if from_clip_id < 0
            || to_clip_id < 0
            || animation.hand_set.clip(from_clip_id).is_none()
            || animation.hand_set.clip(to_clip_id).is_none()
        {
            return None;
        }

        let from_time = finite_time(from_time_seconds);
        let to_time = finite_time(to_time_seconds);
        let weight = if from_weight.is_finite() {
            from_weight.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let posed = animation
            .hand_skin
            .pose_sections_and_normals_blended_with_root_motion(
                &animation.hand_set,
                from_clip_id,
                from_time,
                to_clip_id,
                to_time,
                weight,
            );

        build_view_model_pose(animation, posed, |bone_index| {
            animation
                .hand_set
                .pose_bone_transform_blended_with_root_motion(
                    from_clip_id,
                    from_time,
                    to_clip_id,
                    to_time,
                    weight,
                    bone_index,
                )
        })
    }
}

/// Builds a posed view model from skinned hand sections and skeleton bone lookup.
fn build_view_model_pose(
    animation: &ViewModelAnimation,
    posed: PosedSections,
    bone_transform: impl Fn(usize) -> Option<BonePoseTransform>,
) -> Option<ViewModelPose> {
    let bone = bone_transform(HUMAN_VIEW_WEAPON_BONE)?;
    let hand = posed
        .positions
        .into_iter()
        .zip(posed.normals)
        .map(|(positions, normals)| ViewModelSectionPose { positions, normals })
        .collect();
    let mut parts = Vec::with_capacity(animation.weapon_parts.len());

    for part in &animation.weapon_parts {
        let bone = bone_transform(part.role.bone_index())?;

        parts.push(ViewModelWeaponPartPose {
            role: part.role,
            sections: pose_rigid_sections(&part.mesh, bone),
        });
    }

    Some(ViewModelPose {
        hand,
        weapon: pose_rigid_sections(&animation.weapon_base, bone),
        parts,
    })
}

/// Clamps a clip time into a finite non-negative value.
fn finite_time(time_seconds: f32) -> f32 {
    if time_seconds.is_finite() {
        time_seconds
    } else {
        0.0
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
        let transform = crate::geometry::SceneTransform {
            translation: bone.position,
            rotation: bone.rotation,
        };

        for section in &mut self.sections {
            for vertex in &mut section.vertices {
                vertex.apply_rigid_transform(transform);
            }

            section.bounds = bounds_for_vertices(section.vertices.iter());
        }

        for point in &mut self.magic_vertices {
            *point = transform.transform_point(*point);
        }

        self.bounds =
            bounds_for_vertices(self.sections.iter().flat_map(|section| &section.vertices));
        self.bounding_radius = self
            .bounds
            .as_ref()
            .map_or(0.0, AxisAlignedBounds::bounding_radius);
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

/// Computes bounds for a vertex iterator in model-local engine metres.
fn bounds_for_vertices<'a>(
    vertices: impl Iterator<Item = &'a ModelVertex>,
) -> Option<AxisAlignedBounds> {
    let positions: Vec<RenderPosition> = vertices.map(|vertex| vertex.position).collect();

    AxisAlignedBounds::from_positions(&positions)
}
