//! Loaded `AreaActivate` oriented volume matching and criteria bitmasks.

use igix_core::EnginePosition;
use igix_mission::OrientationAngles;
use igix_qvm::{BootstrapError, ScriptRuntime};

use crate::coords::ObjectPositionExt;
use crate::error::{GameplayError, GameplayErrorKind};
use crate::flow::commands::FlowScriptState;
use crate::flow::types::AreaHuman;
use crate::mission::GameplayTaskRecord;
use crate::player::WorldVector;

use super::init::{TaskTriple, field_expression, field_orientation, field_position};

/// Raw engine units per metre used by loaded area dimensions.
const RAW_UNITS_PER_METRE: f64 = 4096.0;

/// Script-visible criteria selectors registered for mission expressions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CriteriaSelector {
    /// Any human target.
    Human,

    /// Any vehicle target.
    Vehicle,

    /// Human team zero.
    Human0,

    /// Human team one.
    Human1,

    /// Human team two.
    Human2,

    /// Human team three.
    Human3,

    /// Human team four.
    Human4,

    /// Human team five.
    Human5,

    /// Human team six.
    Human6,

    /// Human team seven.
    Human7,
}

impl CriteriaSelector {
    /// Every selector in registration and parsing order.
    const ALL: [Self; 10] = [
        Self::Human,
        Self::Vehicle,
        Self::Human0,
        Self::Human1,
        Self::Human2,
        Self::Human3,
        Self::Human4,
        Self::Human5,
        Self::Human6,
        Self::Human7,
    ];

    /// Returns the script-visible selector name.
    const fn name(self) -> &'static str {
        match self {
            Self::Human => "CRITERIA_HUMAN",
            Self::Vehicle => "CRITERIA_VEHICLE",
            Self::Human0 => "CRITERIA_HUMAN0",
            Self::Human1 => "CRITERIA_HUMAN1",
            Self::Human2 => "CRITERIA_HUMAN2",
            Self::Human3 => "CRITERIA_HUMAN3",
            Self::Human4 => "CRITERIA_HUMAN4",
            Self::Human5 => "CRITERIA_HUMAN5",
            Self::Human6 => "CRITERIA_HUMAN6",
            Self::Human7 => "CRITERIA_HUMAN7",
        }
    }

    /// Returns the bit assigned to this selector.
    const fn bits(self) -> u32 {
        match self {
            Self::Human => 1,
            Self::Vehicle => 2,
            Self::Human0 => 4,
            Self::Human1 => 8,
            Self::Human2 => 16,
            Self::Human3 => 32,
            Self::Human4 => 64,
            Self::Human5 => 128,
            Self::Human6 => 256,
            Self::Human7 => 512,
        }
    }

    /// Resolves one script-visible selector name.
    fn from_name(token: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|selector| selector.name() == token)
    }
}

/// Bit selecting any human inside an `AreaActivate` box.
const CRITERIA_HUMAN_BIT: u32 = 1;

/// Bit selecting any vehicle inside an `AreaActivate` box.
const CRITERIA_VEHICLE_BIT: u32 = 2;

/// First bit assigned to team-specific human criteria selectors.
const CRITERIA_HUMAN_TEAM_BASE: u32 = 2;

/// Half extents in metres along the raw X, Y and Z axes of an oriented area box.
#[derive(Debug, Clone, Copy, PartialEq)]
struct AreaHalfExtents {
    /// Half extent along the raw X axis in metres.
    x: f64,

    /// Half extent along the raw Y axis in metres.
    y: f64,

    /// Half extent along the raw Z axis in metres.
    z: f64,
}

/// One row of the raw local-to-world rotation matrix for an oriented area box.
#[derive(Debug, Clone, Copy, PartialEq)]
struct AreaRotationRow {
    /// Row component multiplying raw X deltas.
    x: f64,

    /// Row component multiplying raw Y deltas.
    y: f64,

    /// Row component multiplying raw Z deltas.
    z: f64,
}

/// Raw local-to-world rotation matrix stored as three named rows.
#[derive(Debug, Clone, Copy, PartialEq)]
struct AreaRotation {
    /// First matrix row applied to the raw delta X component.
    first_row: AreaRotationRow,

    /// Second matrix row applied to the raw delta Y component.
    second_row: AreaRotationRow,

