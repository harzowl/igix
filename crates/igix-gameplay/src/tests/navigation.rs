//! Native AI navigation graph conversion and route tests.

use igix_mission::{
    AiGraphFileRecord, AiGraphLinkRecord, AiGraphNodeRecord, AiGraphPoint, AiGraphRecord,
    AiGraphRouteParams, AiGraphTaskRecord, AiNodeCriteria, AiRouteCell, MissionData,
    ObjectPosition, TaskHeader,
};

use crate::player::WorldVector;
use crate::systems::NavigationGraph;
use crate::tests::fixtures::{FixtureArg, int, manifest_args, recorded, text};

const CAPACITY: i32 = 5;

fn task_call(task_id: i32, type_name: &str, fields: &[FixtureArg]) -> igix_qvm::RecordedCall {
    let mut args = vec![int(task_id), text(type_name), text("")];

    args.extend_from_slice(fields);

    recorded("Task_New", &args)
}

fn mission_calls() -> Vec<igix_qvm::RecordedCall> {
    vec![
        recorded("DefineMission", &manifest_args()),
        task_call(101, "PatrolPathCommand", &[int(2), int(1)]),
        task_call(102, "PatrolPathCommand", &[int(3), int(2)]),
        task_call(103, "PatrolPathCommand", &[int(0), int(240)]),
        task_call(104, "PatrolPathCommand", &[int(1), int(5)]),
        task_call(105, "PatrolPathCommand", &[int(4), int(0)]),
        task_call(106, "PatrolPathCommand", &[int(5), int(2)]),
        task_call(107, "PatrolPathCommand", &[int(6), int(0)]),
        task_call(108, "PatrolPathCommand", &[int(7), int(0)]),
        task_call(109, "PatrolPathCommand", &[int(8), int(3)]),
        {
            let slots: Vec<FixtureArg> = (0..9)
                .map(|_| FixtureArg::Nested { calls: Vec::new() })
                .collect();

            task_call(2417, "PatrolPath", &slots)
        },
    ]
}

fn graph_task() -> AiGraphTaskRecord {
    AiGraphTaskRecord {
        header: TaskHeader {
            raw_task_index: 3,
            task_id: 7,
            script_name: String::new(),
        },
        position: ObjectPosition {
            x: 4096.0,
            y: 0.0,
            z: 0.0,
        },
        update: false,
        graph_data_nodes: 2,
        declared_max_nodes: CAPACITY,
        graph_data_links: 1,
        params: AiGraphRouteParams {
            cover_mid_offset: 1.5,
            cover_top_offset: 2.5,
            max_height_difference: 3.5,
            link_width: 0.35,
            link_ground_distance: 1.5,
            precise_links: false,
            precise_step: 0.05,
        },
    }
}

fn graph_nodes() -> Vec<AiGraphNodeRecord> {
    vec![
        node(1, 0.0, AiNodeCriteria::default()),
        node(2, 40960.0, AiNodeCriteria::default()),
        node(
            3,
            20480.0,
            AiNodeCriteria {
                view: true,
                ..AiNodeCriteria::default()
            },
        ),
        node(
            4,
            81920.0,
            AiNodeCriteria {
                stair: true,
                ..AiNodeCriteria::default()
            },
        ),
    ]
}

fn route_table() -> Vec<AiRouteCell> {
    let mut route_table = vec![
        AiRouteCell {
            next_node: -1,
            cost: -1.0,
        };
        (CAPACITY * CAPACITY) as usize
    ];
    let index = (CAPACITY * 2 + 1) as usize;
    route_table[index] = AiRouteCell {
        next_node: 2,
        cost: 10.0,
    };

    route_table
}

