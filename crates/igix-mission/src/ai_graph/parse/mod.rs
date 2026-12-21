//! Fail-closed decoders for new-style and legacy graph stream files.

mod cursor;
mod legacy;
mod new;

use std::collections::BTreeMap;

use crate::error::{MissionError, MissionErrorKind};

use super::{AiGraphFileRecord, AiGraphLinkRecord, AiGraphNodeRecord, AiRouteCell};

use cursor::Cursor;

/// Magic word selecting the tagged-field new-style graph stream.
pub(super) const NEW_MAGIC: u32 = 0xffee_ddcc;

/// Largest accepted dense node capacity.
pub(super) const MAX_CAPACITY: i32 = 1000;

/// Highest accepted dense node identifier.
pub(super) const MAX_NODE_ID: i32 = 999;

/// Bytes per precomputed route-table cell.
const ROUTE_CELL_BYTES: usize = 8;

/// Sentinel cost for unreachable route cells.
pub(super) const UNREACHABLE_COST: f32 = -1.0;

/// Closed set of graph field-name hashes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub(super) enum GraphFieldHash {
    /// `nMaxNodes` dense capacity.
    MaxNodes = 0x000d_3ae6,

    /// Precomputed `RouteTable` buffer.
    RouteTable = 0x000f_de0d,

    /// `nNodeID` node identifier.
    NodeId = 0x0007_35ce,

    /// `tNodePosition` local position vector.
    NodePosition = 0x001d_4295,

    /// `vNodeGamma` gamma float bits.
    NodeGamma = 0x000f_7e9c,

    /// `vNodeRadius` radius float bits.
    NodeRadius = 0x0014_3023,

    /// `nNodeMaterial` material id.
    NodeMaterial = 0x001b_b629,

    /// `nNodeCriteria` criteria symbol string.
    NodeCriteria = 0x001b_d3e5,

    /// `nLinkID1` first link endpoint.
    LinkIdentifierPrimary = 0x0009_104a,

    /// `nLinkID2` second link endpoint.
    LinkIdentifierSecondary = 0x0009_18f6,

    /// `eLinkType` link type code.
    LinkType = 0x000d_a923,
}

impl GraphFieldHash {
    /// Converts one stream hash word into its known closed-set field.
    pub(super) fn from_raw(raw: u32) -> Option<Self> {
        [
            Self::MaxNodes,
            Self::RouteTable,
            Self::NodeId,
            Self::NodePosition,
            Self::NodeGamma,
            Self::NodeRadius,
            Self::NodeMaterial,
            Self::NodeCriteria,
            Self::LinkIdentifierPrimary,
            Self::LinkIdentifierSecondary,
            Self::LinkType,
        ]
        .into_iter()
        .find(|field| *field as u32 == raw)
    }
}

/// Closed set of graph field type discriminants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum FieldType {
    /// Tagged byte value.
    Byte = 0,

    /// Tagged 16-bit word value.
    Word = 2,

    /// Tagged 32-bit value written with tag four.
    DwordA = 4,

    /// Tagged 32-bit value written with tag five.
    DwordB = 5,

    /// Tagged 32-bit float bits written with tag six.
    DwordC = 6,

    /// Tagged three-double vector.
    Vector = 8,

    /// Tagged string.
    String = 9,

    /// Tagged raw buffer.
    Buffer = 10,
}

impl FieldType {
    /// Converts one stream field type byte into its closed-set variant.
    pub(super) fn from_raw(raw: u8) -> Option<Self> {
        [
            Self::Byte,
            Self::Word,
            Self::DwordA,
            Self::DwordB,
            Self::DwordC,
            Self::Vector,
            Self::String,
            Self::Buffer,
        ]
        .into_iter()
        .find(|field| *field as u8 == raw)
    }

    /// Reports whether this field type carries a 32-bit dword payload.
    pub(super) fn is_dword(self) -> bool {
        matches!(self, Self::DwordA | Self::DwordB | Self::DwordC)
    }
}

#[bon::bon]
impl AiGraphFileRecord {
    /// Parses one graph file in new-style tagged or legacy fixed layout.
    #[builder(start_fn = builder, finish_fn = build)]
    pub fn parse(input: &str, bytes: &[u8]) -> Result<Self, MissionError> {
        let mut cursor = Cursor::new(input, bytes);

        if bytes.len() >= 4 && cursor.u32_le()? == NEW_MAGIC {
            Self::parse_new_style(&mut cursor)
        } else {
            cursor.offset = 0;

            Self::parse_legacy(&mut cursor)
        }
    }

