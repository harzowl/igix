//! Raw mission to render-local gameplay coordinate conversion helpers.

use igix_core::{EnginePosition, RawPosition};
use igix_mission::{MissionData, ObjectPosition};

use crate::player::WorldVector;

/// Resolves the mission HumanPlayer raw origin into engine space.
pub(crate) fn mission_origin_engine(data: &MissionData) -> EnginePosition {
    let Some(human) = data.human_players.first() else {
        return RawPosition {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
        .to_engine();
    };

    RawPosition {
        x: f64::from(human.position.x),
        y: f64::from(human.position.y),
        z: f64::from(human.position.z),
    }
    .to_engine()
}

/// Converts one raw mission point into render-local gameplay coordinates.
pub(crate) fn raw_to_local(raw: [f64; 3], origin_engine: EnginePosition) -> WorldVector {
    let local = RawPosition {
        x: raw[0],
        y: raw[1],
        z: raw[2],
    }
    .to_engine()
    .rebase(origin_engine);

    WorldVector::new(f64::from(local.x), f64::from(local.y), f64::from(local.z))
}

/// Converts one authored object position into render-local coordinates.
pub(crate) fn object_to_local(
    position: ObjectPosition,
    origin_engine: EnginePosition,
) -> WorldVector {
    raw_to_local(
        [
            f64::from(position.x),
            f64::from(position.y),
            f64::from(position.z),
        ],
        origin_engine,
    )
}
