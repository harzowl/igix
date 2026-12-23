//! Loaded `TASKTYPE_EXPLODEMAGICOBJ` blast accumulation and destruction state.

use igix_core::RenderPosition;
use igix_mission::MagicObjectParameters;

/// Immutable loaded configuration for one exploding magic attachment.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ExplodeMagicObjectDescriptor {
    /// Dynamic placement index owning the attachment model.
    pub(super) placement_index: usize,

    /// Raw mission task index owning the attachment.
    pub(super) raw_task_index: usize,

    /// Model instance index within the owning raw task.
    pub(super) model_instance_index: usize,

    /// Authored attachment record path from the root model.
    pub(super) attachment_path: Vec<usize>,

    /// Intact attachment model stem.
    pub(super) intact_model: String,

    /// Render-local attachment position in metres.
    pub(super) position: RenderPosition,

    /// Model bounding radius in metres.
    pub(super) radius: f32,

    /// Authored destruction model, sound and blast configuration.
    pub(super) config: ExplodeMagicObjectConfig,
}

/// Loaded fields from one `TASKTYPE_EXPLODEMAGICOBJ` magic-object definition.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ExplodeMagicObjectConfig {
    /// Model stem selected when the object explodes.
    pub(crate) destroyed_model: String,

    /// Authored destruction sound name.
    pub(super) sound_name: String,

    /// Blast accumulation threshold required for destruction.
    pub(super) threshold: f32,

    /// Horizontal explosion scale field.
    pub(super) field14: f32,

    /// Vertical explosion scale field.
    pub(super) field18: f32,

    /// Authored owner-reference scalar passed to the effect task.
    pub(super) field1c: f32,

    /// Authored auxiliary scalar not read by the recovered destruction handler.
    pub(super) field20: f32,

    /// Authored fragment burst count.
    pub(super) field24: i32,

    /// Authored fireball burst count.
    pub(super) field28: i32,
}

impl ExplodeMagicObjectConfig {
    /// Converts validated magic-object parameters when they carry explode behavior.
    pub(crate) fn from_magic(behavior: &MagicObjectParameters) -> Option<Self> {
        let MagicObjectParameters::ExplodeMagicObj {
            destroyed_model,
            sound_name,
            field10,
            field28,
            field24,
            field20,
            field18,
            field1c,
            field14,
        } = behavior
        else {
            return None;
        };
        let valid = !destroyed_model.trim().is_empty()
            && !sound_name.trim().is_empty()
            && field10.is_finite()
            && *field10 >= 0.0
            && field14.is_finite()
            && *field14 > 0.0
            && field18.is_finite()
            && *field18 > 0.0
            && field1c.is_finite()
            && field20.is_finite()
            && *field24 >= 0
            && *field28 >= 0;

        valid.then(|| Self {
            destroyed_model: destroyed_model.trim().to_owned(),
            sound_name: sound_name.trim().to_owned(),
            threshold: *field10,
            field14: *field14,
            field18: *field18,
            field1c: *field1c,
            field20: *field20,
            field24: *field24,
            field28: *field28,
        })
    }
}

/// Live blast accumulator and destruction state for one magic object.
#[derive(Debug, Clone, PartialEq)]
pub struct ExplodeMagicObjectState {
    /// Dynamic placement index owning the attachment model.
    pub placement_index: usize,

    /// Raw mission task index owning the attachment.
    pub raw_task_index: usize,

    /// Model instance index within the owning raw task.
    pub model_instance_index: usize,

    /// Authored attachment record path from the root model.
    pub attachment_path: Vec<usize>,

    /// Render-local attachment position in metres.
    pub position: RenderPosition,

    /// Accumulated blast contribution.
    pub accumulated_blast: f32,

    /// Authored blast threshold.
    pub threshold: f32,

    /// Whether destruction presentation has triggered.
    pub destroyed: bool,

    /// Intact attachment model stem selected before destruction.
    pub intact_model: String,

    /// Destroyed model stem selected at the threshold.
    pub destroyed_model: String,

    /// Destruction sound name emitted once at the threshold.
    pub sound_name: String,

    /// Loaded destruction presentation and explosion geometry parameters.
    pub effect: ExplodeMagicObjectEffect,
}

/// Loaded destruction presentation and explosion geometry parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct ExplodeMagicObjectEffect {
    /// Authored horizontal explosion scale.
    pub horizontal_scale: f32,

    /// Authored vertical explosion scale.
    pub vertical_scale: f32,

    /// Authored owner-reference scalar.
    pub owner_parameter: f32,

    /// Authored auxiliary scalar not read by the recovered destruction handler.
    pub auxiliary_parameter: f32,

    /// Authored fragment burst count.
    pub fragment_count: i32,

    /// Authored fireball burst count.
    pub fireball_count: i32,
}

/// Mutable loaded exploding magic attachment instance.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ExplodeMagicObjectInstance {
    /// Placement identity and loaded blast configuration.
    descriptor: ExplodeMagicObjectDescriptor,

    /// Accumulated blast contribution.
    blast: f32,

    /// Whether the destruction threshold was reached.
    destroyed: bool,
}

