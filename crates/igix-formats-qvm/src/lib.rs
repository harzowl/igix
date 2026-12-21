#![deny(unsafe_code)]

//! QVM v8 container, table and instruction decoding without execution.
//!
//! The crate validates the 60-byte `LOOP` v8 header, both count-prefixed
//! identifier and string tables, and the code section bounds before decoding
//! every instruction into typed operands and disassembly text. No VM state,
//! callbacks or script semantics live here; those belong to `igix-qvm`.

mod decode;
mod error;
mod file;
mod header;
mod instruction;
mod opcode;
mod text;

pub use error::{QvmError, QvmErrorKind};
pub use file::QvmFile;
pub use header::{HEADER_SIZE, QvmHeader, QvmHeaderFields, QvmTable};
pub use instruction::{Instruction, Operand};
pub use opcode::Opcode;

#[cfg(test)]
mod tests;
