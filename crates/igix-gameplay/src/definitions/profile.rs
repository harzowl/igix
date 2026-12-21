//! Configuration script bindings for player profiles and controls.

use igix_qvm::{BootstrapError, Value};

use crate::error::{GameplayError, GameplayErrorKind};
use crate::value::{DataValue, arg_bool, arg_float, arg_int, arg_text};

use super::script::{DefinitionRuntime, DefinitionRuntimeBindings, ScriptCall};

mod players;

pub use players::{
    PlayerCore, PlayerDisplay, PlayerFx, PlayerMouse, PlayerMusic, PlayerProfile, PlayerSpeech,
    ProfileInputRemap,
};

/// Profile catalog parsed from `config.qvm` or a language configuration script.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlayerProfileCatalog {
    /// Active profile index from `GOStart`.
    pub active_index: i32,

    /// Parsed player profiles in script order.
    pub profiles: Vec<PlayerProfile>,

    /// Content-control password from `GOContentControlPW`.
    pub content_control_password: String,
}

/// Binds config-script player-profile callbacks onto a definition runtime.
pub(crate) trait ProfileDefinitionBindings {
    /// Registers config-script lifecycle and player commands.
    fn register_profile_lifecycle(&mut self) -> Result<(), BootstrapError>;

    /// Registers input-profile and active-mission commands.
    fn register_profile_input(&mut self) -> Result<(), BootstrapError>;

    /// Registers graphics and option commands.
    fn register_profile_graphics(&mut self) -> Result<(), BootstrapError>;

    /// Registers sound option commands.
    fn register_profile_sound(&mut self) -> Result<(), BootstrapError>;
}

impl ProfileDefinitionBindings for DefinitionRuntime {
    fn register_profile_lifecycle(&mut self) -> Result<(), BootstrapError> {
        self.bind_runtime_value("GOStart", |runtime, call| {
            let active = arg_int(call.values(), 0, &call.script, call.pc, "GOStart.active")?;
            let password = std::mem::take(
                &mut runtime
                    .state_mut()
                    .core_state
                    .profiles
                    .content_control_password,
            );

            runtime.state_mut().core_state.profiles = PlayerProfileCatalog {
                active_index: active,
                content_control_password: password,
                ..PlayerProfileCatalog::default()
            };

            Ok(config_result())
        })?;
        self.bind_runtime_value("GOPlayer", |runtime, call| {
            let name = arg_text(call.values(), 0, &call.script, call.pc, "GOPlayer.name")?;
            let profile = PlayerProfile {
                player_core: PlayerCore {
                    name,
                    ..PlayerCore::default()
                },
                ..PlayerProfile::default()
            };

            runtime
                .state_mut()
                .core_state
                .profiles
                .profiles
                .push(profile);

            Ok(config_result())
        })?;

        self.bind_runtime_value("GOContentControlPW", |runtime, call| {
            let password = arg_text(
                call.values(),
                0,
                &call.script,
                call.pc,
                "GOContentControlPW.password",
            )?;

            runtime
                .state_mut()
                .core_state
                .profiles
                .content_control_password = password;

            Ok(config_result())
        })
    }

    fn register_profile_input(&mut self) -> Result<(), BootstrapError> {
        self.bind_runtime_value("GOInRemap", |runtime, call| {
            let remap = ProfileInputRemap {
                action: config_token(call, 0, "GOInRemap.action")?,
                device: config_token(call, 1, "GOInRemap.device")?,
                key: config_token(call, 2, "GOInRemap.key")?,
            };

            update_last(runtime, call, |profile| {
                profile.player_core.remaps.push(remap)
            })?;

            Ok(config_result())
        })?;
        self.bind_runtime_value("GOInMouInv", |runtime, call| {
            let value = arg_int(call.values(), 0, &call.script, call.pc, "GOInMouInv.value")?;

            update_last(runtime, call, |profile| {
                profile.player_mouse.mouse_invert = value
            })?;

            Ok(config_result())
        })?;
        self.bind_runtime_value("GOInMouSens", |runtime, call| {
            let value = arg_float(call.values(), 0, &call.script, call.pc, "GOInMouSens.value")?;

            update_last(runtime, call, |profile| {
                profile.player_mouse.mouse_sensitivity = value
            })?;

            Ok(config_result())
        })?;

        self.bind_runtime_value("GOActiveMission", |runtime, call| {
            let value = arg_int(
                call.values(),
                0,
                &call.script,
                call.pc,
                "GOActiveMission.id",
            )?;

            update_last(runtime, call, |profile| {
                profile.player_core.active_mission = value
            })?;

            Ok(config_result())
        })
    }

    fn register_profile_graphics(&mut self) -> Result<(), BootstrapError> {
        register_display(self)?;

        register_game_options(self)
    }

    fn register_profile_sound(&mut self) -> Result<(), BootstrapError> {
        self.bind_runtime_value("GOSoundSpeech", |runtime, call| {
            let setting = sound_pair(call, "GOSoundSpeech")?;

            update_last(runtime, call, |profile| {
                profile.player_speech.speech_enabled = setting.enabled;
                profile.player_speech.speech_volume = setting.volume;
            })?;

            Ok(config_result())
        })?;
        self.bind_runtime_value("GOSoundMusic", |runtime, call| {
            let setting = sound_pair(call, "GOSoundMusic")?;

            update_last(runtime, call, |profile| {
                profile.player_music.music_enabled = setting.enabled;
                profile.player_music.music_volume = setting.volume;
            })?;

            Ok(config_result())
        })?;

        self.bind_runtime_value("GOSoundFX", |runtime, call| {
            let setting = sound_pair(call, "GOSoundFX")?;

            update_last(runtime, call, |profile| {
                profile.player_fx.fx_enabled = setting.enabled;
                profile.player_fx.fx_volume = setting.volume;
            })?;

            Ok(config_result())
        })
    }
}

