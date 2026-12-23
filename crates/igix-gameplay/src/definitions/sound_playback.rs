//! Conditional sound playback resolution from loaded sound definitions.

use super::sound::SoundCatalog;
use super::sound_types::{SoundBase, SoundDefinitionKind};
use crate::sound::SoundPlaybackParameters;

/// Resolved graph envelope and parameter binding from one `DefineGraph`.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundGraphSpec {
    /// Gain-curve parameter index or `-1`.
    pub gain_param: i32,

    /// Pitch-curve parameter index or `-1`.
    pub pitch_param: i32,

    /// Dynamic key parameter index or `-1`.
    pub key_param: i32,

    /// Additional pitch parameter index or `-1`.
    pub pitch_add_param: i32,

    /// Eleven gain envelope points sampled over parameter 0..1.
    pub gain_curve: Vec<f32>,

    /// Eleven pitch envelope points sampled over parameter 0..1.
    pub pitch_curve: Vec<f32>,
}

impl SoundGraphSpec {
    /// Evaluates one eleven-point authored curve with linear interpolation.
    pub fn evaluate_curve(curve: &[f32], parameter: f32) -> f32 {
        if curve.is_empty() {
            return 1.0;
        }

        let clamped = parameter.clamp(0.0, 1.0);
        let scaled = clamped * (curve.len() - 1) as f32;
        let lower = scaled.floor() as usize;
        let upper = (lower + 1).min(curve.len() - 1);
        let fraction = scaled - lower as f32;

        curve[lower] + (curve[upper] - curve[lower]) * fraction
    }

    /// Returns the interpolated gain envelope at one parameter value.
    pub fn gain_at(&self, parameter: f32) -> f32 {
        Self::evaluate_curve(&self.gain_curve, parameter)
    }

    /// Returns the interpolated pitch envelope at one parameter value.
    pub fn pitch_at(&self, parameter: f32) -> f32 {
        Self::evaluate_curve(&self.pitch_curve, parameter)
    }
}

/// Resolved trigger-once condition metadata from one `DefineTriggerOnce`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundTriggerSpec {
    /// Trigger condition parameter index.
    pub trigger_param: i32,

    /// Gain parameter index or `-1`.
    pub gain_param: i32,

    /// Pitch parameter index or `-1`.
    pub pitch_param: i32,

    /// Dynamic key parameter index or `-1`.
    pub key_param: i32,

    /// Whether a zero trigger value fires the trigger.
    pub invert: bool,
}

impl SoundTriggerSpec {
    /// Returns whether one authored trigger parameter value fires playback.
    pub fn fires(&self, trigger_value: f32) -> bool {
        (trigger_value != 0.0) ^ self.invert
    }

    /// Evaluates the trigger condition from a runtime parameter table.
    #[must_use]
    pub fn fires_with_parameters(&self, parameters: &SoundPlaybackParameters) -> bool {
        let value = parameters.float(self.trigger_param).unwrap_or(0.0);

        self.fires(value)
    }
}

/// Resolved leaf playback fields for one conditional sound request.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundPlaybackSpec {
    /// Shared sample key, offset, gain and audible distance fields.
    pub base: SoundBase,

    /// Whether this leaf is nested under a group root.
    ///
    /// A root leaf's local position is overwritten when the engine calls
    /// `SetSoundInstancePosition`, while a group instantiation retains each
    /// child leaf's authored `DefineSound` offset.
    pub offset_is_group_local: bool,

    /// Whether playback repeats until stopped.
    pub looping: bool,

    /// Authored playback duration in seconds, when constrained.
    pub duration_seconds: Option<f32>,

    /// Authored graph envelopes and parameter indices when this leaf is a graph.
    pub graph: Option<SoundGraphSpec>,

    /// Authored trigger metadata when this leaf is a trigger-once definition.
    pub trigger: Option<SoundTriggerSpec>,

    /// Authored volume parameter index for a plain sound definition or `-1`.
    pub volume_param: i32,

    /// Authored pitch parameter index for a plain sound definition or `-1`.
    pub pitch_param: i32,

    /// Authored dynamic key parameter index for a plain sound definition or `-1`.
    pub key_param: i32,
}

