//! AI graph stream decoder and navigation query tests.

use crate::ai_graph::validate_graph_capacity;
use crate::{
    AiGraphFileRecord, AiGraphPoint, AiGraphRecord, AiGraphRouteParams, AiGraphTaskRecord,
    MissionErrorKind, ObjectPosition, TaskHeader,
};

#[derive(Clone, Copy)]
enum FieldHash {
    MaxNodes = 0x000d_3ae6,
    RouteTable = 0x000f_de0d,
    NodeId = 0x0007_35ce,
    NodePosition = 0x001d_4295,
    NodeGamma = 0x000f_7e9c,
    NodeRadius = 0x0014_3023,
    NodeMaterial = 0x001b_b629,
    NodeCriteria = 0x001b_d3e5,
    LinkIdentifierPrimary = 0x0009_104a,
    LinkIdentifierSecondary = 0x0009_18f6,
    LinkType = 0x000d_a923,
}

impl FieldHash {
    fn wire(self) -> u32 {
        self as u32
    }
}

const CAPACITY: usize = 4;

fn push_field(out: &mut Vec<u8>, hash: FieldHash, field_type: u8, value: &[u8]) {
    out.push(4);
    out.extend_from_slice(&hash.wire().to_le_bytes());
    out.extend_from_slice(&[0, field_type]);
    out.extend_from_slice(value);
}

fn dword_value(tag: u8, value: u32) -> Vec<u8> {
    let mut bytes = vec![tag];
    bytes.extend_from_slice(&value.to_le_bytes());

    bytes
}

fn vector_value(x: f64, y: f64, z: f64) -> Vec<u8> {
    let mut bytes = vec![8];

    for value in [x, y, z] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }

    bytes
}

fn string_value(text: &str) -> Vec<u8> {
    let mut bytes = vec![9, (text.len() + 1) as u8];
    bytes.extend_from_slice(text.as_bytes());
    bytes.push(0);

    bytes
}

fn sentinel_route() -> Vec<u8> {
    let mut bytes = vec![0_u8; CAPACITY * CAPACITY * 8];

    for index in 0..CAPACITY * CAPACITY {
        bytes[index * 8..index * 8 + 4].copy_from_slice(&(-1_i32).to_le_bytes());
        bytes[index * 8 + 4..index * 8 + 8].copy_from_slice(&(-1.0_f32).to_le_bytes());
    }

    bytes
}

fn set_route_cell(bytes: &mut [u8], row: usize, column: usize, next: i32, cost: f32) {
    let offset = (CAPACITY * column + row) * 8;
    bytes[offset..offset + 4].copy_from_slice(&next.to_le_bytes());
    bytes[offset + 4..offset + 8].copy_from_slice(&cost.to_le_bytes());
}

fn route_bytes() -> Vec<u8> {
    let mut bytes = sentinel_route();

    for (row, column, next, cost) in [
        (1_usize, 2_usize, 2_i32, 10.0_f32),
        (2, 3, 3, 10.0),
        (1, 3, 2, 20.0),
        (2, 1, 1, 10.0),
        (3, 1, 2, 20.0),
    ] {
        set_route_cell(&mut bytes, row, column, next, cost);
    }

    bytes
}

fn push_node(out: &mut Vec<u8>, id: u32, x: f64, radius: f32, criteria: &str) {
    push_field(out, FieldHash::NodeId, 5, &dword_value(5, id));
    push_field(out, FieldHash::NodePosition, 8, &vector_value(x, 0.0, 0.0));
    push_field(
        out,
        FieldHash::NodeGamma,
        6,
        &dword_value(6, 0.0_f32.to_bits()),
    );
    push_field(
        out,
        FieldHash::NodeRadius,
        6,
        &dword_value(6, radius.to_bits()),
    );
    push_field(
        out,
        FieldHash::NodeMaterial,
        5,
        &dword_value(5, (-1_i32) as u32),
    );
    push_field(out, FieldHash::NodeCriteria, 9, &string_value(criteria));
}

