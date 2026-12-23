//! Retail ammunition definition native binding.

use igix_qvm::BootstrapError;

use crate::error::GameplayError;

use super::reader::ArgumentReader;
use super::script::{DefinitionRuntime, DefinitionRuntimeBindings, ScriptCall, register_constant};
use super::types::ColorBytes;

/// Canonical ammunition record from `DefineAmmoType`.
#[derive(Debug, Clone, PartialEq)]
pub struct AmmoDefinition {
    /// Pickup and script ammunition id.
    pub ammo_id: i32,

    /// Script constant such as `AMMO_ID_919`.
    pub script_constant: String,

    /// Display-name token.
    pub display_name: String,

    /// Description token.
    ///
    /// Unused metadata: written at record offset `+0x48` by
    /// `HandleDefineAmmoTypeScript`; no recovered runtime reader uses it and
    /// presentation UI is excluded.
    pub description: String,

    /// Calibre key matching weapon calibre ids.
    pub calibre_id: i32,

    /// Unused floating-point metadata written at record offset `+0x24`.
    ///
    /// `HandleDefineAmmoTypeScript` stores this value and no recovered runtime
    /// reader references `AmmoTypeDefinition + 0x24`. The loaded value is
    /// preserved losslessly and never replaced by a constant.
    pub extra_float: f32,

    /// Whether projectile/tracer render entries are enabled.
    pub render_tracer: bool,

    /// Pickup model stem.
    pub pickup_model: String,

    /// Final short string token such as `Sound0`.
    ///
    /// Unused metadata written at record offset `+0x158` by
    /// `HandleDefineAmmoTypeScript`; no recovered runtime reader references
    /// `AmmoTypeDefinition + 0x158`. The loaded value is preserved losslessly
    /// and never replaced by a constant.
    pub final_token: String,

    /// Source script logical path.
    pub source_script: String,

    /// Tracer or projectile start colour.
    pub start_color: ColorBytes,

    /// Tracer or projectile end colour.
    pub end_color: ColorBytes,
}

/// Binds ammunition definition callbacks onto a definition runtime.
pub(crate) trait AmmoDefinitionBindings {
    /// Registers the native `DefineAmmoType` binding.
    fn register_ammo_definition(&mut self) -> Result<(), BootstrapError>;
}

impl AmmoDefinitionBindings for DefinitionRuntime {
    fn register_ammo_definition(&mut self) -> Result<(), BootstrapError> {
        self.bind_runtime_call("DefineAmmoType", |runtime, call| {
            let definition = parse_ammo_definition(call)?;

            if !runtime
                .state_mut()
                .core_state
                .ammo_ids
                .insert(definition.ammo_id)
            {
                return Err(GameplayError::duplicate_binding(
                    &call.script,
                    call.pc,
                    format!("duplicate ammo id {}", definition.ammo_id),
                ));
            }

            register_constant(
                runtime,
                call,
                &definition.script_constant,
                definition.ammo_id,
            )?;
            runtime.state_mut().core_state.ammo.push(definition);

            Ok(())
        })
    }
}

/// Parses one `DefineAmmoType` callback with its 15 positional fields.
fn parse_ammo_definition(call: &ScriptCall) -> Result<AmmoDefinition, GameplayError> {
    call.require_arity(15, "DefineAmmoType")?;

    let mut reader = call.reader("DefineAmmoType", 0);
    let ammo_id = reader.int("ammo id")?;
    let script_constant = reader.text("script constant")?;
    let display_name = reader.text("display name")?;
    let description = reader.text("description")?;
    let calibre_id = reader.int("calibre key")?;
    let extra_float = reader.float("extra float")?;
    let start_color = read_color(&mut reader, "start")?;
    let end_color = read_color(&mut reader, "end")?;
    let render_tracer = reader.bool("render flag")?;
    let pickup_model = reader.text("pickup model")?;
    let final_token = reader.text("final token")?;

    Ok(AmmoDefinition {
        ammo_id,
        script_constant,
        display_name,
        description,
        calibre_id,
        extra_float,
        render_tracer,
        pickup_model,
        final_token,
        source_script: call.script.clone(),
        start_color,
        end_color,
    })
}

/// Reads one three-byte RGB colour group from the callback cursor.
fn read_color(reader: &mut ArgumentReader<'_>, prefix: &str) -> Result<ColorBytes, GameplayError> {
    Ok(ColorBytes {
        red: reader.byte(&format!("{prefix} red"))?,
        green: reader.byte(&format!("{prefix} green"))?,
        blue: reader.byte(&format!("{prefix} blue"))?,
    })
}
