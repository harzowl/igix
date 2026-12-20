//! Native task-state symbol fields published for mission task instances.

/// Returns the script-visible state fields owned by one native task type.
///
/// These fields are engine task-handler state (not declaration parameters) and
/// default to zero/false until the owning subsystem updates them.
pub(crate) fn task_state_fields(type_name: &str) -> Option<&'static [&'static str]> {
    let fields: &'static [&'static str] = match type_name {
        "AlarmControl" => &["isAlarm", "isTrigger"],
        "AnimTask" => &["isRun", "nTick"],
        "AreaActivate" => &["nActive"],
        "Cabinet" => &["isSearched"],
        "Car" => &["isExploded"],
        "ConditionalContainer" => &["isRun"],
        "ControlsMenu" => &["isReset", "nOffset"],
        "CutScene" => &["isFinished", "isRun", "nTick"],
        "Door" => &[
            "isClosed",
            "isLastOpen",
            "isLocked",
            "isOpen",
            "isPicked",
            "nDoorOpenTicks",
        ],
        "EditVariable" => &["nValue"],
        "Elevator" => &["isMoving", "vFloor"],
        "ExplodeObject" => &["isExploded"],
        "Generator" => &["isExploded", "isOn"],
        "GenericPickup" => &["isPickedUp"],
        "GenericTBA" => &["isFinished"],
        "GuardGenerator" => &["isOn", "isSpawned", "nSpawns"],
        "GunPickup" => &["isPickedUp"],
        "HumanAI" => &["isDetection"],
        "HumanPlayer" => &["isDead"],
        "HumanSoldier" | "HumanSoldierFemale" => &["isDead"],
        "InputBox" => &["zData"],
        "LevelFlow" => &["isFailed", "nTick"],
        "LevelTimer" => &["isRun", "nTick"],
        "ListBox" | "ScrollListBox" => &["nActiveID"],
        "MenuScreen" => &["nUserData"],
        "PlaceExplosiveTBA" => &["isFinished"],
        "Radio" => &["isExploded"],
        "SCamera" => &["isDetection", "isExploded"],
        "SCameraControl" => &["isDetection", "isOn"],
        "StatusMessage" => &["isSendt", "nTickSendt", "nTicksSinceFinishedDisplay"],
        "Switch" => &["isLastPressed", "isPressed"],
        "Terminal" => &["isExploded", "isHacked", "isHackedThisTick"],
        "ToggleBox" => &["isOn"],
        _ => return None,
    };

    Some(fields)
}
