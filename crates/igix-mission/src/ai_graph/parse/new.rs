//! Tagged-field graph stream decoding for modern graph data files.

use std::collections::BTreeMap;

use super::super::{AiGraphFileRecord, AiGraphLinkRecord, AiGraphNodeRecord, AiNodeCriteria};
use super::cursor::{Cursor, NewValue};
use super::{FieldType, GraphFieldHash, MAX_CAPACITY, MAX_NODE_ID};
use crate::error::MissionError;

/// In-progress node staging for new-style node field groups.
#[derive(Default)]
struct NodeStaging {
    /// Staged node id.
    id: Option<i32>,

    /// Staged local position.
    position: Option<super::super::AiGraphPoint>,

    /// Staged gamma angle.
    gamma: Option<f32>,

    /// Staged radius.
    radius: Option<f32>,

    /// Staged material id.
    material: Option<i32>,
}

/// In-progress link staging for new-style link field groups.
#[derive(Default)]
struct LinkStaging {
    /// Staged first endpoint.
    first: Option<i32>,

    /// Staged second endpoint.
    second: Option<i32>,
}

/// New-style parse scratch state.
struct NewState {
    /// Declared dense capacity.
    capacity: Option<i32>,

    /// Raw route-table buffer before cell decoding.
    route_bytes: Option<Vec<u8>>,

    /// Nodes collected by dense id.
    nodes: BTreeMap<i32, AiGraphNodeRecord>,

    /// Decoded links.
    links: Vec<AiGraphLinkRecord>,

    /// Active node staging record.
    staging: NodeStaging,

    /// Active link staging record.
    link_staging: LinkStaging,
}

impl NewState {
    /// Creates empty new-style parse state.
    fn new() -> Self {
        Self {
            capacity: None,
            route_bytes: None,
            nodes: BTreeMap::new(),
            links: Vec::new(),
            staging: NodeStaging::default(),
            link_staging: LinkStaging::default(),
        }
    }
}

/// Reads one new-style value token after validating its field type.
fn read_new_value(
    cursor: &mut Cursor<'_>,
    field_type: FieldType,
) -> Result<NewValue, MissionError> {
    if field_type.is_dword() {
        let value = cursor.tagged_dword(
            &[super::cursor::TokenTag::from_field_type(field_type)],
            "graph dword",
        )?;

        return Ok(NewValue::U32 { value });
    }

    match field_type {
        FieldType::Vector => Ok(NewValue::Vec3 {
            value: cursor.tagged_vector()?,
        }),
        FieldType::String => Ok(NewValue::Str {
            value: cursor.tagged_string()?,
        }),
        FieldType::Buffer => Ok(NewValue::Buffer {
            value: cursor.tagged_buffer()?,
        }),
        FieldType::Word => Ok(NewValue::U32 {
            value: u32::from(cursor.tagged_word()?),
        }),
        FieldType::Byte => Ok(NewValue::U32 {
            value: u32::from(cursor.tagged_byte()?),
        }),
        other => Err(cursor.error(format!("unsupported graph field type {}", other as u8))),
    }
}

/// Extracts one unsigned value or fails with a type mismatch.
fn expect_u32(value: NewValue, label: &str, cursor: &Cursor<'_>) -> Result<u32, MissionError> {
    match value {
        NewValue::U32 { value } => Ok(value),
        _ => Err(cursor.error(format!("{label}: expected dword value"))),
    }
}

/// Extracts one signed integer from a raw dword value.
fn expect_i32(value: NewValue, label: &str, cursor: &Cursor<'_>) -> Result<i32, MissionError> {
    Ok(expect_u32(value, label, cursor)? as i32)
}

/// Extracts one float from raw dword bits or fails with a type mismatch.
fn expect_f32_bits(value: NewValue, label: &str, cursor: &Cursor<'_>) -> Result<f32, MissionError> {
    Ok(f32::from_bits(expect_u32(value, label, cursor)?))
}

