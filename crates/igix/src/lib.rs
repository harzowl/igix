#![deny(unsafe_code)]

//! IGIX's public API.
//!
//! The facade re-exports public subsystem crates so applications and future
//! consumers use stable paths while implementations stay behind them. The
//! facade holds no logic and does not import Bevy types itself.

/// Shared domain primitives and boundary diagnostic vocabulary.
pub use igix_core as core;

/// Generated viewer settings schema and loader.
pub use igix_settings as settings;
