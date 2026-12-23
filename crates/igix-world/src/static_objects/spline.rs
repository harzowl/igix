//! Static spline and linear-wire model deformation into render-local meshes.

use igix_core::{EnginePosition, RawPosition, RenderPosition};
use igix_mission::OrientationAngles;

use crate::geometry::{AxisAlignedBounds, SceneNormal, rebase_engine};
use crate::model::{ModelCollisionPart, ModelMesh, ModelMeshSection, ModelVertex, PlacementKind};

use super::spline_math::{HermiteSample, RawVector, SplineFrame};

/// Raw project units per metre used to restore model coordinates.
const RAW_UNITS_PER_METRE: f64 = 4096.0;

/// One static spline segment to emit between consecutive waypoints.
pub(crate) struct SplineSegmentSpec {
    /// Raw task index of the later waypoint.
    pub raw_task_index: usize,

    /// Segment model stem.
    pub model_name: String,

    /// Authored collision LOD model index from the owning `SplineObj` task.
    pub collision_lod: i32,

    /// First raw waypoint position.
    pub start: RawPosition,

    /// Second raw waypoint position.
    pub end: RawPosition,

    /// First waypoint orientation.
    pub start_orientation: OrientationAngles,

    /// Second waypoint orientation.
    pub end_orientation: OrientationAngles,

    /// Authored per-segment dirlight response.
    pub lighting_effect: crate::model::PlacementLightingEffect,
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

    /// Authored dirlight response for this generated placement.
    pub lighting_effect: crate::model::PlacementLightingEffect,
}

/// Raw local axis carrying model length for normal remapping.
#[derive(Debug, Clone, Copy)]
enum SplineNormal {
    /// Spline segment models run along raw local X.
    LocalX,

    /// Linear wire models run along raw local Y.
    LocalY,
}

impl DeformedMesh {
    /// Deforms one spline model and its selected collision-LOD mesh.
    pub(crate) fn from_spline_mesh(
        source: &ModelMesh,
        collision_source: &ModelMesh,
        spec: &SplineSegmentSpec,
        origin_engine: EnginePosition,
    ) -> Self {
        let start_frame = SplineFrame::from_angles(spec.start_orientation);
        let end_frame = SplineFrame::from_angles(spec.end_orientation);
        let chord =
            RawVector::from_position(spec.end).subtract(RawVector::from_position(spec.start));
        let chord_length = chord.length();
        let tangent_start = start_frame.forward().scale(chord_length);
        let tangent_end = end_frame.forward().scale(chord_length);
        let extents = raw_extents(source, 0);
        let span = (extents.max - extents.min).max(1.0e-9);
        let map = |raw: RawVector| {
            let t = ((raw.x - extents.min) / span).clamp(0.0, 1.0);
            let sample =
                HermiteSample::evaluate(spec.start, spec.end, tangent_start, tangent_end, t);
            let frame = SplineFrame::blend(start_frame, end_frame, sample.derivative, t);
            let offset = frame.side().scale(raw.y).add(frame.up().scale(raw.z));

            RawSplineSample {
                position: sample.position.add(offset),
                frame,
            }
        };
        let sections = deform_sections(source, origin_engine, SplineNormal::LocalX, &map);
        let collision_parts =
            deform_collision_parts(collision_source, origin_engine, SplineNormal::LocalX, &map);
        let mesh = finish_mesh(source, sections, collision_parts);

        Self {
            mesh,
            kind: PlacementKind::SplineSegment,
            raw_task_index: spec.raw_task_index,
            source_position: spec.start,
            lighting_effect: spec.lighting_effect,
        }
    }

    /// Deforms one wire model along its straight endpoint segment.
    pub(crate) fn from_wire_mesh(
        source: &ModelMesh,
        spec: &WireSpec,
        origin_engine: EnginePosition,
    ) -> Self {
        let delta =
            RawVector::from_position(spec.stop).subtract(RawVector::from_position(spec.start));
        let wire_length = delta.length();
        let frame = SplineFrame::from_forward(delta, RawVector::Z_AXIS);
        let extents = raw_extents(source, 1);
        let span = (extents.max - extents.min).max(1.0e-9);
        let map = |raw: RawVector| {
            let t = ((raw.y - extents.min) / span).clamp(0.0, 1.0);
            let base =
                RawVector::from_position(spec.start).add(frame.forward().scale(t * wire_length));
            let offset = frame.side().scale(raw.x).add(frame.up().scale(raw.z));

            RawSplineSample {
                position: base.add(offset),
                frame,
            }
        };
        let sections = deform_sections(source, origin_engine, SplineNormal::LocalY, &map);
        let mesh = finish_mesh(source, sections, Vec::new());

        Self {
            mesh,
            kind: PlacementKind::Wire,
            raw_task_index: spec.raw_task_index,
            source_position: spec.start,
            lighting_effect: crate::model::PlacementLightingEffect::default(),
        }
    }
}

/// Raw-space mapped vertex position paired with its local spline frame.
struct RawSplineSample {
    /// Mapped raw-space vertex position in project units.
    position: RawVector,

