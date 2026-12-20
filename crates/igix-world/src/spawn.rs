//! Player spawn anchoring, grounding and initial camera orientation.

use igix_core::{EnginePosition, RawPosition, RenderPosition};
use igix_mission::MissionData;

use crate::error::{WorldError, WorldErrorKind};
use crate::geometry::{raw_position, rebase_engine};
use crate::model::{ModelMesh, ModelPlacement};
use crate::terrain::TerrainScene;

/// Standing eye offset above the HumanPlayer task origin, in engine metres.
pub(crate) const PLAYER_EYE_OFFSET_METRES: f64 = 0.69;

/// Spawn anchor and initial camera orientation derived from `HumanPlayer`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerSpawn {
    /// Player model stem from the typed `HumanPlayer` task.
    pub model: String,

    /// Script team identifier copied from the spawn task.
    pub team: i32,

    /// Raw spawn position anchoring the render-local origin.
    pub source_raw: RawPosition,

    /// Grounded render-local camera translation raised to standing eye height.
    pub render_position: RenderPosition,

    /// Initial engine camera yaw derived as raw gamma plus pi.
    pub camera_yaw: f32,

    /// Initial engine camera pitch; zero for the static spawn view.
    pub camera_pitch: f32,
}

impl PlayerSpawn {
    /// Returns the render-local feet position below the standing eye offset.
    #[must_use]
    pub fn feet_position(&self) -> RenderPosition {
        RenderPosition {
            x: self.render_position.x,
            y: self.render_position.y - PLAYER_EYE_OFFSET_METRES as f32,
            z: self.render_position.z,
        }
    }
}

/// Extracts the unique human spawn anchor and initial camera orientation.
pub(crate) fn build_spawn(
    mission: &MissionData,
) -> Result<(RawPosition, EnginePosition, PlayerSpawn), WorldError> {
    if mission.human_players.len() != 1 {
        return Err(WorldError::context(
            WorldErrorKind::MissingContext,
            "HumanPlayer",
            format!(
                "expected exactly one HumanPlayer spawn, found {}",
                mission.human_players.len()
            ),
        ));
    }

    let human = &mission.human_players[0];

    if !human.position.x.is_finite()
        || !human.position.y.is_finite()
        || !human.position.z.is_finite()
        || !human.gamma.is_finite()
    {
        return Err(WorldError::context(
            WorldErrorKind::InvalidScene,
            "HumanPlayer",
            "spawn position and gamma must be finite",
        ));
    }

    let origin_raw = raw_position(human.position.x, human.position.y, human.position.z);
    let origin_engine = origin_raw.to_engine();
    let eye_engine = EnginePosition {
        y: origin_engine.y + PLAYER_EYE_OFFSET_METRES,
        ..origin_engine
    };
    let render_position = rebase_engine(eye_engine, origin_engine);
    let spawn = PlayerSpawn {
        model: human.model.clone(),
        team: human.team,
        source_raw: origin_raw,
        render_position,
        camera_yaw: human.gamma + std::f32::consts::PI,
        camera_pitch: 0.0,
    };

    Ok((origin_raw, origin_engine, spawn))
}

/// Grounds the player spawn on the highest nearby model or terrain support.
pub(crate) fn ground_spawn(
    spawn: &mut PlayerSpawn,
    placements: &[ModelPlacement],
    models: &[ModelMesh],
    terrain: &TerrainScene,
) {
    let Some(support) = crate::model::spawn_support_height(placements, models, terrain, 0.0, 0.0)
    else {
        return;
    };

    spawn.render_position.y = support + PLAYER_EYE_OFFSET_METRES as f32;
}