    /// Third matrix row applied to the raw delta Z component.
    third_row: AreaRotationRow,
}

/// Loaded oriented-box geometry and criteria mask for one `AreaActivate` task.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flow) struct AreaState {
    /// Render-local box center in metres.
    center: WorldVector,

    /// Half extents in metres along raw X, Y and Z axes.
    half_extents: AreaHalfExtents,

    /// Raw local-to-world rotation matrix from authored Euler angles.
    rotation: AreaRotation,

    /// Bitmask of criteria selectors evaluated by [`CriteriaSelector`].
    criteria: u32,
}

impl AreaState {
    /// Builds area geometry and criteria from loaded task fields.
    pub(in crate::flow) fn from_record(
        record: &GameplayTaskRecord,
        origin_engine: EnginePosition,
    ) -> Result<Self, GameplayError> {
        let position = field_position(record, "Position")
            .ok_or_else(|| area_error(record, "AreaActivate task is missing its Position field"))?;
        let orientation = field_orientation(record, "Orientation").ok_or_else(|| {
            area_error(record, "AreaActivate task is missing its Orientation field")
        })?;
        let dimensions = TaskTriple::read(record, "Dimensions").ok_or_else(|| {
            area_error(record, "AreaActivate task is missing its Dimensions field")
        })?;
        let criteria_source = field_expression(record, "Criteria")
            .ok_or_else(|| area_error(record, "AreaActivate task is missing its Criteria field"))?;
        let criteria =
            parse_criteria(&criteria_source).map_err(|message| area_error(record, &message))?;
        let half_extents = AreaHalfExtents {
            x: (f64::from(dimensions.first.abs()) / RAW_UNITS_PER_METRE) * 0.5,
            y: (f64::from(dimensions.second.abs()) / RAW_UNITS_PER_METRE) * 0.5,
            z: (f64::from(dimensions.third.abs()) / RAW_UNITS_PER_METRE) * 0.5,
        };

        Ok(Self {
            center: position.object_to_local(origin_engine),
            half_extents,
            rotation: raw_euler_matrix(orientation),
            criteria,
        })
    }

    /// Counts supplied humans and vehicles matching loaded criteria inside this box.
    pub(in crate::flow) fn count_active(
        &self,
        humans: &[AreaHuman],
        vehicles: &[WorldVector],
    ) -> i64 {
        let humans = humans
            .iter()
            .filter(|human| self.matches_human(human.team) && self.contains(human.position));
        let vehicles = vehicles.iter().filter(|vehicle| {
            self.criteria & CRITERIA_VEHICLE_BIT != 0 && self.contains(**vehicle)
        });

        (humans.count() + vehicles.count()) as i64
    }

    /// Reports whether one human team matches the authored criteria mask.
    fn matches_human(&self, team: i32) -> bool {
        if self.criteria & CRITERIA_HUMAN_BIT != 0 {
            return true;
        }

        (0..8).contains(&team)
            && self.criteria & (1_u32 << (CRITERIA_HUMAN_TEAM_BASE + team as u32)) != 0
    }

    /// Reports whether one render-local point lies inside this oriented box.
    fn contains(&self, position: WorldVector) -> bool {
        let delta = position.minus(self.center);
        let raw_x = delta.x;
        let raw_y = -delta.z;
        let raw_z = delta.y;
        let local_x = self.rotation.first_row.x * raw_x
            + self.rotation.second_row.x * raw_y
            + self.rotation.third_row.x * raw_z;

        if local_x.abs() > self.half_extents.x {
            return false;
        }

        let local_y = self.rotation.first_row.y * raw_x
            + self.rotation.second_row.y * raw_y
            + self.rotation.third_row.y * raw_z;

        if local_y.abs() > self.half_extents.y {
            return false;
        }

        let local_z = self.rotation.first_row.z * raw_x
            + self.rotation.second_row.z * raw_y
            + self.rotation.third_row.z * raw_z;

        local_z.abs() <= self.half_extents.z
    }
}

/// Parses a loaded criteria expression made of selectors joined by `|`.
fn parse_criteria(source: &str) -> Result<u32, String> {
    let mut mask = 0_u32;
    let mut found = false;

    for token in source.split('|') {
        let token = token.trim();

        if token.is_empty() {
            return Err("AreaActivate Criteria contains an empty selector".to_owned());
        }

        mask |= criteria_token(token).ok_or_else(|| {
            format!("AreaActivate Criteria references unknown selector '{token}'")
        })?;
        found = true;
    }

    if !found {
        return Err("AreaActivate Criteria is empty".to_owned());
    }

    Ok(mask)
}

