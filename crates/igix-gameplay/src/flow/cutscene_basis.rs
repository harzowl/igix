//! Raw cutscene Euler rotation and look-at basis conversion helpers.

use igix_core::RawPosition;

use crate::player::WorldVector;

/// Engine-space camera basis vectors reported in the public cutscene pose.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct CutsceneBasis {
    /// Engine-space normalized camera forward direction.
    pub(super) forward: WorldVector,

    /// Engine-space normalized camera up direction.
    pub(super) up: WorldVector,
}

/// Raw z-up direction vector used while deriving camera basis vectors.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RawDirection {
    /// Direction component along the raw X axis.
    x: f64,

    /// Direction component along the raw Y axis.
    y: f64,

    /// Direction component along the raw Z axis.
    z: f64,
}

/// Reference rotation storage block in the engine's flat nine-float order.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RotationStorage {
    /// First storage row corresponding to flat indices zero through two.
    first_row: RawDirection,

    /// Second storage row corresponding to flat indices three through five.
    second_row: RawDirection,

    /// Third storage row corresponding to flat indices six through eight.
    third_row: RawDirection,
}

/// Raw look-at or Euler basis vectors before conversion to engine space.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RawCameraBasis {
    /// Raw facing direction derived from the camera target or Euler angles.
    forward: RawDirection,

    /// Raw up direction orthogonalized against the facing direction.
    up: RawDirection,
}

/// Multiplies two reference nine-float rotation storage blocks.
fn multiply_transform(left: &RotationStorage, right: &RotationStorage) -> RotationStorage {
    let first_row = RawDirection {
        x: left.first_row.x * right.first_row.x
            + left.second_row.x * right.first_row.y
            + left.third_row.x * right.first_row.z,
        y: left.first_row.y * right.first_row.x
            + left.second_row.y * right.first_row.y
            + left.third_row.y * right.first_row.z,
        z: left.first_row.z * right.first_row.x
            + left.second_row.z * right.first_row.y
            + left.third_row.z * right.first_row.z,
    };
    let second_row = RawDirection {
        x: left.first_row.x * right.second_row.x
            + left.second_row.x * right.second_row.y
            + left.third_row.x * right.second_row.z,
        y: left.first_row.y * right.second_row.x
            + left.second_row.y * right.second_row.y
            + left.third_row.y * right.second_row.z,
        z: left.first_row.z * right.second_row.x
            + left.second_row.z * right.second_row.y
            + left.third_row.z * right.second_row.z,
    };
    let third_row = RawDirection {
        x: left.first_row.x * right.third_row.x
            + left.second_row.x * right.third_row.y
            + left.third_row.x * right.third_row.z,
        y: left.first_row.y * right.third_row.x
            + left.second_row.y * right.third_row.y
            + left.third_row.y * right.third_row.z,
        z: left.first_row.z * right.third_row.x
            + left.second_row.z * right.third_row.y
            + left.third_row.z * right.third_row.z,
    };

    RotationStorage {
        first_row,
        second_row,
        third_row,
    }
}

/// Builds the reference X-axis rotation storage block.
fn rotation_x(angle: f64) -> RotationStorage {
    let (sine, cosine) = angle.sin_cos();

    RotationStorage {
        first_row: RawDirection {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        },
        second_row: RawDirection {
            x: 0.0,
            y: cosine,
            z: -sine,
        },
        third_row: RawDirection {
            x: 0.0,
            y: sine,
            z: cosine,
        },
    }
}

/// Builds the reference Y-axis rotation storage block.
fn rotation_y(angle: f64) -> RotationStorage {
    let (sine, cosine) = angle.sin_cos();

    RotationStorage {
        first_row: RawDirection {
            x: cosine,
            y: 0.0,
            z: sine,
        },
        second_row: RawDirection {
            x: 0.0,
            y: 1.0,
            z: 0.0,
        },
        third_row: RawDirection {
            x: -sine,
            y: 0.0,
            z: cosine,
        },
    }
}

/// Builds the reference Z-axis rotation storage block.
fn rotation_z(angle: f64) -> RotationStorage {
    let (sine, cosine) = angle.sin_cos();

    RotationStorage {
        first_row: RawDirection {
            x: cosine,
            y: -sine,
            z: 0.0,
        },
        second_row: RawDirection {
            x: sine,
            y: cosine,
            z: 0.0,
        },
        third_row: RawDirection {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        },
    }
}

/// Normalizes one raw vector, replacing zero length with a fallback direction.
fn normalize_raw(vector: RawDirection, fallback: RawDirection) -> RawDirection {
    let length = (vector.x * vector.x + vector.y * vector.y + vector.z * vector.z).sqrt();

    if length <= f64::EPSILON {
        return fallback;
    }

    RawDirection {
        x: vector.x / length,
        y: vector.y / length,
        z: vector.z / length,
    }
}

/// Derives raw forward and up vectors from authored Alpha/Beta/Gamma angles.
fn euler_forward_up(alpha: f64, beta: f64, gamma: f64) -> RawCameraBasis {
    let z = rotation_z(gamma);
    let y = rotation_y(beta);
    let x = rotation_x(alpha);
    let yz = multiply_transform(&y, &z);
    let storage = multiply_transform(&x, &yz);

    RawCameraBasis {
        forward: RawDirection {
            x: storage.first_row.z,
            y: storage.second_row.z,
            z: storage.third_row.z,
        },
        up: RawDirection {
            x: -storage.first_row.y,
            y: -storage.second_row.y,
            z: -storage.third_row.y,
        },
    }
}

/// Derives raw forward and up vectors aimed at one target position.
fn look_at_forward_up(position: RawPosition, target: RawPosition) -> RawCameraBasis {
    let forward = normalize_raw(
        RawDirection {
            x: target.x - position.x,
            y: target.y - position.y,
            z: target.z - position.z,
        },
        RawDirection {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        },
    );
    let side = normalize_raw(
        RawDirection {
            x: forward.y,
            y: -forward.x,
            z: 0.0,
        },
        RawDirection {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        },
    );
    let up = normalize_raw(
        RawDirection {
            x: side.y * forward.z - side.z * forward.y,
            y: -(side.x * forward.z - side.z * forward.x),
            z: side.x * forward.y - side.y * forward.x,
        },
        RawDirection {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        },
    );

    RawCameraBasis { forward, up }
}

/// Converts one raw z-up direction into engine Y-up coordinates and normalizes it.
fn raw_direction_to_engine(vector: RawDirection) -> WorldVector {
    let engine = RawDirection {
        x: vector.x,
        y: vector.z,
        z: -vector.y,
    };
    let normalized = normalize_raw(
        engine,
        RawDirection {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        },
    );

    WorldVector::new(normalized.x, normalized.y, normalized.z)
}

/// Converts one raw camera basis pair into engine Y-up coordinates.
fn to_engine_basis(basis: RawCameraBasis) -> CutsceneBasis {
    CutsceneBasis {
        forward: raw_direction_to_engine(basis.forward),
        up: raw_direction_to_engine(basis.up),
    }
}

impl CutsceneBasis {
    /// Derives engine-space camera basis vectors from authored Euler angles.
    pub(super) fn from_euler(alpha: f64, beta: f64, gamma: f64) -> Self {
        to_engine_basis(euler_forward_up(alpha, beta, gamma))
    }

    /// Derives engine-space camera basis vectors aimed at a raw target position.
    pub(super) fn look_at(position: RawPosition, target: RawPosition) -> Self {
        to_engine_basis(look_at_forward_up(position, target))
    }
}
