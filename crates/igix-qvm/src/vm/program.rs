//! Immutable decoded script execution context.

use std::collections::HashMap;

use igix_formats_qvm::QvmFile;

/// Script path, decoded file and instruction lookup used while executing.
pub(crate) struct VmProgram<'a, 'bytes> {
    /// Logical script path for diagnostics.
    pub(crate) script: &'a str,

    /// PC-to-instruction-index lookup.
    pub(crate) index: HashMap<usize, usize>,

    /// Decoded QVM script file.
    pub(crate) file: &'a QvmFile<'bytes>,
}

impl<'a, 'bytes> VmProgram<'a, 'bytes> {
    /// Builds an execution program context for one parsed script.
    pub(crate) fn new(script: &'a str, file: &'a QvmFile<'bytes>) -> Self {
        let index = file
            .instructions()
            .iter()
            .enumerate()
            .map(|(instruction_index, instruction)| (instruction.pc(), instruction_index))
            .collect();

        Self {
            script,
            index,
            file,
        }
    }
}
