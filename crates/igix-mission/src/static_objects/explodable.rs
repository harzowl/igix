//! Schema-first scripted explodable object task projections.

use igix_mission_derive::TaskExtractor;

use super::models::{StaticModelKind, StaticModelRecord};
use super::motion_types::{StaticModelMotion, TbaActivation};
use crate::TaskType;
use crate::value::{ObjectPosition, OrientationAngles, TaskHeader};

/// Optional conversion hook applied after the shared explodable record fields.
trait ExplodableExtras {
    /// Returns task-family-specific motion metadata before field moves.
    fn explodable_motion(&self) -> Option<StaticModelMotion> {
        None
    }
}

/// Converts one scripted explodable task projection into its static model record.
trait ExplodableTask: ExplodableExtras {
    /// Converts the decoded task fields using the task family's static kind.
    fn into_record(self, task_type: TaskType) -> StaticModelRecord;
}

/// Shared conversion callback for explodable task schemas.
fn convert_explodable<T: ExplodableTask>(task_type: TaskType, task: T) -> StaticModelRecord {
    task.into_record(task_type)
}

/// Builds the TBA activation motion payload from authored decoded fields.
fn tba_activation_motion(
    task_id: i32,
    activate_anim: i32,
    status_icon: String,
    activate_radius_metres: Option<f32>,
    task_id_to_place: Option<i32>,
) -> StaticModelMotion {
    StaticModelMotion::Tba {
        activation: TbaActivation {
            task_id,
            activate_animation_id: activate_anim,
            status_icon,
            activate_radius_metres,
            task_id_to_place,
        },
    }
}

/// Builds one decoded task layout from the shared explodable schema fields.
macro_rules! explodable_task {
    (
        $name:ident,
        $task:ident,
        $kind:ident,
        $($extra:tt)*
    ) => {
        #[derive(Debug, Clone, PartialEq, TaskExtractor)]
        #[task(types = [$task], store = models::static_models, convert = convert_explodable)]
        struct $name {
            #[task(header)]
            header: TaskHeader,

            #[task(field = "Position")]
            position: ObjectPosition,

            #[task(field = "Orientation")]
            orientation: OrientationAngles,

            #[task(field = "Model", ty = StringShort)]
            model: String,

            #[task(field = "Destroyed model", ty = StringShort)]
            destroyed_model: String,

            #[task(field = "Damage scale", ty = RealSingle, skip)]
            _damage_scale: (),

            #[task(field = "Explosion radius", ty = RealSingle, skip)]
            _explosion_radius: (),

            #[task(field = "Explosion falloff radius", ty = RealSingle, skip)]
            _explosion_falloff_radius: (),

            #[task(field = "Explosion damage scale", ty = RealSingle, skip)]
            _explosion_damage_scale: (),

            #[task(field = "Explosion delay", ty = RealSingle, skip)]
            _explosion_delay: (),

            #[task(field = "Explosion fragments", ty = IntWord, skip)]
            _explosion_fragments: (),

            #[task(field = "Explosion fireballs", ty = IntWord, skip)]
            _explosion_fireballs: (),

            #[task(field = "Explosion expression", ty = VarString, skip)]
            _explosion_expression: (),

            #[task(field = "Explosion sound", ty = StringShort, skip)]
            _explosion_sound: (),

            $($extra)*
        }

        impl ExplodableTask for $name {
            fn into_record(self, _task_type: TaskType) -> StaticModelRecord {
                let motion = self.explodable_motion();
                let mut record = StaticModelRecord::model_pair(
                    self.header,
                    StaticModelKind::$kind,
                    self.position,
                    self.orientation,
                    self.model,
                );

                if let Some(motion) = motion {
                    record.motion = motion;
                }

                record.variant_models.push(self.destroyed_model);

                record
            }
        }
    };
}

/// Builds a TBA family layout with its shared activation fields.
macro_rules! explodable_tba_task {
    (
        $name:ident,
        $task:ident,
        $kind:ident,
        $($extra:tt)*
    ) => {
        explodable_task!(
            $name,
            $task,
            $kind,

            #[task(field = "Explodable", ty = BoolByte, skip)]
            _explodable: (),

            #[task(field = "On Expression", ty = VarString, skip)]
            _on_expression: (),

            #[task(field = "Activate Anim", ty = IntHalfword)]
            activate_anim: i32,

            #[task(field = "Activate Time (s)", ty = RealSingle, skip)]
            _activate_time: (),

            #[task(field = "Click to select sprite", ty = DropDownCombo)]
            click_to_select_sprite: String,
            $($extra)*
        );
    };
}

