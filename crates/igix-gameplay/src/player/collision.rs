//! Triangle-mesh collision world and recovered three-height player sweep.

mod query;

use std::collections::BTreeSet;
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

/// How far above a ground point the recovered material probe starts in metres.
const MATERIAL_PROBE_ABOVE: f64 = 0.05;

/// How far below its start the recovered material probe reaches in metres.
const MATERIAL_PROBE_DEPTH: f64 = 0.5;

/// Maximum grounded drop snapped to the ground in metres.
const GROUND_SNAP_DISTANCE: f64 = 0.5;

/// Maximum drop snapped to ground while sliding down a slope in metres.
const SLIDING_GROUND_SNAP_DISTANCE: f64 = 2.0;

/// Body origin height above feet used as the recovered roof-probe origin in metres.
const ROOF_PROBE_ORIGIN_HEIGHT: f64 = igix_core::HUMAN_BODY_ORIGIN_HEIGHT;

/// Recovered upward roof probe reach in metres (`8192` raw units).
const ROOF_PROBE_REACH: f64 = 8192.0 / 4096.0;

/// Ceiling clearance below which the recovered roof flag raises in metres.
const ROOF_CLEARANCE: f64 = 7372.8 / 4096.0;

/// Vertical reach of the recovered human separation cylinder in metres.
const HUMAN_SEPARATION_HEIGHT: f64 = 7372.8 / 4096.0;

/// Horizontal radius of the recovered human separation cylinder in metres.
const HUMAN_SEPARATION_RADIUS: f64 = 2252.8 / 4096.0;

/// Wall-normal vertical threshold matching retail collision filtering.
const WALL_NORMAL_LIMIT: f64 = 0.1;

/// Maximum wall projection corrections before resetting the motion.
const MAX_WALL_CORRECTIONS: usize = 10;

/// Recovered camera-sweep advance past one transparent surface hit in metres.
const CAMERA_PASS_THROUGH_STEP_METRES: f64 = 20.48 / 4096.0;

/// Horizontal/near-vertical axis magnitude used to detect floor or ceiling contacts.
const OVERHANG_UNIT_LIMIT: f64 = 0.999_899_98;

/// Minimum slide change treated as meeting the same wall plane again.
const SLIDE_EPSILON: f64 = 1.0e-3;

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

    /// Optional destructible-object tag disabled by gameplay destruction state.
    tag: Option<u32>,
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
    /// Default world triangle batches for visibility, shots, cameras and material probes.
    volumes: Vec<CollisionVolume>,

    /// Human-movement triangle batches from recovered collision mesh level one.
    player_volumes: Vec<CollisionVolume>,

    /// Whether player collision has a dedicated level separate from default world volumes.
    has_player_layer: bool,

    /// Optional terrain collision source queried on demand.
    terrain: Option<Arc<dyn TerrainCollisionSource>>,

    /// Material indices whose recovered camera-sweep real value is positive.
    camera_pass_through_materials: Vec<bool>,

    /// Destructible placement tags currently removed from collision queries.
    disabled_tags: BTreeSet<u32>,
}

impl fmt::Debug for CollisionWorld {
    /// Formats collision world geometry counts without traversing triangles.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CollisionWorld")
            .field("volumes", &self.volumes.len())
            .field("player_volumes", &self.player_volumes.len())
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

    /// Destructible placement tag when this surface belongs to a breakable object.
    pub object_tag: Option<u32>,
}

/// Resolved swept motion result.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MotionResult {
    /// Collision-clamped end position in metres.
    pub(crate) position: WorldVector,

    /// Whether the sweep met a blocking wall.
    pub(crate) touched_wall: bool,

    /// Whether an airborne high probe clamped the body below an overhang.
    pub(crate) stopped_by_overhang: bool,

    /// Whether the overhang response also clears horizontal velocity.
    pub(crate) cancelled_horizontal_motion: bool,
}

/// Static player-layer and terrain hits resolved for one segment.
#[derive(Debug, Clone, Copy, PartialEq)]
struct PlayerLayerHits {
    /// Nearest static hit on the player-movement triangle layer.
    static_hit: Option<SurfaceHit>,

