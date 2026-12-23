//! Triangle-mesh collision world and recovered three-height player sweep.

mod query;

use std::fmt;
use std::sync::Arc;

use super::types::WorldVector;

/// Retail collision skin distance in metres (10.24 raw units).
const SKIN_DISTANCE: f64 = 10.24 / 4096.0;

/// Standing collision sample heights above the feet in metres.
const STANDING_SAMPLE_HEIGHTS: [f64; 3] = [0.1, 0.4, 1.8];

/// Crouched collision sample heights above the feet in metres.
const CROUCHED_SAMPLE_HEIGHTS: [f64; 3] = [0.1, 0.2, 1.3];

/// Standing downward ground probe start bias in metres.
const STANDING_GROUND_BIAS: f64 = 0.4;

/// Crouched downward ground probe start bias in metres.
const CROUCHED_GROUND_BIAS: f64 = 0.2;

/// Downward ground probe length in metres.
const GROUND_PROBE_LENGTH: f64 = 1000.0;

/// Maximum grounded drop snapped to the ground in metres.
const GROUND_SNAP_DISTANCE: f64 = 0.5;

/// Wall-normal vertical threshold matching retail collision filtering.
const WALL_NORMAL_LIMIT: f64 = 0.1;

/// Maximum wall projection corrections before resetting the motion.
const MAX_WALL_CORRECTIONS: usize = 10;

/// Recovered camera-sweep advance past one transparent surface hit in metres.
const CAMERA_PASS_THROUGH_STEP_METRES: f64 = 20.48 / 4096.0;

/// Normalized segment direction and length shared by collision sweeps.
struct SegmentRay {
    /// Unit direction from segment start to segment end.
    direction: WorldVector,

    /// Segment length in metres.
    length: f64,
}

impl SegmentRay {
    /// Builds a usable ray or returns `None` for a degenerate segment.
    fn new(start: WorldVector, end: WorldVector) -> Option<Self> {
        let delta = end.minus(start);
        let length = delta.length();

        if length <= f64::EPSILON {
            return None;
        }

        Some(Self {
            direction: delta.scale(1.0 / length),
            length,
        })
    }
}

/// Axis-aligned world collision box in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CollisionBox {
    /// Minimum X/Y/Z corner.
    pub min: WorldVector,

    /// Maximum X/Y/Z corner.
    pub max: WorldVector,
}

/// One world-space collision triangle in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CollisionTriangle {
    /// First triangle corner.
    pub first: WorldVector,

    /// Second triangle corner.
    pub second: WorldVector,

    /// Third triangle corner.
    pub third: WorldVector,

    /// Collision surface material identifier, or `-1` when unknown.
    pub material: i16,
}

impl CollisionTriangle {
    /// Creates a triangle with unknown material identifier.
    #[must_use]
    pub const fn new(first: WorldVector, second: WorldVector, third: WorldVector) -> Self {
        Self {
            first,
            second,
            third,
            material: -1,
        }
    }
}

/// Bounds-filtered collision triangle batch.
#[derive(Debug, Clone, PartialEq)]
struct CollisionVolume {
    /// Minimum X/Y/Z corner in metres.
    min: WorldVector,

    /// Maximum X/Y/Z corner in metres.
    max: WorldVector,

    /// Triangles enclosed by the bounds.
    triangles: Vec<CollisionTriangle>,
}

/// Dynamic terrain collision source queried alongside static triangle batches.
pub trait TerrainCollisionSource: fmt::Debug + Send + Sync {
    /// Returns the closest terrain hit along one world-space segment.
    fn segment_hit(
        &self,
        start: WorldVector,
        end: WorldVector,
        wall_only: bool,
    ) -> Option<SurfaceHit>;

    /// Reports whether any terrain surface blocks the segment.
    fn segment_blocked(&self, start: WorldVector, end: WorldVector, wall_only: bool) -> bool {
        self.segment_hit(start, end, wall_only).is_some()
    }

    /// Reports whether the terrain source contains no queryable geometry.
    fn is_empty(&self) -> bool;
}

/// Static and terrain collision geometry queried by movement and cameras.
#[derive(Default)]
pub struct CollisionWorld {
    /// Triangle batches with spatial bounds for segment filtering.
    volumes: Vec<CollisionVolume>,

