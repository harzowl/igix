//! Authored weather traceline probing, terrain slabs and camera-centred cell grid.

use bevy::math::Vec3;
use igix_gameplay::flow::WeatherState;

use super::geometry::WeatherCamera;

/// Raw engine units in one render-local metre.
pub(super) const RAW_UNITS_PER_METRE: f32 = 4096.0;

/// Retail weather grid cell pitch in render-local metres.
pub(super) const CELL_PITCH_METRES: f32 = 10895.36 / RAW_UNITS_PER_METRE;

/// Number of weather grid cells along each horizontal axis.
pub(super) const GRID_DIMENSION: i32 = 12;

/// Offset from the camera cell to the first grid cell.
const GRID_START_OFFSET: i32 = -(GRID_DIMENSION / 2) + 1;

/// Grid dimensions converted to the non-negative usize indexing domain.
const GRID_DIMENSION_USIZE: usize = GRID_DIMENSION as usize;

/// Number of probed cell corners along each horizontal axis.
const CORNER_DIMENSION: i32 = GRID_DIMENSION + 1;

/// Corner lattice dimension converted to the non-negative usize indexing domain.
const CORNER_DIMENSION_USIZE: usize = CORNER_DIMENSION as usize;

/// Number of terrain-relative weather depth slabs.
pub(super) const SLAB_COUNT: usize = 3;

/// Height span of one weather depth slab above the camera-band anchor in metres.
pub(super) const SLAB_SPAN_METRES: f32 = 24576.0 / RAW_UNITS_PER_METRE;

/// Authored slab base heights above the camera-band anchor in metres, highest first.
pub(super) const SLAB_HEIGHTS: [f32; SLAB_COUNT] = [12.0, 6.0, 0.0];

/// Camera-height quantization offset from the recovered 36864-unit value.
const WEATHER_BAND_OFFSET_METRES: f32 = 36864.0 / RAW_UNITS_PER_METRE;

/// Conservative horizontal margin covering local rain width and snow card extent.
const WEATHER_CELL_CULL_MARGIN: f32 = 0.1;

/// Conservative vertical margin covering the maximum rain line length in metres.
const WEATHER_COLUMN_CULL_MARGIN: f32 = 0.5;

/// Authored weather terrain-probe band around the active camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WeatherProbeBand {
    /// Probe height above the camera in metres.
    pub(crate) above_camera: f32,

    /// Probe depth below the camera in metres.
    pub(crate) below_camera: f32,
}

impl WeatherProbeBand {
    /// Returns the authored traceline terrain-probe band in render-local metres.
    #[must_use]
    pub(crate) fn from_state(state: &WeatherState) -> Self {
        let raw = WeatherTracelineProbeRaw::from_state(state);

        Self {
            above_camera: raw.start / RAW_UNITS_PER_METRE,
            below_camera: raw.end / RAW_UNITS_PER_METRE,
        }
    }
}

/// Placement counts assigned to the three camera-band depth slabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct WeatherSlabCounts {
    /// Highest slab above the camera-band anchor.
    pub(crate) high: usize,

    /// Middle slab above the camera-band anchor.
    pub(crate) middle: usize,

    /// Lowest slab above the camera-band anchor.
    pub(crate) low: usize,
}

impl WeatherSlabCounts {
    /// Records one placement in the selected slab index.
    pub(super) fn record(&mut self, slab: usize) {
        match slab {
            0 => self.high += 1,
            1 => self.middle += 1,
            _ => self.low += 1,
        }
    }
}

/// One camera-centred terrain cell placement for one weather depth slab.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WeatherCellPlacement {
    /// World translation of the cell's slab base.
    pub(crate) translation: Vec3,

    /// Terrain-relative slab index.
    pub(crate) slab: usize,

    /// Global horizontal grid cell index.
    pub(crate) grid_x: i32,

    /// Global vertical grid cell index.
    pub(crate) grid_z: i32,

    /// Recovered particle render bucket selected by grid parity.
    pub(crate) bucket: usize,

    /// Number of leading height-sorted particles drawn for this cell slab.
    pub(crate) particle_count: usize,
}

