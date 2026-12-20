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
        "StatusMessage" => &["isSendt", "nTickSendt", "nTicksSinceFinishedDisplay"],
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
        "GenericPickup" | "GunPickup" => &["isPickedUp"],
        "Radio" => &["isExploded", "isOn"],
        _ => return None,
    };

    Some(fields)
}

/// Returns state fields for world-object, vehicle and mechanism task types.
fn object_state_fields(type_name: &str) -> Option<&'static [&'static str]> {
    let fields: &'static [&'static str] = match type_name {
        "Door" => &[
            "isClosed",
            "isLastClosed",
            "isLastOpen",
            "isLocked",
            "isOpen",
            "isPicked",
            "nDoorOpenTicks",
        ],
        "Elevator" => &[
            "isMoving",
            "nInactive",
            "nWantedFloor",
            "vFloor",
            "vLastFloor",
        ],
        "GenericTBA" | "PlaceExplosiveTBA" => &[
            "isExploded",
            "isFinished",
            "isFinishedThisTick",
            "isInUse",
            "isLastInUse",
            "isOn",
        ],
        "GuardGenerator" => &["isOn", "isSpawned", "nSpawns"],
        "SCamera" => &[
            "isDetection",
            "isExploded",
            "isLastDetection",
            "nDetectionTime",
        ],
        "SCameraControl" => &["isDetection", "isExploded", "isOn"],
        "Switch" => &[
            "isDestroyed",
            "isLastDestroyed",
            "isLastOn",
            "isLastPressed",
            "isOn",
            "isPressed",
        ],
        "Terminal" => &[
            "isExploded",
            "isHacked",
            "isHackedThisTick",
            "isInUse",
            "isLastInUse",
            "isOn",
        ],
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
