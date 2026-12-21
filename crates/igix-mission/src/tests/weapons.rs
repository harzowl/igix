//! Player gun child, ammo reserve and world pickup task projection tests.

use igix_qvm::RecordedCall;

use super::{extract_with, float, int, string, task_call};

fn gun_pickup_call(task_id: i32, constant: &str) -> RecordedCall {
    task_call(
        "GunPickup",
        task_id,
        vec![
            float(1.0),
            float(2.0),
            float(3.0),
            float(0.5),
            int(0),
            float(1.25),
            string(constant),
        ],
    )
}

#[test]
fn extracts_gun_child_tasks_with_weapon_ids_and_slots() {
    let data = extract_with(vec![
        task_call("Gun", -1, vec![string("WEAPON_ID_AK47"), int(0)]),
        task_call("GunMP5SD", -1, vec![string("WEAPON_ID_MP5SD"), int(1)]),
        gun_pickup_call(5, "WEAPON_ID_GLOCK"),
    ])
    .expect("gun task extraction");

    assert_eq!(data.model_state.guns.len(), 2);
    assert_eq!(data.model_state.guns[0].weapon_id, "WEAPON_ID_AK47");
    assert_eq!(data.model_state.guns[0].slot, 0);
    assert_eq!(data.model_state.guns[1].weapon_id, "WEAPON_ID_MP5SD");
    assert_eq!(data.model_state.guns[1].slot, 1);
}

#[test]
fn extracts_add_ammo_child_tasks_with_script_ids_and_amounts() {
    let data = extract_with(vec![
        task_call("AddAmmo", -1, vec![string("AMMO_ID_919"), int(49)]),
        task_call("AddAmmo", -1, vec![string("AMMO_ID_GRENADE"), int(2)]),
        gun_pickup_call(5, "WEAPON_ID_GLOCK"),
    ])
    .expect("ammo task extraction");

    assert_eq!(data.model_state.add_ammo.len(), 2);
    assert_eq!(data.model_state.add_ammo[0].ammo_id, "AMMO_ID_919");
    assert_eq!(data.model_state.add_ammo[0].amount, 49);
    assert_eq!(data.model_state.add_ammo[1].ammo_id, "AMMO_ID_GRENADE");
    assert_eq!(data.model_state.add_ammo[1].amount, 2);
    assert!(data.model_state.guns.is_empty());
}

#[test]
fn extracts_gun_and_ammo_pickup_tasks() {
    let data = extract_with(vec![
        gun_pickup_call(5, "WEAPON_ID_UZI"),
        task_call(
            "AmmoPickup",
            -1,
            vec![
                float(40.0),
                float(50.0),
                float(60.0),
                int(0),
                float(0.25),
                int(0),
                string("AMMO_ID_919"),
                int(32),
            ],
        ),
    ])
    .expect("pickup extraction");

    assert_eq!(data.summary_state.gun_pickups.len(), 1);
    assert_eq!(data.summary_state.gun_pickups[0].header.task_id, 5);
    assert_eq!(data.summary_state.gun_pickups[0].position.x, 1.0);
    assert_eq!(data.summary_state.gun_pickups[0].orientation.first, 0.5);
    assert_eq!(data.summary_state.gun_pickups[0].orientation.third, 1.25);
    assert_eq!(data.summary_state.gun_pickups[0].weapon_id, "WEAPON_ID_UZI");
    assert_eq!(data.summary_state.ammo_pickups.len(), 1);
    assert_eq!(data.summary_state.ammo_pickups[0].ammo_id, "AMMO_ID_919");
    assert_eq!(data.summary_state.ammo_pickups[0].amount, 32);
}
