//! Surface material and impact-effect definitions from `material.qvm`.

use std::collections::BTreeMap;

use igix_qvm::CallbackKind;
use igix_qvm::RecordedCall;

use crate::error::{GameplayError, GameplayErrorKind};
use crate::value::{call_values, malformed};

use super::reader::ArgumentReader;
use super::types::TaskTypeRef;

/// Scale factor converting fixed-point QMaterial integers to floats.
const Q_MATERIAL_FIXED_SCALE: f32 = 1.0 / 1_048_576.0;

/// One QMaterial component with direct real, scaled and raw integer forms.
#[derive(Debug, Clone, PartialEq)]
pub struct QMaterialComponent {
    /// Direct real script value in declaration order.
    pub real: f32,

    /// Fixed-point value converted by shifting twenty bits.
    pub scaled: f32,

    /// Raw integer script value before scaling.
    pub raw: i32,
}

/// Three numeric render/audio components from `DefineQMaterial`.
#[derive(Debug, Clone, PartialEq)]
pub struct QMaterialValues {
    /// First declared component pair.
    pub primary: QMaterialComponent,

    /// Second declared component pair.
    pub secondary: QMaterialComponent,

    /// Third declared component pair.
    pub tertiary: QMaterialComponent,
}

/// One primary or secondary bullet-impact parameter block.
#[derive(Debug, Clone, PartialEq)]
pub struct MaterialImpactBlock {
    /// First boolean feature flag.
    pub flag_a: bool,

    /// Second boolean feature flag.
    pub flag_b: bool,

    /// Primary bullet-hole texture resource name.
    pub primary_texture: String,

    /// Secondary dent texture resource name.
    pub secondary_texture: String,

    /// Decal scale in metres.
    pub decal_scale: f32,

    /// Particle or effect resource name attached to the impact.
    pub effect_resource: String,
}

/// Gameplay material definition from `DefineGameMaterial`.
#[derive(Debug, Clone, PartialEq)]
pub struct GameMaterialDefinition {
    /// Material name such as `Concrete` or `Flesh`.
    pub name: String,

    /// First response/footstep scalar in declaration order.
    pub response_primary: f32,

    /// Second response/footstep scalar in declaration order.
    pub response_secondary: f32,

    /// Third response/footstep scalar in declaration order.
    pub response_tertiary: f32,

    /// First boolean material flag.
    pub flag: bool,

    /// Penetration or ricochet tuning value.
    pub tuning_value: f32,

    /// Six footstep surface-sound names in declaration order.
    pub footstep_sounds: Vec<String>,

    /// Landing surface-sound name.
    pub landing_sound: String,

    /// Rain or wet-footstep surface-sound name.
    pub rain_sound: String,

    /// Six bullet-impact sound names in declaration order.
    pub impact_sounds: Vec<String>,

    /// First general hit sound name.
    pub hit_sound_a: String,

    /// Second general hit sound name.
    pub hit_sound_b: String,

    /// Task type referenced by the primary impact block.
    pub primary_task_type: TaskTypeRef,

    /// Primary impact-effect parameters.
    pub primary_impact: MaterialImpactBlock,

    /// Task type referenced by the secondary impact block.
    pub secondary_task_type: TaskTypeRef,

    /// Secondary impact-effect parameters.
    pub secondary_impact: MaterialImpactBlock,
}

/// One active material at its script-selected table index.
#[derive(Debug, Clone, PartialEq)]
pub struct MaterialDefinition {
    /// Active material table index selected by `SetActiveMaterial`.
    pub index: usize,

    /// Numeric QMaterial render/audio values.
    pub q_material: QMaterialValues,

    /// Gameplay surface and impact-effect definition.
    pub game_material: GameMaterialDefinition,

    /// Source script logical path.
    pub source_script: String,
}

/// Partial material accumulated between the three script callbacks.
struct PartialMaterial {
    /// Parsed QMaterial values.
    q_material: Option<QMaterialValues>,

    /// Parsed game material definition.
    game_material: Option<GameMaterialDefinition>,
}

/// Incremental material callback state during one script pass.
struct MaterialState {
    /// Most recent `SetActiveMaterial` index.
    active: Option<usize>,

    /// Partial materials keyed by material index.
    partials: BTreeMap<usize, PartialMaterial>,

    /// Latest material script logical path.
    source: String,
}

impl MaterialState {
    /// Creates empty material extraction state.
    fn new() -> Self {
        Self {
            active: None,
            partials: BTreeMap::new(),
            source: String::new(),
        }
    }