/// Completes one staged new-style node and validates its dense id.
fn finish_new_node(
    state: &mut NewState,
    criteria_name: &str,
    cursor: &Cursor<'_>,
) -> Result<(), MissionError> {
    let staging = std::mem::take(&mut state.staging);
    let id = staging
        .id
        .ok_or_else(|| cursor.error("node criteria without id"))?;
    let position = staging
        .position
        .ok_or_else(|| cursor.error("node missing tNodePosition"))?;
    let gamma = staging
        .gamma
        .ok_or_else(|| cursor.error("node missing vNodeGamma"))?;
    let radius = staging
        .radius
        .ok_or_else(|| cursor.error("node missing vNodeRadius"))?;
    let material = staging.material.unwrap_or(-1);
    let criteria = AiNodeCriteria::from_name(criteria_name)
        .ok_or_else(|| cursor.error(format!("unknown node criteria '{criteria_name}'")))?;
    let capacity = state
        .capacity
        .ok_or_else(|| cursor.error("node appeared before nMaxNodes"))?;

    validate_node_id(id, capacity, cursor)?;

    if state.nodes.contains_key(&id) {
        return Err(cursor.error(format!("duplicate graph node id {id}")));
    }

    state.nodes.insert(
        id,
        AiGraphNodeRecord {
            id,
            gamma,
            radius,
            material,
            local_position: position,
            criteria,
        },
    );

    Ok(())
}

/// Validates one dense graph node identifier against capacity.
fn validate_node_id(id: i32, capacity: i32, cursor: &Cursor<'_>) -> Result<(), MissionError> {
    if id <= 0 || id > MAX_NODE_ID || id >= capacity {
        return Err(cursor.error(format!("graph node id {id} outside 1..{capacity}")));
    }

    Ok(())
}

/// Validates and appends one decoded graph link.
fn push_link(
    state: &mut NewState,
    first: i32,
    second: i32,
    link_type: i32,
    cursor: &Cursor<'_>,
) -> Result<(), MissionError> {
    if !state.nodes.contains_key(&first) || !state.nodes.contains_key(&second) {
        return Err(cursor.error(format!(
            "graph link {first}-{second} references missing node"
        )));
    }

    state.links.push(AiGraphLinkRecord {
        from: first,
        to: second,
        link_type,
    });

    Ok(())
}

/// Decodes one node-field staging update from the new-style stream.
fn apply_node_field(
    state: &mut NewState,
    hash: GraphFieldHash,
    value: NewValue,
    cursor: &Cursor<'_>,
) -> Result<(), MissionError> {
    match hash {
        GraphFieldHash::NodeId => {
            if state.staging.id.is_some() {
                return Err(cursor.error("graph node missing nNodeCriteria"));
            }

            state.staging = NodeStaging {
                id: Some(expect_i32(value, "nNodeID", cursor)?),
                ..NodeStaging::default()
            };
        }
        GraphFieldHash::NodePosition => {
            let NewValue::Vec3 { value: position } = value else {
                return Err(cursor.error("tNodePosition: expected vector"));
            };

            state.staging.position = Some(position);
        }
        GraphFieldHash::NodeGamma => {
            state.staging.gamma = Some(expect_f32_bits(value, "vNodeGamma", cursor)?);
        }
        GraphFieldHash::NodeRadius => {
            state.staging.radius = Some(expect_f32_bits(value, "vNodeRadius", cursor)?);
        }
        GraphFieldHash::NodeMaterial => {
            state.staging.material = Some(expect_i32(value, "nNodeMaterial", cursor)?);
        }
        GraphFieldHash::NodeCriteria => {
            let NewValue::Str { value: name } = value else {
                return Err(cursor.error("nNodeCriteria: expected string"));
            };

            finish_new_node(state, &name, cursor)?;
        }
        _ => return Err(cursor.error("unexpected node field hash")),
    }

    Ok(())
}

/// Decodes one link field staging update from the new-style stream.
fn apply_link_field(
    state: &mut NewState,
    hash: GraphFieldHash,
    value: NewValue,
    cursor: &Cursor<'_>,
) -> Result<(), MissionError> {
    let promoted = expect_i32(value, "link field", cursor)?;

    match hash {
        GraphFieldHash::LinkIdentifierPrimary => {
            state.link_staging = LinkStaging {
                first: Some(promoted),
                second: None,
            };
        }
        GraphFieldHash::LinkIdentifierSecondary => {
            if state.link_staging.first.is_none() || state.link_staging.second.is_some() {
                return Err(cursor.error("nLinkID2 without matching nLinkID1"));
            }

            state.link_staging.second = Some(promoted);
        }
        GraphFieldHash::LinkType => {
            let first = state
                .link_staging
                .first
                .take()
                .ok_or_else(|| cursor.error("eLinkType without nLinkID1"))?;
            let second = state
                .link_staging
                .second
                .take()
                .ok_or_else(|| cursor.error("eLinkType without nLinkID2"))?;

            push_link(state, first, second, promoted, cursor)?;
        }
        _ => return Err(cursor.error("unexpected link field hash")),
    }

    Ok(())
}

