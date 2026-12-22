use crate::model::ModelMesh;
use igix_core::RenderPosition;
use igix_mission::{ObjectPosition, SplineObjRecord, SplineObjWaypointRecord, TaskHeader};

use super::super::spline_math::RawVector;
use super::place::PlacedCar;
use super::rail::RailPath;
use super::*;

/// Builds one waypoint with identity orientation.
fn waypoint(x: f32, y: f32, z: f32) -> SplineObjWaypointRecord {
    SplineObjWaypointRecord {
        header: TaskHeader {
            raw_task_index: 1,
            task_id: -1,
            script_name: String::new(),
        },
        orientation: igix_mission::OrientationAngles::zero(),
        position: ObjectPosition { x, y, z },
        waypoint_model: String::new(),
        segment_model: String::new(),
        sample_count: 1,
        align: true,
        flip: false,
        automatic_orientation: false,
    }
}

/// Builds one straight spline record.
fn spline() -> SplineObjRecord {
    SplineObjRecord {
        header: TaskHeader {
            raw_task_index: 2,
            task_id: 1500,
            script_name: String::new(),
        },
        linear_segments: false,
        display_waypoints: false,
        snap_length: true,
        automatic_orientation: false,
        matrices_per_segment: 1,
        collision_lod: 0,
        position: ObjectPosition {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        gamma: 0.0,
        dirlight_angular_effect: igix_mission::ColorRgb {
            red: 0.0,
            green: 0.0,
            blue: 0.0,
        },
        dirlight_ambient_effect: igix_mission::ColorRgb {
            red: 0.0,
            green: 0.0,
            blue: 0.0,
        },
    }
}

/// Asserts one raw vector matches expected components.
fn assert_raw(actual: RawVector, expected: RawVector) {
    for (index, (left, right)) in [
        (actual.x, expected.x),
        (actual.y, expected.y),
        (actual.z, expected.z),
    ]
    .into_iter()
    .enumerate()
    {
        assert!(
            (left - right).abs() < 1.0e-3,
            "component {index}: {left} != {right}"
        );
    }
}

/// Builds one raw vector from expected test components.
fn raw_vector(x: f64, y: f64, z: f64) -> RawVector {
    RawVector { x, y, z }
}

#[test]
fn straight_rail_walks_couplers_and_places_car_on_chord() {
    let spline = spline();
    let first = waypoint(0.0, 0.0, 0.0);
    let second = waypoint(40_960.0, 0.0, 0.0);
    let path = RailPath::build(&spline, &[&first, &second]).expect("rail path");
    let points = path
        .walk_couplers(20_480.0, &[-8_192.0, -8_192.0])
        .expect("coupler walk");

    assert_raw(points[0], raw_vector(20_480.0, 0.0, 0.0));
    assert_raw(points[1], raw_vector(12_288.0, 0.0, 0.0));
    assert_raw(points[2], raw_vector(4_096.0, 0.0, 0.0));

    let wrapped = path
        .walk_couplers(-10_240.0, &[0.0])
        .expect("wrapped coupler");

    assert_raw(wrapped[0], raw_vector(30_720.0, 0.0, 0.0));

    let placed = PlacedCar::from_couplers(points[0], points[1], 0.5, 1.0, 0.5);

    assert_raw(placed.position, raw_vector(16_384.0, 4_096.0, 2_048.0));
    assert!(placed.orientation.first.abs() < 1.0e-6);
    assert!(placed.orientation.second.abs() < 1.0e-6);
    assert!(placed.orientation.third.abs() < 1.0e-6);
}

/// Builds one synthetic train record for travel tests.
fn train_record(raw_task_index: usize, track_position: f32) -> TrainRecord {
    TrainRecord {
        header: TaskHeader {
            raw_task_index,
            task_id: -1,
            script_name: String::new(),
        },
        play_sound: String::new(),
        parameters: igix_mission::TrainParameters {
            track_position,
            original_thrust: 0.2,
            railroad_task_id: 1500,
            model: "train".to_owned(),
            thrust_step: 0.01,
            max_speed: 200.0,
            flip_direction: false,
            displacement_x: 0.0,
            displacement_y: 0.0,
        },
    }
}

/// Builds a straight rail path and consist plan for every supplied car record.
fn straight_plan(cars: &[TrainRecord]) -> TrainConsistPlan {
    let spline = spline();
    let first = waypoint(0.0, 0.0, 0.0);
    let second = waypoint(409_600.0, 0.0, 0.0);
    let path = RailPath::build(&spline, &[&first, &second]).expect("rail path");
    let steps = vec![-8_192.0; cars.len()];
    let geometry = TrainGeometry {
        coupling_length: 8_192.0,
        pivot_fraction: 0.5,
    };
    let origin = igix_core::EnginePosition {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    TrainConsistPlan::new(
        &cars[0],
        cars,
        path,
        steps,
        vec![geometry; cars.len()],
        origin,
    )
}

#[test]
fn consist_plan_advances_with_throttle_and_updates_couplers() {
    let cars = [train_record(1, 50_000.0), train_record(2, 0.0)];
    let plan = straight_plan(&cars);
    let mut state = plan.initial_travel_state();
    let start = plan.sample_state(&state);

    plan.step_travel(&mut state, true, Some(0.5));

    let position_before_ticks = state.track_position;

    plan.step_travel(&mut state, true, Some(0.5));
    plan.step_travel(&mut state, true, Some(0.5));

    let later = plan.sample_state(&state);

    assert!(state.track_position > position_before_ticks);
    assert_eq!((start.len(), later.len()), (2, 2));
    assert_ne!(
        start[0].transform.translation,
        later[0].transform.translation
    );
    assert_ne!(
        start[1].transform.translation,
        later[1].transform.translation
    );

    let start_gap = (start[0].transform.translation.x - start[1].transform.translation.x).abs();
    let later_gap = (later[0].transform.translation.x - later[1].transform.translation.x).abs();

    assert!((start_gap - later_gap).abs() < 1.0e-3);
}

#[test]
fn train_geometry_measures_couplers_and_pivot_from_magic_vertices() {
    let mesh = ModelMesh {
        model_name: "train".to_owned(),
        sections: Vec::new(),
        bounds: None,
        bounding_radius: 0.0,
        attachments: Vec::new(),
        magic_vertices: vec![
            RenderPosition {
                x: -2.0,
                y: 0.0,
                z: 0.0,
            },
            RenderPosition {
                x: 3.0,
                y: 0.0,
                z: 0.0,
            },
        ],
        collision_parts: Vec::new(),
    };
    let geometry = TrainGeometry::from_mesh(&mesh);

    assert!((geometry.coupling_length - 20_480.0).abs() < 1.0e-6);
    assert!((geometry.pivot_fraction - 0.4).abs() < 1.0e-6);
}

#[test]
fn consist_runtime_waits_for_dispatch_and_interpolates_between_ticks() {
    let lead = train_record(1, 50_000.0);
    let expected_start = lead.parameters.track_position;
    let cars = [lead];
    let plan = straight_plan(&cars);
    let mut state = plan.initial_travel_state();

    plan.step_travel(&mut state, true, Some(0.5));
    assert_eq!(state.track_position, expected_start);

    plan.step_travel(&mut state, true, Some(0.5));

    let previous = state.previous_track_position;
    let current = state.track_position;

    assert!(current > previous);

    let midpoint = plan.sample_state_interpolated(&state, 0.5);
    let start = plan.sample_state_interpolated(&state, 0.0);
    let end = plan.sample_state_interpolated(&state, 1.0);
    let expected_x = (start[0].transform.translation.x + end[0].transform.translation.x) * 0.5;

    assert!((midpoint[0].transform.translation.x - expected_x).abs() < 1.0e-3);
}
