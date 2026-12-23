//! Raw mission to render-local gameplay coordinate conversion helpers.

use igix_core::{EnginePosition, RawPosition};
use igix_mission::{MissionData, ObjectPosition, OrientationAngles};

use crate::player::WorldVector;

/// One row of a raw z-up Euler rotation matrix.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RawEulerRow {
    /// Component multiplying input X.
    pub x: f64,

    /// Component multiplying input Y.
    pub y: f64,

    /// Component multiplying input Z.
    pub z: f64,
}

/// Named rows of the raw z-up Euler rotation matrix.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RawEulerMatrix {
    /// Row mapping raw local inputs into the raw X world component.
    pub first_row: RawEulerRow,

    /// Row mapping raw local inputs into the raw Y world component.
    pub second_row: RawEulerRow,

    /// Row mapping raw local inputs into the raw Z world component.
    pub third_row: RawEulerRow,
}

impl RawEulerMatrix {
    /// Builds the raw z-up Euler rotation matrix `Rz(third) * Ry(second) * Rx(first)`.
    pub(crate) fn from_angles(angles: OrientationAngles) -> Self {
        let (sx, cx) = f64::from(angles.first).sin_cos();
        let (sy, cy) = f64::from(angles.second).sin_cos();
        let (sz, cz) = f64::from(angles.third).sin_cos();

        Self {
            first_row: RawEulerRow {
                x: cz * cy,
                y: cz * sy * sx - sz * cx,
                z: cz * sy * cx + sz * sx,
            },
            second_row: RawEulerRow {
                x: sz * cy,
                y: sz * sy * sx + cz * cx,
                z: sz * sy * cx - cz * sx,
            },
            third_row: RawEulerRow {
                x: -sy,
                y: cy * sx,
                z: cy * cx,
            },
        }
    }
}

/// Mission-data adapter resolving the authored player coordinate origin.
pub(crate) trait MissionOriginExt {
    /// Resolves the mission HumanPlayer raw origin into engine space.
    fn mission_origin_engine(&self) -> EnginePosition;
}

impl MissionOriginExt for MissionData {
    fn mission_origin_engine(&self) -> EnginePosition {
        let Some(human) = self.world_state.human_players.first() else {
            return RawPosition::ZERO.to_engine();
        };

        RawPosition {
            x: f64::from(human.position.x),
            y: f64::from(human.position.y),
            z: f64::from(human.position.z),
        }
        .to_engine()
    }
}

/// Raw mission point adapter for render-local gameplay projection.
pub(crate) trait RawPositionExt {
    /// Converts one raw mission point into render-local gameplay coordinates.
    fn raw_to_local(self, origin_engine: EnginePosition) -> WorldVector;
}

impl RawPositionExt for RawPosition {
    fn raw_to_local(self, origin_engine: EnginePosition) -> WorldVector {
        let local = self.to_engine().rebase(origin_engine);

        WorldVector::new(f64::from(local.x), f64::from(local.y), f64::from(local.z))
    }
}

/// Authored object position adapter for raw and render-local conversion.
pub(crate) trait ObjectPositionExt {
    /// Converts one authored f32 object position into raw f64 project coordinates.
    fn raw(self) -> RawPosition;

    /// Converts one authored object position into render-local coordinates.
    fn object_to_local(self, origin_engine: EnginePosition) -> WorldVector;
}

impl ObjectPositionExt for ObjectPosition {
    fn raw(self) -> RawPosition {
        RawPosition {
            x: f64::from(self.x),
            y: f64::from(self.y),
            z: f64::from(self.z),
        }
    }

    fn object_to_local(self, origin_engine: EnginePosition) -> WorldVector {
        self.raw().raw_to_local(origin_engine)
    }
}

/// Render-local gameplay vector adapter for raw mission coordinates.
pub(crate) trait WorldVectorExt {
    /// Converts one render-local gameplay point back into raw mission coordinates.
    fn local_to_raw(self, origin_engine: EnginePosition) -> RawPosition;
}

impl WorldVectorExt for WorldVector {
    fn local_to_raw(self, origin_engine: EnginePosition) -> RawPosition {
        let x = origin_engine.x + self.x;
        let y = origin_engine.y + self.y;
        let z = origin_engine.z + self.z;

        RawPosition {
            x: x * 4096.0,
            y: -z * 4096.0,
            z: y * 4096.0,
        }
    }
}
