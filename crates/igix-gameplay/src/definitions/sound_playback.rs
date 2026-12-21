//! Conditional sound playback resolution from loaded sound definitions.

use super::sound::SoundCatalog;
use super::sound_types::{SoundBase, SoundDefinitionKind};

/// Resolved leaf playback fields for one conditional sound request.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundPlaybackSpec {
    /// Shared sample key, offset, gain and audible distance fields.
    pub base: SoundBase,

    /// Whether playback repeats until stopped.
    pub looping: bool,

    /// Authored playback duration in seconds, when constrained.
    pub duration_seconds: Option<f32>,
}

impl SoundCatalog {
    /// Finds one definition index depth-first in declaration order.
    pub(super) fn find_index(&self, name: &str) -> Option<usize> {
        let mut stack: Vec<usize> = self.roots.iter().rev().copied().collect();

        while let Some(index) = stack.pop() {
            let definition = self.definitions.get(index)?;

            if definition.name == name {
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
        let Some(index) = self.find_index(name) else {
            return Vec::new();
        };
        let mut specs = Vec::new();

        self.collect_playback_specs(index, &mut specs);

        specs
    }

    /// Collects leaf playback specs under one definition index.
    fn collect_playback_specs(&self, index: usize, specs: &mut Vec<SoundPlaybackSpec>) {
        let Some(definition) = self.definitions.get(index) else {
            return;
        };

        match &definition.kind {
            SoundDefinitionKind::Group => {
                for &child in &definition.children {
                    self.collect_playback_specs(child, specs);
                }
            }
            SoundDefinitionKind::Sound { base, looping, .. } => {
                specs.push(playback_spec(base, *looping, None));
            }
            SoundDefinitionKind::Graph { base, .. } => {
                specs.push(playback_spec(base, true, None));
            }
            SoundDefinitionKind::TriggerOnce {
                base,
                duration,
                looping,
                ..
            } => {
                let duration_seconds = (*duration >= 0.0).then_some(*duration);

                specs.push(playback_spec(base, *looping, duration_seconds));
            }
        }
    }
}

/// Builds one leaf playback spec from shared base and timing fields.
fn playback_spec(
    base: &SoundBase,
    looping: bool,
    duration_seconds: Option<f32>,
) -> SoundPlaybackSpec {
    SoundPlaybackSpec {
        base: base.clone(),
        looping,
        duration_seconds,
    }
}
