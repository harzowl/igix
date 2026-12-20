//! Static object and spline task projection tests.

use igix_qvm::{RecordedCall, Value};

use super::{extract_with, float, ident, int, string, task_call};
use crate::{CharacterRig, StaticModelKind};

fn orientation_values() -> Vec<Value> {
    vec![int(0), int(0), float(0.5)]
}

fn oriented_fields() -> Vec<Value> {
    let mut fields = vec![float(1.0), float(2.0), float(3.0)];

    fields.extend(orientation_values());

    fields
}

fn model_pair_call(type_name: &str, model: &str, destroyed: &str) -> RecordedCall {
    let mut fields = oriented_fields();

    fields.extend([string(model), string(destroyed)]);

    task_call(type_name, -1, fields)
}

fn fence_call() -> RecordedCall {
    task_call(
        "Fence",
        -1,
        vec![
            float(1.0),
            float(2.0),
            float(3.0),
            float(0.5),
            string("302_01_1"),
            string(""),
        ],
    )
}

fn wire_call() -> RecordedCall {
    task_call(
        "Wire",
        -1,
        vec![
            float(1.0),
            float(2.0),
            float(3.0),
            float(9.0),
            float(8.0),
            float(7.0),
            string("320_01_1"),
        ],
    )
}

fn switch_call() -> RecordedCall {
    let mut fields = oriented_fields();

    fields.extend([
        string("1"),
        ident("FALSE"),
        string("234_01_1"),
        string("234_02_1"),
        string("202_01_1"),
        string("202_02_1"),
        string("202_03_1"),
        ident("FALSE"),
    ]);

    task_call("Switch", -1, fields)
}

fn terminal_call() -> RecordedCall {
    model_pair_call("Terminal", "252_01_1", "203_02_1")
}

fn explode_call() -> RecordedCall {
    model_pair_call("ExplodeObject", "203_01_1", "203_02_1")
}

fn camera_call() -> RecordedCall {
    let fields = vec![
        float(1.0),
        float(2.0),
        float(3.0),
        float(0.75),
        string("313_01_1"),
        float(-0.1),
        float(1.25),
        string("313_02_1"),
    ];

    task_call("SCamera", 1301, fields)
}

fn spline_object_call() -> RecordedCall {
    let mut fields = vec![
        ident("TRUE"),
        ident("FALSE"),
        ident("FALSE"),
        ident("FALSE"),
        int(20),
        int(0),
        float(0.0),
        float(0.0),
        float(0.0),
        float(std::f32::consts::PI),
    ];

    fields.extend([int(1), int(1), int(1), int(0), int(0), int(0)]);
    fields.extend([Value::Unit, Value::Unit]);

    task_call("SplineObj", -1, fields)
}

fn simple_static_call(type_name: &str, model: &str) -> RecordedCall {
    let mut fields = oriented_fields();

    fields.push(string(model));

    task_call(type_name, -1, fields)
}

fn alarm_light_call() -> RecordedCall {
    let mut fields = oriented_fields();

    fields.extend([
        string("1"),
        string("344_03_1"),
        string("344_01_1"),
        string(""),
    ]);

    task_call("AlarmLight", -1, fields)
}

fn cabinet_call() -> RecordedCall {
    task_call(
        "Cabinet",
        -1,
        vec![
            float(1.0),
            float(2.0),
            float(3.0),
            float(-1.57),
            string("206_01_1"),
        ],
    )
}

fn character_call(type_name: &str, model: &str, gamma: f32) -> RecordedCall {
    task_call(
        type_name,
        -1,
        vec![
            float(1.0),
            float(2.0),
            float(3.0),
            float(gamma),
            string(model),
            int(1),
            int(1),
            int(2),
            Value::Unit,
            Value::Unit,
        ],
    )
}

fn vehicle_call(type_name: &str, model: &str) -> RecordedCall {
    let mut fields = vec![float(1.0), float(2.0), float(3.0)];

    fields.extend(orientation_values());
    fields.extend([
        float(1.5),
        int(0),
        int(0),
        int(0),
        string(model),
        ident("TRUE"),
        ident("FALSE"),
        string(""),
    ]);

    task_call(type_name, -1, fields)
}

fn train_call(model: &str) -> RecordedCall {
    task_call(
        "Train",
        -1,
        vec![
            float(12.5),
            float(0.5),
            int(1500),
            string(model),
            float(0.05),
            float(200.0),
            ident("FALSE"),
            float(0.25),
            float(0.5),
            string(""),
        ],
    )
}

