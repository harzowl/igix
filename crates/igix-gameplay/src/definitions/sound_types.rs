//! Sound definition metadata shared by scripts and playback resolution.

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

    /// Base gain clamped to 0..=1 by consumers.
    pub volume: f32,

    /// Minimum audible distance in metres.
    pub min_distance: f32,

    /// Maximum audible distance in metres.
    pub max_distance: f32,

    /// Emitter-local position offset in metres.
    pub offset: SoundOffset,
}

/// One parsed sound definition or named group in declaration order.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundDefinition {
    /// Case-sensitive logical sound definition name.
    pub name: String,

    /// Direct child definition indices for groups, empty for leaf definitions.
    pub children: Vec<usize>,

    /// Source script logical path.
    pub script: String,

    /// Callback call PC in the source script.
    pub pc: usize,

    /// Definition payload variant.
    pub kind: SoundDefinitionKind,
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
