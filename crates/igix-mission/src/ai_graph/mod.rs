//! AIGraph task metadata, graph-file loading and navigation queries.

pub(crate) mod parse;
pub(crate) mod task;

use igix_assets::DataRoot;

use crate::TaskType;
use crate::error::MissionError;
use crate::extractor::MissionData;
use crate::value::{ObjectPosition, TaskHeader};

/// Raw units per metre used by graph node radii and route costs.
const RAW_UNITS_PER_METRE: f64 = 4096.0;

/// Decoded node criteria bitset names from the graph stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AiNodeCriteria {
    /// Node is tagged `NODECRITERIA_DOOR`.
    pub door: bool,

    /// Node is tagged `NODECRITERIA_VIEW`.
    pub view: bool,

    /// Node is tagged `NODECRITERIA_STAIR`.
    pub stair: bool,
}

impl AiNodeCriteria {
    /// Converts one script criteria symbol into its decoded bit.
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        match name {
            "" => Some(Self::default()),
            "NODECRITERIA_DOOR" => Some(Self {
                door: true,
                ..Self::default()
            }),
            "NODECRITERIA_VIEW" => Some(Self {
                view: true,
                ..Self::default()
            }),
            "NODECRITERIA_STAIR" => Some(Self {
                stair: true,
                ..Self::default()
            }),
            _ => None,
        }
    }
}

/// Selected nearest graph node and its raw radius-adjusted score.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AiGraphNearestNode {
    /// Dense node identifier chosen by the search.
    pub node_id: i32,

    /// Raw radius-adjusted distance score used for comparison.
    pub score: f64,
}

/// Position in raw graph coordinates with f64 precision.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AiGraphPoint {
    /// Raw X component.
    pub x: f64,

    /// Raw Y component.
    pub y: f64,

    /// Raw Z component.
    pub z: f64,
}

impl AiGraphPoint {
    /// Creates one raw graph point from scalar components.
    pub(crate) fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// Returns the Euclidean distance to another raw graph point.
    fn distance(self, other: Self) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;

        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

/// Route-authoring parameters stored on an `AIGraph` task.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AiGraphRouteParams {
    /// Node cover mid offset.
    pub cover_mid_offset: f64,

    /// Node cover top offset.
    pub cover_top_offset: f64,

    /// Maximum height difference between linked nodes.
    pub max_height_difference: f64,

    /// Width of node links.
    pub link_width: f64,

    /// Maximum authored distance in raw units from node links to the ground.
    pub link_ground_distance: f64,

    /// Whether the precise slow link method is enabled.
    pub precise_links: bool,

    /// Step value used by the precise link method.
    pub precise_step: f64,
}

/// Typed `AIGraph` task metadata extracted from `Task_New` arguments.
#[derive(Debug, Clone, PartialEq)]
pub struct AiGraphTaskRecord {
    /// Raw task metadata.
    pub header: TaskHeader,

    /// Authored raw graph position.
    pub position: ObjectPosition,

    /// Authored `Update` push-button state.
    pub update: bool,

    /// Authored graph-data exported node count.
    pub graph_data_nodes: i32,

    /// Maximum node count declared in the graph data field.
    pub declared_max_nodes: i32,

    /// Authored graph-data exported link count.
    pub graph_data_links: i32,

    /// Route-authoring parameters.
    pub params: AiGraphRouteParams,
}

/// One graph node decoded from a graph file.
#[derive(Debug, Clone, PartialEq)]
pub struct AiGraphNodeRecord {
    /// Dense node identifier.
    pub id: i32,

    /// Node gamma angle.
    pub gamma: f32,

    /// Node radius in raw-scale metres.
    pub radius: f32,

    /// Collision material identifier or `-1`.
    pub material: i32,

    /// Node position relative to the graph origin in raw units.
    pub local_position: AiGraphPoint,

    /// Decoded criteria flags.
    pub criteria: AiNodeCriteria,
}

/// One undirected adjacency link decoded from a graph file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiGraphLinkRecord {
    /// First endpoint node id.
    pub from: i32,

    /// Second endpoint node id.
    pub to: i32,

    /// Authored link type code.
    pub link_type: i32,
}

/// One precomputed route-table cell `(next node, cost)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AiRouteCell {
    /// Next node toward the destination column, or `-1` when unreachable.
    pub next_node: i32,

    /// Route cost in raw units, or `-1.0` when unreachable.
    pub cost: f32,
}

