//! Sound definition catalog from `sounds.qvm` callback calls.

use std::collections::HashMap;

use igix_qvm::BootstrapError;

use crate::error::{GameplayError, GameplayErrorKind};

use super::reader::ArgumentReader;
use super::script::{
    DefinitionRuntime, ScriptCall, bind_frame_call, require_arity, require_min_arity,
};

/// Emitter-local three-axis position offset in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundOffset {
    /// Offset along the emitter local X axis.
    pub x: f32,

    /// Offset along the emitter local Y axis.
    pub y: f32,

    /// Offset along the emitter local Z axis.
    pub z: f32,
}

/// Shared sample key, spatial offset and distance fields for leaf definitions.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundBase {
    /// Uppercase sample bank key.
    pub sample_key: String,

    /// Emitter-local position offset in metres.
    pub offset: SoundOffset,

    /// Base gain clamped to 0..=1 by consumers.
    pub volume: f32,

    /// Minimum audible distance in metres.
    pub min_distance: f32,

    /// Maximum audible distance in metres.
    pub max_distance: f32,
}

/// One parsed sound definition or named group in declaration order.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundDefinition {
    /// Case-sensitive logical sound definition name.
    pub name: String,

    /// Definition payload variant.
    pub kind: SoundDefinitionKind,

    /// Direct child definition indices for groups, empty for leaf definitions.
    pub children: Vec<usize>,

    /// Source script logical path.
    pub script: String,

    /// Callback call PC in the source script.
    pub pc: usize,
}

/// Payload for one of the four sound script callbacks.
#[derive(Debug, Clone, PartialEq)]
pub enum SoundDefinitionKind {
    /// Named container grouping child definitions.
    Group,

    /// One-shot or looping sound definition.
    Sound {
        /// Shared sample key, offset, volume and distance fields.
        base: SoundBase,

        /// Volume parameter-table index or `-1`.
        volume_param: i32,

        /// Pitch parameter-table index or `-1`.
        pitch_param: i32,

        /// Dynamic key parameter-table index or `-1`.
        key_param: i32,

        /// Unassigned script parameter preserved as authored in field 124.
        parameter_unassigned: f32,

        /// Whether playback loops until stopped.
        looping: bool,
    },

    /// Always-looping graph driven by two 11-point parameter envelopes.
    Graph {
        /// Shared sample key, offset, volume and distance fields.
        base: SoundBase,

        /// Gain-curve parameter index or `-1`.
        gain_param: i32,

        /// Pitch-curve parameter index or `-1`.
        pitch_param: i32,

        /// Dynamic key parameter index or `-1`.
        key_param: i32,

        /// Additional pitch parameter index or `-1`.
        pitch_add_param: i32,

        /// Eleven gain envelope points sampled over parameter 0..1.
        gain_curve: Vec<f32>,

        /// Eleven pitch envelope points sampled over parameter 0..1.
        pitch_curve: Vec<f32>,
    },

    /// Edge-triggered one-shot or looping sound definition.
    TriggerOnce {
        /// Shared sample key, offset, volume and distance fields.
        base: SoundBase,

        /// Play duration in seconds, or a negative value for sample length.
        duration: f32,

        /// Trigger condition parameter index.
        trigger_param: i32,

        /// Gain parameter index or `-1`.
        gain_param: i32,

        /// Pitch parameter index or `-1`.
        pitch_param: i32,

        /// Dynamic key parameter index or `-1`.
        key_param: i32,

        /// Whether playback loops.
        looping: bool,

        /// Whether a zero trigger value fires the trigger.
        invert: bool,
    },
}

/// Ordered tree of sound definitions with declaration-order lookup.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundCatalog {
    /// Every parsed definition in callback order.
    pub definitions: Vec<SoundDefinition>,

    /// Root definition indices in declaration order.
    pub roots: Vec<usize>,
}

impl SoundCatalog {
    /// Looks up the first case-sensitive definition by recursive declaration order.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<&SoundDefinition> {
        let mut stack: Vec<usize> = self.roots.iter().rev().copied().collect();

        while let Some(index) = stack.pop() {
            let definition = self.definitions.get(index)?;

            if definition.name == name {
                return Some(definition);
            }

            for child in definition.children.iter().rev() {
                stack.push(*child);
            }
        }

