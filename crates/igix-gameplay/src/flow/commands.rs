//! Native script command bindings for mission-flow and UI hooks.

use igix_qvm::expression::Scalar;
use igix_qvm::{BootstrapError, ScriptRuntime};

use crate::error::GameplayError;

use super::objects::register_criteria_constants;
use super::runtime::MissionFlowRuntime;

/// One registered movie-subtitle font slot and resource path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SubtitleFont {
    /// Font slot index authored in `MovieSubtitle_RegisterFont`.
    pub(crate) slot: i32,

    /// Font resource path supplied for that slot.
    pub(crate) path: String,
}

/// One registered movie-subtitle text descriptor argument list.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SubtitleText {
    /// Evaluated callback arguments in declared order.
    pub(crate) arguments: Vec<Scalar>,
}

/// Mutable flow-script state mutated by native expression commands.
#[derive(Debug, Clone)]
pub(crate) struct FlowScriptState {
    /// Mission id selected by `Game_SetMission`.
    pub(crate) mission_id: Option<i32>,

    /// Whether player movement and action input remains enabled.
    pub(crate) player_input_enabled: bool,

    /// Whether the computer/menu overlay is enabled.
    pub(crate) menu_enabled: bool,

    /// Whether music playback is enabled.
    pub(crate) music_enabled: bool,

    /// Music volume set by `Game_SetMusicVolume`.
    pub(crate) music_volume: f64,

    /// Sound-effect volume set by `Game_SetSFXVolume`.
    pub(crate) sfx_volume: f64,

    /// Whether the USA locale branch is active.
    pub(crate) country_usa: bool,

    /// Whether the cut-scene break key is currently held.
    pub(crate) break_cutscene_key: bool,

    /// Current LevelFlow failure flag visible to scripts.
    pub(crate) level_failed: bool,

    /// Number of cut-scene deletion requests issued by scripts.
    pub(crate) cutscene_deletions: u64,

    /// Serial increased on each `StatusMessageScreen_ClearMessages` call.
    pub(crate) clear_messages_serial: u64,

    /// Registered subtitle font slot/path pairs.
    pub(crate) subtitle_fonts: Vec<SubtitleFont>,

    /// Registered movie-subtitle text descriptors.
    pub(crate) subtitle_texts: Vec<SubtitleText>,
}

impl Default for FlowScriptState {
    fn default() -> Self {
        Self {
            mission_id: None,
            player_input_enabled: true,
            menu_enabled: true,
            music_enabled: true,
            music_volume: 1.0,
            sfx_volume: 1.0,
            country_usa: false,
            break_cutscene_key: false,
            level_failed: false,
            cutscene_deletions: 0,
            clear_messages_serial: 0,
            subtitle_fonts: Vec::new(),
            subtitle_texts: Vec::new(),
        }
    }
}

/// Registers all mission-flow, game and UI expression command handlers.
pub(crate) fn register(runtime: &mut ScriptRuntime<FlowScriptState>) -> Result<(), BootstrapError> {
    register_game_commands(runtime)?;
    register_flow_queries(runtime)?;
    register_criteria_constants(runtime)?;

    register_ui_commands(runtime)
}

/// Registers game state, volume and player-input commands.
fn register_game_commands(
    runtime: &mut ScriptRuntime<FlowScriptState>,
) -> Result<(), BootstrapError> {
    let registry = runtime.registry_mut();

    registry.register_expression_function("Game_SetMission", |runtime, args| {
        runtime.state_mut().mission_id = Some(integer_arg(args, 0) as i32);

        Ok(unit_result())
    })?;
    registry
        .register_expression_function("Game_UpdateVolume", |_runtime, _args| Ok(unit_result()))?;
    registry.register_expression_function("Game_DisablePlayerInput", |runtime, _args| {
        runtime.state_mut().player_input_enabled = false;

        Ok(unit_result())
    })?;
    registry.register_expression_function("Game_EnablePlayerInput", |runtime, _args| {
        runtime.state_mut().player_input_enabled = true;

        Ok(unit_result())
    })?;
    registry.register_expression_function("Game_SetMusicVolume", |runtime, args| {
        runtime.state_mut().music_volume = float_arg(args, 0);

        Ok(unit_result())
    })?;
    registry.register_expression_function("Game_SetSFXVolume", |runtime, args| {
        runtime.state_mut().sfx_volume = float_arg(args, 0);

        Ok(unit_result())
    })?;
    registry.register_expression_function("Game_EnableMusic", |runtime, _args| {
        runtime.state_mut().music_enabled = true;

        Ok(unit_result())
    })?;
    registry.register_expression_function("Game_DisableMusic", |runtime, _args| {
        runtime.state_mut().music_enabled = false;

        Ok(unit_result())
    })?;

    registry.register_expression_function("Game_CutsceneDelete", |runtime, _args| {
        runtime.state_mut().cutscene_deletions += 1;

        Ok(unit_result())
    })
}