    /// Nearest oriented terrain hit along the same segment.
    terrain_hit: Option<SurfaceHit>,
}

/// Resolved downward ground surface probe.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GroundProbe {
    /// Ground surface height in metres when a surface was found.
    pub(crate) ground_y: Option<f64>,

    /// Ground surface collision material identifier when a surface was hit.
    pub(crate) material: Option<i16>,

    /// Ground surface normal when a surface was hit.
    pub(crate) normal: Option<WorldVector>,
}

impl CollisionWorld {
    /// Creates an empty collision world.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds one triangle batch and computes its spatial bounds.
    pub fn add_triangles(&mut self, triangles: Vec<CollisionTriangle>) {
        let Some(volume) = CollisionVolume::bounded(triangles, None) else {
            return;
        };

        self.volumes.push(volume);
    }

    /// Adds one tagged triangle batch eligible for runtime destruction removal.
    pub fn add_triangles_tagged(&mut self, triangles: Vec<CollisionTriangle>, tag: u32) {
        let Some(volume) = CollisionVolume::bounded(triangles, Some(tag)) else {
            return;
        };

        self.volumes.push(volume);
    }

    /// Enables the dedicated human-movement collision layer.
    ///
    /// Host assembly calls this before adding recovered level-one collision
    /// mesh parts. Synthetic worlds that never call it keep querying their
    /// default triangles for both movement and world traces.
    pub fn enable_player_layer(&mut self) {
        self.has_player_layer = true;
    }

    /// Adds one human-movement triangle batch and enables the player layer.
    pub fn add_player_triangles(&mut self, triangles: Vec<CollisionTriangle>) {
        self.has_player_layer = true;

        if let Some(volume) = CollisionVolume::bounded(triangles, None) {
            self.player_volumes.push(volume);
        }
    }

    /// Adds one tagged human-movement triangle batch and enables the player layer.
    pub fn add_player_triangles_tagged(&mut self, triangles: Vec<CollisionTriangle>, tag: u32) {
        self.has_player_layer = true;

        if let Some(volume) = CollisionVolume::bounded(triangles, Some(tag)) {
            self.player_volumes.push(volume);
        }
    }

    /// Replaces the set of destructible tags excluded from all collision queries.
    pub fn set_disabled_tags(&mut self, tags: impl IntoIterator<Item = u32>) {
        self.disabled_tags = tags.into_iter().collect();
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
        let static_hit = SurfaceHit::nearest(&self.volumes, start, end, false, &self.disabled_tags);
        let terrain_hit = self.oriented_terrain_hit(start, end);

        Self::nearest_hit(static_hit, terrain_hit)
    }

    /// Selects the closer of a static hit and a terrain hit.
    fn nearest_hit(
        static_hit: Option<SurfaceHit>,
        terrain_hit: Option<SurfaceHit>,
    ) -> Option<SurfaceHit> {
        match terrain_hit {
            Some(terrain) if static_hit.is_none_or(|hit| terrain.distance < hit.distance) => {
                Some(terrain)
            }
            _ => static_hit,
        }
    }

    /// Casts one terrain hit whose normal faces the side the probe crossed from.
    fn oriented_terrain_hit(&self, start: WorldVector, end: WorldVector) -> Option<SurfaceHit> {
        let terrain = self.terrain.as_ref()?;
        let mut hit = terrain.segment_hit(start, end, false)?;
        let direction = end.minus(start);

        if hit.normal.dot(direction) > 0.0 {
            hit.normal = hit.normal.scale(-1.0);
        }

        Some(hit)
    }

    /// Returns the closest human-movement ground hit with detailed static material.
    ///
    /// Terrain hits keep the terrain material row. Static model hits keep the
    /// movement-support hit point and replace its material with the nearest
    /// default-level model surface inside the recovered probe band.
    #[must_use]
    pub fn ground_hit(&self, start: WorldVector, end: WorldVector) -> Option<SurfaceHit> {
        let hits = self.player_layer_hits(start, end);

        if hits.terrain_hit.is_some_and(|terrain| {
            hits.static_hit
                .is_none_or(|hit| terrain.distance < hit.distance)
        }) {
            return hits.terrain_hit;
        }

        let mut hit = hits.static_hit?;

        if let Some(material) = self.detailed_ground_material(hit.point) {
            hit.material = material;
        }

        Some(hit)
    }

