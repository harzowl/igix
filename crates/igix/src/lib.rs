#![deny(unsafe_code)]

//! IGIX's public API.
//!
//! The facade re-exports public subsystem crates so applications and future
//! consumers use stable paths while implementations stay behind them. The
//! facade holds no logic and does not import Bevy types itself.

/// Retail data-root validation, archive mounts and shared resource lookup.
pub use igix_assets as assets;

/// Shared domain primitives and boundary diagnostic vocabulary.
pub use igix_core as core;

/// Bevy-free retail gameplay definitions and typed mission gameplay projections.
pub use igix_gameplay as gameplay;

/// Typed mission manifest, placements, terrain tables, sky and lighting.
pub use igix_mission as mission;

/// QVM v8 bytecode VM, generic script runtime, expression engine and recording bindings.
pub use igix_qvm as qvm;

/// Bevy viewer host, window, controls, capture and debug HUD.
pub use igix_host as host;

/// Bevy legacy static renderer, custom materials and scene spawning.
pub use igix_render as render;

/// Generated viewer settings schema and loader.
pub use igix_settings as settings;

/// Bevy-free static world and scene assembly.
pub use igix_world as world;

/// Game data formats.
pub mod formats {
    /// ILFF resource archives and chunk containers.
    pub use igix_formats_ilff as ilff;

    /// ILSF audio sample headers, raw PCM and IMA ADPCM decoding.
    pub use igix_formats_ilsf as ilsf;

    /// LOOP texture, terrain-atlas and sprite containers.
    pub use igix_formats_loop as loop_tex;

    /// Inner-ILFF MEF model geometry containers.
    pub use igix_formats_mef as mef;

    /// Big-endian FORM/MTP model-to-texture mapping packages.
    pub use igix_formats_mtp as mtp;

    /// Terrain control trees, geometry, grids and lightmap sequences.
    pub use igix_formats_terrain as terrain;

    /// QVM v8 script containers, tables and decoded instructions.
    pub use igix_formats_qvm as qvm;
}