/// Registers LevelFlow query expression commands.
fn register_flow_queries(
    runtime: &mut ScriptRuntime<FlowScriptState>,
) -> Result<(), BootstrapError> {
    let registry = runtime.registry_mut();

    registry.register_expression_function("LevelFlow_GetBreakCutSceneKey", |runtime, _args| {
        Ok(boolean_result(runtime.state().break_cutscene_key))
    })?;
    registry.register_expression_function("LevelFlow_IsCountryUSA", |runtime, _args| {
        Ok(boolean_result(runtime.state().country_usa))
    })?;
    registry.register_expression_function("LevelFlow_LevelFailed", |runtime, _args| {
        Ok(boolean_result(runtime.state().level_failed))
    })?;
    registry.register_expression_function("MenuManager_SetEnabled", |runtime, args| {
        runtime.state_mut().menu_enabled = integer_arg(args, 0) == 1;

        Ok(unit_result())
    })?;

    Ok(())
}

/// Registers subtitle and status-message UI command handlers.
fn register_ui_commands(
    runtime: &mut ScriptRuntime<FlowScriptState>,
) -> Result<(), BootstrapError> {
    let registry = runtime.registry_mut();

    registry.register_expression_function("MovieSubtitle_RegisterFont", |runtime, args| {
        let slot = integer_arg(args, 0) as i32;
        let path = text_arg(args, 1);

        runtime
            .state_mut()
            .subtitle_fonts
            .push(SubtitleFont { slot, path });

        Ok(Scalar::Int { value: 2 })
    })?;
    registry.register_expression_function("MovieSubtitle_RegisterText", |runtime, args| {
        runtime.state_mut().subtitle_texts.push(SubtitleText {
            arguments: args.to_vec(),
        });

        Ok(Scalar::Int { value: 14 })
    })?;

    registry.register_expression_function("StatusMessageScreen_ClearMessages", |runtime, _args| {
        runtime.state_mut().clear_messages_serial += 1;

        Ok(unit_result())
    })
}

/// Returns the integer argument at one index or zero when omitted.
fn integer_arg(arguments: &[Scalar], index: usize) -> i64 {
    arguments
        .get(index)
        .and_then(Scalar::as_int)
        .unwrap_or_default()
}

/// Returns the float argument at one index or zero when omitted.
fn float_arg(arguments: &[Scalar], index: usize) -> f64 {
    arguments
        .get(index)
        .and_then(Scalar::as_float)
        .unwrap_or_default()
}

/// Returns the text argument at one index or an empty string when absent.
fn text_arg(arguments: &[Scalar], index: usize) -> String {
    match arguments.get(index) {
        Some(Scalar::Text { value }) => value.clone(),
        _ => String::new(),
    }
}

/// Builds the recovered successful command result value.
fn unit_result() -> Scalar {
    Scalar::Int { value: 1 }
}

/// Builds a recovered boolean command result value.
fn boolean_result(value: bool) -> Scalar {
    Scalar::Int {
        value: i64::from(value),
    }
}

impl MissionFlowRuntime {
    /// Returns whether script flow commands currently allow player input.
    #[must_use]
    pub fn player_input_enabled(&self) -> bool {
        self.script.state().player_input_enabled
    }

    /// Returns whether the script menu overlay is enabled.
    #[must_use]
    pub fn menu_enabled(&self) -> bool {
        self.script.state().menu_enabled
    }

    /// Returns the mission id selected by `Game_SetMission`.
    #[must_use]
    pub fn scripted_mission_id(&self) -> Option<i32> {
        self.script.state().mission_id
    }

    /// Returns whether scripted music playback is enabled.
    #[must_use]
    pub fn music_enabled(&self) -> bool {
        self.script.state().music_enabled
    }

    /// Returns the scripted music volume.
    #[must_use]
    pub fn music_volume(&self) -> f64 {
        self.script.state().music_volume
    }

    /// Returns the scripted sound-effect volume.
    #[must_use]
    pub fn sfx_volume(&self) -> f64 {
        self.script.state().sfx_volume
    }

    /// Returns the number of scripted cutscene deletion requests.
    #[must_use]
    pub fn cutscene_deletions(&self) -> u64 {
        self.script.state().cutscene_deletions
    }

    /// Returns registered subtitle font count.
    #[must_use]
    pub fn subtitle_font_count(&self) -> usize {
        self.script.state().subtitle_fonts.len()
    }

    /// Returns registered subtitle text count.
    #[must_use]
    pub fn subtitle_text_count(&self) -> usize {
        self.script.state().subtitle_texts.len()
    }

    /// Returns whether the country-locale branch reports USA.
    #[must_use]
    pub fn country_usa(&self) -> bool {
        self.script.state().country_usa
    }

