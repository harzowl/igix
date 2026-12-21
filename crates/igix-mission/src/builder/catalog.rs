//! Generic task-script catalog finalization without a mission manifest.

use crate::error::MissionError;
use crate::extractor::ScriptTaskCatalog;

use super::Builder;

impl Builder {
    /// Finalizes a generic task script catalog that requires no manifest.
    pub(crate) fn finish_task_catalog(mut self) -> Result<ScriptTaskCatalog, MissionError> {
        if let Some(error) = self.take_pending_failure() {
            return Err(error);
        }

        Ok(ScriptTaskCatalog {
            declarations: self.core.declarations,
            raw_tasks: self.core.raw_tasks,
        })
    }
}
