//! Raw mission to render-local gameplay coordinate conversion helpers.

use igix_core::{EnginePosition, RawPosition};
use igix_mission::{MissionData, ObjectPosition};

use crate::player::WorldVector;

/// Resolves the mission HumanPlayer raw origin into engine space.
pub(crate) fn mission_origin_engine(data: &MissionData) -> EnginePosition {
    let Some(human) = data.human_players.first() else {
        return RawPosition::ZERO.to_engine();
    };

    RawPosition {
        x: f64::from(human.position.x),
        y: f64::from(human.position.y),
        z: f64::from(human.position.z),
    }
    .to_engine()
}

/// Converts one raw mission point into render-local gameplay coordinates.
pub(crate) fn raw_to_local(raw: RawPosition, origin_engine: EnginePosition) -> WorldVector {
    let local = raw.to_engine().rebase(origin_engine);

    WorldVector::new(f64::from(local.x), f64::from(local.y), f64::from(local.z))
}

/// Converts one authored f32 object position into raw f64 project coordinates.
pub(crate) fn object_position_raw(position: ObjectPosition) -> RawPosition {
    RawPosition {
        x: f64::from(position.x),
        y: f64::from(position.y),
        z: f64::from(position.z),
    }
}

/// Converts one authored object position into render-local coordinates.
pub(crate) fn object_to_local(
    position: ObjectPosition,
    origin_engine: EnginePosition,
) -> WorldVector {
    raw_to_local(object_position_raw(position), origin_engine)
}

/// Converts one render-local gameplay point back into raw mission coordinates.
pub(crate) fn local_to_raw(position: WorldVector, origin_engine: EnginePosition) -> RawPosition {
    let x = origin_engine.x + position.x;
    let y = origin_engine.y + position.y;
    let z = origin_engine.z + position.z;

    RawPosition {
        x: x * 4096.0,
        y: -z * 4096.0,
        z: y * 4096.0,
    }
}
