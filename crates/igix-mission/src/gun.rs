//! Typed `Gun` and `AddAmmo` task projections attached to character and player tasks.

use std::collections::HashMap;

use igix_qvm::RecordedCall;

use crate::TaskTree;

use crate::error::MissionError;
use crate::value::{TaskHeader, task_reader};

/// Typed `Gun`/specialized gun child task projection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GunRecord {
    /// Raw task metadata.
    pub header: TaskHeader,

    /// Authored weapon script id such as `WEAPON_ID_AK47`.
    pub weapon_id: String,

    /// Authored weapon slot index.
    pub slot: i32,
}

/// Typed `AddAmmo` child task projection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddAmmoRecord {
    /// Raw task metadata.
    pub header: TaskHeader,

    /// Authored ammunition script id such as `AMMO_ID_919`.
    pub ammo_id: String,

    /// Signed reserve amount added to the owner inventory.
    pub amount: i32,
}

/// Extracts one `AddAmmo` child task from its two authored fields.
pub(crate) fn extract_add_ammo(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<AddAmmoRecord, MissionError> {
    let mut reader = task_reader(call, "AddAmmo");

    Ok(AddAmmoRecord {
        header,
        ammo_id: reader.string("ID")?,
        amount: reader.int("Ammo")?,
    })
}

/// Reports whether one task type is a gun attachment task.
pub(crate) fn is_gun_task_type(type_name: &str) -> bool {
    type_name.starts_with("Gun") && type_name != "GunPickup"
}

/// Extracts one `Gun` child task from its two authored fields.
pub(crate) fn extract_gun(
    call: &RecordedCall,
    type_name: &str,
    header: TaskHeader,
) -> Result<GunRecord, MissionError> {
    let mut reader = task_reader(call, type_name);

    Ok(GunRecord {
        header,
        weapon_id: reader.string("ID")?,
        slot: reader.int("Slot")?,
    })
}

/// Finds the first non-empty slot-zero gun descendant of one task.
#[must_use]
pub fn find_primary_gun<'a>(
    tree: &TaskTree,
    raw_index: usize,
    guns: &'a HashMap<usize, &'a GunRecord>,
) -> Option<&'a GunRecord> {
    for &child in tree.children(raw_index) {
        if let Some(gun) = guns.get(&child)
            && gun.slot == 0
            && !gun.weapon_id.trim().is_empty()
        {
            return Some(gun);
        }

        if let Some(found) = find_primary_gun(tree, child, guns) {
            return Some(found);
        }
    }

    None
}
