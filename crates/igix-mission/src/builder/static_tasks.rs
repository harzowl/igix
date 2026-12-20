//! Static object, character, vehicle and spline task dispatch.

use igix_qvm::RecordedCall;

use super::Builder;
use crate::error::MissionError;
use crate::gun::{extract_add_ammo, extract_gun, is_gun_task_type};
use crate::patrol::{extract_human_ai, extract_patrol_command, extract_patrol_path};
use crate::pickup::{extract_ammo_pickup, extract_gun_pickup};
use crate::static_objects::{
    StaticModelKind, extract_ai_gun_holder, extract_explode_object, extract_fence,
    extract_rotating_object, extract_security_camera, extract_simple_static_model,
    extract_spline_obj, extract_spline_waypoint, extract_static_alarm_light,
    extract_static_cabinet, extract_static_gamma_model, extract_static_model_pair,
    extract_static_vehicle, extract_stationary_gun, extract_switch, extract_terminal,
    extract_train, extract_wire,
};
use crate::value::TaskHeader;

impl Builder {
    /// Dispatches supported static object and spline task families.
    pub(super) fn add_static_object(
        &mut self,
        call: &RecordedCall,
        type_name: &str,
        header: TaskHeader,
    ) -> Result<(), MissionError> {
        if is_gun_task_type(type_name) {
            self.guns.push(extract_gun(call, type_name, header)?);

            return Ok(());
        }

        match type_name {
            "AddAmmo" => self.add_ammo.push(extract_add_ammo(call, header)?),
            "GunPickup" => self.gun_pickups.push(extract_gun_pickup(call, header)?),
            "AmmoPickup" => self.ammo_pickups.push(extract_ammo_pickup(call, header)?),
            "Fence" => self.fences.push(extract_fence(call, header)?),
            "Wire" => self.wires.push(extract_wire(call, header)?),
            "Switch" => self.switches.push(extract_switch(call, header)?),
            "Terminal" => self.terminals.push(extract_terminal(call, header)?),
            "ExplodeObject" => self
                .explode_objects
                .push(extract_explode_object(call, header)?),
            "SCamera" => self
                .security_cameras
                .push(extract_security_camera(call, header)?),
            "SplineObj" => self.spline_objects.push(extract_spline_obj(call, header)?),
            "SplineObjWaypoint" => self
                .spline_waypoints
                .push(extract_spline_waypoint(call, header)?),
            "AlarmLight" => self
                .static_models
                .push(extract_static_alarm_light(call, header)?),
            "Cabinet" => self
                .static_models
                .push(extract_static_cabinet(call, header)?),
            "HumanSoldier" => self.static_models.push(extract_static_gamma_model(
                call,
                "HumanSoldier",
                header,
                StaticModelKind::HumanSoldier,
            )?),
            "HumanSoldierFemale" => self.static_models.push(extract_static_gamma_model(
                call,
                "HumanSoldierFemale",
                header,
                StaticModelKind::HumanSoldierFemale,
            )?),
            "HumanSoldierRPG" => self.static_models.push(extract_static_gamma_model(
                call,
                "HumanSoldierRPG",
                header,
                StaticModelKind::HumanSoldierRpg,
            )?),
            "Car" => self.static_models.push(extract_static_vehicle(
                call,
                "Car",
                header,
                StaticModelKind::Car,
            )?),
            "Heli" => self.static_models.push(extract_static_vehicle(
                call,
                "Heli",
                header,
                StaticModelKind::Heli,
            )?),
            "Plane" => self.static_models.push(extract_static_vehicle(
                call,
                "Plane",
                header,
                StaticModelKind::Plane,
            )?),
            "Train" => self.trains.push(extract_train(call, header)?),
            "RotatingObject" => self
                .static_models
                .push(extract_rotating_object(call, header)?),
            "StationaryGun" => self
                .static_models
                .push(extract_stationary_gun(call, header)?),
            "AIStationaryGunHolder" => self
                .static_models
                .push(extract_ai_gun_holder(call, header)?),
            "PatrolPath" => self.patrol_paths.push(extract_patrol_path(call, header)),
            "PatrolPathCommand" => self
                .patrol_commands
                .push(extract_patrol_command(call, header)?),
            "HumanAI" => self.human_ai.push(extract_human_ai(call, header)?),
            _ => self.add_extra_static_model(call, type_name, header)?,
        }

        Ok(())
    }

    /// Dispatches remaining static model task families by shared field layout.
    fn add_extra_static_model(
        &mut self,
        call: &RecordedCall,
        type_name: &str,
        header: TaskHeader,
    ) -> Result<(), MissionError> {
        if let Some(kind) = pair_static_model_kind(type_name) {
            self.static_models
                .push(extract_static_model_pair(call, type_name, header, kind)?);
        } else if let Some((kind, model_field)) = simple_static_model_spec(type_name) {
            self.static_models.push(extract_simple_static_model(
                call,
                type_name,
                header,
                kind,
                model_field,
            )?);
        }

        Ok(())
    }
}

/// Maps task types sharing Position/Orientation/Model/Destroyed model fields.
fn pair_static_model_kind(type_name: &str) -> Option<StaticModelKind> {
    match type_name {
        "Generator" => Some(StaticModelKind::Generator),
        "AlarmControl" => Some(StaticModelKind::AlarmControl),
        "GenericTBA" => Some(StaticModelKind::GenericTba),
        "PlaceExplosiveTBA" => Some(StaticModelKind::PlaceExplosiveTba),
        "Radio" => Some(StaticModelKind::Radio),
        "SCameraControl" => Some(StaticModelKind::CameraControl),
        "Siren" => Some(StaticModelKind::Siren),
        _ => None,
    }
}

/// Maps task types with standard Position/Orientation plus one model field.
fn simple_static_model_spec(type_name: &str) -> Option<(StaticModelKind, &'static str)> {
    match type_name {
        "Elevator" => Some((StaticModelKind::Elevator, "Model")),
        "GenericPickup" => Some((StaticModelKind::GenericPickup, "Model")),
        _ => None,
    }
}