/// Decoded graph file contents before pairing with task metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct AiGraphFileRecord {
    /// Node capacity used by the dense node and route tables.
    pub capacity: i32,

    /// Decoded nodes sorted by id.
    pub nodes: Vec<AiGraphNodeRecord>,

    /// Decoded undirected links.
    pub links: Vec<AiGraphLinkRecord>,

    /// Column-major capacity-squared route table.
    pub route_table: Vec<AiRouteCell>,
}

/// Complete loaded AI navigation graph paired with its task metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct AiGraphRecord {
    /// Typed task metadata extracted from the mission bootstrap script.
    pub task: AiGraphTaskRecord,

    /// Decoded contents of the matching graph data file.
    pub file: AiGraphFileRecord,
}

impl AiGraphRecord {
    /// Returns the script task id owning this graph.
    #[must_use]
    pub fn task_id(&self) -> i32 {
        self.task.header.task_id
    }

    /// Returns all decoded nodes sorted by dense id.
    #[must_use]
    pub fn nodes(&self) -> &[AiGraphNodeRecord] {
        &self.file.nodes
    }

    /// Finds one node by its dense identifier.
    #[must_use]
    pub fn node(&self, id: i32) -> Option<&AiGraphNodeRecord> {
        self.file
            .nodes
            .binary_search_by_key(&id, |node| node.id)
            .ok()
            .map(|index| &self.file.nodes[index])
    }

    /// Computes one node's raw world position by adding the graph origin.
    #[must_use]
    pub fn node_world_raw(&self, id: i32) -> Option<AiGraphPoint> {
        self.node(id).map(|node| self.node_raw(node))
    }

    /// Computes one node record's raw world position.
    fn node_raw(&self, node: &AiGraphNodeRecord) -> AiGraphPoint {
        let origin = self.task.position;

        AiGraphPoint::new(
            f64::from(origin.x) + node.local_position.x,
            f64::from(origin.y) + node.local_position.y,
            f64::from(origin.z) + node.local_position.z,
        )
    }

    /// Finds the closest non-view node using the retail radius-adjusted score.
    #[must_use]
    pub fn nearest_node(
        &self,
        world_raw: AiGraphPoint,
        include_view: bool,
    ) -> Option<AiGraphNearestNode> {
        let mut best: Option<AiGraphNearestNode> = None;

        for node in self.nodes() {
            if !include_view && node.criteria.view {
                continue;
            }

            let position = self.node_raw(node);
            let score = position.distance(world_raw) - f64::from(node.radius) * RAW_UNITS_PER_METRE;

            if best.is_none_or(|previous| score < previous.score) {
                best = Some(AiGraphNearestNode {
                    node_id: node.id,
                    score,
                });
            }
        }

        best
    }

    /// Returns one valid route cell for source and destination node ids.
    #[must_use]
    pub fn route_cell(&self, from: i32, to: i32) -> Option<AiRouteCell> {
        if from < 0 || to < 0 || from >= self.file.capacity || to >= self.file.capacity {
            return None;
        }

        let capacity = usize::try_from(self.file.capacity).ok()?;
        let index = capacity * usize::try_from(to).ok()? + usize::try_from(from).ok()?;
        let cell = *self.file.route_table.get(index)?;

        (cell.next_node != -1).then_some(cell)
    }

    /// Builds the node-id hop sequence after `from` ending at `to`.
    #[must_use]
    pub fn route_hops(&self, from: i32, to: i32) -> Option<Vec<i32>> {
        if self.node(from).is_none() || self.node(to).is_none() {
            return None;
        }

        if from == to {
            return Some(Vec::new());
        }

        let limit = usize::try_from(self.file.capacity).ok()?.max(1);
        let mut hops = Vec::new();
        let mut current = from;

        for _ in 0..limit {
            let cell = self.route_cell(current, to)?;

            self.node(cell.next_node)?;
            hops.push(cell.next_node);

            if cell.next_node == to {
                return Some(hops);
            }

            current = cell.next_node;
        }

        None
    }
}

/// Validates graph capacity, nodes, links and authored route parameters.
pub(crate) fn validate_graph_capacity(
    input: &str,
    task: &AiGraphTaskRecord,
    file: &AiGraphFileRecord,
) -> Result<(), MissionError> {
    if file.capacity != task.declared_max_nodes {
        return Err(MissionError::without_offset(
            crate::MissionErrorKind::MalformedGraphFile,
            input,
            format!(
                "graph capacity {} does not match declared max nodes {}",
                file.capacity, task.declared_max_nodes
            ),
        ));
    }

    if file.capacity <= 0 || file.nodes.len() > usize::try_from(file.capacity).unwrap_or(0) {
        return Err(MissionError::without_offset(
            crate::MissionErrorKind::MalformedGraphFile,
            input,
            "graph node count exceeds declared capacity",
        ));
    }

    validate_declared_counts(input, task, file)?;
    validate_graph_entries(input, file)?;
    validate_route_params(input, &task.params)?;

    Ok(())
}