impl SoundPlaybackSpec {
    /// Builds one direct streaming leaf that bypasses mission sound definitions.
    #[must_use]
    pub fn simple_stream(sample_key: String) -> Self {
        Self {
            base: SoundBase {
                sample_key,
                volume: 1.0,
                min_distance: 0.0,
                max_distance: 1.0,
                offset: super::sound_types::SoundOffset {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                },
            },
            offset_is_group_local: false,
            looping: false,
            duration_seconds: None,
            graph: None,
            trigger: None,
            volume_param: -1,
            pitch_param: -1,
            key_param: -1,
        }
    }

    /// Returns the base volume scaled by the authored graph envelope at one parameter value.
    #[must_use]
    pub fn volume_at(&self, parameter: f32) -> f32 {
        let envelope = self
            .graph
            .as_ref()
            .map_or(1.0, |graph| graph.gain_at(parameter));

        (self.base.volume * envelope).clamp(0.0, 1.0)
    }

    /// Returns the authored pitch multiplier at one parameter value.
    #[must_use]
    pub fn pitch_at(&self, parameter: f32) -> f32 {
        self.graph
            .as_ref()
            .map_or(1.0, |graph| graph.pitch_at(parameter))
    }

    /// Evaluates gain using a runtime parameter table.
    #[must_use]
    pub fn volume_with_parameters(&self, parameters: &SoundPlaybackParameters) -> f32 {
        if let Some(graph) = &self.graph {
            let envelope = parameters
                .float(graph.gain_param)
                .map_or(1.0, |value| graph.gain_at(value));

            return (self.base.volume * envelope).clamp(0.0, 1.0);
        }

        if let Some(trigger) = &self.trigger {
            let gain = parameters
                .float(trigger.gain_param)
                .map_or(1.0, |value| value.clamp(0.0, 1.0));

            return (self.base.volume * gain).clamp(0.0, 1.0);
        }

        parameters.float(self.volume_param).map_or_else(
            || self.base.volume.clamp(0.0, 1.0),
            |value| value.clamp(0.0, 1.0),
        )
    }

    /// Evaluates pitch using a runtime parameter table.
    #[must_use]
    pub fn pitch_with_parameters(&self, parameters: &SoundPlaybackParameters) -> f32 {
        if let Some(graph) = &self.graph {
            let mut pitch = parameters
                .float(graph.pitch_param)
                .map_or(1.0, |value| graph.pitch_at(value));

            if let Some(addition) = parameters.float(graph.pitch_add_param) {
                pitch += addition;
            }

            return pitch.max(0.0);
        }

        if let Some(trigger) = &self.trigger {
            return parameters
                .float(trigger.pitch_param)
                .map_or(1.0, |value| value.clamp(0.5, 2.0));
        }

        parameters
            .float(self.pitch_param)
            .map_or(1.0, |value| value.clamp(0.5, 2.0))
    }

    /// Resolves the sample key, honoring a dynamic key parameter when supplied.
    #[must_use]
    pub fn sample_key_with_parameters(&self, parameters: &SoundPlaybackParameters) -> String {
        let key_param = self
            .graph
            .as_ref()
            .map_or(self.key_param, |graph| graph.key_param);
        let key_param = self
            .trigger
            .as_ref()
            .map_or(key_param, |trigger| trigger.key_param);

        parameters
            .key(key_param)
            .map_or_else(|| self.base.sample_key.clone(), str::to_owned)
    }

    /// Reports whether a trigger-once leaf fires with the supplied parameters.
    #[must_use]
    pub fn triggered_by(&self, parameters: &SoundPlaybackParameters) -> bool {
        self.trigger
            .as_ref()
            .is_none_or(|trigger| trigger.fires_with_parameters(parameters))
    }
}

impl SoundCatalog {
    /// Finds one definition index depth-first in declaration order.
    pub(super) fn find_index(&self, name: &str) -> Option<usize> {
        self.find_index_matching(name, false)
    }

    /// Finds one definition index, optionally comparing names ASCII-insensitively.
    fn find_index_matching(&self, name: &str, ignore_ascii_case: bool) -> Option<usize> {
        let mut stack: Vec<usize> = self.roots.iter().rev().copied().collect();

        while let Some(index) = stack.pop() {
            let definition = self.definitions.get(index)?;
            let matched = if ignore_ascii_case {
                definition.name.eq_ignore_ascii_case(name)
            } else {
                definition.name == name
            };

            if matched {
                return Some(index);
            }

            for child in definition.children.iter().rev() {
                stack.push(*child);
            }
        }

        None
    }