    /// Queries detailed level-zero model surfaces beneath one ground hit.
    fn detailed_ground_material(&self, point: WorldVector) -> Option<i16> {
        if self.volumes.is_empty() {
            return None;
        }

        let start = WorldVector::new(point.x, point.y + MATERIAL_PROBE_ABOVE, point.z);
        let end = WorldVector::new(point.x, start.y - MATERIAL_PROBE_DEPTH, point.z);

        SurfaceHit::nearest(&self.volumes, start, end, false, &self.disabled_tags)
            .map(|hit| hit.material)
    }

    /// Reports whether any surface blocks a world-space segment.
    #[must_use]
    pub fn segment_blocked(&self, start: WorldVector, end: WorldVector) -> bool {
        if query::blocks(&self.volumes, start, end, false, &self.disabled_tags) {
            return true;
        }

        self.terrain
            .as_ref()
            .is_some_and(|terrain| terrain.segment_blocked(start, end, false))
    }

    /// Reports whether the human-movement layer holds no queryable geometry.
    fn player_is_empty(&self) -> bool {
        self.player_triangle_volumes().is_empty()
            && self.terrain.as_ref().is_none_or(|source| source.is_empty())
    }

    /// Returns the human-movement triangle batches for the active configuration.
    fn player_triangle_volumes(&self) -> &[CollisionVolume] {
        if self.has_player_layer {
            &self.player_volumes
        } else {
            &self.volumes
        }
    }

    /// Returns the closest human-movement surface hit along one segment.
    pub(crate) fn player_segment_hit(
        &self,
        start: WorldVector,
        end: WorldVector,
    ) -> Option<SurfaceHit> {
        let hits = self.player_layer_hits(start, end);

        Self::nearest_hit(hits.static_hit, hits.terrain_hit)
    }

    /// Queries the static player layer and oriented terrain for one segment.
    fn player_layer_hits(&self, start: WorldVector, end: WorldVector) -> PlayerLayerHits {
        PlayerLayerHits {
            static_hit: SurfaceHit::nearest(
                self.player_triangle_volumes(),
                start,
                end,
                false,
                &self.disabled_tags,
            ),
            terrain_hit: self.oriented_terrain_hit(start, end),
        }
    }

    /// Reports whether the recovered upward probe finds a ceiling within 1.8 m.
    pub(crate) fn is_under_roof(&self, feet: WorldVector) -> bool {
        let origin = WorldVector::new(feet.x, feet.y + ROOF_PROBE_ORIGIN_HEIGHT, feet.z);
        let end = origin.offset_by(WorldVector::vertical(ROOF_PROBE_REACH));
        let Some(hit) = self.player_segment_hit(origin, end) else {
            return false;
        };

        hit.normal.y < 0.0 && hit.point.y - feet.y < ROOF_CLEARANCE
    }
}

impl WorldVector {
    /// Resolves the recovered human separation pass against nearby living humans.
    ///
    /// A move whose endpoint enters another human's vertical cylinder and closes
    /// the horizontal distance is refused horizontally while keeping the resolved
    /// endpoint height. Moving away from an already-overlapping human stays allowed.
    pub(crate) fn resolve_human_separation(
        self,
        end: WorldVector,
        other_humans: &[WorldVector],
    ) -> WorldVector {
        let mut result = end;

        for other in other_humans {
            if (result.y - other.y).abs() >= HUMAN_SEPARATION_HEIGHT {
                continue;
            }

            let end_distance = horizontal_distance(result, *other);

            if end_distance >= HUMAN_SEPARATION_RADIUS {
                continue;
            }

            let start_distance = horizontal_distance(self, *other);

            if start_distance > end_distance {
                result = WorldVector::new(self.x, result.y, self.z);
            }
        }

        result
    }
}

