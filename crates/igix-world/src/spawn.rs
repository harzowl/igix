//! Player spawn anchoring, grounding and initial camera orientation.

use igix_core::{
    EnginePosition, HUMAN_STANDING_TARGET_HEIGHT, RawPosition, RenderPosition, STANDING_EYE_HEIGHT,
};
use igix_mission::MissionData;

use crate::error::{WorldError, WorldErrorKind};
use crate::geometry::{raw_position, rebase_engine};
use crate::model::{ModelMesh, ModelPlacement};
use crate::terrain::TerrainScene;

/// Spawn anchor and initial camera orientation derived from `HumanPlayer`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerSpawn {
    /// Player model stem from the typed `HumanPlayer` task.
    pub model: String,

    /// Script team identifier copied from the spawn task.
    pub team: i32,

    /// Initial engine camera yaw derived as raw gamma plus pi.
    pub camera_yaw: f32,

    /// Initial engine camera pitch; zero for the static spawn view.
    pub camera_pitch: f32,

    /// Raw spawn position anchoring the render-local origin.
    pub source_raw: RawPosition,

    /// Grounded render-local camera translation raised to standing eye height.
    pub render_position: RenderPosition,
}

impl PlayerSpawn {
    /// Returns the render-local feet position below the standing eye height.
    #[must_use]
    pub fn feet_position(&self) -> RenderPosition {
        RenderPosition {
            x: self.render_position.x,
            y: self.render_position.y - STANDING_EYE_HEIGHT as f32,
            z: self.render_position.z,
        }
    }
}

/// Spawn anchor coordinates and initial camera orientation for one mission.
pub(crate) struct SpawnAnchor {
    /// Raw spawn position anchoring render-local rebasing.
    pub(crate) origin_raw: RawPosition,

    /// Engine-space spawn position before render-local rebasing.
    pub(crate) origin_engine: EnginePosition,

    /// Grounded player spawn and initial camera pose.
    pub(crate) spawn: PlayerSpawn,
}

impl SpawnAnchor {
    /// Extracts the unique human spawn anchor and initial camera orientation.
    pub(crate) fn build(mission: &MissionData) -> Result<Self, WorldError> {
        if mission.world_state.human_players.len() != 1 {
            return Err(WorldError::context(
                WorldErrorKind::MissingContext,
                "HumanPlayer",
                format!(
                    "expected exactly one HumanPlayer spawn, found {}",
                    mission.world_state.human_players.len()
                ),
            ));
        }

        let human = &mission.world_state.human_players[0];

        if !human.position.x.is_finite()
            || !human.position.y.is_finite()
            || !human.position.z.is_finite()
            || !human.heading_model.gamma.is_finite()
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
            y: origin_engine.y + HUMAN_STANDING_TARGET_HEIGHT,
            ..origin_engine
        };
        let render_position = rebase_engine(eye_engine, origin_engine);
        let spawn = PlayerSpawn {
            model: human.heading_model.model.clone(),
            team: human.team,
            camera_yaw: human.heading_model.gamma + std::f32::consts::PI,
            camera_pitch: 0.0,
            source_raw: origin_raw,
            render_position,
        };

        Ok(Self {
            origin_raw,
            origin_engine,
            spawn,
        })
    }
}

impl PlayerSpawn {
    /// Grounds the player spawn on the highest nearby model or terrain support.
    pub(crate) fn ground(
        &mut self,
        placements: &[ModelPlacement],
        models: &[ModelMesh],
        terrain: &TerrainScene,
    ) {
        let Some(support) =
            crate::model::spawn_support_height(placements, models, terrain, 0.0, 0.0)
        else {
            return;
        };

        self.render_position.y = support + STANDING_EYE_HEIGHT as f32;
    }
}