pub(crate) fn mission_with_graph() -> MissionData {
    let mut data = MissionData::extract(&mission_calls()).expect("mission data");

    data.summary_state.ai_graph_tasks = vec![graph_task()];
    data.summary_state.ai_graphs = vec![AiGraphRecord {
        task: graph_task(),
        file: AiGraphFileRecord {
            capacity: CAPACITY,
            nodes: graph_nodes(),
            links: vec![AiGraphLinkRecord {
                from: 1,
                to: 2,
                link_type: 1,
            }],
            route_table: route_table(),
        },
    }];

    data
}

fn node(id: i32, x: f64, criteria: AiNodeCriteria) -> AiGraphNodeRecord {
    AiGraphNodeRecord {
        id,
        gamma: 0.0,
        radius: 0.5,
        material: -1,
        local_position: AiGraphPoint { x, y: 0.0, z: 0.0 },
        criteria,
    }
}

#[test]
fn navigation_graph_converts_raw_nodes_to_local_metres_and_routes() {
    let mission = mission_with_graph();
    let navigation = NavigationGraph::from_mission(&mission);

    assert_eq!(navigation.graph_count(), 1);
    assert_eq!(navigation.node_count(), 4);

    let first = navigation.node_position(7, 1).expect("node 1");
    let second = navigation.node_position(7, 2).expect("node 2");

    assert!((first.x - 1.0).abs() < 1.0e-6);
    assert!((second.x - 11.0).abs() < 1.0e-6);
    assert_eq!(
        navigation.nearest_node(7, WorldVector::horizontal(1.5, 0.0), false),
        Some(1)
    );
    assert_eq!(
        navigation.nearest_node(7, WorldVector::horizontal(5.0, 0.0), true),
        Some(3)
    );

    let route = navigation
        .route_to_node(7, WorldVector::horizontal(1.0, 0.0), 2)
        .expect("route to node 2");

    assert_eq!(route.len(), 1);
    assert_eq!(route[0].node_id, 2);
    assert!((route[0].position.x - 11.0).abs() < 1.0e-6);
    assert!(navigation.route_to_node(7, WorldVector::ZERO, 3).is_none());
    assert!(navigation.nearest_node(99, first, false).is_none());
    assert!(navigation.node_position(7, 99).is_none());
}

#[test]
fn navigation_graph_decodes_all_patrol_command_families() {
    let mission = mission_with_graph();
    let navigation = NavigationGraph::from_mission(&mission);

    let patrol = navigation.patrol_path(2417).expect("patrol path");

    assert_eq!(
        patrol.iter().map(|step| step.command).collect::<Vec<_>>(),
        vec![
            crate::systems::NavigationPatrolCommand::Move {
                node_id: 1,
                run: false,
            },
            crate::systems::NavigationPatrolCommand::Move {
                node_id: 2,
                run: true,
            },
            crate::systems::NavigationPatrolCommand::Animation { clip_id: 240 },
            crate::systems::NavigationPatrolCommand::Delay { ticks: 5 },
            crate::systems::NavigationPatrolCommand::Crouch,
            crate::systems::NavigationPatrolCommand::LookAtNode { node_id: 2 },
            crate::systems::NavigationPatrolCommand::End,
            crate::systems::NavigationPatrolCommand::Quit,
            crate::systems::NavigationPatrolCommand::SetSpeed { parameter: 3 },
        ]
    );
    assert_eq!(navigation.patrol_start_clip(2417), Some(240));
    assert_eq!(navigation.patrol_start_clip(101), None);
}

#[test]
fn navigation_cover_node_selects_reachable_non_view_node() {
    let mission = mission_with_graph();
    let navigation = NavigationGraph::from_mission(&mission);

    assert_eq!(
        navigation.cover_node(
            7,
            WorldVector::horizontal(1.0, 0.0),
            WorldVector::horizontal(1.0, 0.0),
            20.0,
        ),
        Some(2)
    );
    assert_eq!(
        navigation.cover_node(
            7,
            WorldVector::horizontal(1.0, 0.0),
            WorldVector::horizontal(1.0, 0.0),
            1.0,
        ),
        None
    );
}