        None
    }

    /// Counts definitions whose kind matches a callback category label.
    #[must_use]
    pub fn count_kind(&self, label: &str) -> usize {
        self.definitions
            .iter()
            .filter(|definition| kind_label(&definition.kind) == label)
            .count()
    }
}

/// Returns a stable label for one definition kind.
fn kind_label(kind: &SoundDefinitionKind) -> &'static str {
    match kind {
        SoundDefinitionKind::Group => "group",
        SoundDefinitionKind::Sound { .. } => "sound",
        SoundDefinitionKind::Graph { .. } => "graph",
        SoundDefinitionKind::TriggerOnce { .. } => "trigger_once",
    }
}

/// Sound definition tree accumulated during one script run.
#[derive(Debug, Default)]
pub(crate) struct SoundAccumulator {
    /// Every definition in callback completion order.
    definitions: Vec<SoundDefinition>,

    /// Child definition indices keyed by parent callback frame id.
    pending_children: HashMap<u64, Vec<usize>>,

    /// Top-level definition indices in declaration order.
    roots: Vec<usize>,
}

impl SoundAccumulator {
    /// Finalizes the ordered sound catalog and rejects empty scripts.
    pub(crate) fn finish(self) -> Result<SoundCatalog, GameplayError> {
        if self.definitions.is_empty() {
            return Err(GameplayError::without_offset(
                GameplayErrorKind::UnknownDefinition,
                "sounds",
                "sound script defines no definitions",
            ));
        }

        Ok(SoundCatalog {
            definitions: self.definitions,
            roots: self.roots,
        })
    }
}

/// Registers native sound catalog callback bindings.
pub(crate) fn register(runtime: &mut DefinitionRuntime) -> Result<(), BootstrapError> {
    bind_frame_call(runtime, "DefineGroup", |runtime, frame, parent, call| {
        attach_definition(runtime, frame, parent, parse_group(call)?)
    })?;
    bind_frame_call(runtime, "DefineSound", |runtime, frame, parent, call| {
        attach_definition(runtime, frame, parent, parse_sound(call)?)
    })?;
    bind_frame_call(runtime, "DefineGraph", |runtime, frame, parent, call| {
        attach_definition(runtime, frame, parent, parse_graph(call)?)
    })?;

    bind_frame_call(
        runtime,
        "DefineTriggerOnce",
        |runtime, frame, parent, call| {
            attach_definition(runtime, frame, parent, parse_trigger(call)?)
        },
    )
}

/// Attaches one parsed definition to its parent frame and declaration roots.
fn attach_definition(
    runtime: &mut DefinitionRuntime,
    frame_id: Option<u64>,
    parent_id: Option<u64>,
    mut definition: SoundDefinition,
) -> Result<(), GameplayError> {
    let state = runtime.state_mut();

    if let Some(frame) = frame_id
        && let Some(children) = state.sounds.pending_children.remove(&frame)
    {
        definition.children = children;
    }

    let index = state.sounds.definitions.len();

    state.sounds.definitions.push(definition);

    if let Some(parent) = parent_id {
        state
            .sounds
            .pending_children
            .entry(parent)
            .or_default()
            .push(index);
    } else {
        state.sounds.roots.push(index);
    }

    Ok(())
}

/// Builds the common header fields of one parsed sound definition.
fn definition_shell(call: &ScriptCall, name: String, kind: SoundDefinitionKind) -> SoundDefinition {
    SoundDefinition {
        name,
        kind,
        children: Vec::new(),
        script: call.script.clone(),
        pc: call.pc,
    }
}

/// Parses one `DefineGroup` callback with child placeholders after its name.
fn parse_group(call: &ScriptCall) -> Result<SoundDefinition, GameplayError> {
    let values = call.values();
    let name = values
        .first()
        .and_then(crate::DataValue::as_text)
        .ok_or_else(|| {
            crate::value::malformed(
                &call.script,
                call.pc,
                "DefineGroup expects a string name as its first argument",
            )
        })?;

    Ok(definition_shell(
        call,
        name.to_owned(),
        SoundDefinitionKind::Group,
    ))
}

