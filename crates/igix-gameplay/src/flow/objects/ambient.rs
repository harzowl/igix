//! Loaded `AmbientArea` volume scheduling and sound-positional state.

use igix_core::EnginePosition;

use crate::coords::ObjectPositionExt;
use crate::error::{GameplayError, GameplayErrorKind};
use crate::flow::{runtime::MissionFlowRuntime, types::AmbientSoundState};
use crate::mission::GameplayTaskRecord;
use crate::player::WorldVector;

use super::ObjectBehavior;
use super::area::AreaRotation;
use super::init::{TaskTriple, field_float, field_orientation, field_position, required_text};

/// Volume step applied per 30 Hz tick while fading an ambient area.
const AMBIENT_FADE_STEP: f64 = 0.05;

/// Tick rate used to convert ambient delay seconds to countdown ticks.
const AMBIENT_TICKS_PER_SECOND: f64 = 30.0;

/// Re-arm delay scale recovered from the ambient-area update callback.
const AMBIENT_REARM_SCALE: f64 = 100.0;

/// Half-box dimensions in metres along raw area axes.
#[derive(Debug, Clone, Copy, PartialEq)]
struct AmbientBoxSize {
    /// Raw X half extent in metres.
    x: f64,

    /// Raw Y half extent in metres.
    y: f64,

    /// Raw Z half extent in metres.
    z: f64,
}

/// Loaded ambient-area volume, timer, sound list and random state.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flow) struct AmbientAreaState {
    /// Render-local area centre in metres.
    position: WorldVector,

    /// Raw local-to-world orientation matrix for box checks.
    rotation: AreaRotation,

    /// Half-box size in metres along raw axes.
    size: AmbientBoxSize,

    /// Minimum delay seconds before a sound may start.
    min_delay: f64,

    /// Random additional delay seconds.
    random_wait: f64,

    /// Split sound definition names from `SoundDef`.
    sound_names: Vec<String>,

    /// Current fading volume in `0..=1`.
    volume: f64,

    /// Remaining countdown ticks before selecting a sound.
    delay_ticks: f64,

    /// Currently active sound name, when playing.
    active_sound: Option<String>,

    /// Render-local listener position captured when the active bed changes.
    sound_position: WorldVector,

    /// Monotonic generation incremented on sound changes.
    generation: u64,

    /// Deterministic random state for delays and sound choice.
    random: crate::random::PseudoRandomState,
}

impl AmbientAreaState {
    /// Loads and validates required fields from one projected `AmbientArea` record.
    pub(in crate::flow) fn from_record(
        record: &GameplayTaskRecord,
        origin_engine: EnginePosition,
    ) -> Result<Self, GameplayError> {
        let type_name = "AmbientArea";
        let position = field_position(record, "Position")
            .ok_or_else(|| GameplayError::missing_field(record, type_name, "Position"))?;
        let orientation = field_orientation(record, "Orientation")
            .ok_or_else(|| GameplayError::missing_field(record, type_name, "Orientation"))?;
        let size = TaskTriple::read(record, "Size")
            .ok_or_else(|| GameplayError::missing_field(record, type_name, "Size"))?;
        let min_delay = field_float(record, "Min Delay")
            .ok_or_else(|| GameplayError::missing_field(record, type_name, "Min Delay"))?;
        let random_wait = field_float(record, "Random wait")
            .ok_or_else(|| GameplayError::missing_field(record, type_name, "Random wait"))?;
        let sound_def = required_text(record, type_name, "SoundDef")?;

        validate_ambient_numbers(record, min_delay, random_wait, size)?;

        let sound_names = parse_sound_names(record, &sound_def)?;
        let mut random =
            crate::random::PseudoRandomState::seeded(record.header.raw_task_index as u32);
        let delay_ticks =
            initial_delay_ticks(&mut random, f64::from(min_delay), f64::from(random_wait));

        Ok(Self {
            position: position.object_to_local(origin_engine),
            rotation: AreaRotation::from_euler(orientation),
            size: AmbientBoxSize {
                x: f64::from(size.first),
                y: f64::from(size.second),
                z: f64::from(size.third),
            },
            min_delay: f64::from(min_delay),
            random_wait: f64::from(random_wait),
            sound_names,
            volume: 0.0,
            delay_ticks,
            active_sound: None,
            sound_position: WorldVector::ZERO,
            generation: 0,
            random,
        })
    }

    /// Advances volume fade, delay countdown and active sound selection.
    ///
    /// The recovered ambient-area update fades volume by `0.05` per 30 Hz
    /// tick, selects one sound when its countdown reaches zero inside the
    /// box, keeps that selection at the listener while inside, and destroys
    /// the active sound when the fade reaches zero outside. While the sound
    /// is active its authored `DefineSound` loop flag decides whether it
    /// loops until release or plays once; the ambient area does not replay a
    /// finished one-shot selection until the fade reaches zero and the area
    /// is entered again. Re-arming after a fade-out uses the recovered
    /// `100`-tick-per-second delay scale.
    pub(in crate::flow) fn step(&mut self, listener: WorldVector, delta_seconds: f64) {
        let inside = self.contains(listener);
        let ticks = (delta_seconds * AMBIENT_TICKS_PER_SECOND).max(0.0);
        let fade = AMBIENT_FADE_STEP * ticks;

        if inside {
            self.volume = (self.volume + fade).min(1.0);
        } else {
            self.volume = (self.volume - fade).max(0.0);
        }

        if self.volume > 0.0 {
            if self.active_sound.is_none() {
                if inside && self.delay_ticks <= 0.0 {
                    self.select_sound(listener);
                }
            } else if inside {
                self.sound_position = listener;
            }
        } else {
            self.delay_ticks =
                rearm_delay_ticks(&mut self.random, self.min_delay, self.random_wait);
            self.active_sound = None;
        }

        if self.delay_ticks > 0.0 {
            self.delay_ticks = (self.delay_ticks - ticks).max(0.0);
        }
    }

