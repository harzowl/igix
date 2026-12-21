//! Mission source input for world scene assembly.

use igix_core::MissionPath;
use igix_mission::MissionData;

/// Mission source accepted by the [`WorldScene`] builder.
#[derive(Debug, Clone, Copy)]
pub enum WorldSceneMission<'a> {
    /// Mission path loaded through bootstrap extraction.
    Path {
        /// Mission path to load through bootstrap extraction.
        path: &'a MissionPath,
    },

    /// Already-extracted mission records.
    Data {
        /// Extracted mission records to assemble.
        data: &'a MissionData,
    },
}

impl<'a> From<&'a MissionPath> for WorldSceneMission<'a> {
    fn from(path: &'a MissionPath) -> Self {
        Self::Path { path }
    }
}

impl<'a> From<&'a MissionData> for WorldSceneMission<'a> {
    fn from(data: &'a MissionData) -> Self {
        Self::Data { data }
    }
}