/// Resolves one script criteria selector name into its internal bit.
fn criteria_token(token: &str) -> Option<u32> {
    CriteriaSelector::from_name(token).map(CriteriaSelector::bits)
}

/// Builds a raw z-up Euler rotation matrix `Rz(third) * Ry(second) * Rx(first)`.
fn raw_euler_matrix(angles: OrientationAngles) -> AreaRotation {
    let (sx, cx) = f64::from(angles.first).sin_cos();
    let (sy, cy) = f64::from(angles.second).sin_cos();
    let (sz, cz) = f64::from(angles.third).sin_cos();
    let rotate_x = AreaRotation {
        first_row: AreaRotationRow {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        },
        second_row: AreaRotationRow {
            x: 0.0,
            y: cx,
            z: -sx,
        },
        third_row: AreaRotationRow {
            x: 0.0,
            y: sx,
            z: cx,
        },
    };
    let rotate_y = AreaRotation {
        first_row: AreaRotationRow {
            x: cy,
            y: 0.0,
            z: sy,
        },
        second_row: AreaRotationRow {
            x: 0.0,
            y: 1.0,
            z: 0.0,
        },
        third_row: AreaRotationRow {
            x: -sy,
            y: 0.0,
            z: cy,
        },
    };
    let rotate_z = AreaRotation {
        first_row: AreaRotationRow {
            x: cz,
            y: -sz,
            z: 0.0,
        },
        second_row: AreaRotationRow {
            x: sz,
            y: cz,
            z: 0.0,
        },
        third_row: AreaRotationRow {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        },
    };

    multiply_matrix(multiply_matrix(rotate_z, rotate_y), rotate_x)
}

/// Multiplies two row-major 3x3 rotation matrices.
fn multiply_matrix(left: AreaRotation, right: AreaRotation) -> AreaRotation {
    AreaRotation {
        first_row: AreaRotationRow {
            x: left.first_row.x * right.first_row.x
                + left.first_row.y * right.second_row.x
                + left.first_row.z * right.third_row.x,
            y: left.first_row.x * right.first_row.y
                + left.first_row.y * right.second_row.y
                + left.first_row.z * right.third_row.y,
            z: left.first_row.x * right.first_row.z
                + left.first_row.y * right.second_row.z
                + left.first_row.z * right.third_row.z,
        },
        second_row: AreaRotationRow {
            x: left.second_row.x * right.first_row.x
                + left.second_row.y * right.second_row.x
                + left.second_row.z * right.third_row.x,
            y: left.second_row.x * right.first_row.y
                + left.second_row.y * right.second_row.y
                + left.second_row.z * right.third_row.y,
            z: left.second_row.x * right.first_row.z
                + left.second_row.y * right.second_row.z
                + left.second_row.z * right.third_row.z,
        },
        third_row: AreaRotationRow {
            x: left.third_row.x * right.first_row.x
                + left.third_row.y * right.second_row.x
                + left.third_row.z * right.third_row.x,
            y: left.third_row.x * right.first_row.y
                + left.third_row.y * right.second_row.y
                + left.third_row.z * right.third_row.y,
            z: left.third_row.x * right.first_row.z
                + left.third_row.y * right.second_row.z
                + left.third_row.z * right.third_row.z,
        },
    }
}

/// Registers script criteria constants on the flow expression runtime.
pub(in crate::flow) fn register_criteria_constants(
    runtime: &mut ScriptRuntime<FlowScriptState>,
) -> Result<(), BootstrapError> {
    for selector in CriteriaSelector::ALL {
        let value = selector.bits() as i32;

        runtime
            .registry_mut()
            .register_constant(selector.name(), igix_qvm::Value::int(value))?;
    }

    Ok(())
}

/// Builds one fail-closed area field diagnostic.
fn area_error(record: &GameplayTaskRecord, message: &str) -> GameplayError {
    GameplayError::without_offset(
        GameplayErrorKind::InvalidValue,
        &record.header.script_name,
        message.to_owned(),
    )
}