    /// Optional terrain collision source queried on demand.
    terrain: Option<Arc<dyn TerrainCollisionSource>>,

    /// Material indices whose recovered camera-sweep real value is positive.
    camera_pass_through_materials: Vec<bool>,
}

impl fmt::Debug for CollisionWorld {
    /// Formats collision world geometry counts without traversing triangles.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CollisionWorld")
            .field("volumes", &self.volumes.len())
            .field("has_terrain", &self.terrain.is_some())
            .finish()
    }
}

/// Closest swept-segment surface hit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceHit {
    /// World-space intersection point.
    pub point: WorldVector,

    /// Surface normal, horizontalized for wall hits.
    pub normal: WorldVector,

    /// Segment distance to the hit point in metres.
    pub distance: f64,

    /// Collision surface material identifier.
    pub material: i16,
}

/// Resolved swept motion result.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MotionResult {
    /// Collision-clamped end position in metres.
    pub(crate) position: WorldVector,
}

/// Resolved downward ground surface probe.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GroundProbe {
    /// Ground surface height in metres when a surface was found.
    pub(crate) ground_y: Option<f64>,

    /// Ground surface collision material identifier when a surface was hit.
    pub(crate) material: Option<i16>,
}

impl CollisionWorld {
    /// Creates an empty collision world.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds one triangle batch and computes its spatial bounds.
    pub fn add_triangles(&mut self, triangles: Vec<CollisionTriangle>) {
        let Some(volume) = CollisionVolume::bounded(triangles) else {
            return;
        };

        self.volumes.push(volume);
    }

    /// Builds one collision world from a flat triangle list.
    #[must_use]
    pub fn from_triangles(triangles: Vec<CollisionTriangle>) -> Self {
        let mut world = Self::new();

        world.add_triangles(triangles);

        world
    }

    /// Builds a collision world from synthetic axis-aligned boxes.
    #[must_use]
    pub fn from_boxes(boxes: &[CollisionBox]) -> Self {
        let mut world = Self::new();

        for collision in boxes {
            world.add_triangles(collision.triangles());
        }

        world
    }

    /// Attaches one on-demand terrain collision source.
    pub fn set_terrain(&mut self, terrain: Arc<dyn TerrainCollisionSource>) {
        self.terrain = Some(terrain);
    }

    /// Marks one loaded material index as camera pass-through.
    pub fn set_camera_pass_through_material(&mut self, index: usize, pass_through: bool) {
        if self.camera_pass_through_materials.len() <= index {
            self.camera_pass_through_materials.resize(index + 1, false);
        }

        self.camera_pass_through_materials[index] = pass_through;
    }

    /// Returns the closest camera-blocking hit, skipping loaded pass-through materials.
    #[must_use]
    pub fn segment_camera_hit(&self, start: WorldVector, end: WorldVector) -> Option<SurfaceHit> {
        let ray = SegmentRay::new(start, end)?;
        let mut traversed = 0.0_f64;

        while traversed < ray.length {
            let origin = start.offset_by(ray.direction.scale(traversed));
            let hit = self.segment_hit(origin, end)?;
            let distance = traversed + hit.distance;

            if !self.camera_material_pass_through(hit.material) {
                return Some(SurfaceHit { distance, ..hit });
            }

            traversed = distance + CAMERA_PASS_THROUGH_STEP_METRES;
        }

        None
    }

    /// Reports whether one hit material index is marked camera pass-through.
    fn camera_material_pass_through(&self, material: i16) -> bool {
        usize::try_from(material)
            .ok()
            .and_then(|index| self.camera_pass_through_materials.get(index))
            .copied()
            .unwrap_or(false)
    }