/// Shared leading fields of every leaf sound callback.
struct SoundHead {
    /// Logical sound definition name.
    name: String,

    /// Shared sample key, offset, volume and distance fields.
    base: SoundBase,
}

/// Reads the six shared leading fields from one sound callback reader.
fn read_sound_head(reader: &mut ArgumentReader<'_>) -> Result<SoundHead, GameplayError> {
    let name = reader.text("name")?;
    let base = read_sound_base(reader)?;

    Ok(SoundHead { name, base })
}

/// Reads the five shared sample, offset, gain and distance fields.
fn read_sound_base(reader: &mut ArgumentReader<'_>) -> Result<SoundBase, GameplayError> {
    let sample_key = reader.text("sample key")?;
    let offset = SoundOffset {
        x: reader.float("offset x")?,
        y: reader.float("offset y")?,
        z: reader.float("offset z")?,
    };
    let volume = reader.float("volume")?;
    let min_distance = reader.float("min distance")?;
    let max_distance = reader.float("max distance")?;

    Ok(SoundBase {
        sample_key,
        offset,
        volume,
        min_distance,
        max_distance,
    })
}

/// Parses one `DefineSound` callback with its 13 positional fields.
fn parse_sound(call: &ScriptCall) -> Result<SoundDefinition, GameplayError> {
    require_min_arity(call, 13, "DefineSound")?;

    let mut reader = call.reader("DefineSound", 0);
    let head = read_sound_head(&mut reader)?;
    let volume_param = reader.int("volume param")?;
    let pitch_param = reader.int("pitch param")?;
    let key_param = reader.int("key param")?;
    let parameter_124 = reader.float("parameter 124")?;
    let looping = reader.bool("loop")?;

    Ok(definition_shell(
        call,
        head.name,
        SoundDefinitionKind::Sound {
            base: head.base,
            volume_param,
            pitch_param,
            key_param,
            parameter_unassigned: parameter_124,
            looping,
        },
    ))
}

/// Parses one `DefineGraph` callback with two 11-point curves.
fn parse_graph(call: &ScriptCall) -> Result<SoundDefinition, GameplayError> {
    require_arity(call, 34, "DefineGraph")?;

    let mut reader = call.reader("DefineGraph", 0);
    let head = read_sound_head(&mut reader)?;
    let gain_param = reader.int("gain param")?;
    let pitch_param = reader.int("pitch param")?;
    let key_param = reader.int("key param")?;
    let pitch_add_param = reader.int("pitch add param")?;
    let gain_curve = read_f32_array11(&mut reader, "gain curve")?;
    let pitch_curve = read_f32_array11(&mut reader, "pitch curve")?;

    Ok(definition_shell(
        call,
        head.name,
        SoundDefinitionKind::Graph {
            base: head.base,
            gain_param,
            pitch_param,
            key_param,
            pitch_add_param,
            gain_curve,
            pitch_curve,
        },
    ))
}

/// Parses one `DefineTriggerOnce` callback with 15 positional fields.
fn parse_trigger(call: &ScriptCall) -> Result<SoundDefinition, GameplayError> {
    require_arity(call, 15, "DefineTriggerOnce")?;

    let mut reader = call.reader("DefineTriggerOnce", 0);
    let head = read_sound_head(&mut reader)?;
    let duration = reader.float("duration")?;
    let trigger_param = reader.int("trigger param")?;
    let gain_param = reader.int("gain param")?;
    let pitch_param = reader.int("pitch param")?;
    let key_param = reader.int("key param")?;
    let looping = reader.bool("loop")?;
    let invert = reader.bool("invert")?;

    Ok(definition_shell(
        call,
        head.name,
        SoundDefinitionKind::TriggerOnce {
            base: head.base,
            duration,
            trigger_param,
            gain_param,
            pitch_param,
            key_param,
            looping,
            invert,
        },
    ))
}

/// Reads an eleven-point floating envelope curve.
fn read_f32_array11(
    reader: &mut ArgumentReader<'_>,
    prefix: &str,
) -> Result<Vec<f32>, GameplayError> {
    let mut values = Vec::with_capacity(11);

    for index in 0..11 {
        values.push(reader.float(&format!("{prefix}[{index}]"))?);
    }

    Ok(values)
}