    /// Reports whether one render-local listener lies inside the area box.
    fn contains(&self, listener: WorldVector) -> bool {
        let local = self.rotation.local_point(listener.minus(self.position));

        local.x.abs() < self.size.x && local.y.abs() < self.size.y && local.z.abs() < self.size.z
    }

    /// Chooses one authored sound name and increments its playback generation.
    fn select_sound(&mut self, listener: WorldVector) {
        if self.sound_names.is_empty() {
            return;
        }

        let index = ((self.random.next_unit() * self.sound_names.len() as f64) + 0.5).floor()
            as usize
            % self.sound_names.len();

        self.active_sound = Some(self.sound_names[index].clone());
        self.sound_position = listener;
        self.generation = self.generation.wrapping_add(1);
    }

    /// Builds the public host sound snapshot when a sound is currently active.
    pub(in crate::flow) fn snapshot(
        &self,
        raw_task_index: usize,
        task_id: i32,
    ) -> Option<AmbientSoundState> {
        let sound_name = self.active_sound.clone()?;

        (self.volume > 0.0).then_some(AmbientSoundState {
            raw_task_index,
            task_id,
            sound_name,
            position: self.sound_position,
            volume: self.volume as f32,
            generation: self.generation,
        })
    }
}

/// Validates finite positive ambient dimensions and non-negative delays.
fn validate_ambient_numbers(
    record: &GameplayTaskRecord,
    min_delay: f32,
    random_wait: f32,
    size: TaskTriple,
) -> Result<(), GameplayError> {
    let values = [f64::from(min_delay), f64::from(random_wait)];

    if values
        .iter()
        .any(|value| !value.is_finite() || *value < 0.0)
    {
        return Err(ambient_error(
            record,
            "AmbientArea delays must be finite and non-negative",
        ));
    }

    let dimensions = [size.first, size.second, size.third];

    if dimensions
        .iter()
        .any(|value| !value.is_finite() || *value <= 0.0)
    {
        return Err(ambient_error(
            record,
            "AmbientArea Size must be finite and positive",
        ));
    }

    Ok(())
}

/// Splits authored sound names on space, comma and semicolon delimiters.
fn parse_sound_names(
    record: &GameplayTaskRecord,
    source: &str,
) -> Result<Vec<String>, GameplayError> {
    let names: Vec<String> = source
        .split(|ch: char| ch == ' ' || ch == ',' || ch == ';')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect();

    if names.is_empty() || names.len() > 8 {
        return Err(ambient_error(
            record,
            "AmbientArea SoundDef must list between one and eight sound names",
        ));
    }

    Ok(names)
}

/// Draws one non-negative countdown value at the supplied tick scale.
fn draw_delay_value(
    random: &mut crate::random::PseudoRandomState,
    min_delay: f64,
    random_wait: f64,
    scale: f64,
) -> f64 {
    let value = (random.next_unit() * random_wait + min_delay) * scale;

    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}

/// Draws the initial countdown using the recovered 30-tick scale and
/// round-to-nearest-even behavior.
fn initial_delay_ticks(
    random: &mut crate::random::PseudoRandomState,
    min_delay: f64,
    random_wait: f64,
) -> f64 {
    draw_delay_value(random, min_delay, random_wait, AMBIENT_TICKS_PER_SECOND).round_ties_even()
}

/// Draws the fade-out re-arm countdown using the recovered 100-tick scale and
/// truncation after adding one half tick.
fn rearm_delay_ticks(
    random: &mut crate::random::PseudoRandomState,
    min_delay: f64,
    random_wait: f64,
) -> f64 {
    let value = draw_delay_value(random, min_delay, random_wait, AMBIENT_REARM_SCALE);

    if value > 0.0 {
        (value + 0.5).floor()
    } else {
        0.0
    }
}

/// Builds one fail-closed ambient-area diagnostic.
fn ambient_error(record: &GameplayTaskRecord, message: &str) -> GameplayError {
    GameplayError::without_offset(
        GameplayErrorKind::InvalidValue,
        &record.header.script_name,
        format!("AmbientArea: {message}"),
    )
}

impl MissionFlowRuntime {
    /// Advances one `AmbientArea` volume and sound scheduling step.
    pub(in crate::flow) fn step_ambient_area(&mut self, index: usize, delta_seconds: f64) {
        if !self.task_container_enabled(index) {
            return;
        }

        let listener = self
            .subsystems
            .ambient_listener
            .unwrap_or(WorldVector::ZERO);

        if let ObjectBehavior::AmbientArea { state } =
            &mut self.execution.tasks[index].object.behavior
        {
            state.step(listener, delta_seconds);
        }
    }

    /// Returns active ambient-area sound sources for host playback.
    #[must_use]
    pub fn ambient_area_sounds(&self) -> Vec<AmbientSoundState> {
        self.execution
            .tasks
            .iter()
            .enumerate()
            .filter_map(|(index, task)| {
                if !self.task_container_enabled(index) {
                    return None;
                }

                match &task.object.behavior {
                    ObjectBehavior::AmbientArea { state } => {
                        state.snapshot(task.task_state.raw_task_index, task.task_state.task_id)
                    }
                    _ => None,
                }
            })
            .collect()
    }
}