/// Returns the horizontal XZ distance between two world positions.
fn horizontal_distance(first: WorldVector, second: WorldVector) -> f64 {
    let dx = first.x - second.x;
    let dz = first.z - second.z;

    (dx * dx + dz * dz).sqrt()
}

impl MotionResult {
    /// Resolves a full player motion delta using the recovered three-height wall sweep.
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
        let first_probe = usize::from(grounded);
        let probe_count = if grounded { 2 } else { 3 };
        let mut destination = end;
        let mut touched_wall = false;
        let mut stopped_by_overhang = false;
        let mut cancelled_horizontal_motion = false;
        let mut checks = 0_usize;

        loop {
            let motion = destination.minus(start);
            let Some(ray) = SegmentRay::new(start, destination) else {
                break;
            };
            let extended = ray.direction.scale(ray.length + SKIN_DISTANCE);

            checks += 1;

            let samples =
                probe_wall_samples(world, start, extended, heights, first_probe, probe_count);

            if !grounded
                && !samples.have_wall
                && samples
                    .low_hit
                    .is_some_and(|hit| hit.normal.normalized().y > OVERHANG_UNIT_LIMIT)
            {
                destination = snap_airborne_low_probe(samples.low_hit, heights[0]);
            }

            if !grounded && !samples.have_wall && samples.high_hit.is_some() {
                let overhang = apply_high_probe(samples.high_hit, destination, heights[2]);

                destination = overhang.destination;
                cancelled_horizontal_motion = overhang.cancelled_horizontal;
                stopped_by_overhang = true;

                break;
            }

            let Some(wall) = samples.wall else {
                break;
            };
            let approach = motion.x * wall.normal.x + motion.z * wall.normal.z;

            if approach >= 0.0 {
                break;
            }

            let slid = project_off_wall(start, destination, wall);
            let unchanged = (slid.x - destination.x).abs() < SLIDE_EPSILON
                && (slid.y - destination.y).abs() < SLIDE_EPSILON
                && (slid.z - destination.z).abs() < SLIDE_EPSILON;

            destination = slid;
            touched_wall = true;

            if unchanged {
                break;
            }

            if checks > MAX_WALL_CORRECTIONS {
                destination = start;

                break;
            }
        }

        Self {
            position: destination,
            touched_wall,
            stopped_by_overhang,
            cancelled_horizontal_motion,
        }
    }
}

/// Snaps an airborne low probe onto an upward-facing surface.
fn snap_airborne_low_probe(hit: Option<SurfaceHit>, low_height: f64) -> WorldVector {
    match hit {
        Some(hit) => WorldVector::new(hit.point.x, hit.point.y - low_height, hit.point.z),
        None => WorldVector::ZERO,
    }
}

/// Result of the airborne high-probe ceiling/overhang response.
struct OverhangResponse {
    /// Clamped destination position.
    destination: WorldVector,

    /// Whether horizontal motion is cleared by this overhang contact.
    cancelled_horizontal: bool,
}

/// Applies an airborne high-probe hit below an overhang or ceiling.
fn apply_high_probe(
    hit: Option<SurfaceHit>,
    destination: WorldVector,
    high_height: f64,
) -> OverhangResponse {
    let Some(hit) = hit else {
        return OverhangResponse {
            destination,
            cancelled_horizontal: false,
        };
    };
    let cancelled_horizontal = hit.normal.normalized().y >= -OVERHANG_UNIT_LIMIT;

    OverhangResponse {
        destination: WorldVector::new(
            if cancelled_horizontal {
                hit.point.x
            } else {
                destination.x
            },
            hit.point.y - high_height - SKIN_DISTANCE,
            if cancelled_horizontal {
                hit.point.z
            } else {
                destination.z
            },
        ),
        cancelled_horizontal,
    }
}

/// Per-sample ray hits collected during one wall sweep iteration.
struct WallSamples {
    /// Raw low-height probe hit, when active and hit.
    low_hit: Option<SurfaceHit>,

    /// Raw high-height probe hit, when active and hit.
    high_hit: Option<SurfaceHit>,