/// Registers display and performance option commands.
fn register_display(runtime: &mut DefinitionRuntime) -> Result<(), BootstrapError> {
    runtime.bind_runtime_value("GOGfxDisp", |runtime, call| {
        let width = arg_int(call.values(), 0, &call.script, call.pc, "GOGfxDisp.width")?;
        let height = arg_int(call.values(), 1, &call.script, call.pc, "GOGfxDisp.height")?;
        let bpp = arg_int(call.values(), 2, &call.script, call.pc, "GOGfxDisp.bpp")?;

        update_last(runtime, call, |profile| {
            profile.player_display.display_width = width;
            profile.player_display.display_height = height;
            profile.player_display.display_bpp = bpp;
        })?;

        Ok(config_result())
    })?;
    runtime.bind_runtime_value("GOGfxDevice", |runtime, call| {
        let value = arg_text(call.values(), 0, &call.script, call.pc, "GOGfxDevice.name")?;

        update_last(runtime, call, |profile| {
            profile.player_core.graphics_device = value
        })?;

        Ok(config_result())
    })?;
    runtime.bind_runtime_value("GOGfxGamma", |runtime, call| {
        let value = arg_float(call.values(), 0, &call.script, call.pc, "GOGfxGamma.value")?;

        update_last(runtime, call, |profile| profile.player_core.gamma = value)?;

        Ok(config_result())
    })?;

    runtime.bind_runtime_value("GOGfxPerformance", |runtime, call| {
        let value = arg_int(
            call.values(),
            0,
            &call.script,
            call.pc,
            "GOGfxPerformance.value",
        )?;

        update_last(runtime, call, |profile| {
            profile.player_core.performance = value
        })?;

        Ok(config_result())
    })
}

/// Registers language, difficulty and gore option commands.
fn register_game_options(runtime: &mut DefinitionRuntime) -> Result<(), BootstrapError> {
    runtime.bind_runtime_value("GOGameLang", |runtime, call| {
        let value = config_token(call, 0, "GOGameLang.language")?;

        update_last(runtime, call, |profile| {
            profile.player_core.language = value
        })?;

        Ok(config_result())
    })?;
    runtime.bind_runtime_value("GOGameDiff", |runtime, call| {
        let value = config_token(call, 0, "GOGameDiff.difficulty")?;

        update_last(runtime, call, |profile| {
            profile.player_core.difficulty = value
        })?;

        Ok(config_result())
    })?;

    runtime.bind_runtime_value("GOIsBlood", |runtime, call| {
        let value = arg_bool(call.values(), 0, &call.script, call.pc, "GOIsBlood.value")?;

        update_last(runtime, call, |profile| {
            profile.player_core.blood_enabled = value
        })?;

        Ok(config_result())
    })
}

/// One parsed sound option enable flag and volume pair from a config callback.
#[derive(Debug, Clone, Copy, PartialEq)]
struct SoundSetting {
    /// Whether the authored sound channel is enabled.
    enabled: bool,

    /// Channel volume multiplier parsed from the callback's second argument.
    volume: f32,
}

/// Parses one sound enable flag and volume pair from a config callback.
fn sound_pair(call: &ScriptCall, callback: &str) -> Result<SoundSetting, GameplayError> {
    let enabled = arg_bool(
        call.values(),
        0,
        &call.script,
        call.pc,
        &format!("{callback}.enabled"),
    )?;
    let volume = arg_float(
        call.values(),
        1,
        &call.script,
        call.pc,
        &format!("{callback}.volume"),
    )?;

    Ok(SoundSetting { enabled, volume })
}

/// Builds the recovered zero result returned by configuration commands.
fn config_result() -> Value {
    Value::int(0)
}

/// Converts one config token to its authored label or decimal number.
fn config_token(call: &ScriptCall, index: usize, field: &str) -> Result<String, GameplayError> {
    let value = call.values().get(index).ok_or_else(|| {
        GameplayError::at(
            GameplayErrorKind::MalformedCallback,
            &call.script,
            call.pc,
            format!("{field} missing argument {index}"),
        )
    })?;

    Ok(match value {
        DataValue::Int { value } => value.to_string(),
        DataValue::Float { value } => value.to_string(),
        DataValue::Bool { value } => value.to_string(),
        DataValue::Text { value } | DataValue::Symbol { name: value } => value.clone(),
        DataValue::Unit => "unit".to_owned(),
    })
}

/// Applies one update to the most recently created profile.
fn update_last(
    runtime: &mut DefinitionRuntime,
    call: &ScriptCall,
    update: impl FnOnce(&mut PlayerProfile),
) -> Result<(), GameplayError> {
    let Some(profile) = runtime.state_mut().core_state.profiles.profiles.last_mut() else {
        return Err(GameplayError::at(
            GameplayErrorKind::InvalidValue,
            &call.script,
            call.pc,
            format!("{} appears before GOPlayer", call.name),
        ));
    };

    update(profile);

    Ok(())
}
