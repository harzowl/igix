//! Electric-fence shock volume geometry recovered from `Fence` task callbacks.

use super::types::WorldVector;

/// Extra length tolerance beyond each recovered fence endpoint in metres.
///
/// `OnFenceLevelEventB` expands the model anchor range by `1228.8` raw units.
pub const FENCE_ENDPOINT_MARGIN_METRES: f64 = 1228.8 / 4096.0;

/// Half-thickness of the recovered fence shock plane in metres.
///
/// `OnFenceLevelEventB` rejects positions with `|local Y| >= 1228.8` raw
/// units, giving a `0.3` m slab on either side of the fence face.
pub const FENCE_HALF_THICKNESS_METRES: f64 = 1228.8 / 4096.0;

/// Upper vertical extent of the recovered fence shock volume in metres.
///
/// `OnFenceLevelEventB` accepts local height in `(0, 12288)` raw units.
pub const FENCE_HEIGHT_METRES: f64 = 12288.0 / 4096.0;

/// One loaded fence task's recovered shock volume in render-local metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FenceHazard {
    /// Raw mission task index of the owning `Fence` task.
    pub raw_task_index: usize,

    /// Fence task origin in render-local metres.
    pub origin: WorldVector,

    /// Lower model-local endpoint distance along the fence length in metres.
    pub length_min_metres: f64,

    /// Upper model-local endpoint distance along the fence length in metres.
    pub length_max_metres: f64,

    /// Unit vector along the model-local fence length axis.
    pub length_axis: WorldVector,

    /// Unit vector along the model-local fence lateral normal axis.
    pub lateral_axis: WorldVector,

    /// Unit vector along the model-local vertical up axis.
    pub up_axis: WorldVector,
}

impl FenceHazard {
    /// Reports whether one world point lies in the recovered shock volume.
    ///
    /// The checks match `OnFenceLevelEventB`: length within the two model
    /// endpoints plus `0.3` m, lateral distance under `0.3` m, and height
    /// strictly between zero and `3` m above the task origin.
    #[must_use]
    pub fn contains_point(&self, point: WorldVector) -> bool {
        let offset = point.minus(self.origin);
        let length = offset.dot(self.length_axis);
        let lateral = offset.dot(self.lateral_axis);
        let vertical = offset.dot(self.up_axis);

        length >= self.length_min_metres - FENCE_ENDPOINT_MARGIN_METRES
            && length <= self.length_max_metres + FENCE_ENDPOINT_MARGIN_METRES
            && lateral.abs() < FENCE_HALF_THICKNESS_METRES
            && vertical > 0.0
            && vertical < FENCE_HEIGHT_METRES
    }
}