fn waypoint_call() -> RecordedCall {
    let mut fields = vec![int(0), int(0), float(std::f32::consts::PI)];

    fields.extend([float(100.0), float(200.0), float(300.0)]);
    fields.extend([
        string(""),
        string("320_02_1"),
        int(20),
        ident("FALSE"),
        ident("FALSE"),
        ident("FALSE"),
    ]);

    task_call("SplineObjWaypoint", 400, fields)
}

#[test]
fn extracts_static_object_task_families() {
    let data = extract_with(vec![
        fence_call(),
        wire_call(),
        switch_call(),
        terminal_call(),
        explode_call(),
        camera_call(),
    ])
    .expect("static object extraction");

    assert_eq!(data.fences.len(), 1);
    assert_eq!(data.fences[0].model, "302_01_1");
    assert_eq!(data.fences[0].gamma, 0.5);
    assert_eq!(data.wires.len(), 1);
    assert_eq!(data.wires[0].start.x, 1.0);
    assert_eq!(data.wires[0].stop.z, 7.0);
    assert_eq!(data.switches.len(), 1);
    assert!(!data.switches[0].initial_on);
    assert_eq!(data.switches[0].initial_model(), "202_01_1");
    assert_eq!(data.terminals.len(), 1);
    assert_eq!(data.terminals[0].destroyed_model, "203_02_1");
    assert_eq!(data.explode_objects.len(), 1);
    assert_eq!(data.explode_objects[0].model, "203_01_1");
    assert_eq!(data.security_cameras.len(), 1);
    assert_eq!(data.security_cameras[0].holder_gamma, 0.75);
    assert_eq!(data.security_cameras[0].camera_gamma, 1.25);
    assert_eq!(data.security_cameras[0].camera_model, "313_02_1");
}

#[test]
fn extracts_additional_static_model_task_families() {
    let data = extract_with(vec![
        model_pair_call("Generator", "201_01_1", "300_01_1"),
        model_pair_call("AlarmControl", "300_01_1", ""),
        alarm_light_call(),
        cabinet_call(),
        simple_static_call("Elevator", "200_01_1"),
        simple_static_call("GenericPickup", "139_02_1"),
        model_pair_call("GenericTBA", "202_01_1", ""),
        model_pair_call("PlaceExplosiveTBA", "", ""),
        model_pair_call("Radio", "204_01_1", "204_02_1"),
        model_pair_call("SCameraControl", "300_01_1", ""),
        model_pair_call("Siren", "310_01_1", ""),
    ])
    .expect("additional static model extraction");

    assert_eq!(data.static_models.len(), 11);
    assert_eq!(data.static_models[0].kind, StaticModelKind::Generator);
    assert_eq!(data.static_models[0].model, "201_01_1");
    assert_eq!(data.static_models[1].kind, StaticModelKind::AlarmControl);
    assert_eq!(data.static_models[2].kind, StaticModelKind::AlarmLight);
    assert_eq!(data.static_models[2].model, "344_01_1");
    assert_eq!(data.static_models[3].kind, StaticModelKind::Cabinet);
    assert_eq!(data.static_models[3].model, "206_01_1");
    assert_eq!(data.static_models[3].orientation.third, -1.57);
    assert_eq!(data.static_models[4].kind, StaticModelKind::Elevator);
    assert_eq!(data.static_models[5].model, "139_02_1");
    assert_eq!(data.static_models[6].kind, StaticModelKind::GenericTba);
    assert_eq!(
        data.static_models[7].kind,
        StaticModelKind::PlaceExplosiveTba
    );
    assert_eq!(data.static_models[8].model, "204_01_1");
    assert_eq!(data.static_models[9].kind, StaticModelKind::CameraControl);
    assert_eq!(data.static_models[10].model, "310_01_1");
}

