//! Retail ammunition definition callback extraction.

use igix_qvm::RecordedCall;

use crate::error::GameplayError;
use crate::value::call_values;

use super::reader::ArgumentReader;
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
    pub description: String,

    /// Calibre key matching weapon calibre ids.
    pub calibre_id: i32,

    /// Unassigned floating-point record field preserved from the script.
    pub extra_float: f32,

    /// Tracer or projectile start colour.
    pub start_color: ColorBytes,

    /// Tracer or projectile end colour.
    pub end_color: ColorBytes,

    /// Whether projectile/tracer render entries are enabled.
    pub render_tracer: bool,

    /// Pickup model stem.
    pub pickup_model: String,

    /// Final short string token such as `Sound0`.
    pub final_token: String,

    /// Source script logical path.
    pub source_script: String,
}

/// Parses one `DefineAmmoType` callback with its 15 positional fields.
pub(crate) fn parse_ammo_definition(call: &RecordedCall) -> Result<AmmoDefinition, GameplayError> {
    let values = call_values(call);
    let input = call.script.as_str();

    if values.len() != 15 {
        return Err(crate::value::malformed(
            input,
            call.pc,
            format!(
                "DefineAmmoType expects 15 arguments, found {}",
                values.len()
            ),
        ));
    }

    let mut reader = ArgumentReader::new(&values, input, call.pc, "DefineAmmoType", 0);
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
        start_color,
        end_color,
        render_tracer,
        pickup_model,
        final_token,
        source_script: call.script.clone(),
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
