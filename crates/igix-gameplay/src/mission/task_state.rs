//! Native task-state symbol fields published for mission task instances.

/// Returns the script-visible state fields owned by one native task type.
///
/// These fields are engine task-handler state rather than declaration
/// parameters; the flow runtime initializes them and updates them from task
/// expressions and subsystem events.
pub(crate) fn task_state_fields(type_name: &str) -> Option<&'static [&'static str]> {
    flow_state_fields(type_name)
        .or_else(|| simple_state_fields(type_name))
        .or_else(|| object_state_fields(type_name))
        .or_else(|| actor_state_fields(type_name))
        .or_else(|| ui_state_fields(type_name))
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

/// Returns state fields for mission-flow and container task types.
fn flow_state_fields(type_name: &str) -> Option<&'static [&'static str]> {
    let fields: &'static [&'static str] = match type_name {
        "AlarmControl" => &["isAlarm", "isTrigger", "nTriggerLastTick"],
        "AnimTask" => &["isRun", "nTick"],
        "AreaActivate" => &["nActive"],
        "ConditionalContainer" => &["isRun"],
        "CutScene" => &["isFinished", "isRun", "nTick"],
        "EditVariable" => &["nValue"],
        "LevelFlow" => &["isFailed", "nTick"],
        "LevelTimer" => &["isRun", "nTick"],
        "StatusMessage" => &[
            "isFinishedDisplay",
            "isSendt",
            "nFinishedDisplay",
            "nTickSendt",
            "nTicksSinceFinishedDisplay",
        ],
        _ => return None,
    };

    Some(fields)
}

/// Returns state fields for simple power, pickup and destruction objects.
fn simple_state_fields(type_name: &str) -> Option<&'static [&'static str]> {
    let fields: &'static [&'static str] = match type_name {
        "Cabinet" => &["isSearched"],
        "Car" => &["isExploded"],
        "ControlsMenu" => &["isReset", "nOffset"],
        "ExplodeObject" => &["isExploded"],
        "Generator" => &["isExploded", "isOn"],
        "GenericPickup" | "GunPickup" | "AmmoPickup" => &["isPickedUp"],
        "Radio" => &["isExploded", "isOn"],
        _ => return None,
    };

    Some(fields)
}

/// Returns state fields for world-object, vehicle and mechanism task types.
fn object_state_fields(type_name: &str) -> Option<&'static [&'static str]> {
    let fields: &'static [&'static str] = match type_name {
        "Door" => DOOR_FIELDS,
        "Elevator" => ELEVATOR_FIELDS,
        "GenericTBA" | "PlaceExplosiveTBA" => GENERIC_TBA_FIELDS,
        "GuardGenerator" => &["isOn", "isSpawned", "nSpawns"],
        "SCamera" => &[
            "isDetection",
            "isExploded",
            "isLastDetection",
            "nDetectionTime",
        ],
        "SCameraControl" => &["isDetection", "isExploded", "isOn"],
        "Switch" => SWITCH_FIELDS,
        "Terminal" => TERMINAL_FIELDS,
        _ => return None,
    };

    Some(fields)
}

/// Returns state fields for human and camera actor task types.
fn actor_state_fields(type_name: &str) -> Option<&'static [&'static str]> {
    let fields: &'static [&'static str] = match type_name {
        "HumanAI" => &["isDetection"],
        "HumanPlayer" => &["isDead"],
        "HumanSoldier" | "HumanSoldierFemale" | "HumanSoldierPistol" | "HumanSoldierRPG" => {
            &["isDead"]
        }
        _ => return None,
    };

    Some(fields)
}

/// Returns state fields for UI and status-message task types.
fn ui_state_fields(type_name: &str) -> Option<&'static [&'static str]> {
    let fields: &'static [&'static str] = match type_name {
        "InputBox" => &["zData"],
        "ListBox" | "ScrollListBox" => &["nActiveID"],
        "MenuScreen" => &["nUserData"],
        "ToggleBox" => &["isOn"],
        _ => return None,
    };

    Some(fields)
}

/// Returns state fields stored as floating-point script symbols.
pub(crate) fn task_state_float_field(type_name: &str, field: &str) -> bool {
    type_name == "Elevator" && matches!(field, "vFloor" | "vLastFloor")
}
