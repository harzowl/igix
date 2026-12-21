//! Terrain heightmap placement lookup and bilinear displacement sampling.

use igix_core::RawPosition;
use igix_formats_terrain::HeightGrid;

use crate::error::WorldError;

use crate::terrain::TerrainHeightMapPlacement;

use super::materials::round_half_away;

/// Parses an optional terrain height grid with structured error context.
pub(crate) fn parse_optional_height_grid(
    height_bytes: Option<&[u8]>,
) -> Result<Option<HeightGrid<'_>>, WorldError> {
    height_bytes
        .map(|bytes| {
            HeightGrid::parse(bytes)
                .map_err(|error| WorldError::from_terrain("terrain/terrain.hmp", &error))
        })
        .transpose()
}

impl TerrainHeightMapPlacement {
    /// Finds the most detailed heightmap placement covering one raw cell centre.
    pub(crate) fn find_covering(placements: &[Self], center_raw: RawPosition) -> Option<&Self> {
        let mut selected: Option<&Self> = None;

        for placement in placements {
            let half = (1_u64 << (30 - u32::from(placement.level))) as f64;
            let center_x = placement.origin_raw.x + half;
            let center_y = placement.origin_raw.y + half;
            let inside =
                (center_raw.x - center_x).abs() <= half && (center_raw.y - center_y).abs() <= half;

            if !inside {
                continue;
            }

            selected = choose_placement(selected, placement);
        }

        selected
    }
}

/// Selects the more detailed covering heightmap placement.
fn choose_placement<'a>(
    current: Option<&'a TerrainHeightMapPlacement>,
    candidate: &'a TerrainHeightMapPlacement,
) -> Option<&'a TerrainHeightMapPlacement> {
    let Some(current) = current else {
        return Some(candidate);
    };

    if candidate.level > current.level
        || (candidate.level == current.level && candidate.task_index < current.task_index)
    {
        return Some(candidate);
    }

    Some(current)
}

/// Samples one placement's bilinear signed height displacement in raw units.
///
/// Returns `None` when the placement's table slot is unavailable. The formula
/// matches the recovered terrain cell builder: round sample coordinates, clamp
/// to the `0..count` sample indices, bilinearly blend a bordered `(count+1)^2`
/// grid and subtract the 64 baseline before scaling by 256.
pub(crate) fn sample_displacement(
    heights: &HeightGrid<'_>,
    placement: &TerrainHeightMapPlacement,
    raw_x: f64,
    raw_y: f64,
) -> Option<f32> {
    let entry_index = usize::try_from(placement.bitmap_id).ok()?;
    let count = i32::try_from(placement.grid_count).ok()?;

    if count <= 0 {
        return None;
    }

    let sample_x = (raw_x - placement.origin_raw.x) * placement.grid_scale;
    let sample_y = (raw_y - placement.origin_raw.y) * placement.grid_scale;
    let rounded_x = round_half_away(sample_x) as i32;
    let rounded_y = round_half_away(sample_y) as i32;
    let x = rounded_x.clamp(0, count - 1);
    let y = rounded_y.clamp(0, count - 1);
    let fraction_x = (sample_x - f64::from(x)) as f32;
    let fraction_y = (sample_y - f64::from(y)) as f32;
    let sample = |sample_x: i32, sample_y: i32| -> f32 {
        heights
            .sample(entry_index, sample_x as u32, sample_y as u32)
            .map_or(0.0, f32::from)
    };
    let bottom_left = sample(x, y);
    let bottom_right = sample(x + 1, y);
    let top_left = sample(x, y + 1);
    let top_right = sample(x + 1, y + 1);
    let bottom = (bottom_right - bottom_left) * fraction_x + bottom_left;
    let top = (top_right - top_left) * fraction_x + top_left;
    let value = (top - bottom) * fraction_y + bottom;

    Some((value - 64.0) * 256.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placement(level: u8, origin_x: f64, origin_y: f64) -> TerrainHeightMapPlacement {
        TerrainHeightMapPlacement {
            task_index: 0,
            level,
            bitmap_id: 0,
            grid_count: 32,
            origin_raw: RawPosition {
                x: origin_x,
                y: origin_y,
                z: 0.0,
            },
            grid_scale: 1.0 / 8192.0,
            normal_smooth: 0,
            blur_smooth: 0,
        }
    }

    #[test]
    fn heightmap_placement_covers_centered_double_cell_square() {
        let placements = [placement(11, 0.0, 0.0)];

        assert!(
            TerrainHeightMapPlacement::find_covering(
                &placements,
                RawPosition {
                    x: 500_000.0,
                    y: 500_000.0,
                    z: 0.0,
                },
            )
            .is_some()
        );
        assert!(
            TerrainHeightMapPlacement::find_covering(
                &placements,
                RawPosition {
                    x: 2_000_000.0,
                    y: 0.0,
                    z: 0.0,
                },
            )
            .is_none()
        );
    }

    #[test]
    fn heightmap_sampling_bilinearly_blends_signed_samples() {
        let mut raw = vec![0_u8; 0xc00];
        raw[8..12].copy_from_slice(&32_u32.to_le_bytes());

        for _y in 0..33 {
            for x in 0..33 {
                raw.push((64 + x) as u8);
            }
        }

        let grid = HeightGrid::parse(&raw).expect("parse synthetic height grid");
        let placement = placement(13, 0.0, 0.0);
        let displacement = sample_displacement(&grid, &placement, 0.25 * 8192.0, 0.0)
            .expect("sample displacement");

        assert!((displacement - 64.0).abs() < 1.0e-3);
    }
}
