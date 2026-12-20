//! Movie-subtitle definition scripts and native subtitle registration bindings.

use igix_assets::DataRoot;
use igix_qvm::{BootstrapError, Value};

use crate::error::GameplayError;
use crate::value::{DataValue, arg_bool, arg_float, arg_int, arg_text};

use super::script::{DefinitionRuntime, bind_runtime_value, load_definition_file, require_arity};

/// One `MovieSubtitle_RegisterFont` font registration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovieSubtitleFont {
    /// Zero-based font slot from `MovieSubtitle_RegisterFont` argument zero.
    pub slot: i32,

    /// Font resource logical path.
    pub path: String,
}

/// One `MovieSubtitle_RegisterText` subtitle descriptor.
#[derive(Debug, Clone, PartialEq)]
pub struct MovieSubtitleText {
    /// Zero-based font index from `MovieSubtitle_RegisterText` argument zero.
    pub font_slot: i32,

    /// Subtitle display text.
    pub text: String,

    /// Horizontal anchor in viewport pixels.
    pub x: i32,

    /// Vertical anchor in viewport pixels.
    pub y: i32,

    /// Red colour component.
    pub red: f32,

    /// Green colour component.
    pub green: f32,

    /// Blue colour component.
    pub blue: f32,

    /// Whether the subtitle is horizontally centered.
    pub centered: bool,

    /// Complete authored argument list preserved losslessly.
    pub arguments: Vec<DataValue>,
}

/// Ordered fonts and subtitle texts loaded from one subtitle script.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MovieSubtitleCatalog {
    /// Registered fonts in callback order.
    pub fonts: Vec<MovieSubtitleFont>,

    /// Registered subtitle texts in callback order.
    pub texts: Vec<MovieSubtitleText>,
}

/// Registers native `MovieSubtitle_RegisterFont`/`MovieSubtitle_RegisterText`.
pub(crate) fn register(runtime: &mut DefinitionRuntime) -> Result<(), BootstrapError> {
    bind_runtime_value(runtime, "MovieSubtitle_RegisterFont", |runtime, call| {
        require_arity(call, 2, "MovieSubtitle_RegisterFont")?;

        let slot = arg_int(call.values(), 0, &call.script, call.pc, "subtitle.fontSlot")?;
        let path = arg_text(call.values(), 1, &call.script, call.pc, "subtitle.fontPath")?;

        runtime
            .state_mut()
            .subtitles
            .fonts
            .push(MovieSubtitleFont { slot, path });

        Ok(Value::Int { value: 2 })
    })?;

    bind_runtime_value(runtime, "MovieSubtitle_RegisterText", |runtime, call| {
        require_arity(call, 14, "MovieSubtitle_RegisterText")?;

        let values = call.values();
        let font_slot = arg_int(values, 0, &call.script, call.pc, "subtitle.fontSlot")?;
        let text = arg_text(values, 1, &call.script, call.pc, "subtitle.text")?;
        let x = arg_int(values, 2, &call.script, call.pc, "subtitle.x")?;
        let y = arg_int(values, 3, &call.script, call.pc, "subtitle.y")?;
        let red = arg_float(values, 4, &call.script, call.pc, "subtitle.red")?;
        let green = arg_float(values, 5, &call.script, call.pc, "subtitle.green")?;
        let blue = arg_float(values, 6, &call.script, call.pc, "subtitle.blue")?;
        let centered = arg_bool(values, 7, &call.script, call.pc, "subtitle.centered")?;

        runtime.state_mut().subtitles.texts.push(MovieSubtitleText {
            font_slot,
            text,
            x,
            y,
            red,
            green,
            blue,
            centered,
            arguments: values.to_vec(),
        });

        Ok(Value::Int { value: 14 })
    })
}

/// Loads one intro/outro subtitle definition script by logical path.
pub fn load_movie_subtitles(
    root: &DataRoot,
    logical_path: &str,
) -> Result<MovieSubtitleCatalog, GameplayError> {
    load_definition_file(root, logical_path, |state| {
        std::mem::take(&mut state.subtitles)
    })
}
