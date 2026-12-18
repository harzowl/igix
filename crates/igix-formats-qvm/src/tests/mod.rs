//! Unit and hostile-input tests for QVM v8 decoding.

pub(super) use igix_test_support::{build_qvm_file as build_qvm, build_qvm_raw};

mod hostile;
mod malformed;
mod opcodes;