    /// Advances state with one recorded callback.
    fn add_call(&mut self, call: &RecordedCall) -> Result<(), GameplayError> {
        match call.callback {
            CallbackKind::SetActiveMaterial => self.set_active(call),
            CallbackKind::DefineQMaterial => self.define_q(call),
            CallbackKind::DefineGameMaterial => self.define_game(call),
            _ => Ok(()),
        }
    }

    /// Handles one `SetActiveMaterial` callback.
    fn set_active(&mut self, call: &RecordedCall) -> Result<(), GameplayError> {
        let index = parse_active_index(call)?;

        if self.partials.contains_key(&index) {
            return Err(GameplayError::at(
                GameplayErrorKind::DuplicateDefinition,
                &call.script,
                call.pc,
                format!("material index {index} was already selected"),
            ));
        }

        self.active = Some(index);
        self.source = call.script.clone();

        Ok(())
    }

    /// Handles one `DefineQMaterial` callback.
    fn define_q(&mut self, call: &RecordedCall) -> Result<(), GameplayError> {
        let index = self.require_active(call, "DefineQMaterial")?;
        let partial = self.partial_mut(index);

        if partial.q_material.is_some() {
            return Err(duplicate_material(call, index, "DefineQMaterial"));
        }

        partial.q_material = Some(parse_q_material(call)?);

        Ok(())
    }

    /// Handles one `DefineGameMaterial` callback.
    fn define_game(&mut self, call: &RecordedCall) -> Result<(), GameplayError> {
        let index = self.require_active(call, "DefineGameMaterial")?;
        let partial = self.partial_mut(index);

        if partial.game_material.is_some() {
            return Err(duplicate_material(call, index, "DefineGameMaterial"));
        }

        partial.game_material = Some(parse_game_material(call)?);

        Ok(())
    }

    /// Requires a preceding active material selection.
    fn require_active(&self, call: &RecordedCall, context: &str) -> Result<usize, GameplayError> {
        self.active.ok_or_else(|| {
            malformed(
                &call.script,
                call.pc,
                format!("{context} appears before SetActiveMaterial"),
            )
        })
    }

    /// Returns the partially filled material entry for one index.
    fn partial_mut(&mut self, index: usize) -> &mut PartialMaterial {
        self.partials.entry(index).or_insert(PartialMaterial {
            q_material: None,
            game_material: None,
        })
    }
}

/// Extracts active material definitions from one recorded material script.
pub(crate) fn extract_materials(
    calls: &[RecordedCall],
) -> Result<Vec<MaterialDefinition>, GameplayError> {
    let mut state = MaterialState::new();

    for call in calls {
        state.add_call(call)?;
    }

    finish_materials(state.partials, &state.source)
}

/// Parses `SetActiveMaterial` and rejects negative indices.
fn parse_active_index(call: &RecordedCall) -> Result<usize, GameplayError> {
    let values = call_values(call);
    let index = values
        .first()
        .and_then(crate::DataValue::as_i32)
        .ok_or_else(|| {
            malformed(
                &call.script,
                call.pc,
                "SetActiveMaterial expects one integer material index",
            )
        })?;

    usize::try_from(index).map_err(|_| {
        malformed(
            &call.script,
            call.pc,
            format!("negative material index {index}"),
        )
    })
}

/// Builds one duplicate material callback error.
fn duplicate_material(call: &RecordedCall, index: usize, context: &str) -> GameplayError {
    GameplayError::at(
        GameplayErrorKind::DuplicateDefinition,
        &call.script,
        call.pc,
        format!("{context} repeated for material index {index}"),
    )
}

/// Parses the six `DefineQMaterial` components into named triples.
fn parse_q_material(call: &RecordedCall) -> Result<QMaterialValues, GameplayError> {
    let values = call_values(call);

    if values.len() != 6 {
        return Err(malformed(
            &call.script,
            call.pc,
            format!(
                "DefineQMaterial expects 6 arguments, found {}",
                values.len()
            ),
        ));
    }

    let mut reader = ArgumentReader::new(&values, &call.script, call.pc, "DefineQMaterial", 0);
    let real_primary = reader.float("value 0")?;
    let real_secondary = reader.float("value 1")?;
    let real_tertiary = reader.float("value 2")?;
    let raw_primary = reader.int("component 0")?;
    let raw_secondary = reader.int("component 1")?;
    let raw_tertiary = reader.int("component 2")?;

    Ok(QMaterialValues {
        primary: q_component(real_primary, raw_primary),
        secondary: q_component(real_secondary, raw_secondary),
        tertiary: q_component(real_tertiary, raw_tertiary),
    })
}