/// One camera grid cell before slab replication.
struct TerrainCell {
    /// Global horizontal grid cell index.
    grid_x: i32,

    /// Global vertical grid cell index.
    grid_z: i32,

    /// Cell centre world X coordinate in metres.
    center_x: f32,

    /// Cell centre world Z coordinate in metres.
    center_z: f32,
}

/// Authored traceline probe endpoints scaled to raw engine units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WeatherTracelineProbeRaw {
    /// Probe start height above the camera in raw engine units.
    pub(crate) start: f32,

    /// Probe end depth below the camera in raw engine units.
    pub(crate) end: f32,
}

impl WeatherTracelineProbeRaw {
    /// Returns the authored raw-unit probe endpoints from traceline state.
    #[must_use]
    pub(crate) fn from_state(state: &WeatherState) -> Self {
        Self {
            start: state.overlay.traceline_start.max(0.0) * RAW_UNITS_PER_METRE,
            end: state.overlay.traceline_end.max(0.0) * RAW_UNITS_PER_METRE,
        }
    }
}

impl WeatherCamera {
    /// Builds the 12×12 cell grid and terrain-clipped slab placements per cell.
    #[must_use]
    pub(crate) fn cell_placements<F>(
        &self,
        probe: WeatherProbeBand,
        bucket_heights: &[Vec<f32>],
        terrain_height: &F,
    ) -> Vec<WeatherCellPlacement>
    where
        F: Fn(f32, f32, WeatherProbeBand) -> Option<f32>,
    {
        let anchor_y = weather_vertical_anchor(self.snapshot.position.y);
        let bounds = WeatherColumnBounds::from_anchor(anchor_y);
        let corners = probed_corner_heights(self, probe, terrain_height);
        let mut placements = Vec::new();

        for row in 0..GRID_DIMENSION_USIZE {
            for column in 0..GRID_DIMENSION_USIZE {
                let grid_x = camera_grid_x(self) + GRID_START_OFFSET + row as i32;
                let grid_z = camera_grid_z(self) + GRID_START_OFFSET + column as i32;
                let center_x = (grid_x as f32 + 0.5) * CELL_PITCH_METRES;
                let center_z = (grid_z as f32 + 0.5) * CELL_PITCH_METRES;

                if !camera_visible_column(center_x, center_z, &bounds, self) {
                    continue;
                }

                let cell = TerrainCell {
                    grid_x,
                    grid_z,
                    center_x,
                    center_z,
                };
                let max_z = max_corner_height(&corners, row, column);
                let bucket = ((grid_z.rem_euclid(2) as usize) << 1) | grid_x.rem_euclid(2) as usize;

                let heights = bucket_heights.get(bucket).map(Vec::as_slice).unwrap_or(&[]);

                append_cell_placements(
                    &mut placements,
                    &cell,
                    bucket,
                    max_z - anchor_y,
                    anchor_y,
                    heights,
                );
            }
        }

        placements
    }
}

/// Appends non-empty particle-prefix placements for one probed terrain cell.
///
/// Mirrors the recovered three-pass slab clipping: each pass raises the
/// threshold by one 6 m slab span, draws nothing above the slab span, draws
/// the full bucket below zero, and otherwise draws only the height-sorted
/// particles whose local height exceeds the probed surface threshold.
fn append_cell_placements(
    placements: &mut Vec<WeatherCellPlacement>,
    cell: &TerrainCell,
    bucket: usize,
    max_height_above_anchor: f32,
    anchor_y: f32,
    particle_heights: &[f32],
) {
    for (slab, height) in SLAB_HEIGHTS.iter().enumerate() {
        let threshold = max_height_above_anchor - height;
        let particle_count = if threshold < 0.0 {
            particle_heights.len()
        } else if threshold > SLAB_SPAN_METRES {
            0
        } else {
            particle_heights.partition_point(|particle_height| *particle_height > threshold)
        };

        if particle_count == 0 {
            continue;
        }

        placements.push(WeatherCellPlacement {
            translation: Vec3::new(cell.center_x, anchor_y + height, cell.center_z),
            slab,
            grid_x: cell.grid_x,
            grid_z: cell.grid_z,
            bucket,
            particle_count,
        });
    }
}

