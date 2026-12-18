//! Terrain hole cells discarded for building underground access.

use igix_core::RawPosition;
use igix_mission::{MissionData, TerrainDiscardTask};

use super::lightmaps::snap_and_center;
use crate::error::WorldError;

/// One `DiscardTerrain` task snapped to a centered terrain cell.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainDiscardPlacement {
    /// Index in the mission's typed `DiscardTerrain` task list.
    pub task_index: usize,

    /// Terrain cell level controlling the discarded square size.
    pub level: u8,

    /// Snapped raw origin of the discarded centered cell.
    pub origin_raw: RawPosition,

    /// Snapped raw centre of the discarded centered cell.
    pub center_raw: RawPosition,
}

impl TerrainDiscardPlacement {
    /// Returns horizontal raw bounds `(min_x, max_x, min_y, max_y)`.
    pub(crate) fn horizontal_bounds(&self) -> (f64, f64, f64, f64) {
        let half = (1_u64 << (30 - u32::from(self.level))) as f64;
        let size = half * 2.0;

        (
            self.origin_raw.x,
            self.origin_raw.x + size,
            self.origin_raw.y,
            self.origin_raw.y + size,
        )
    }
}

/// Validates and snaps all extracted `DiscardTerrain` tasks.
pub(crate) fn build_discards(
    mission: &MissionData,
) -> Result<Vec<TerrainDiscardPlacement>, WorldError> {
    let mut discards = Vec::with_capacity(mission.terrain_discards.len());

    for (task_index, task) in mission.terrain_discards.iter().enumerate() {
        let level = validate_level(task)?;
        super::validate_finite_position(task.position, "terrain/discard")?;

        let (origin_raw, center_raw) =
            snap_and_center(task.position.x, task.position.y, task.position.z, level);

        discards.push(TerrainDiscardPlacement {
            task_index,
            level,
            origin_raw,
            center_raw,
        });
    }

    Ok(discards)
}

/// Validates one discard task level in the control-cell range.
fn validate_level(task: &TerrainDiscardTask) -> Result<u8, WorldError> {
    if (0..=30).contains(&task.level) {
        return Ok(task.level as u8);
    }

    Err(WorldError::terrain(
        "terrain/discard",
        format!("discard level {} outside 0..=30", task.level),
    ))
}

#[cfg(test)]
mod tests {
    use igix_mission::{ObjectPosition, TaskHeader};

    use super::*;

    fn task(x: f32, y: f32, z: f32, level: i32) -> TerrainDiscardTask {
        TerrainDiscardTask {
            header: TaskHeader {
                raw_task_index: 0,
                task_id: -1,
                script_name: String::new(),
            },
            position: ObjectPosition { x, y, z },
            level,
        }
    }

    #[test]
    fn discard_rejects_out_of_range_level_and_non_finite_position() {
        assert!(validate_level(&task(0.0, 0.0, 0.0, 31)).is_err());
        assert!(
            super::super::validate_finite_position(task(f32::NAN, 0.0, 0.0, 15).position, "test")
                .is_err()
        );
        assert!(validate_level(&task(0.0, 0.0, 0.0, 15)).is_ok());
        assert!(
            super::super::validate_finite_position(task(1.0, 2.0, 3.0, 15).position, "test")
                .is_ok()
        );
    }

    #[test]
    fn discard_snaps_to_centered_level_cell_bounds() {
        let task = task(23_513_444.0, -54_958_376.0, 0.0, 15);
        let (origin, center) =
            snap_and_center(task.position.x, task.position.y, task.position.z, 15);
        let placement = TerrainDiscardPlacement {
            task_index: 0,
            level: 15,
            origin_raw: origin,
            center_raw: center,
        };
        let bounds = placement.horizontal_bounds();

        assert_eq!(origin.x, 23_461_888.0);
        assert_eq!(origin.y, -54_984_704.0);
        assert_eq!(center.x, origin.x + 32_768.0);
        assert_eq!(center.y, origin.y + 32_768.0);
        assert_eq!(bounds.1 - bounds.0, 65_536.0);
        assert_eq!(bounds.3 - bounds.2, 65_536.0);
    }
}