fn push_link(out: &mut Vec<u8>, first: u32, second: u32, link_type: u32) {
    push_field(
        out,
        FieldHash::LinkIdentifierPrimary,
        5,
        &dword_value(5, first),
    );
    push_field(
        out,
        FieldHash::LinkIdentifierSecondary,
        5,
        &dword_value(5, second),
    );
    push_field(out, FieldHash::LinkType, 5, &dword_value(5, link_type));
}

fn new_style_bytes(criteria: &str) -> Vec<u8> {
    let mut out = 0xffee_ddcc_u32.to_le_bytes().to_vec();
    let route = route_bytes();
    let mut buffer = vec![0, 10, 5];
    buffer.extend_from_slice(&(route.len() as u32).to_le_bytes());
    buffer.extend_from_slice(&route);

    push_field(
        &mut out,
        FieldHash::MaxNodes,
        5,
        &dword_value(5, CAPACITY as u32),
    );
    push_field(&mut out, FieldHash::RouteTable, 10, &buffer);
    push_node(&mut out, 1, 0.0, 0.5, "");
    push_node(&mut out, 2, 40960.0, 0.5, "NODECRITERIA_STAIR");
    push_node(&mut out, 3, 100.0, 1.0, criteria);
    push_link(&mut out, 1, 2, 1);
    push_link(&mut out, 2, 3, 1);

    out
}

fn push_legacy_node(out: &mut Vec<u8>, id: u32, x: f64, criteria: &str) {
    out.extend_from_slice(&dword_value(5, id));
    out.extend_from_slice(&vector_value(x, 0.0, 0.0));
    out.extend_from_slice(&dword_value(6, 0.0_f32.to_bits()));
    out.extend_from_slice(&dword_value(6, 0.5_f32.to_bits()));
    out.extend_from_slice(&string_value(criteria));
    out.extend_from_slice(&dword_value(5, 0));
    out.extend_from_slice(&dword_value(5, 0));
}

fn legacy_bytes() -> Vec<u8> {
    let mut out = Vec::new();

    for (tag, value) in [(5, 2_u32), (5, CAPACITY as u32), (5, 2_u32)] {
        out.extend_from_slice(&dword_value(tag, value));
    }

    push_legacy_node(&mut out, 1, 0.0, "");
    push_legacy_node(&mut out, 2, 40960.0, "NODECRITERIA_DOOR");

    for value in [2_u32, 1_u32, 1_u32, 2_u32, 1_u32, 1_u32] {
        out.extend_from_slice(&dword_value(5, value));
    }

    let mut full_route = sentinel_route();
    set_route_cell(&mut full_route, 1, 2, 2, 10.0);
    out.extend_from_slice(&[0, 10, 5]);
    out.extend_from_slice(&(full_route.len() as u32).to_le_bytes());
    out.extend_from_slice(&full_route);

    out
}