    /// Reports whether neither static triangles nor terrain geometry are loaded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.volumes.is_empty() && self.terrain.as_ref().is_none_or(|source| source.is_empty())
    }

    /// Returns the closest surface hit along one world-space segment.
    #[must_use]
    pub fn segment_hit(&self, start: WorldVector, end: WorldVector) -> Option<SurfaceHit> {
        let mut best = SurfaceHit::nearest(&self.volumes, start, end, false);

        if let Some(terrain) = &self.terrain
            && let Some(hit) = terrain.segment_hit(start, end, false)
            && best.is_none_or(|current| hit.distance < current.distance)
        {
            best = Some(hit);
        }

        best
    }

    /// Reports whether any surface blocks a world-space segment.
    #[must_use]
    pub fn segment_blocked(&self, start: WorldVector, end: WorldVector) -> bool {
        if query::blocks(&self.volumes, start, end, false) {
            return true;
        }

        self.terrain
            .as_ref()
            .is_some_and(|terrain| terrain.segment_blocked(start, end, false))
    }

    /// Returns the closest wall-like hit along one world-space segment.
    pub(crate) fn nearest_wall_hit(
        &self,
        start: WorldVector,
        end: WorldVector,
    ) -> Option<SurfaceHit> {
        let mut best = SurfaceHit::nearest(&self.volumes, start, end, true);

        if let Some(terrain) = &self.terrain
            && let Some(hit) = terrain.segment_hit(start, end, true)
            && best.is_none_or(|current| hit.distance < current.distance)
        {
            best = Some(hit);
        }

        best
    }
}

impl MotionResult {
    /// Resolves a full player motion delta using the retail three-height wall sweep.
    pub(crate) fn resolve(
        start: WorldVector,
        end: WorldVector,
        crouched: bool,
        grounded: bool,
        world: &CollisionWorld,
    ) -> Self {
        let heights = if crouched {
            &CROUCHED_SAMPLE_HEIGHTS[..]
        } else {
            &STANDING_SAMPLE_HEIGHTS[..]
        };
        let first_sample = usize::from(grounded);
        let mut end = end;
        let mut corrections = 0_usize;

        while let Some(hit) = nearest_wall_hit(world, start, end, heights, first_sample) {
            end = project_off_wall(start, end, hit);
            corrections += 1;

            if corrections > MAX_WALL_CORRECTIONS {
                end = start;
                break;
            }
        }

        Self { position: end }
    }
}

/// Finds the nearest wall hit among the swept height samples.
fn nearest_wall_hit(
    world: &CollisionWorld,
    start: WorldVector,
    end: WorldVector,
    heights: &[f64],
    first_sample: usize,
) -> Option<SurfaceHit> {
    let ray = SegmentRay::new(start, end)?;
    let extended = start.offset_by(ray.direction.scale(ray.length + SKIN_DISTANCE));
    let mut best: Option<SurfaceHit> = None;

    for height in &heights[first_sample..] {
        let lift = WorldVector::vertical(*height);
        let Some(hit) = world.nearest_wall_hit(start.offset_by(lift), extended.offset_by(lift))
        else {
            continue;
        };

        if best.is_none_or(|current| hit.distance < current.distance) {
            best = Some(hit);
        }
    }

    best
}

/// Projects the endpoint along the wall plane and pushes out by the skin margin.
fn project_off_wall(start: WorldVector, end: WorldVector, mut hit: SurfaceHit) -> WorldVector {
    let toward_start = start.minus(hit.point);

    if toward_start.dot(hit.normal) < 0.0 {
        hit.normal = hit.normal.scale(-1.0);
    }

    let relative = end.minus(hit.point);
    let projected = relative.minus(hit.normal.scale(relative.dot(hit.normal)));

    hit.point
        .offset_by(projected)
        .offset_by(hit.normal.scale(SKIN_DISTANCE))
}

impl GroundProbe {
    /// Probes the highest ground surface below and slightly above the feet.
    pub(crate) fn probe(position: WorldVector, crouched: bool, world: &CollisionWorld) -> Self {
        let bias = if crouched {
            CROUCHED_GROUND_BIAS
        } else {
            STANDING_GROUND_BIAS
        };
        let start = WorldVector::new(position.x, position.y + bias, position.z);
        let end = WorldVector::new(position.x, position.y - GROUND_PROBE_LENGTH, position.z);
        let hit = world.segment_hit(start, end);

        if let Some(hit) = hit {
            Self {
                ground_y: Some(hit.point.y),
                material: Some(hit.material),
            }
        } else {
            Self {
                ground_y: world.is_empty().then_some(0.0),
                material: None,
            }
        }
    }
}

/// Returns the maximum grounded downward snap distance in metres.
pub(crate) const fn ground_snap_distance() -> f64 {
    GROUND_SNAP_DISTANCE
}