/// Validates authored graph-data node and link counts against loaded entries.
fn validate_declared_counts(
    input: &str,
    task: &AiGraphTaskRecord,
    file: &AiGraphFileRecord,
) -> Result<(), MissionError> {
    if task.graph_data_nodes >= 0
        && usize::try_from(task.graph_data_nodes).ok() != Some(file.nodes.len())
    {
        return Err(MissionError::without_offset(
            crate::MissionErrorKind::MalformedGraphFile,
            input,
            format!(
                "graph node count {} does not match declared graph data nodes {}",
                file.nodes.len(),
                task.graph_data_nodes
            ),
        ));
    }

    if task.graph_data_links >= 0
        && usize::try_from(task.graph_data_links).ok() != Some(file.links.len())
    {
        return Err(MissionError::without_offset(
            crate::MissionErrorKind::MalformedGraphFile,
            input,
            format!(
                "graph link count {} does not match declared graph data links {}",
                file.links.len(),
                task.graph_data_links
            ),
        ));
    }

    Ok(())
}

/// Validates node ids and link endpoints against the declared graph capacity.
fn validate_graph_entries(input: &str, file: &AiGraphFileRecord) -> Result<(), MissionError> {
    for node in &file.nodes {
        if node.id < 0 || node.id >= file.capacity {
            return Err(MissionError::without_offset(
                crate::MissionErrorKind::MalformedGraphFile,
                input,
                format!(
                    "graph node id {} is outside capacity {}",
                    node.id, file.capacity
                ),
            ));
        }
    }

    for link in &file.links {
        if link.from < 0 || link.from >= file.capacity || link.to < 0 || link.to >= file.capacity {
            return Err(MissionError::without_offset(
                crate::MissionErrorKind::MalformedGraphFile,
                input,
                format!(
                    "graph link {}..{} is outside capacity {}",
                    link.from, link.to, file.capacity
                ),
            ));
        }
    }

    Ok(())
}

/// Validates authored route-authoring parameters for finite non-negative values.
fn validate_route_params(input: &str, params: &AiGraphRouteParams) -> Result<(), MissionError> {
    let values = [
        params.cover_mid_offset,
        params.cover_top_offset,
        params.max_height_difference,
        params.link_width,
        params.link_ground_distance,
        params.precise_step,
    ];

    if values
        .iter()
        .any(|value| !value.is_finite() || *value < 0.0)
    {
        return Err(MissionError::without_offset(
            crate::MissionErrorKind::MalformedGraphFile,
            input,
            "graph route parameters must be finite and non-negative",
        ));
    }

    if params.precise_links && params.precise_step <= 0.0 {
        return Err(MissionError::without_offset(
            crate::MissionErrorKind::MalformedGraphFile,
            input,
            "precise graph links require a positive step value",
        ));
    }

    Ok(())
}

impl AiGraphRouteParams {
    /// Applies the recovered script-write fixed-point scale to large cover offsets.
    pub(crate) fn normalize_script_write_scale(&mut self) {
        for value in [&mut self.cover_mid_offset, &mut self.cover_top_offset] {
            if *value > 100.0 {
                *value *= 0.000_244_140_625;
            }
        }
    }
}

/// Loads every referenced `graphs/graph<task-id>.dat` file for one mission.
pub fn load_ai_graphs(root: &DataRoot, mission: &mut MissionData) -> Result<(), MissionError> {
    let mut tasks = Vec::new();

    for (index, raw) in mission.world_state.raw_tasks.iter().enumerate() {
        if TaskType::from_name(&raw.type_name) == Some(TaskType::AiGraph) {
            tasks.push(AiGraphTaskRecord::extract(index, raw)?);
        }
    }

    let level_path = mission.world_state.manifest.level_resource_path.clone();
    let mut loaded = Vec::with_capacity(tasks.len());

    for task in &tasks {
        let path = format!("{level_path}/graphs/graph{}.dat", task.header.task_id);
        let bytes = root
            .read_relative(&path)
            .map_err(|error| MissionError::from_asset(&error))?;
        let file = AiGraphFileRecord::builder()
            .input(&path)
            .bytes(&bytes)
            .build()?;

        validate_graph_capacity(&path, task, &file)?;

        loaded.push(AiGraphRecord {
            task: task.clone(),
            file,
        });
    }

    mission.summary_state.ai_graph_tasks = tasks;
    mission.summary_state.ai_graphs = loaded;

    Ok(())
}