/// Builds one synthetic new-style AI graph record for navigation assertions.
fn new_style_graph(criteria: &str) -> AiGraphRecord {
    let bytes = new_style_bytes(criteria);
    let parsed = AiGraphFileRecord::builder()
        .input("graph.dat")
        .bytes(&bytes)
        .build()
        .expect("parse graph");

    AiGraphRecord {
        task: AiGraphTaskRecord {
            header: TaskHeader {
                raw_task_index: 0,
                task_id: 7,
                script_name: String::new(),
            },
            position: ObjectPosition {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            update: false,
            graph_data_flag: 1,
            declared_max_nodes: CAPACITY as i32,
            graph_data_reserved: 0,
            params: AiGraphRouteParams {
                cover_mid_offset: 1.0,
                cover_top_offset: 2.0,
                max_height_difference: 3.0,
                link_width: 0.3,
                link_ground_distance: 1.0,
                precise_links: false,
                precise_step: 0.05,
            },
        },
        file: parsed,
    }
}

#[test]
fn parses_new_style_graph_nodes_links_and_routes() {
    let graph = new_style_graph("NODECRITERIA_VIEW");

    assert_eq!(graph.file.capacity, CAPACITY as i32);
    assert_eq!(graph.nodes().len(), 3);
    assert_eq!(graph.file.links.len(), 2);
    assert!(graph.node(2).expect("node2").criteria.stair);
    assert!(graph.node(3).expect("node3").criteria.view);
    assert_eq!(
        graph
            .nearest_node(AiGraphPoint::new(0.0, 0.0, 0.0), false)
            .map(|nearest| nearest.node_id),
        Some(1)
    );
    assert_eq!(
        graph
            .nearest_node(AiGraphPoint::new(0.0, 0.0, 0.0), true)
            .map(|nearest| nearest.node_id),
        Some(3)
    );
    assert_eq!(graph.route_hops(1, 3), Some(vec![2, 3]));
    assert_eq!(graph.route_cell(1, 2).map(|cell| cell.next_node), Some(2));
    assert!(graph.route_hops(3, 2).is_none());
}

#[test]
fn rejects_graph_capacity_that_disagrees_with_declared_max_nodes() {
    let mut graph = new_style_graph("");

    validate_graph_capacity("graph.dat", &graph.task, &graph.file)
        .expect("matching declared capacity");
    graph.task.declared_max_nodes += 1;

    let error = validate_graph_capacity("graph.dat", &graph.task, &graph.file)
        .expect_err("mismatched declared capacity");

    assert_eq!(error.kind(), MissionErrorKind::MalformedGraphFile);
    assert!(error.reason().contains("declared max nodes"));
}

#[test]
fn parses_legacy_graph_and_rejects_malformed_files() {
    let legacy = AiGraphFileRecord::builder()
        .input("legacy.dat")
        .bytes(&legacy_bytes())
        .build()
        .expect("legacy parse");

    assert_eq!(legacy.capacity, CAPACITY as i32);
    assert_eq!(legacy.nodes.len(), 2);
    assert_eq!(legacy.links.len(), 2);
    assert!(legacy.nodes[1].criteria.door);

    let cell_index = CAPACITY * 2 + 1;

    assert_eq!(legacy.route_table[cell_index].next_node, 2);

    let mut truncated = new_style_bytes("");

    truncated.truncate(truncated.len() - 3);

    let error = AiGraphFileRecord::builder()
        .input("bad.dat")
        .bytes(&truncated)
        .build()
        .expect_err("truncated");
    assert_eq!(error.kind(), MissionErrorKind::MalformedGraphFile);

    let unknown = new_style_bytes("NODECRITERIA_UNKNOWN");
    let error = AiGraphFileRecord::builder()
        .input("criteria.dat")
        .bytes(&unknown)
        .build()
        .expect_err("unknown criteria");
    assert_eq!(error.kind(), MissionErrorKind::MalformedGraphFile);
}

#[test]
fn normalizes_large_cover_offsets_and_rejects_bad_route_metadata() {
    let mut params = AiGraphRouteParams {
        cover_mid_offset: 4096.0,
        cover_top_offset: 2048.0,
        max_height_difference: 3.0,
        link_width: 0.3,
        link_ground_distance: 1.0,
        precise_links: true,
        precise_step: 0.05,
    };
    params.normalize_script_write_scale();
    assert_eq!(params.cover_mid_offset, 1.0);
    assert_eq!(params.cover_top_offset, 0.5);

    let mut graph = new_style_graph("");
    graph.task.params.max_height_difference = -1.0;

    let error = validate_graph_capacity("graph.dat", &graph.task, &graph.file)
        .expect_err("negative route parameter");
    assert_eq!(error.kind(), MissionErrorKind::MalformedGraphFile);
    assert!(error.reason().contains("route parameters"));
}