impl ExplodeMagicObjectInstance {
    /// Creates one intact instance from loaded descriptor data.
    pub(super) fn new(descriptor: ExplodeMagicObjectDescriptor) -> Self {
        Self {
            descriptor,
            blast: 0.0,
            destroyed: false,
        }
    }

    /// Restores intact blast accumulation state.
    pub(super) fn reset(&mut self) {
        self.blast = 0.0;
        self.destroyed = false;
    }

    /// Adds one radial explosion contribution and reports a new destruction.
    pub(super) fn apply_explosion(
        &mut self,
        center: RenderPosition,
        radius: f32,
        falloff: f32,
        damage: f32,
    ) -> bool {
        if self.destroyed {
            return false;
        }

        let position = self.descriptor.position;
        let dx = position.x - center.x;
        let dy = position.y - center.y;
        let dz = position.z - center.z;
        let distance = (dx * dx + dy * dy + dz * dz).sqrt();
        let effective = (radius + self.descriptor.radius).max(0.0);
        let contribution = if distance <= effective {
            damage.max(0.0)
        } else if falloff > 0.0 && distance < effective + falloff {
            let fraction = (1.0 - (distance - effective) / falloff).clamp(0.0, 1.0);

            damage.max(0.0) * fraction
        } else {
            0.0
        };

        if !contribution.is_finite() || contribution <= 0.0 {
            return false;
        }

        self.blast += contribution;

        if self.blast >= self.descriptor.config.threshold {
            self.destroyed = true;

            return true;
        }

        false
    }

    /// Builds one public snapshot of accumulated blast and destruction fields.
    pub(super) fn snapshot(&self) -> ExplodeMagicObjectState {
        let config = &self.descriptor.config;

        ExplodeMagicObjectState {
            placement_index: self.descriptor.placement_index,
            raw_task_index: self.descriptor.raw_task_index,
            model_instance_index: self.descriptor.model_instance_index,
            attachment_path: self.descriptor.attachment_path.clone(),
            position: self.descriptor.position,
            accumulated_blast: self.blast,
            threshold: config.threshold,
            destroyed: self.destroyed,
            intact_model: self.descriptor.intact_model.clone(),
            destroyed_model: config.destroyed_model.clone(),
            sound_name: config.sound_name.clone(),
            effect: ExplodeMagicObjectEffect {
                horizontal_scale: config.field14,
                vertical_scale: config.field18,
                owner_parameter: config.field1c,
                auxiliary_parameter: config.field20,
                fragment_count: config.field24,
                fireball_count: config.field28,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn descriptor() -> ExplodeMagicObjectDescriptor {
        ExplodeMagicObjectDescriptor {
            placement_index: 7,
            raw_task_index: 3,
            model_instance_index: 0,
            attachment_path: vec![1],
            intact_model: "300_01_1".to_owned(),
            position: RenderPosition {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            radius: 1.0,
            config: ExplodeMagicObjectConfig {
                destroyed_model: "300_02_1".to_owned(),
                sound_name: "explo_01_m".to_owned(),
                threshold: 1.0,
                field14: 2.0,
                field18: 5.0,
                field1c: 3.0,
                field20: 0.0,
                field24: 5,
                field28: 2,
            },
        }
    }

    #[test]
    fn loaded_threshold_destroys_once_and_publishes_authored_fields() {
        let mut object = ExplodeMagicObjectInstance::new(descriptor());
        let center = |x| RenderPosition { x, y: 0.0, z: 0.0 };

        assert!(!object.apply_explosion(center(0.0), 1.0, 1.0, 0.4));
        assert!(!object.destroyed);
        assert!(object.apply_explosion(center(1.5), 1.0, 1.0, 0.6));
        assert!(object.destroyed);
        assert_eq!(object.snapshot().accumulated_blast, 1.0);
        assert_eq!(object.snapshot().destroyed_model, "300_02_1");
        assert_eq!(object.snapshot().sound_name, "explo_01_m");
        assert_eq!(object.snapshot().effect.horizontal_scale, 2.0);
        assert_eq!(object.snapshot().effect.vertical_scale, 5.0);
        assert_eq!(object.snapshot().effect.fragment_count, 5);
        assert_eq!(object.snapshot().effect.fireball_count, 2);
        assert_eq!(object.snapshot().intact_model, "300_01_1");
        assert_eq!(object.snapshot().attachment_path, vec![1]);

        assert!(!object.apply_explosion(center(0.0), 1.0, 1.0, 10.0));
        assert_eq!(object.snapshot().accumulated_blast, 1.0);
        object.reset();
        assert!(!object.destroyed);
    }

    #[test]
    fn malformed_explode_magic_config_is_rejected() {
        let behavior = MagicObjectParameters::ExplodeMagicObj {
            destroyed_model: String::new(),
            sound_name: "explo".to_owned(),
            field10: 1.0,
            field28: 0,
            field24: 1,
            field20: 0.0,
            field18: 1.0,
            field1c: 0.0,
            field14: 1.0,
        };
        assert!(ExplodeMagicObjectConfig::from_magic(&behavior).is_none());

        let mut negative = behavior;

        if let MagicObjectParameters::ExplodeMagicObj {
            field14, field24, ..
        } = &mut negative
        {
            *field14 = 0.0;
            *field24 = -1;
        }

        assert!(ExplodeMagicObjectConfig::from_magic(&negative).is_none());
    }
}