    /// Validates decoded route bytes and assembles one complete graph file.
    pub(super) fn finish(
        input: &str,
        route_offset: usize,
        capacity: Option<i32>,
        route_bytes: Option<Vec<u8>>,
        nodes: BTreeMap<i32, AiGraphNodeRecord>,
        links: Vec<AiGraphLinkRecord>,
    ) -> Result<Self, MissionError> {
        let capacity = capacity.ok_or_else(|| {
            MissionError::malformed_graph(input, 0, "graph file missing capacity")
        })?;
        let route_bytes = route_bytes.ok_or_else(|| {
            MissionError::malformed_graph(input, 0, "graph file missing route table")
        })?;
        let route_table = decode_route_table(input, route_offset, capacity, &route_bytes, &nodes)?;

        Ok(Self {
            capacity,
            nodes: nodes.into_values().collect(),
            links,
            route_table,
        })
    }
}

impl MissionError {
    /// Builds one malformed-graph error with explicit input path and offset.
    pub(crate) fn malformed_graph(input: &str, offset: usize, reason: impl Into<String>) -> Self {
        Self::at(MissionErrorKind::MalformedGraphFile, input, offset, reason)
    }
}

/// Converts graph capacity into a validated route-table cell count.
fn route_table_cell_count(
    input: &str,
    route_offset: usize,
    capacity: i32,
) -> Result<usize, MissionError> {
    let capacity = usize::try_from(capacity).map_err(|_| {
        MissionError::malformed_graph(input, route_offset, "invalid graph capacity")
    })?;

    capacity.checked_mul(capacity).ok_or_else(|| {
        MissionError::malformed_graph(input, route_offset, "route table size overflow")
    })
}

/// Decodes one route-table cell from its byte offset in the route buffer.
fn decode_route_cell(bytes: &[u8], offset: usize) -> AiRouteCell {
    let next_node = i32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ]);
    let cost = f32::from_le_bytes([
        bytes[offset + 4],
        bytes[offset + 5],
        bytes[offset + 6],
        bytes[offset + 7],
    ]);

    AiRouteCell { next_node, cost }
}

/// Decodes and validates every precomputed route-table cell.
fn decode_route_table(
    input: &str,
    route_offset: usize,
    capacity: i32,
    bytes: &[u8],
    nodes: &BTreeMap<i32, AiGraphNodeRecord>,
) -> Result<Vec<AiRouteCell>, MissionError> {
    let cell_count = route_table_cell_count(input, route_offset, capacity)?;
    let expected = cell_count.checked_mul(ROUTE_CELL_BYTES).ok_or_else(|| {
        MissionError::malformed_graph(input, route_offset, "route table byte size overflow")
    })?;

    if bytes.len() != expected {
        return Err(MissionError::malformed_graph(
            input,
            route_offset,
            format!("route table has {} bytes, expected {expected}", bytes.len()),
        ));
    }

    let mut cells = Vec::with_capacity(cell_count);

    for index in 0..cell_count {
        let offset = index * ROUTE_CELL_BYTES;
        let cell = decode_route_cell(bytes, offset);

        validate_route_cell(
            input,
            route_offset + offset,
            cell.next_node,
            cell.cost,
            nodes,
        )?;
        cells.push(cell);
    }

    Ok(cells)
}

/// Validates one decoded route cell against node ids and sentinels.
fn validate_route_cell(
    input: &str,
    offset: usize,
    next: i32,
    cost: f32,
    nodes: &BTreeMap<i32, AiGraphNodeRecord>,
) -> Result<(), MissionError> {
    if next == -1 {
        return if cost == UNREACHABLE_COST {
            Ok(())
        } else {
            Err(MissionError::malformed_graph(
                input,
                offset,
                "route sentinel has non-sentinel cost",
            ))
        };
    }

    if !nodes.contains_key(&next) {
        return Err(MissionError::malformed_graph(
            input,
            offset,
            format!("route cell next node {next} does not exist"),
        ));
    }

    if !cost.is_finite() || cost < 0.0 {
        return Err(MissionError::malformed_graph(
            input,
            offset,
            format!("route cell has invalid cost {cost}"),
        ));
    }

    Ok(())
}
