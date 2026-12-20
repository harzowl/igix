//! Task type name classification into gameplay families.

use super::types::GameplayTaskFamily;

/// Maps one retail task type name to its gameplay family.
#[must_use]
pub(crate) fn classify_task_family(type_name: &str) -> GameplayTaskFamily {
    match type_name {
        "LevelFlow"
        | "LevelTimer"
        | "StatusMessage"
        | "CutScene"
        | "ConditionalContainer"
        | "DefineComputerObjective"
        | "ComputerHilight"
        | "EditVariable" => GameplayTaskFamily::MissionFlow,
        "AreaActivate" | "GuardGenerator" | "AlarmControl" | "AlarmSwitch" => {
            GameplayTaskFamily::Trigger
        }
        "GunPickup" | "AmmoPickup" | "GenericPickup" | "AddAmmo" => GameplayTaskFamily::Pickup,
        "Smoke" | "RainEffect" | "ExplodeObject" | "PlaceExplosiveTBA" | "Fragment"
        | "FireBall" | "GunShotEffect" | "GunFlame" | "GunClip" | "GunMovingPart" | "GunCasing"
        | "BulletHole" | "Explosion" | "ExplosionSmoke" | "GlassShatter" | "FlashTask"
        | "GlowTask" | "Sprite3D" => GameplayTaskFamily::Effect,
        "HumanAI" | "HumanSoldier" | "HumanSoldierFemale" | "HumanSoldierRPG"
        | "HumanSoldierPistol" | "SCamera" | "SCameraControl" | "HumanPlayer" => {
            GameplayTaskFamily::Ai
        }
        "PatrolPath" | "PatrolPathCommand" => GameplayTaskFamily::Patrol,
        "Car" | "Heli" | "Plane" | "Train" | "Vehicle" | "T80" | "APC" | "RocketPod" => {
            GameplayTaskFamily::Vehicle
        }
        "StationaryGun" | "AIStationaryGunHolder" => GameplayTaskFamily::StationaryGun,
        "AnimTask" | "AnimTrigger" | "PilotAnim" => GameplayTaskFamily::Animation,
        "SoundDefSound"
        | "SoundDefGraph"
        | "SoundDefTriggerOnce"
        | "ConditionalSound"
        | "AmbientArea"
        | "EnvironmentSound" => GameplayTaskFamily::Audio,
        "Building" | "EditRigidObj" | "Door" | "Fence" | "Wire" | "Switch" | "Terminal"
        | "SplineObj" | "SplineObjWaypoint" | "Generator" | "AlarmLight" | "Cabinet"
        | "Elevator" | "GenericTBA" | "Radio" | "RotatingObject" | "Siren" => {
            GameplayTaskFamily::Object
        }
        _ => GameplayTaskFamily::Other,
    }
}