explodable_task!(
    GeneratorTask,
    Generator,
    Generator,

    /// GeneratorTask `Run sound` script field.
    #[task(field = "Run sound", ty = StringShort, skip)]
    _run_sound: (),

    /// GeneratorTask `Shutdown sound` script field.
    #[task(field = "Shutdown sound", ty = StringShort, skip)]
    _shutdown_sound: (),

    /// GeneratorTask `On expression` script field.
    #[task(field = "On expression", ty = VarString, skip)]
    _on_expression: (),

    /// GeneratorTask `Use backup timer` script field.
    #[task(field = "Use backup timer", ty = BoolByte, skip)]
    _use_backup_timer: (),

    /// GeneratorTask `Seconds until power backup` script field.
    #[task(field = "Seconds until power backup", ty = RealSingle, skip)]
    _seconds_until_power_backup: (),
);

explodable_task!(
    AlarmControlTask,
    AlarmControl,
    AlarmControl,

    /// AlarmControlTask `On Expression` script field.
    #[task(field = "On Expression", ty = VarString, skip)]
    _on_expression: (),

    /// AlarmControlTask `Hack Time (s)` script field.
    #[task(field = "Hack Time (s)", ty = RealSingle, skip)]
    _hack_time: (),

    /// AlarmControlTask `Trigger Expression` script field.
    #[task(field = "Trigger Expression", ty = VarString, skip)]
    _trigger_expression: (),

    /// AlarmControlTask `Alarm Expression` script field.
    #[task(field = "Alarm Expression", ty = VarString, skip)]
    _alarm_expression: (),
);

explodable_task!(
    RadioTask,
    Radio,
    Radio,

    /// RadioTask `Radio sound 0` script field.
    #[task(field = "Radio sound 0", ty = StringShort, skip)]
    _radio_sound_first: (),

    /// RadioTask `Radio sound 1` script field.
    #[task(field = "Radio sound 1", ty = StringShort, skip)]
    _radio_sound_second: (),

    /// RadioTask `Radio sound 2` script field.
    #[task(field = "Radio sound 2", ty = StringShort, skip)]
    _radio_sound_third: (),

    /// RadioTask `Radio sound 3` script field.
    #[task(field = "Radio sound 3", ty = StringShort, skip)]
    _radio_sound_fourth: (),

    /// RadioTask `Shutdown sound` script field.
    #[task(field = "Shutdown sound", ty = StringShort, skip)]
    _shutdown_sound: (),

    /// RadioTask `On expression` script field.
    #[task(field = "On expression", ty = VarString, skip)]
    _on_expression: (),
);

explodable_task!(
    SecurityCameraControlTask,
    SecurityCameraControl,
    CameraControl,

    /// SecurityCameraControlTask `On Expression` script field.
    #[task(field = "On Expression", ty = VarString, skip)]
    _on_expression: (),

    /// SecurityCameraControlTask `Hack Time (s)` script field.
    #[task(field = "Hack Time (s)", ty = RealSingle, skip)]
    _hack_time: (),

    /// SecurityCameraControlTask `Detection Expression` script field.
    #[task(field = "Detection Expression", ty = VarString, skip)]
    _detection_expression: (),
);

explodable_task!(
    SirenTask,
    Siren,
    Siren,

    /// SirenTask `Working Sound` script field.
    #[task(field = "Working Sound", ty = StringMedium, skip)]
    _working_sound: (),

    /// SirenTask `Faulty Sound` script field.
    #[task(field = "Faulty Sound", ty = StringMedium, skip)]
    _faulty_sound: (),

    /// SirenTask `On Expression` script field.
    #[task(field = "On Expression", ty = VarString, skip)]
    _on_expression: (),
);

explodable_tba_task!(GenericTbaTask, GenericTba, GenericTba,);

impl ExplodableExtras for GenericTbaTask {
    fn explodable_motion(&self) -> Option<StaticModelMotion> {
        Some(tba_activation_motion(
            self.header.task_id,
            self.activate_anim,
            self.click_to_select_sprite.clone(),
            None,
            None,
        ))
    }
}

explodable_tba_task!(
    PlaceExplosiveTbaTask,
    PlaceExplosiveTba,
    PlaceExplosiveTba,

    /// PlaceExplosiveTbaTask `Activate radius (meters)` script field.
    #[task(field = "Activate radius (meters)", ty = RealSingle)]
    activate_radius: f32,

    /// PlaceExplosiveTbaTask `Task ID to place` script field.
    #[task(field = "Task ID to place", ty = IntWord)]
    task_id_to_place: i32,
);

impl ExplodableExtras for PlaceExplosiveTbaTask {
    fn explodable_motion(&self) -> Option<StaticModelMotion> {
        Some(tba_activation_motion(
            self.header.task_id,
            self.activate_anim,
            self.click_to_select_sprite.clone(),
            Some(self.activate_radius),
            Some(self.task_id_to_place),
        ))
    }
}

impl ExplodableExtras for GeneratorTask {}
impl ExplodableExtras for AlarmControlTask {}
impl ExplodableExtras for RadioTask {}
impl ExplodableExtras for SecurityCameraControlTask {}
impl ExplodableExtras for SirenTask {}