    /// Resolves a named definition or group into ordered leaf playback specs.
    #[must_use]
    pub fn playback_specs(&self, name: &str) -> Vec<SoundPlaybackSpec> {
        self.playback_specs_matching(name, false)
    }

    /// Resolves one definition using ASCII case-insensitive name matching.
    #[must_use]
    pub fn playback_specs_ignore_ascii_case(&self, name: &str) -> Vec<SoundPlaybackSpec> {
        self.playback_specs_matching(name, true)
    }

    /// Resolves one definition into ordered leaf playback specs.
    #[must_use]
    pub fn playback_specs_matching(
        &self,
        name: &str,
        ignore_ascii_case: bool,
    ) -> Vec<SoundPlaybackSpec> {
        let Some(index) = self.find_index_matching(name, ignore_ascii_case) else {
            return Vec::new();
        };
        let mut specs = Vec::new();

        self.collect_playback_specs(index, false, &mut specs);

        specs
    }

    /// Collects leaf playback specs under one definition index.
    fn collect_playback_specs(
        &self,
        index: usize,
        group_local: bool,
        specs: &mut Vec<SoundPlaybackSpec>,
    ) {
        let Some(definition) = self.definitions.get(index) else {
            return;
        };

        match &definition.kind {
            SoundDefinitionKind::Group => {
                for &child in &definition.children {
                    self.collect_playback_specs(child, true, specs);
                }
            }
            SoundDefinitionKind::Sound {
                base,
                volume_param,
                pitch_param,
                key_param,
                looping,
                ..
            } => {
                specs.push(playback_spec(
                    base,
                    group_local,
                    *looping,
                    None,
                    None,
                    None,
                    SoundParameterIndices {
                        volume: *volume_param,
                        pitch: *pitch_param,
                        key: *key_param,
                    },
                ));
            }
            SoundDefinitionKind::Graph {
                base,
                gain_param,
                pitch_param,
                key_param,
                pitch_add_param,
                gain_curve,
                pitch_curve,
            } => {
                let graph = SoundGraphSpec {
                    gain_param: *gain_param,
                    pitch_param: *pitch_param,
                    key_param: *key_param,
                    pitch_add_param: *pitch_add_param,
                    gain_curve: gain_curve.clone(),
                    pitch_curve: pitch_curve.clone(),
                };

                specs.push(playback_spec(
                    base,
                    group_local,
                    true,
                    None,
                    Some(graph),
                    None,
                    SoundParameterIndices::NONE,
                ));
            }
            SoundDefinitionKind::TriggerOnce {
                base,
                duration,
                trigger_param,
                gain_param,
                pitch_param,
                key_param,
                looping,
                invert,
            } => {
                let duration_seconds = (*duration >= 0.0).then_some(*duration);
                let trigger = SoundTriggerSpec {
                    trigger_param: *trigger_param,
                    gain_param: *gain_param,
                    pitch_param: *pitch_param,
                    key_param: *key_param,
                    invert: *invert,
                };

                specs.push(playback_spec(
                    base,
                    group_local,
                    *looping,
                    duration_seconds,
                    None,
                    Some(trigger),
                    SoundParameterIndices::NONE,
                ));
            }
        }
    }
}

/// Authored plain sound parameter-table bindings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SoundParameterIndices {
    /// Volume parameter index or `-1`.
    volume: i32,

    /// Pitch parameter index or `-1`.
    pitch: i32,

    /// Dynamic key parameter index or `-1`.
    key: i32,
}

impl SoundParameterIndices {
    /// Empty parameter binding used by graph and trigger leaves.
    const NONE: Self = Self {
        volume: -1,
        pitch: -1,
        key: -1,
    };
}

/// Builds one leaf playback spec from shared base and timing fields.
fn playback_spec(
    base: &SoundBase,
    offset_is_group_local: bool,
    looping: bool,
    duration_seconds: Option<f32>,
    graph: Option<SoundGraphSpec>,
    trigger: Option<SoundTriggerSpec>,
    indices: SoundParameterIndices,
) -> SoundPlaybackSpec {
    SoundPlaybackSpec {
        base: base.clone(),
        offset_is_group_local,
        looping,
        duration_seconds,
        graph,
        trigger,
        volume_param: indices.volume,
        pitch_param: indices.pitch,
        key_param: indices.key,
    }
}