/// Quantizes camera altitude onto the recovered 6 m weather-slab band anchor.
#[must_use]
pub(crate) fn weather_vertical_anchor(camera_y: f32) -> f32 {
    ((camera_y - WEATHER_BAND_OFFSET_METRES) / SLAB_SPAN_METRES + 0.5).floor() * SLAB_SPAN_METRES
}

/// Camera-space vertical bounds covering all rendered weather slabs.
#[derive(Debug, Clone, Copy)]
struct WeatherColumnBounds {
    /// Vertical centre of the whole weather column volume.
    center_y: f32,

    /// Half-height of the weather column volume including line margin.
    half_height: f32,
}

impl WeatherColumnBounds {
    /// Builds conservative vertical bounds from the camera band anchor.
    fn from_anchor(anchor_y: f32) -> Self {
        let min_y = anchor_y + SLAB_HEIGHTS[SLAB_COUNT - 1];
        let max_y = anchor_y + SLAB_HEIGHTS[0] + SLAB_SPAN_METRES + WEATHER_COLUMN_CULL_MARGIN;

        Self {
            center_y: (min_y + max_y) * 0.5,
            half_height: (max_y - min_y) * 0.5,
        }
    }
}

/// Returns the global horizontal cell index containing the camera.
fn camera_grid_x(camera: &WeatherCamera) -> i32 {
    (camera.snapshot.position.x / CELL_PITCH_METRES).floor() as i32
}

/// Returns the global vertical cell index containing the camera.
fn camera_grid_z(camera: &WeatherCamera) -> i32 {
    (camera.snapshot.position.z / CELL_PITCH_METRES).floor() as i32
}

/// Probes the 13×13 cell-corner lattice surrounding the 12×12 weather grid.
///
/// The recovered viewport task stores the nearest model or terrain hit along
/// each downward segment; when nothing overlaps the authored band the record
/// keeps the shifted segment endpoint at the band bottom.
fn probed_corner_heights<F>(
    camera: &WeatherCamera,
    probe: WeatherProbeBand,
    terrain_height: &F,
) -> Vec<f32>
where
    F: Fn(f32, f32, WeatherProbeBand) -> Option<f32>,
{
    let base_x = camera_grid_x(camera) + GRID_START_OFFSET;
    let base_z = camera_grid_z(camera) + GRID_START_OFFSET;
    let bottom_y = camera.snapshot.position.y - probe.below_camera;
    let mut corners = Vec::with_capacity(CORNER_DIMENSION_USIZE * CORNER_DIMENSION_USIZE);

    for row in 0..=GRID_DIMENSION {
        let corner_x = (base_x + row) as f32 * CELL_PITCH_METRES;

        for column in 0..=GRID_DIMENSION {
            let corner_z = (base_z + column) as f32 * CELL_PITCH_METRES;
            let height = terrain_height(corner_x, corner_z, probe).unwrap_or(bottom_y);

            corners.push(height);
        }
    }

    corners
}

/// Returns the maximum probed height at one cell's four corners.
fn max_corner_height(corners: &[f32], row: usize, column: usize) -> f32 {
    let stride = CORNER_DIMENSION_USIZE;
    let top_left = corners[row * stride + column];
    let top_right = corners[row * stride + column + 1];
    let bottom_left = corners[(row + 1) * stride + column];
    let bottom_right = corners[(row + 1) * stride + column + 1];

    top_left.max(top_right).max(bottom_left).max(bottom_right)
}

/// Reports whether a weather cell's full column bounds intersect the camera frustum.
fn camera_visible_column(
    x: f32,
    z: f32,
    bounds: &WeatherColumnBounds,
    camera: &WeatherCamera,
) -> bool {
    let center = Vec3::new(x, bounds.center_y, z);
    let half_width = CELL_PITCH_METRES * 0.5 + WEATHER_CELL_CULL_MARGIN;
    let half_extents = Vec3::new(half_width, bounds.half_height, half_width);

    camera.volume_visible(center, half_extents)
}

/// Returns the horizontal world span of one weather grid cell in metres.
#[cfg(test)]
#[must_use]
pub(crate) fn weather_cell_pitch() -> f32 {
    CELL_PITCH_METRES
}
