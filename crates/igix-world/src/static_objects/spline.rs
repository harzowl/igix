//! Static spline and linear-wire model deformation into render-local meshes.

use igix_core::{EnginePosition, RawPosition, RenderPosition};
use igix_mission::OrientationAngles;

use crate::geometry::{AxisAlignedBounds, SceneNormal, rebase_engine};
use crate::model::{ModelMesh, ModelMeshSection, ModelVertex, PlacementKind};

use super::spline_math::{
    SplineFrame, add, hermite_sample, length, normalize, point, scale, subtract,
};

/// Raw project units per metre used to restore model coordinates.
const RAW_UNITS_PER_METRE: f64 = 4096.0;

/// One static spline segment to emit between consecutive waypoints.
pub(crate) struct SplineSegmentSpec {
    /// Raw task index of the later waypoint.
    pub raw_task_index: usize,

    /// Segment model stem.
    pub model_name: String,

    /// First raw waypoint position.
    pub start: RawPosition,

    /// Second raw waypoint position.
    pub end: RawPosition,

    /// First waypoint orientation.
    pub start_orientation: OrientationAngles,

    /// Second waypoint orientation.
    pub end_orientation: OrientationAngles,
}

/// One linear wire segment to emit between two endpoints.
pub(crate) struct WireSpec {
    /// Raw task index owning the wire.
    pub raw_task_index: usize,

    /// Wire model stem.
    pub model_name: String,

    /// First raw endpoint.
    pub start: RawPosition,

    /// Second raw endpoint.
    pub stop: RawPosition,
}

/// One deformed source mesh paired with its placement metadata.
pub(crate) struct DeformedMesh {
    /// Deformed render-local mesh.
    pub mesh: ModelMesh,

    /// Placement category used for the generated placement.
    pub kind: PlacementKind,

    /// Stable raw task index for the placement.
    pub raw_task_index: usize,

    /// Source raw anchor position.
    pub source_position: RawPosition,
}

/// Raw local axis carrying model length for normal remapping.
#[derive(Debug, Clone, Copy)]
enum SplineNormal {
    /// Spline segment models run along raw local X.
    LocalX,

    /// Linear wire models run along raw local Y.
    LocalY,
}

/// Deforms one spline model along the segment between two waypoints.
pub(crate) fn deform_spline_mesh(
    source: &ModelMesh,
    spec: &SplineSegmentSpec,
    origin_engine: EnginePosition,
) -> DeformedMesh {
    let start_frame = SplineFrame::from_angles(spec.start_orientation);
    let end_frame = SplineFrame::from_angles(spec.end_orientation);
    let chord = subtract(point(spec.end), point(spec.start));
    let chord_length = length(chord);
    let tangent_start = scale(start_frame.forward(), chord_length);
    let tangent_end = scale(end_frame.forward(), chord_length);
    let (min_x, max_x) = raw_extents(source, 0);
    let span = (max_x - min_x).max(1.0e-9);
    let mesh = deform_sections(source, origin_engine, SplineNormal::LocalX, |raw| {
        let t = ((raw[0] - min_x) / span).clamp(0.0, 1.0);
        let (curve, tangent) = hermite_sample(spec.start, spec.end, tangent_start, tangent_end, t);
        let frame = SplineFrame::blend(start_frame, end_frame, tangent, t);
        let offset = add(scale(frame.side(), raw[1]), scale(frame.up(), raw[2]));

        (add(curve, offset), frame)
    });

    DeformedMesh {
        mesh,
        kind: PlacementKind::SplineSegment,
        raw_task_index: spec.raw_task_index,
        source_position: spec.start,
    }
}

/// Deforms one wire model along its straight endpoint segment.
pub(crate) fn deform_wire_mesh(
    source: &ModelMesh,
    spec: &WireSpec,
    origin_engine: EnginePosition,
) -> DeformedMesh {
    let delta = subtract(point(spec.stop), point(spec.start));
    let wire_length = length(delta);
    let frame = SplineFrame::from_forward(delta, [0.0, 0.0, 1.0]);
    let (min_y, max_y) = raw_extents(source, 1);
    let span = (max_y - min_y).max(1.0e-9);
    let mesh = deform_sections(source, origin_engine, SplineNormal::LocalY, |raw| {
        let t = ((raw[1] - min_y) / span).clamp(0.0, 1.0);
        let base = add(point(spec.start), scale(frame.forward(), t * wire_length));
        let offset = add(scale(frame.side(), raw[0]), scale(frame.up(), raw[2]));

        (add(base, offset), frame)
    });

    DeformedMesh {
        mesh,
        kind: PlacementKind::Wire,
        raw_task_index: spec.raw_task_index,
        source_position: spec.start,
    }
}

