//! Native task-state symbol fields published for mission task instances.

use igix_mission::TaskType;

/// Returns the script-visible state fields owned by one native task type.
///
/// These fields are engine task-handler state rather than declaration
/// parameters; the flow runtime initializes them and updates them from task
/// expressions and subsystem events.
pub(crate) fn task_state_fields(task_type: Option<TaskType>) -> Option<&'static [&'static str]> {
    flow_state_fields(task_type)
        .or_else(|| simple_state_fields(task_type))
        .or_else(|| object_state_fields(task_type))
        .or_else(|| actor_state_fields(task_type))
        .or_else(|| ui_state_fields(task_type))
}

/// Resolves a task type name and returns its script-visible state fields.
pub(crate) fn task_state_fields_by_name(type_name: &str) -> Option<&'static [&'static str]> {
    task_state_fields(TaskType::from_name(type_name))
}

/// State fields owned by doors.
const DOOR_FIELDS: &[&str] = &[
    "isClosed",
    "isLastClosed",
    "isLastOpen",
    "isLocked",
    "isOpen",
    "isPicked",
    "nDoorOpenTicks",
];

/// State fields owned by elevator task instances.
const ELEVATOR_FIELDS: &[&str] = &[
    "isMoving",
    "isStart",
    "isStop",
    "isWantedFloor0",
    "isWantedFloor1",
    "isWantedFloor2",
    "isWantedFloor3",
    "isWantedFloor4",
    "isWantedFloor5",
    "isWantedFloor6",
    "isWantedFloor7",
    "isWantedFloor8",
    "isWantedFloor9",
    "nInactive",
    "nWantedFloor",
    "vFloor",
    "vLastFloor",
];

/// State fields shared by generic TBA variants.
const GENERIC_TBA_FIELDS: &[&str] = &[
    "isExploded",
    "isFinished",
    "isFinishedThisTick",
    "isInUse",
    "isLastInUse",
    "isOn",
];

/// State fields owned by switches.
const SWITCH_FIELDS: &[&str] = &[
    "isDestroyed",
    "isLastDestroyed",
    "isLastOn",
    "isLastPressed",
    "isOn",
    "isPressed",
];

/// State fields owned by terminals and camera controls.
const TERMINAL_FIELDS: &[&str] = &[
    "isExploded",
    "isHacked",
    "isHackedThisTick",
    "isInUse",
    "isLastInUse",
    "isOn",
];

/// State fields owned by alarm controls derived from the terminal task.
const ALARM_CONTROL_FIELDS: &[&str] = &[
    "isAlarm",
    "isExploded",
    "isHacked",
    "isHackedThisTick",
    "isInUse",
    "isLastInUse",
    "isOn",
    "isTrigger",
    "nTriggerLastTick",
];

/// State fields owned by camera controls derived from the terminal task.
const CAMERA_CONTROL_FIELDS: &[&str] = &[
    "isDetection",
    "isExploded",
    "isHacked",
    "isHackedThisTick",
    "isInUse",
    "isLastInUse",
    "isOn",
];

/// State fields owned by cabinets.
const CABINET_FIELDS: &[&str] = &["isInUse", "isLastInUse", "isSearched"];

/// Returns state fields for mission-flow and container task types.
fn flow_state_fields(task_type: Option<TaskType>) -> Option<&'static [&'static str]> {
    Some(match task_type? {
        TaskType::AlarmControl => ALARM_CONTROL_FIELDS,
        TaskType::AnimTask => &["isRun", "nTick"],
        TaskType::AreaActivate => &["nActive"],
        TaskType::ComputerHilight | TaskType::HumanPlayerInput | TaskType::AmbientArea => &[],
        TaskType::ConditionalContainer => &["isRun"],
        TaskType::ConditionalSound => &["isLastRun", "isPlaying", "isRun", "nPlayTick"],
        TaskType::CutScene => &["isFinished", "isRun", "nTick"],
        TaskType::EditVariable => &["nValue"],
        TaskType::LevelFlow => &["isFailed", "nTick"],
        TaskType::LevelTimer => &["isRun", "nTick"],
        TaskType::Smoke => &["vGenerateFactor"],
        TaskType::RainEffect => &["isRun", "vFade"],
        TaskType::MineField => &["isExploded"],
        TaskType::Siren => &["isExploded", "isLastOn", "isOn"],
        TaskType::StatusMessage => &[
            "isFinishedDisplay",
            "isSendt",
            "nFinishedDisplay",
            "nTickSendt",
            "nTicksSinceFinishedDisplay",
        ],
        _ => return None,
    })
}