/// Checks one node field's declared field type against the stream token.
fn check_node_field_type(
    hash: GraphFieldHash,
    field_type: FieldType,
    cursor: &Cursor<'_>,
) -> Result<(), MissionError> {
    let expected = match hash {
        GraphFieldHash::NodeId | GraphFieldHash::NodeMaterial => FieldType::DwordB,
        GraphFieldHash::NodePosition => FieldType::Vector,
        GraphFieldHash::NodeGamma | GraphFieldHash::NodeRadius => FieldType::DwordC,
        GraphFieldHash::NodeCriteria => FieldType::String,
        _ => return Err(cursor.error("unknown graph node field")),
    };

    if field_type != expected {
        return Err(cursor.error("graph node field type mismatch"));
    }

    Ok(())
}

/// Decodes one new-style field value into graph builder state.
fn apply_new_field(
    state: &mut NewState,
    hash: GraphFieldHash,
    field_type: FieldType,
    cursor: &mut Cursor<'_>,
) -> Result<(), MissionError> {
    let value = read_new_value(cursor, field_type)?;

    match hash {
        GraphFieldHash::MaxNodes if field_type == FieldType::DwordB => {
            let capacity = expect_i32(value, "nMaxNodes", cursor)?;

            if !(1..=MAX_CAPACITY).contains(&capacity) {
                return Err(cursor.error(format!("nMaxNodes {capacity} outside range")));
            }

            state.capacity = Some(capacity);
        }
        GraphFieldHash::RouteTable if field_type == FieldType::Buffer => {
            let NewValue::Buffer { value: bytes } = value else {
                return Err(cursor.error("RouteTable: expected buffer"));
            };

            state.route_bytes = Some(bytes);
        }
        GraphFieldHash::NodeId
        | GraphFieldHash::NodePosition
        | GraphFieldHash::NodeGamma
        | GraphFieldHash::NodeRadius
        | GraphFieldHash::NodeMaterial
        | GraphFieldHash::NodeCriteria => {
            check_node_field_type(hash, field_type, cursor)?;
            apply_node_field(state, hash, value, cursor)?;
        }
        GraphFieldHash::LinkIdentifierPrimary
        | GraphFieldHash::LinkIdentifierSecondary
        | GraphFieldHash::LinkType
            if field_type == FieldType::DwordB =>
        {
            apply_link_field(state, hash, value, cursor)?;
        }
        _ => return Err(cursor.error("graph field type mismatch")),
    }

    Ok(())
}

impl AiGraphFileRecord {
    /// Parses a complete new-style tagged-field graph stream.
    pub(super) fn parse_new_style(cursor: &mut Cursor<'_>) -> Result<Self, MissionError> {
        let mut state = NewState::new();

        while cursor.remaining() > 0 {
            let raw_hash = cursor.field_hash()?;
            let hash = GraphFieldHash::from_raw(raw_hash).ok_or_else(|| {
                cursor.error(format!("unknown graph field hash 0x{raw_hash:08x}"))
            })?;
            let raw_type = cursor.field_type()?;
            let field_type = FieldType::from_raw(raw_type)
                .ok_or_else(|| cursor.error(format!("unknown graph field type {raw_type}")))?;

            apply_new_field(&mut state, hash, field_type, cursor)?;
        }

        if state.staging.id.is_some() {
            return Err(cursor.error("graph stream ended inside node record"));
        }

        if state.link_staging.first.is_some() {
            return Err(cursor.error("graph stream ended inside link record"));
        }

        Self::finish(
            cursor.input,
            0,
            state.capacity,
            state.route_bytes,
            state.nodes,
            state.links,
        )
    }
}