#[test]
fn extracts_character_vehicle_holder_and_train_families() {
    let data = extract_with(vec![
        character_call("HumanSoldier", "000_01_1", 1.25),
        character_call("HumanSoldierFemale", "012_01_1", -0.5),
        character_call("HumanSoldierRPG", "013_01_1", 2.0),
        vehicle_call("Car", "622_01_1"),
        vehicle_call("Heli", "709_01_1"),
        vehicle_call("Plane", "702_02_1"),
        train_call("609_01_1"),
    ])
    .expect("dynamic model family extraction");

    assert_eq!(data.static_models.len(), 6);
    assert_eq!(data.static_models[0].kind, StaticModelKind::HumanSoldier);
    assert_eq!(data.static_models[0].orientation.third, 1.25);
    assert_eq!(
        data.static_models[0].rig,
        Some(CharacterRig {
            skeleton_id: 1,
            stand_animation: 2,
            team: 1,
        })
    );
    assert_eq!(
        data.static_models[1].kind,
        StaticModelKind::HumanSoldierFemale
    );
    assert_eq!(data.static_models[2].kind, StaticModelKind::HumanSoldierRpg);
    assert_eq!(data.static_models[3].kind, StaticModelKind::Car);
    assert_eq!(data.static_models[3].model, "622_01_1");
    assert_eq!(data.static_models[3].orientation.third, 0.5);
    assert_eq!(data.static_models[3].rig, None);
    assert_eq!(data.static_models[4].kind, StaticModelKind::Heli);
    assert_eq!(data.static_models[5].kind, StaticModelKind::Plane);
    assert_eq!(data.trains.len(), 1);
    assert_eq!(data.trains[0].track_position, 12.5);
    assert_eq!(data.trains[0].original_thrust, 0.5);
    assert_eq!(data.trains[0].railroad_task_id, 1500);
    assert_eq!(data.trains[0].model, "609_01_1");
    assert_eq!(data.trains[0].thrust_step, 0.05);
    assert_eq!(data.trains[0].max_speed, 200.0);
    assert_eq!(data.trains[0].displacement_x, 0.25);
    assert_eq!(data.trains[0].displacement_y, 0.5);
}

#[test]
fn switch_initial_model_falls_back_when_preferred_is_empty() {
    let mut fields = oriented_fields();

    fields.extend([
        string("0"),
        ident("TRUE"),
        string(""),
        string(""),
        string("202_01_1"),
        string("202_02_1"),
        string("202_03_1"),
        ident("FALSE"),
    ]);

    let data = extract_with(vec![task_call("Switch", -1, fields)]).expect("switch extraction");

    assert_eq!(data.switches[0].initial_model(), "202_01_1");
}

#[test]
fn extracts_spline_objects_and_waypoints_in_task_order() {
    let data =
        extract_with(vec![waypoint_call(), spline_object_call()]).expect("spline extraction");

    assert_eq!(data.spline_objects.len(), 1);
    assert!(data.spline_objects[0].linear_segments);
    assert_eq!(data.spline_objects[0].matrices_per_segment, 20);
    assert_eq!(data.spline_waypoints.len(), 1);
    assert_eq!(data.spline_waypoints[0].position.x, 100.0);
    assert_eq!(data.spline_waypoints[0].segment_model, "320_02_1");
    assert_eq!(data.spline_waypoints[0].sample_count, 20);
}

#[test]
fn extracts_gun_child_tasks_with_weapon_ids_and_slots() {
    let data = extract_with(vec![
        task_call("Gun", -1, vec![string("WEAPON_ID_AK47"), int(0)]),
        task_call("GunMP5SD", -1, vec![string("WEAPON_ID_MP5SD"), int(1)]),
        task_call("GunPickup", 5, vec![string("WEAPON_ID_GLOCK")]),
    ])
    .expect("gun task extraction");

    assert_eq!(data.guns.len(), 2);
    assert_eq!(data.guns[0].weapon_id, "WEAPON_ID_AK47");
    assert_eq!(data.guns[0].slot, 0);
    assert_eq!(data.guns[1].weapon_id, "WEAPON_ID_MP5SD");
    assert_eq!(data.guns[1].slot, 1);
}

#[test]
fn extracts_add_ammo_child_tasks_with_script_ids_and_amounts() {
    let data = extract_with(vec![
        task_call("AddAmmo", -1, vec![string("AMMO_ID_919"), int(49)]),
        task_call("AddAmmo", -1, vec![string("AMMO_ID_GRENADE"), int(2)]),
        task_call("GunPickup", 5, vec![string("WEAPON_ID_GLOCK")]),
    ])
    .expect("ammo task extraction");

    assert_eq!(data.add_ammo.len(), 2);
    assert_eq!(data.add_ammo[0].ammo_id, "AMMO_ID_919");
    assert_eq!(data.add_ammo[0].amount, 49);
    assert_eq!(data.add_ammo[1].ammo_id, "AMMO_ID_GRENADE");
    assert_eq!(data.add_ammo[1].amount, 2);
    assert!(data.guns.is_empty());
}