/// Returns state fields for simple power, pickup and destruction objects.
fn simple_state_fields(task_type: Option<TaskType>) -> Option<&'static [&'static str]> {
    Some(match task_type? {
        TaskType::AlarmLight => &["isDestroyed", "isLastDestroyed", "isLastOn", "isOn"],
        TaskType::Cabinet => CABINET_FIELDS,
        TaskType::Car | TaskType::Heli | TaskType::Plane => &["isExploded", "isPlaySound"],
        TaskType::ControlsMenu => &["isReset", "nOffset"],
        TaskType::ExplodeObject => &["isExploded"],
        TaskType::Generator => &["isExploded", "isLastOn", "isOn"],
        TaskType::GenericPickup | TaskType::GunPickup | TaskType::AmmoPickup => &["isPickedUp"],
        TaskType::Radio => &["isExploded", "isLastOn", "isOn"],
        _ => return None,
    })
}

/// Returns state fields for world-object, vehicle and mechanism task types.
fn object_state_fields(task_type: Option<TaskType>) -> Option<&'static [&'static str]> {
    Some(match task_type? {
        TaskType::Door => DOOR_FIELDS,
        TaskType::Elevator => ELEVATOR_FIELDS,
        TaskType::GenericTba | TaskType::PlaceExplosiveTba => GENERIC_TBA_FIELDS,
        TaskType::GuardGenerator => &["isOn", "isSpawned", "nSpawns"],
        TaskType::AiStationaryGunHolder => &["isOn"],
        TaskType::BinocularOverlayHolder => &["isVisible"],
        TaskType::Fence => &[],
        TaskType::SecurityCamera => &[
            "isDetection",
            "isExploded",
            "isLastDetection",
            "nDetectionTime",
        ],
        TaskType::SecurityCameraControl => CAMERA_CONTROL_FIELDS,
        TaskType::Switch => SWITCH_FIELDS,
        TaskType::RotatingObject => &["isDestroyed", "isLastDestroyed", "isLastOn", "isOn"],
        TaskType::Terminal => TERMINAL_FIELDS,
        TaskType::Train => &["isPlaySound"],
        _ => return None,
    })
}

/// Returns state fields for human and camera actor task types.
fn actor_state_fields(task_type: Option<TaskType>) -> Option<&'static [&'static str]> {
    Some(match task_type? {
        TaskType::HumanAI => &["isDetection"],
        TaskType::HumanPlayer => &["isDead"],
        TaskType::HumanSoldier
        | TaskType::HumanSoldierFemale
        | TaskType::HumanSoldierPistol
        | TaskType::HumanSoldierRpg => &["isDead"],
        _ => return None,
    })
}

/// Returns state fields for UI and status-message task types.
fn ui_state_fields(task_type: Option<TaskType>) -> Option<&'static [&'static str]> {
    Some(match task_type? {
        TaskType::InputBox => &["zData"],
        TaskType::ListBox | TaskType::ScrollListBox => &["nActiveID"],
        TaskType::MenuScreen => &["nUserData"],
        TaskType::ToggleBox => &["isOn"],
        _ => return None,
    })
}

/// Returns state fields stored as floating-point script symbols.
pub(crate) fn task_state_float_field(task_type: Option<TaskType>, field: &str) -> bool {
    matches!(
        (task_type, field),
        (Some(TaskType::Elevator), "vFloor" | "vLastFloor")
            | (Some(TaskType::Smoke), "vGenerateFactor")
            | (Some(TaskType::RainEffect), "vFade")
    )
}