    /// Local spline frame applied to the vertex definition.
    frame: SplineFrame,
}

/// Minimum and maximum raw coordinates along one model-local axis.
struct RawExtent {
    /// Smallest coordinate found on the axis.
    min: f64,

    /// Largest coordinate found on the axis.
    max: f64,
}

/// Applies a raw-space vertex map to every section of one source model.
fn deform_sections<F>(
    source: &ModelMesh,
    origin_engine: EnginePosition,
    normal_mode: SplineNormal,
    map: &F,
) -> Vec<ModelMeshSection>
where
    F: Fn(RawVector) -> RawSplineSample,
{
    source
        .sections
        .iter()
        .map(|section| deform_section(section, map, origin_engine, normal_mode))
        .collect()
}

/// Deforms every collision vertex of the selected LOD model onto the spline.
fn deform_collision_parts<F>(
    source: &ModelMesh,
    origin_engine: EnginePosition,
    _normal_mode: SplineNormal,
    map: &F,
) -> Vec<ModelCollisionPart>
where
    F: Fn(RawVector) -> RawSplineSample,
{
    source
        .collision_parts
        .iter()
        .map(|part| {
            let vertices = part
                .vertices
                .iter()
                .map(|vertex| {
                    let mapped = map(raw_point_from_render(*vertex));

                    rebase_engine(raw_to_engine(mapped.position), origin_engine)
                })
                .collect();

            ModelCollisionPart {
                vertices,
                triangles: part.triangles.clone(),
                materials: part.materials.clone(),
            }
        })
        .collect()
}

/// Deforms every vertex in one source section using a raw-space mapping closure.
fn deform_section<F>(
    section: &ModelMeshSection,
    map: &F,
    origin_engine: EnginePosition,
    normal_mode: SplineNormal,
) -> ModelMeshSection
where
    F: Fn(RawVector) -> RawSplineSample,
{
    let vertices: Vec<ModelVertex> = section
        .vertices
        .iter()
        .map(|vertex| {
            let raw = raw_point_from_render(vertex.position);
            let mapped = map(raw);
            let normal_raw = raw_normal_from_scene(vertex.normal);
            let world_normal = transform_normal(normal_raw, mapped.frame, normal_mode);
            let position = rebase_engine(raw_to_engine(mapped.position), origin_engine);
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
fn finish_mesh(
    source: &ModelMesh,
    sections: Vec<ModelMeshSection>,
    collision_parts: Vec<ModelCollisionPart>,
) -> ModelMesh {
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
        collision_parts,
    }
}

/// Transforms a raw model normal using the local frame.
fn transform_normal(normal: RawVector, frame: SplineFrame, mode: SplineNormal) -> RawVector {
    match mode {
        SplineNormal::LocalX => frame
            .forward()
            .scale(normal.x)
            .add(frame.side().scale(normal.y))
            .add(frame.up().scale(normal.z)),
        SplineNormal::LocalY => frame
            .side()
            .scale(normal.x)
            .add(frame.forward().scale(normal.y))
            .add(frame.up().scale(normal.z)),
    }
}

/// Converts an engine-space model position into raw z-up coordinates.
fn raw_point_from_render(position: RenderPosition) -> RawVector {
    RawVector::new(
        f64::from(position.x) * RAW_UNITS_PER_METRE,
        -f64::from(position.z) * RAW_UNITS_PER_METRE,
        f64::from(position.y) * RAW_UNITS_PER_METRE,
    )
}

/// Converts an engine-space model normal into raw z-up components.
fn raw_normal_from_scene(normal: SceneNormal) -> RawVector {
    RawVector::new(
        f64::from(normal.x),
        -f64::from(normal.z),
        f64::from(normal.y),
    )
}

/// Converts raw z-up world coordinates into engine-space position.
fn raw_to_engine(point: RawVector) -> EnginePosition {
    RawPosition {
        x: point.x,
        y: point.y,
        z: point.z,
    }
    .to_engine()
}

/// Converts raw z-up normal into engine-space normal.
fn raw_normal_to_engine(normal: RawVector) -> SceneNormal {
    let normalized = normal.normalize(RawVector::Z_AXIS);

    SceneNormal {
        x: normalized.x as f32,
        y: normalized.z as f32,
        z: -normalized.y as f32,
    }
    .normalized()
}

/// Computes raw local axis extents across all source vertices.
fn raw_extents(source: &ModelMesh, axis: usize) -> RawExtent {
    let values: Vec<f64> = source
        .sections
        .iter()
        .flat_map(|section| section.vertices.iter())
        .map(|vertex| {
            let raw = raw_point_from_render(vertex.position);

            match axis {
                0 => raw.x,
                1 => raw.y,
                _ => raw.z,
            }
        })
        .collect();

    if values.is_empty() {
        return RawExtent {
            min: -0.5,
            max: 0.5,
        };
    }

    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;

    for value in values {
        min = min.min(value);
        max = max.max(value);
    }

    RawExtent { min, max }
}
