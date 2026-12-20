//! Shared helpers for opt-in gameplay corpus test binaries.

#![allow(dead_code)]

use igix_gameplay::flow::MissionFlowRuntime;
use igix_task::Scalar;

/// Reads one required boolean runtime symbol.
pub(crate) fn script_flag(runtime: &MissionFlowRuntime, name: &str) -> bool {
    let Some(Scalar::Bool { value }) = runtime.symbol(name) else {
        panic!("{name}: bool expected");
    };

    value
}

/// Reads one required integer runtime symbol.
pub(crate) fn script_integer(runtime: &MissionFlowRuntime, name: &str) -> i64 {
    let Some(Scalar::Int { value }) = runtime.symbol(name) else {
        panic!("{name}: integer expected");
    };

    value
}

pub mod player;
