//! Typed mission gameplay task records and field values.

use igix_mission::{ColorRgb, ObjectPosition, OrientationAngles, TaskHeader};

use crate::DataValue;

/// Gameplay family used to group mission task records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameplayTaskFamily {
    /// Level flow, objectives, timers, messages and cutscene state.
    MissionFlow,

    /// Spatial/conditional triggers, generators and alarm controls.
    Trigger,

    /// Weapon, ammunition and item pickups or ammo grants.
    Pickup,

    /// Particle, weather, explosion, decal and weapon effect tasks.
    Effect,

    /// Soldier, AI control, camera and human actor tasks.
    Ai,

    /// Patrol path containers and command steps.
    Patrol,

    /// Static object, door, switch, terminal and mechanism tasks.
    Object,

    /// Cars, helicopters, planes, trains and vehicle mounts.
    Vehicle,

    /// Stationary guns and AI stationary-gun holders.
    StationaryGun,

    /// Animation task and trigger records.
    Animation,

    /// Sound definition, conditional sound and ambient audio tasks.
    Audio,

    /// Remaining task families not classified above.
    Other,
}

/// Converted value of one declared mission field.
#[derive(Debug, Clone, PartialEq)]
pub enum GameplayFieldValue {
    /// Integer scalar or integer enum code.
    Int {
        /// Stored integer value.
        value: i32,
    },

    /// Floating-point scalar.
    Float {
        /// Stored float value.
        value: f32,
    },

    /// Boolean true/false symbol or 0/1 value.
    Bool {
        /// Stored truth value.
        value: bool,
    },

    /// Fixed string text.
    Text {
        /// Stored text payload.
        value: String,
    },

    /// Script expression source preserved verbatim.
    Expression {
        /// Expression text source.
        source: String,
    },

    /// Enum or script constant symbol preserved by name.
    Symbol {
        /// Symbol name.
        name: String,
    },

    /// Three-component world position.
    Position {
        /// Converted raw position.
        value: ObjectPosition,
    },

    /// Three-angle orientation triple.
    Orientation {
        /// Converted raw orientation angles.
        value: OrientationAngles,
    },

    /// Three-channel colour.
    Color {
        /// Converted raw colour channels.
        value: ColorRgb,
    },

    /// Generic three-number tuple.
    Triple {
        /// First numeric component.
        first: f32,

        /// Second numeric component.
        second: f32,

        /// Third numeric component.
        third: f32,
    },

    /// Raw value for unclassified declaration types.
    Raw {
        /// Preserved raw data value.
        value: DataValue,
    },
}

/// One declared task field with raw values and typed projection.
#[derive(Debug, Clone, PartialEq)]
pub struct GameplayField {
    /// Declared field display name.
    pub name: String,

    /// Declared script type name.
    pub type_name: String,

    /// Raw flattened values preserving symbols and expressions.
    pub raw_values: Vec<DataValue>,

    /// Typed conversion validated against the declaration.
    pub value: GameplayFieldValue,
}

/// One mission task projected from `Task_New` and its declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct GameplayTaskRecord {
    /// Raw task index, id and script name.
    pub header: TaskHeader,

    /// Script task type name.
    pub type_name: String,

    /// Task instance script name argument.
    pub script_name: String,

    /// Classified gameplay family.
    pub family: GameplayTaskFamily,

    /// Declared fields in declaration order.
    pub fields: Vec<GameplayField>,

    /// Trailing values after declared fields, including child Unit placeholders.
    pub trailing: Vec<DataValue>,
}

impl GameplayTaskRecord {
    /// Looks up one projected field by exact declaration name.
    #[must_use]
    pub fn field(&self, name: &str) -> Option<&GameplayField> {
        self.fields.iter().find(|field| field.name == name)
    }
}

/// Typed mission gameplay task projection for one mission.
#[derive(Debug, Clone, PartialEq)]
pub struct MissionGameplayData {
    /// All projected task records in raw task order.
    pub tasks: Vec<GameplayTaskRecord>,
}

impl MissionGameplayData {
    /// Iterates task records belonging to one gameplay family.
    pub fn tasks_in(
        &self,
        family: GameplayTaskFamily,
    ) -> impl Iterator<Item = &GameplayTaskRecord> + '_ {
        self.tasks.iter().filter(move |task| task.family == family)
    }

    /// Returns the projected task matching one raw task index.
    #[must_use]
    pub fn task_by_index(&self, raw_task_index: usize) -> Option<&GameplayTaskRecord> {
        self.tasks
            .get(raw_task_index)
            .filter(|task| task.header.raw_task_index == raw_task_index)
    }
}