/// Applies a raw-space vertex map to every section of one source model.
fn deform_sections<F>(
    source: &ModelMesh,
    origin_engine: EnginePosition,
    normal_mode: SplineNormal,
    map: F,
) -> ModelMesh
where
    F: Fn([f64; 3]) -> ([f64; 3], SplineFrame),
{
    let sections = source
        .sections
        .iter()
        .map(|section| deform_section(section, &map, origin_engine, normal_mode))
        .collect();

    finish_mesh(source, sections)
}

/// Deforms every vertex in one source section using a raw-space mapping closure.
fn deform_section<F>(
    section: &ModelMeshSection,
    map: &F,
    origin_engine: EnginePosition,
    normal_mode: SplineNormal,
) -> ModelMeshSection
where
    F: Fn([f64; 3]) -> ([f64; 3], SplineFrame),
{
    let vertices: Vec<ModelVertex> = section
        .vertices
        .iter()
        .map(|vertex| {
            let raw = raw_point_from_render(vertex.position);
            let (world, frame) = map(raw);
            let normal_raw = raw_normal_from_scene(vertex.normal);
            let world_normal = transform_normal(normal_raw, frame, normal_mode);
            let position = rebase_engine(raw_to_engine(world), origin_engine);
            let normal = raw_normal_to_engine(world_normal);

            ModelVertex {
                position,
                normal,
                uv: vertex.uv,
                secondary_uv: vertex.secondary_uv,
                colour: vertex.colour,
            }
        })
        .collect();
    let positions: Vec<RenderPosition> = vertices.iter().map(|vertex| vertex.position).collect();

    ModelMeshSection {
        texture_slot: section.texture_slot,
        texture_name: section.texture_name.clone(),
        texture_index: section.texture_index,
        bounds: AxisAlignedBounds::from_positions(&positions),
        vertices,
        indices: section.indices.clone(),
        lightmap_page: section.lightmap_page,
        raw_header: section.raw_header.clone(),
        draw_state: section.draw_state,
    }
}

/// Computes mesh bounds and radius for a list of deformed sections.
fn finish_mesh(source: &ModelMesh, sections: Vec<ModelMeshSection>) -> ModelMesh {
    let positions: Vec<RenderPosition> = sections
        .iter()
        .flat_map(|section| section.vertices.iter().map(|vertex| vertex.position))
        .collect();
    let bounds = AxisAlignedBounds::from_positions(&positions);
    let bounding_radius = positions
        .iter()
        .map(|position| position.x.hypot(position.y).hypot(position.z))
        .fold(0.0_f32, f32::max);

    ModelMesh {
        model_name: source.model_name.clone(),
        sections,
        bounds,
        bounding_radius,
        attachments: Vec::new(),
        magic_vertices: Vec::new(),
        collision_parts: Vec::new(),
    }
}

/// Transforms a raw model normal using the local frame.
fn transform_normal(normal: [f64; 3], frame: SplineFrame, mode: SplineNormal) -> [f64; 3] {
    match mode {
        SplineNormal::LocalX => add(
            add(
                scale(frame.forward(), normal[0]),
                scale(frame.side(), normal[1]),
            ),
            scale(frame.up(), normal[2]),
        ),
        SplineNormal::LocalY => add(
            add(
                scale(frame.side(), normal[0]),
                scale(frame.forward(), normal[1]),
            ),
            scale(frame.up(), normal[2]),
        ),
    }
}

/// Converts an engine-space model position into raw z-up coordinates.
fn raw_point_from_render(position: RenderPosition) -> [f64; 3] {
    [
        f64::from(position.x) * RAW_UNITS_PER_METRE,
        -f64::from(position.z) * RAW_UNITS_PER_METRE,
        f64::from(position.y) * RAW_UNITS_PER_METRE,
    ]
}

/// Converts an engine-space model normal into raw z-up components.
fn raw_normal_from_scene(normal: SceneNormal) -> [f64; 3] {
    [
        f64::from(normal.x),
        -f64::from(normal.z),
        f64::from(normal.y),
    ]
}

/// Converts raw z-up world coordinates into engine-space position.
fn raw_to_engine(point: [f64; 3]) -> EnginePosition {
    RawPosition {
        x: point[0],
        y: point[1],
        z: point[2],
    }
    .to_engine()
}

/// Converts raw z-up normal into engine-space normal.
fn raw_normal_to_engine(normal: [f64; 3]) -> SceneNormal {
    let normalized = normalize(normal, [0.0, 0.0, 1.0]);

    SceneNormal {
        x: normalized[0] as f32,
        y: normalized[2] as f32,
        z: -normalized[1] as f32,
    }
    .normalized()
}

/// Computes raw local axis extents across all source vertices.
fn raw_extents(source: &ModelMesh, axis: usize) -> (f64, f64) {
    let values: Vec<f64> = source
        .sections
        .iter()
        .flat_map(|section| section.vertices.iter())
        .map(|vertex| raw_point_from_render(vertex.position)[axis])
        .collect();

    if values.is_empty() {
        return (-0.5, 0.5);
    }

    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;

    for value in values {
        min = min.min(value);
        max = max.max(value);
    }

    (min, max)
}
