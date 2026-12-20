//! Loaded `AreaActivate` oriented volume matching and criteria bitmasks.

use igix_core::EnginePosition;
use igix_mission::OrientationAngles;
use igix_qvm::{BootstrapError, ScriptRuntime};

use crate::coords::object_to_local;
use crate::error::{GameplayError, GameplayErrorKind};
use crate::flow::commands::FlowScriptState;
use crate::flow::types::AreaHuman;
use crate::mission::GameplayTaskRecord;
use crate::player::WorldVector;

use super::init::{field_expression, field_orientation, field_position, field_triple};

/// Raw engine units per metre used by loaded area dimensions.
const RAW_UNITS_PER_METRE: f64 = 4096.0;

/// Script-visible `AreaActivate` criteria selectors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CriteriaSelector {
    /// Any human inside the box.
    Human,

    /// Any vehicle inside the box.
    Vehicle,

    /// Human from one specific script team.
    HumanTeam {
        /// Team index from zero through seven.
        index: u8,
    },
}

impl CriteriaSelector {
    /// Number of team-specific human selectors.
    const TEAM_COUNT: u8 = 8;

    /// Every registered selector in declaration order.
    const ALL: [Self; 10] = [
        Self::Human,
        Self::Vehicle,
        Self::HumanTeam { index: 0 },
        Self::HumanTeam { index: 1 },
        Self::HumanTeam { index: 2 },
        Self::HumanTeam { index: 3 },
        Self::HumanTeam { index: 4 },
        Self::HumanTeam { index: 5 },
        Self::HumanTeam { index: 6 },
        Self::HumanTeam { index: 7 },
    ];

    /// Script-visible selector name.
    fn name(self) -> &'static str {
        match self {
            Self::Human => "CRITERIA_HUMAN",
            Self::Vehicle => "CRITERIA_VEHICLE",
            Self::HumanTeam { index: 0 } => "CRITERIA_HUMAN0",
            Self::HumanTeam { index: 1 } => "CRITERIA_HUMAN1",
            Self::HumanTeam { index: 2 } => "CRITERIA_HUMAN2",
            Self::HumanTeam { index: 3 } => "CRITERIA_HUMAN3",
            Self::HumanTeam { index: 4 } => "CRITERIA_HUMAN4",
            Self::HumanTeam { index: 5 } => "CRITERIA_HUMAN5",
            Self::HumanTeam { index: 6 } => "CRITERIA_HUMAN6",
            Self::HumanTeam { index: 7 } => "CRITERIA_HUMAN7",
            Self::HumanTeam { .. } => "",
        }
    }

    /// Bitmask value exposed to and accepted from mission expressions.
    fn bit(self) -> u32 {
        match self {
            Self::Human => 1,
            Self::Vehicle => 2,
            Self::HumanTeam { index } => 1_u32 << (2 + u32::from(index)),
        }
    }
}

/// Loaded oriented-box geometry and criteria mask for one `AreaActivate` task.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flow) struct AreaState {
    /// Render-local box center in metres.
    center: WorldVector,

    /// Half extents in metres along raw X, Y and Z axes.
    half_extents: [f64; 3],

    /// Raw local-to-world rotation matrix from authored Euler angles.
    rotation: [[f64; 3]; 3],

    /// Bitmask of criteria selectors evaluated by mission expressions.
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
        let dimensions = field_triple(record, "Dimensions").ok_or_else(|| {
            area_error(record, "AreaActivate task is missing its Dimensions field")
        })?;
        let criteria_source = field_expression(record, "Criteria")
            .ok_or_else(|| area_error(record, "AreaActivate task is missing its Criteria field"))?;
        let criteria =
            parse_criteria(&criteria_source).map_err(|message| area_error(record, &message))?;
        let half_extents = [
            (f64::from(dimensions.0.abs()) / RAW_UNITS_PER_METRE) * 0.5,
            (f64::from(dimensions.1.abs()) / RAW_UNITS_PER_METRE) * 0.5,
            (f64::from(dimensions.2.abs()) / RAW_UNITS_PER_METRE) * 0.5,
        ];

        Ok(Self {
            center: object_to_local(position, origin_engine),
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
            self.criteria & CriteriaSelector::Vehicle.bit() != 0 && self.contains(**vehicle)
        });

        (humans.count() + vehicles.count()) as i64
    }

    /// Reports whether one human team matches the authored criteria mask.
    fn matches_human(&self, team: i32) -> bool {
        if self.criteria & CriteriaSelector::Human.bit() != 0 {
            return true;
        }

        (0..i32::from(CriteriaSelector::TEAM_COUNT)).contains(&team)
            && self.criteria & CriteriaSelector::HumanTeam { index: team as u8 }.bit() != 0
    }

    /// Reports whether one render-local point lies inside this oriented box.
    fn contains(&self, position: WorldVector) -> bool {
        let delta = position.minus(self.center);
        let raw_delta = [delta.x, -delta.z, delta.y];

        for axis in 0..3 {
            let local = self.rotation[0][axis] * raw_delta[0]
                + self.rotation[1][axis] * raw_delta[1]
                + self.rotation[2][axis] * raw_delta[2];

            if local.abs() > self.half_extents[axis] {
                return false;
            }
        }

        true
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
    CriteriaSelector::ALL
        .into_iter()
        .find(|selector| selector.name() == token)
        .map(CriteriaSelector::bit)
}

/// Builds a raw z-up Euler rotation matrix `Rz(third) * Ry(second) * Rx(first)`.
fn raw_euler_matrix(angles: OrientationAngles) -> [[f64; 3]; 3] {
    let (sx, cx) = f64::from(angles.first).sin_cos();
    let (sy, cy) = f64::from(angles.second).sin_cos();
    let (sz, cz) = f64::from(angles.third).sin_cos();
    let rotate_x = [[1.0, 0.0, 0.0], [0.0, cx, -sx], [0.0, sx, cx]];
    let rotate_y = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
    let rotate_z = [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]];

    multiply_matrix(multiply_matrix(rotate_z, rotate_y), rotate_x)
}

/// Multiplies two row-major 3x3 matrices.
fn multiply_matrix(left: [[f64; 3]; 3], right: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut output = [[0.0; 3]; 3];

    for (row, output_row) in output.iter_mut().enumerate() {
        for (column, value) in output_row.iter_mut().enumerate() {
            *value = (0..3)
                .map(|index| left[row][index] * right[index][column])
                .sum();
        }
    }

    output
}

/// Registers script criteria constants on the flow expression runtime.
pub(in crate::flow) fn register_criteria_constants(
    runtime: &mut ScriptRuntime<FlowScriptState>,
) -> Result<(), BootstrapError> {
    for selector in CriteriaSelector::ALL {
        runtime
            .registry_mut()
            .register_constant(selector.name(), igix_qvm::Value::int(selector.bit() as i32))?;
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