/// Builds one QMaterial component with fixed-point scaling applied.
fn q_component(real: f32, raw: i32) -> QMaterialComponent {
    QMaterialComponent {
        real,
        scaled: raw as f32 * Q_MATERIAL_FIXED_SCALE,
        raw,
    }
}

/// Parses the fixed-prefix and two impact blocks of `DefineGameMaterial`.
fn parse_game_material(call: &RecordedCall) -> Result<GameMaterialDefinition, GameplayError> {
    let values = call_values(call);

    if values.len() != 36 {
        return Err(malformed(
            &call.script,
            call.pc,
            format!(
                "DefineGameMaterial expects 36 arguments, found {}",
                values.len()
            ),
        ));
    }

    let mut reader = ArgumentReader::new(&values, &call.script, call.pc, "DefineGameMaterial", 0);
    let name = reader.text("name")?;
    let response_primary = reader.float("response 0")?;
    let response_secondary = reader.float("response 1")?;
    let response_tertiary = reader.float("response 2")?;
    let flag = reader.bool("flag")?;
    let tuning_value = reader.float("tuning value")?;
    let footstep_sounds = read_text_list(&mut reader, 6, "footstep sound")?;
    let landing_sound = reader.text("landing sound")?;
    let rain_sound = reader.text("rain sound")?;
    let impact_sounds = read_text_list(&mut reader, 6, "impact sound")?;
    let hit_sound_a = reader.text("general hit sound a")?;
    let hit_sound_b = reader.text("general hit sound b")?;
    let primary_task_type = reader.task_type("primary impact task type")?;
    let primary_impact = read_impact_block(&mut reader, "primary impact")?;
    let secondary_task_type = reader.task_type("secondary impact task type")?;
    let secondary_impact = read_impact_block(&mut reader, "secondary impact")?;

    Ok(GameMaterialDefinition {
        name,
        response_primary,
        response_secondary,
        response_tertiary,
        flag,
        tuning_value,
        footstep_sounds,
        landing_sound,
        rain_sound,
        impact_sounds,
        hit_sound_a,
        hit_sound_b,
        primary_task_type,
        primary_impact,
        secondary_task_type,
        secondary_impact,
    })
}

/// Reads an ordered count of text fields from one argument reader.
fn read_text_list(
    reader: &mut ArgumentReader<'_>,
    count: usize,
    prefix: &str,
) -> Result<Vec<String>, GameplayError> {
    let mut values = Vec::with_capacity(count);

    for index in 0..count {
        values.push(reader.text(&format!("{prefix}[{index}]"))?);
    }

    Ok(values)
}

/// Reads one six-token GUNSHOTEFFECT impact parameter block.
fn read_impact_block(
    reader: &mut ArgumentReader<'_>,
    prefix: &str,
) -> Result<MaterialImpactBlock, GameplayError> {
    Ok(MaterialImpactBlock {
        flag_a: reader.bool(&format!("{prefix}.flag a"))?,
        flag_b: reader.bool(&format!("{prefix}.flag b"))?,
        primary_texture: reader.text(&format!("{prefix}.primary texture"))?,
        secondary_texture: reader.text(&format!("{prefix}.secondary texture"))?,
        decal_scale: reader.float(&format!("{prefix}.decal scale"))?,
        effect_resource: reader.text(&format!("{prefix}.effect resource"))?,
    })
}

/// Finalizes partial material entries and requires complete Q/game pairs.
fn finish_materials(
    partials: BTreeMap<usize, PartialMaterial>,
    source: &str,
) -> Result<Vec<MaterialDefinition>, GameplayError> {
    let mut materials = Vec::with_capacity(partials.len());

    for (index, partial) in partials {
        let q_material = partial.q_material.ok_or_else(|| {
            GameplayError::without_offset(
                GameplayErrorKind::UnknownDefinition,
                source,
                format!("material index {index} lacks DefineQMaterial"),
            )
        })?;
        let game_material = partial.game_material.ok_or_else(|| {
            GameplayError::without_offset(
                GameplayErrorKind::UnknownDefinition,
                source,
                format!("material index {index} lacks DefineGameMaterial"),
            )
        })?;

        materials.push(MaterialDefinition {
            index,
            q_material,
            game_material,
            source_script: source.to_owned(),
        });
    }

    if materials.is_empty() {
        return Err(GameplayError::without_offset(
            GameplayErrorKind::UnknownDefinition,
            source,
            "material script defines no active materials",
        ));
    }

    Ok(materials)
}
