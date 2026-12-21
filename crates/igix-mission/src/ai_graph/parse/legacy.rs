//! Fixed-layout graph stream decoding for older graph data files.

use std::collections::BTreeMap;

use super::super::{AiGraphFileRecord, AiGraphLinkRecord, AiGraphNodeRecord, AiNodeCriteria};
use super::MAX_CAPACITY;
use super::cursor::{Cursor, TokenTag};
use crate::error::MissionError;

/// Bytes consumed by one legacy pair-list dword pair.
const LEGACY_PAIR_BYTES: usize = 10;

/// Bytes consumed by one legacy link triple.
const LEGACY_LINK_BYTES: usize = 15;

/// Number of node-created pair lists emitted after each legacy node.
const LEGACY_PAIR_LISTS: usize = 2;

/// Reads one legacy tagged 32-bit signed integer.
fn legacy_i32(cursor: &mut Cursor<'_>, label: &str) -> Result<i32, MissionError> {
    let tags = [TokenTag::DwordA, TokenTag::DwordB, TokenTag::Float];

    Ok(cursor.tagged_dword(&tags, label)? as i32)
}

/// Reads one legacy tagged dword count and validates non-negativity.
fn legacy_count(cursor: &mut Cursor<'_>, label: &str) -> Result<i32, MissionError> {
    let value = legacy_i32(cursor, label)?;

    if value < 0 {
        return Err(cursor.error(format!("{label} is negative")));
    }

    Ok(value)
}

/// Validates one dense legacy node identifier against capacity.
fn validate_legacy_node_id(
    id: i32,
    capacity: i32,
    cursor: &Cursor<'_>,
) -> Result<(), MissionError> {
    if id <= 0 || id >= capacity {
        return Err(cursor.error(format!("legacy graph node id {id} outside 1..{capacity}")));
    }

    Ok(())
}

/// Skips the two legacy node-created list payloads after each node.
fn skip_node_pair_lists(cursor: &mut Cursor<'_>) -> Result<(), MissionError> {
    for _ in 0..LEGACY_PAIR_LISTS {
        let count = usize::try_from(legacy_count(cursor, "node list count")?)
            .map_err(|_| cursor.error("node list count overflow"))?;

        if count > cursor.remaining() / LEGACY_PAIR_BYTES {
            return Err(cursor.error("node list count exceeds remaining bytes"));
        }

        for _ in 0..count {
            let _first = legacy_i32(cursor, "node list first")?;
            let _second = legacy_i32(cursor, "node list second")?;
        }
    }

    Ok(())
}

/// Reads one legacy node record including node-created pair lists.
fn read_legacy_node(
    cursor: &mut Cursor<'_>,
    capacity: i32,
) -> Result<AiGraphNodeRecord, MissionError> {
    let id = legacy_i32(cursor, "node id")?;
    let position = cursor.tagged_vector()?;
    let gamma = cursor.tagged_float()?;
    let radius = cursor.tagged_float()?;

    validate_legacy_node_id(id, capacity, cursor)?;

    if cursor.peek() == Some(TokenTag::Float.wire()) {
        let _extra = cursor.tagged_float()?;
    }

    let material = if cursor.peek() == Some(TokenTag::DwordB.wire()) {
        legacy_i32(cursor, "node material")?
    } else {
        -1
    };
    let criteria_name = cursor.tagged_string()?;
    let criteria = AiNodeCriteria::from_name(&criteria_name)
        .ok_or_else(|| cursor.error(format!("unknown node criteria '{criteria_name}'")))?;

    skip_node_pair_lists(cursor)?;

    Ok(AiGraphNodeRecord {
        id,
        gamma,
        radius,
        material,
        local_position: position,
        criteria,
    })
}

/// Reads all legacy nodes and validates duplicate ids.
fn read_legacy_nodes(
    cursor: &mut Cursor<'_>,
    node_count: i32,
    capacity: i32,
) -> Result<BTreeMap<i32, AiGraphNodeRecord>, MissionError> {
    let mut nodes = BTreeMap::new();

    for _ in 0..node_count {
        let node = read_legacy_node(cursor, capacity)?;

        if nodes.insert(node.id, node).is_some() {
            return Err(cursor.error("duplicate legacy graph node id"));
        }
    }

    Ok(nodes)
}

/// Reads all legacy links and validates endpoint references.
fn read_legacy_links(
    cursor: &mut Cursor<'_>,
    link_count: i32,
    nodes: &BTreeMap<i32, AiGraphNodeRecord>,
) -> Result<Vec<AiGraphLinkRecord>, MissionError> {
    let link_count =
        usize::try_from(link_count).map_err(|_| cursor.error("legacy link count out of range"))?;

    if link_count > cursor.remaining() / LEGACY_LINK_BYTES {
        return Err(cursor.error("legacy link count exceeds remaining bytes"));
    }

    let mut links = Vec::with_capacity(link_count);

    for _ in 0..link_count {
        let first = legacy_i32(cursor, "link id A")?;
        let second = legacy_i32(cursor, "link id B")?;
        let link_type = legacy_i32(cursor, "link type")?;

        if !nodes.contains_key(&first) || !nodes.contains_key(&second) {
            return Err(cursor.error("legacy graph link references missing node"));
        }

        links.push(AiGraphLinkRecord {
            from: first,
            to: second,
            link_type,
        });
    }

    Ok(links)
}

impl AiGraphFileRecord {
    /// Parses a complete legacy fixed-layout graph stream.
    pub(super) fn parse_legacy(cursor: &mut Cursor<'_>) -> Result<Self, MissionError> {
        let node_count = legacy_count(cursor, "node count")?;
        let capacity = legacy_count(cursor, "node capacity")?;
        let link_count = legacy_count(cursor, "link count")?;

        if !(1..=MAX_CAPACITY).contains(&capacity) || node_count > capacity {
            return Err(cursor.error("legacy graph capacity or node count outside range"));
        }

        let nodes = read_legacy_nodes(cursor, node_count, capacity)?;
        let links = read_legacy_links(cursor, link_count, &nodes)?;
        let route_offset = cursor.offset;
        let route_bytes = cursor.tagged_buffer()?;

        if cursor.remaining() != 0 {
            return Err(cursor.error("trailing bytes after legacy graph route table"));
        }

        Self::finish(
            cursor.input,
            route_offset,
            Some(capacity),
            Some(route_bytes),
            nodes,
            links,
        )
    }
}
