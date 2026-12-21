//! Raw mission to render-local gameplay coordinate conversion helpers.

use igix_core::{EnginePosition, RawPosition};
use igix_mission::{MissionData, ObjectPosition};

use crate::player::WorldVector;

/// Mission-data adapter resolving the authored player coordinate origin.
pub(crate) trait MissionOriginExt {
    /// Resolves the mission HumanPlayer raw origin into engine space.
    fn mission_origin_engine(&self) -> EnginePosition;
}

impl MissionOriginExt for MissionData {
    fn mission_origin_engine(&self) -> EnginePosition {
        let Some(human) = self.human_players.first() else {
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
    fn object_position_raw(self) -> RawPosition;

    /// Converts one authored object position into render-local coordinates.
    fn object_to_local(self, origin_engine: EnginePosition) -> WorldVector;
}

impl ObjectPositionExt for ObjectPosition {
    fn object_position_raw(self) -> RawPosition {
        RawPosition {
            x: f64::from(self.x),
            y: f64::from(self.y),
            z: f64::from(self.z),
        }
    }

    fn object_to_local(self, origin_engine: EnginePosition) -> WorldVector {
        self.object_position_raw().raw_to_local(origin_engine)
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