    /// Nearest wall-like sample hit, when any wall was hit.
    wall: Option<SurfaceHit>,

    /// Whether a wall-like sample hit was found.
    have_wall: bool,
}

/// Casts the active height probes and picks the nearest wall-like hit.
fn probe_wall_samples(
    world: &CollisionWorld,
    start: WorldVector,
    extended: WorldVector,
    heights: &[f64],
    first_probe: usize,
    probe_count: usize,
) -> WallSamples {
    let mut low_hit = None;
    let mut high_hit = None;
    let mut wall = None;
    let mut nearest = f64::MAX;

    for index in first_probe..first_probe + probe_count {
        let Some(height) = heights.get(index) else {
            continue;
        };
        let origin = start.offset_by(WorldVector::vertical(*height));
        let probe_end = origin.offset_by(extended);
        let Some(hit) = world.player_segment_hit(origin, probe_end) else {
            continue;
        };

        if index == 0 {
            low_hit = Some(hit);
        }

        if index == 2 {
            high_hit = Some(hit);
        }

        if !is_wall_normal(hit.normal) || hit.distance >= nearest {
            continue;
        }

        nearest = hit.distance;
        wall = Some(SurfaceHit {
            normal: flatten_wall_normal(hit.normal),
            ..hit
        });
    }

    WallSamples {
        low_hit,
        high_hit,
        wall,
        have_wall: wall.is_some(),
    }
}

/// Reports whether one ray-facing normal is vertical enough to be a wall.
fn is_wall_normal(normal: WorldVector) -> bool {
    if normal.length() <= f64::EPSILON {
        return false;
    }

    let unit_y = normal.y / normal.length();

    unit_y.abs() < WALL_NORMAL_LIMIT
}

/// Flattens one wall normal to the horizontal plane and renormalizes it.
fn flatten_wall_normal(normal: WorldVector) -> WorldVector {
    let horizontal = WorldVector::horizontal(normal.x, normal.z);

    if horizontal.length() <= f64::EPSILON {
        return normal;
    }

    horizontal.normalized()
}

/// Projects the endpoint along the wall plane and pushes out by the skin margin.
fn project_off_wall(start: WorldVector, end: WorldVector, hit: SurfaceHit) -> WorldVector {
    let mut normal = hit.normal;
    let toward_start = start.minus(hit.point);

    if toward_start.dot(normal) < 0.0 {
        normal = normal.scale(-1.0);
    }

    let relative = end.minus(hit.point);
    let projected = relative.minus(normal.scale(relative.dot(normal)));

    hit.point
        .offset_by(projected)
        .offset_by(normal.scale(SKIN_DISTANCE))
}

impl GroundProbe {
    /// Probes the highest human-ground surface below the feet, with upward retry.
    pub(crate) fn probe(position: WorldVector, crouched: bool, world: &CollisionWorld) -> Self {
        let bias = if crouched {
            CROUCHED_GROUND_BIAS
        } else {
            STANDING_GROUND_BIAS
        };
        let start = WorldVector::new(position.x, position.y + bias, position.z);
        let end = WorldVector::new(position.x, position.y - GROUND_PROBE_LENGTH, position.z);
        let hit = world.ground_hit(start, end).or_else(|| {
            world.ground_hit(
                start,
                start.offset_by(WorldVector::vertical(GROUND_PROBE_LENGTH)),
            )
        });

        if let Some(hit) = hit {
            Self {
                ground_y: Some(hit.point.y),
                material: Some(hit.material),
                normal: Some(hit.normal),
            }
        } else {
            Self {
                ground_y: world.player_is_empty().then_some(0.0),
                material: None,
                normal: None,
            }
        }
    }
}

/// Returns the maximum grounded downward snap distance in metres.
pub(crate) const fn ground_snap_distance() -> f64 {
    GROUND_SNAP_DISTANCE
}

/// Returns the maximum sliding downward snap distance in metres.
pub(crate) const fn sliding_ground_snap_distance() -> f64 {
    SLIDING_GROUND_SNAP_DISTANCE
}
