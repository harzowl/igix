//! Typed `Gun` and `AddAmmo` task projections attached to character and player tasks.

use std::collections::HashMap;

use igix_mission_derive::TaskExtractor;

use crate::TaskTree;
use crate::value::TaskHeader;

/// Typed `Gun`/specialized gun child task projection.
#[derive(Debug, Clone, PartialEq, Eq, TaskExtractor)]
#[task(types = [Gun, GunMp5sd, GunDragunov, GunM16a2, GunSpas12], store = guns)]
pub struct GunRecord {
    /// Raw task metadata for `GunRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Authored weapon script id such as `WEAPON_ID_AK47` for `GunRecord`.
    #[task(field = "ID", ty = EnumString32)]
    pub weapon_id: String,

    /// Authored weapon slot index for `GunRecord`.
    #[task(field = "Slot", ty = Int16)]
    pub slot: i32,
}

/// Typed `AddAmmo` child task projection.
#[derive(Debug, Clone, PartialEq, Eq, TaskExtractor)]
#[task(types = [AddAmmo], store = add_ammo)]
pub struct AddAmmoRecord {
    /// Raw task metadata for `AddAmmoRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Authored ammunition script id such as `AMMO_ID_919` for `AddAmmoRecord`.
    #[task(field = "ID", ty = EnumString32)]
    pub ammo_id: String,

    /// Signed reserve amount added to the owner inventory for `AddAmmoRecord`.
    #[task(field = "Ammo", ty = Int16)]
    pub amount: i32,
}

impl TaskTree {
    /// Finds the first non-empty slot-zero gun descendant of one task.
    #[must_use]
    pub fn find_primary_gun<'a>(
        &self,
        raw_index: usize,
        guns: &'a HashMap<usize, &'a GunRecord>,
    ) -> Option<&'a GunRecord> {
        for &child in self.children(raw_index) {
            if let Some(gun) = guns.get(&child)
                && gun.slot == 0
                && !gun.weapon_id.trim().is_empty()
            {
                return Some(gun);
            }

            if let Some(found) = self.find_primary_gun(child, guns) {
                return Some(found);
            }
        }

        None
    }
}
