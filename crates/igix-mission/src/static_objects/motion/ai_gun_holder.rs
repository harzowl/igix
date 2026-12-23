//! AI stationary-gun holder task fields and conversion.

use igix_mission_derive::TaskExtractor;

use super::super::models::{StaticModelKind, StaticModelRecord};
use super::{StaticModelMotion, TurretMotion};
use crate::TaskType;
use crate::value::{ObjectPosition, OrientationAngles, TaskHeader};

/// AI gun-holder layout with authored view-cone limits.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(
    types = [AiStationaryGunHolder],
    store = models::static_models,
    convert = StaticModelRecord::from_ai_gun_holder
)]
struct AiStationaryGunHolderTask {
    /// Raw task metadata for `AiStationaryGunHolderTask`.
    #[task(header)]
    header: TaskHeader,

    /// Raw placement position for `AiStationaryGunHolderTask`.
    #[task(field = "Position")]
    position: ObjectPosition,

    /// Raw placement orientation angles for `AiStationaryGunHolderTask`.
    #[task(field = "Orientation")]
    orientation: OrientationAngles,

    /// Holder model stem for `AiStationaryGunHolderTask`.
    #[task(field = "Holder model", ty = StringShort)]
    model: String,

    /// View-cone alpha angle for `AiStationaryGunHolderTask`.
    #[task(field = "Viewcone Alpha", ty = Degrees)]
    viewcone_alpha: f32,

    /// View-cone gamma angle for `AiStationaryGunHolderTask`.
    #[task(field = "Viewcone Gamma", ty = Degrees)]
    viewcone_gamma: f32,

    /// View-cone length for `AiStationaryGunHolderTask`.
    #[task(field = "Viewcone Length")]
    viewcone_length: f32,

    /// State expression field for `AiStationaryGunHolderTask`.
    #[task(field = "On expression", ty = VarString)]
    on_expression: String,

    /// Team expression field for `AiStationaryGunHolderTask`.
    #[task(field = "Team expression", ty = VarString)]
    team_expression: String,
}

impl StaticModelRecord {
    /// Converts one AI gun-holder layout into its static model record.
    fn from_ai_gun_holder(_task_type: TaskType, task: AiStationaryGunHolderTask) -> Self {
        Self::from_fields(
            task.header,
            StaticModelKind::AiStationaryGunHolder,
            task.position,
            task.orientation,
            task.model,
            None,
            StaticModelMotion::Turret {
                motion: TurretMotion {
                    weapon_model: String::new(),

                    max_up_degrees: 45.0,

                    max_down_degrees: 30.0,

                    max_sideways_degrees: task.viewcone_gamma.abs().min(180.0),

                    viewcone_alpha_degrees: task.viewcone_alpha,

                    viewcone_gamma_degrees: task.viewcone_gamma,

                    viewcone_length_metres: task.viewcone_length,

                    ammo: -1,

                    on_expression: task.on_expression,

                    team_expression: task.team_expression,
                },
            },
        )
    }
}