    /// Updates the cut-scene break key state read by script expressions.
    pub fn set_break_cutscene_key(&mut self, pressed: bool) {
        self.script.state_mut().break_cutscene_key = pressed;
    }

    /// Updates the USA-locale flag read by `LevelFlow_IsCountryUSA`.
    pub fn set_country_usa(&mut self, is_usa: bool) {
        self.script.state_mut().country_usa = is_usa;
    }

    /// Evaluates one named task expression when present, ignoring its result.
    pub(super) fn evaluate_named_expression(
        &mut self,
        index: usize,
        name: &str,
    ) -> Result<(), GameplayError> {
        let Some(expression_index) = self.tasks[index]
            .expressions
            .iter()
            .position(|expression| expression.name == name)
        else {
            return Ok(());
        };

        let _ = self.evaluate_task_expression(index, expression_index)?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use igix_qvm::ScriptRuntime;
    use igix_qvm::expression::Scalar;

    use super::{FlowScriptState, register};

    fn runtime() -> ScriptRuntime<FlowScriptState> {
        let mut runtime = ScriptRuntime::new(FlowScriptState::default());

        register(&mut runtime).expect("register flow commands");

        runtime
    }

    #[test]
    fn game_commands_update_flow_script_state() {
        let mut runtime = runtime();

        runtime
            .evaluate_expression("Game_SetMission(7)")
            .expect("mission");
        runtime
            .evaluate_expression("Game_DisablePlayerInput()")
            .expect("disable input");
        runtime
            .evaluate_expression("Game_DisableMusic()")
            .expect("disable music");
        runtime
            .evaluate_expression("Game_SetMusicVolume(0.25)")
            .expect("music volume");
        runtime
            .evaluate_expression("Game_SetSFXVolume(0.5)")
            .expect("sfx volume");
        assert_eq!(
            runtime
                .evaluate_expression("Game_CutsceneDelete()")
                .expect("cutscene delete"),
            Scalar::Int { value: 1 }
        );
        assert_eq!(
            runtime
                .evaluate_expression("StatusMessageScreen_ClearMessages()")
                .expect("clear messages"),
            Scalar::Int { value: 1 }
        );

        let state = runtime.state();

        assert_eq!(state.mission_id, Some(7));
        assert!(!state.player_input_enabled);
        assert!(!state.music_enabled);
        assert_eq!(state.music_volume, 0.25);
        assert_eq!(state.sfx_volume, 0.5);
        assert_eq!(state.cutscene_deletions, 1);
        assert_eq!(state.clear_messages_serial, 1);
    }

    #[test]
    fn ui_commands_update_flow_script_state() {
        let mut runtime = runtime();

        assert_eq!(
            runtime
                .evaluate_expression("MenuManager_SetEnabled(FALSE)")
                .expect("menu"),
            Scalar::Int { value: 1 }
        );
        assert_eq!(
            runtime
                .evaluate_expression("MovieSubtitle_RegisterFont(0, \"font1.fnt\")")
                .expect("font"),
            Scalar::Int { value: 2 }
        );
        assert_eq!(
            runtime
                .evaluate_expression(
                    "MovieSubtitle_RegisterText(0, \"Hello\", 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)"
                )
                .expect("text"),
            Scalar::Int { value: 14 }
        );

        let state = runtime.state();

        assert!(!state.menu_enabled);
        assert_eq!(state.subtitle_fonts.len(), 1);
        assert_eq!(state.subtitle_fonts[0].slot, 0);
        assert_eq!(state.subtitle_fonts[0].path, "font1.fnt");
        assert_eq!(state.subtitle_texts.len(), 1);
    }

    #[test]
    fn flow_queries_reflect_host_state() {
        let mut runtime = runtime();

        runtime.state_mut().country_usa = true;
        runtime.state_mut().level_failed = true;
        runtime.state_mut().break_cutscene_key = true;

        assert_eq!(
            runtime
                .evaluate_expression("LevelFlow_IsCountryUSA()")
                .expect("country"),
            Scalar::Int { value: 1 }
        );
        assert_eq!(
            runtime
                .evaluate_expression("LevelFlow_LevelFailed()")
                .expect("failed"),
            Scalar::Int { value: 1 }
        );
        assert_eq!(
            runtime
                .evaluate_expression("LevelFlow_GetBreakCutSceneKey()")
                .expect("break key"),
            Scalar::Int { value: 1 }
        );
        assert_eq!(
            runtime
                .evaluate_expression("GAME_FREQUENCY")
                .expect("frequency"),
            Scalar::Int { value: 30 }
        );
        assert_eq!(
            runtime.evaluate_expression("WORLD_METER").expect("meter"),
            Scalar::Int { value: 4096 }
        );
    }
}
