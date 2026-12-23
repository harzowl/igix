//! Synthetic gameplay script, callback and temporary-root fixtures.

use std::fs;

use igix_assets::DataRoot;
use igix_qvm::{RecordedCall, Value};

use igix_test_support::build_qvm_file;
use tempfile::TempDir;

mod owners;
pub(crate) use owners::{agent_at, corpus_session, player_at};

/// One synthetic QVM call argument literal.
#[derive(Debug, Clone)]
pub(crate) enum FixtureArg {
    /// Signed integer argument.
    Int {
        /// Integer payload.
        value: i32,
    },

    /// Floating-point argument.
    Float {
        /// Float payload.
        value: f32,
    },

    /// String literal argument.
    Text {
        /// Text payload.
        value: String,
    },

    /// Inline identifier symbol argument.
    Symbol {
        /// Symbol name.
        name: String,
    },

    /// Nested callback call evaluated lazily as one argument block.
    Nested {
        /// Nested callback invocations in argument-block order.
        calls: Vec<ScriptCall>,
    },
}

/// One synthetic callback call with its callback name and arguments.
#[derive(Debug, Clone)]
pub(crate) struct ScriptCall {
    /// Native callback symbol name.
    pub(crate) name: &'static str,

    /// Ordered argument literals.
    pub(crate) args: Vec<FixtureArg>,
}

/// Creates an integer fixture argument.
pub(crate) fn int(value: i32) -> FixtureArg {
    FixtureArg::Int { value }
}

/// Creates a float fixture argument.
pub(crate) fn float(value: f32) -> FixtureArg {
    FixtureArg::Float { value }
}

/// Creates a text fixture argument.
pub(crate) fn text(value: &str) -> FixtureArg {
    FixtureArg::Text {
        value: value.to_owned(),
    }
}

/// Creates a symbol fixture argument.
pub(crate) fn symbol(value: &str) -> FixtureArg {
    FixtureArg::Symbol {
        name: value.to_owned(),
    }
}

/// Encodes one synthetic argument literal as a QVM value block ending in BRK.
fn encode_arg(arg: &FixtureArg) -> Vec<u8> {
    let mut code = Vec::new();

    match arg {
        FixtureArg::Int { value: raw } if (-128..=127).contains(raw) => {
            code.extend_from_slice(&[0x03, *raw as i8 as u8]);
        }
        FixtureArg::Int { value: raw } => {
            code.push(0x02);
            code.extend_from_slice(&raw.to_le_bytes());
        }
        FixtureArg::Float { value: raw } => {
            code.push(0x05);
            code.extend_from_slice(&raw.to_bits().to_le_bytes());
        }
        FixtureArg::Text { value: raw } => {
            code.push(0x07);
            code.extend_from_slice(raw.as_bytes());
            code.push(0);
        }
        FixtureArg::Symbol { name: raw } => {
            code.push(0x0b);
            code.extend_from_slice(raw.as_bytes());
            code.push(0);
        }
        FixtureArg::Nested { .. } => unreachable!("nested calls are encoded as argument blocks"),
    }

    code.push(0x00);

    code
}

/// Builds a QVM script executing a sequence of callback calls.
pub(crate) fn build_script(calls: &[ScriptCall]) -> Vec<u8> {
    let mut code = Vec::new();

    for call in calls {
        encode_call(&mut code, call);
    }

    code.push(0x00);

    build_qvm_file(&code, &[], &[])
}

/// Appends one callback call with literal and nested argument blocks.
fn encode_call(code: &mut Vec<u8>, call: &ScriptCall) {
    let call_pc = push_call_header(code, call);
    let branch_pc = code.len();
    let mut offsets = Vec::with_capacity(call.args.len());

    code.extend_from_slice(&[0x14, 0, 0, 0, 0]);

    for arg in &call.args {
        offsets.push(code.len() as u32);
        encode_argument(code, arg);
        code.push(0x00);
    }

    patch_call(code, call_pc, branch_pc, &offsets);
}

/// Appends one literal or nested callback argument block body.
fn encode_argument(code: &mut Vec<u8>, arg: &FixtureArg) {
    if let FixtureArg::Nested { calls } = arg {
        for nested in calls {
            encode_call(code, nested);
        }
    } else {
        code.extend_from_slice(&encode_arg(arg));
    }
}

/// Creates one nested callback argument.
pub(crate) fn nested(calls: Vec<ScriptCall>) -> FixtureArg {
    FixtureArg::Nested { calls }
}

/// Emits callback push and CALL argument table, returning the CALL pc.
fn push_call_header(code: &mut Vec<u8>, call: &ScriptCall) -> usize {
    code.push(0x0b);
    code.extend_from_slice(call.name.as_bytes());
    code.push(0);

    let call_pc = code.len();
    let count = call.args.len() as u32;

    code.push(0x18);
    code.extend_from_slice(&count.to_le_bytes());
    code.resize(code.len() + call.args.len() * 4, 0);

    call_pc
}

/// Patches branch displacement and CALL argument block offsets after layout.
fn patch_call(code: &mut [u8], call_pc: usize, branch_pc: usize, offsets: &[u32]) {
    let target = code.len() as i32;
    let relative = target - (branch_pc + 5) as i32;

    code[branch_pc + 1..branch_pc + 5].copy_from_slice(&relative.to_le_bytes());

    for (slot_index, block_offset) in offsets.iter().enumerate() {
        let slot = call_pc + 5 + slot_index * 4;

        code[slot..slot + 4].copy_from_slice(&block_offset.to_le_bytes());
    }
}

/// Builds a temporary tree root from relative `(path, bytes)` files.
pub(crate) fn write_root(files: &[(&str, Vec<u8>)]) -> (TempDir, DataRoot) {
    let directory = tempfile::tempdir().expect("fixture temp directory");
    let root_path = directory.path().join("root");

    fs::create_dir_all(root_path.join("missions")).expect("create missions dir");

    for (relative, bytes) in files {
        let path = root_path.join(relative);

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent");
        }

        fs::write(path, bytes).expect("write fixture file");
    }

    let root = DataRoot::open(&root_path).expect("valid data root");

    (directory, root)
}

/// Converts a fixture literal into a direct recorded-callback value.
pub(crate) fn to_value(arg: &FixtureArg) -> Value {
    match arg {
        FixtureArg::Int { value } => Value::Int { value: *value },
        FixtureArg::Float { value } => Value::Float { value: *value },
        FixtureArg::Text { value } => Value::String {
            text: value.clone(),
        },
        FixtureArg::Symbol { name } => Value::Identifier { name: name.clone() },
        FixtureArg::Nested { .. } => Value::Unit,
    }
}

/// Builds one direct synthetic recorded callback for extraction unit tests.
pub(crate) fn recorded(name: &str, args: &[FixtureArg]) -> RecordedCall {
    RecordedCall {
        script: "test/script.qvm".to_owned(),
        pc: 4,
        name: name.to_owned(),
        arguments: args.iter().map(to_value).collect(),
    }
}

/// Builds the 47 shared weapon fields placed before task-type fields.
pub(crate) fn weapon_base_args(
    weapon_id: i32,
    script_constant: &str,
    name: &str,
    damage: f32,
    rpm: i32,
) -> Vec<FixtureArg> {
    let mut args = vec![
        int(weapon_id),
        text(script_constant),
        text(name),
        text("Manufacturer"),
        text("Description"),
        symbol("WEAPONTYPE_PISTOL"),
        symbol("SIGHTDISPLAYTYPE_CROSSHAIR"),
        symbol("AMMODISPLAYTYPE_CLIP"),
        int(800),
        int(919),
        float(damage),
        float(1.0),
        float(2.0),
        float(400.0),
        int(1),
        int(rpm),
        int(17),
        int(1),
        float(5.0),
        float(5.0),
        float(1.4),
        float(0.0),
        float(0.4),
        float(0.0),
        text("PISTOL"),
        float(60.0),
        text("Player"),
        int(180),
        int(100),
        text("117_01_1"),
        text("113_01_1"),
    ];

    push_weapon_pistol_tail(&mut args);

    args
}

/// Appends the clip-range and pistol fire-effect fields to shared weapon arguments.
fn push_weapon_pistol_tail(args: &mut Vec<FixtureArg>) {
    for clip in 10..23 {
        args.push(int(clip));
    }

    args.extend([
        text("glock_shot_1"),
        text("glock_shot_2"),
        symbol("HUMANAI_DETECTIONEVENT_GUNSHOT_RANGE"),
    ]);
}

/// Builds a synthetic 48-field `DefineWeaponType` argument list.
pub(crate) fn weapon_seed_args(
    weapon_id: i32,
    script_constant: &str,
    name: &str,
    damage: f32,
    rpm: i32,
) -> Vec<FixtureArg> {
    let mut args = weapon_base_args(weapon_id, script_constant, name, damage, rpm);

    args.push(symbol("TASKTYPE_GUNSHOT"));

    args
}

/// Builds a synthetic 50-field `WeaponConfig` parent field list.
pub(crate) fn weapon_config_fields(
    config_weapon_id: i32,
    config_constant: &str,
    display_name: &str,
    configured_damage: f32,
    configured_rpm: i32,
) -> Vec<FixtureArg> {
    let mut args = weapon_base_args(
        config_weapon_id,
        config_constant,
        display_name,
        configured_damage,
        configured_rpm,
    );

    args.extend([
        symbol("TASKTYPE_GUNSHOT"),
        symbol("TASKTYPE_GUN"),
        symbol("TRUE"),
    ]);

    args
}

/// Builds synthetic `DefineAmmoType` arguments.
pub(crate) fn ammo_args(ammo_id: i32, constant: &str, calibre: i32) -> Vec<FixtureArg> {
    vec![
        int(ammo_id),
        text(constant),
        text("9mm"),
        text("9mm rounds"),
        int(calibre),
        float(3.5),
        int(250),
        int(200),
        int(0),
        int(255),
        int(255),
        int(0),
        int(1),
        text("116_01_1"),
        text("Sound0"),
    ]
}

/// Builds synthetic `DefineSound` arguments for one sample definition.
pub(crate) fn sound_definition_args(name: &str, sample: &str, looping: bool) -> Vec<FixtureArg> {
    vec![
        text(name),
        text(sample),
        float(0.0),
        float(0.0),
        float(0.0),
        float(1.0),
        float(0.0),
        float(30.0),
        int(-1),
        int(-1),
        int(-1),
        float(-1.0),
        symbol(if looping { "TRUE" } else { "FALSE" }),
    ]
}

/// Builds synthetic `DefineHumanPlayerGeneral` arguments.
pub(crate) fn player_general_args() -> Vec<FixtureArg> {
    (0..43).map(|index| float(index as f32 + 0.5)).collect()
}

/// Builds synthetic material call arguments for one active index.
pub(crate) fn material_game_args() -> Vec<FixtureArg> {
    material_game_args_named(
        "Concrete",
        "step_",
        "land",
        "rain",
        "impact_",
        "bullethole_concrete.tex",
        "dent_concrete.tex",
    )
}

/// Builds synthetic material call arguments with authored names and prefixes.
pub(crate) fn material_game_args_named(
    name: &str,
    step_prefix: &str,
    landing: &str,
    rain: &str,
    impact_prefix: &str,
    primary_texture: &str,
    secondary_texture: &str,
) -> Vec<FixtureArg> {
    let mut args = vec![
        text(name),
        float(1.0),
        float(2.0),
        float(3.0),
        symbol("FALSE"),
        float(4.0),
    ];

    for index in 0..6 {
        args.push(text(&format!("{step_prefix}{index}")));
    }

    args.extend([text(landing), text(rain)]);

    for index in 0..6 {
        args.push(text(&format!("{impact_prefix}{index}")));
    }

    args.extend([
        text("Hit0"),
        text("Hit1"),
        symbol("TASKTYPE_GUNSHOTEFFECT"),
        symbol("TRUE"),
        symbol("FALSE"),
        text(primary_texture),
        text(secondary_texture),
        float(0.05),
        text("1012_01_1"),
        symbol("TASKTYPE_GUNSHOTEFFECT"),
        symbol("TRUE"),
        symbol("FALSE"),
        text("bullet2.tex"),
        text("dent2.tex"),
        float(0.06),
        text("1013_01_1"),
    ]);

    args
}

/// Builds synthetic `DefineGraph` arguments with 34 fields.
pub(crate) fn graph_args() -> Vec<FixtureArg> {
    let mut args = vec![
        text("helicopter_1"),
        text("HELI_LOOP"),
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.8),
        float(1.0),
        float(50.0),
        int(1),
        int(2),
        int(3),
        int(4),
    ];

    for index in 0..11 {
        args.push(float(index as f32 / 10.0));
    }

    for index in 0..11 {
        args.push(float(1.0 + index as f32));
    }

    args
}

/// Builds synthetic `Task_New` arguments for one flat task record.
pub(crate) fn task_new_args(
    task_id: i32,
    type_name: &str,
    fields: &[FixtureArg],
) -> Vec<FixtureArg> {
    let mut args = vec![int(task_id), text(type_name), text("task.instance")];

    args.extend_from_slice(fields);

    args
}

/// Builds `Task_DeclareParameters` arguments from name/type pairs.
pub(crate) fn declaration_args(type_name: &str, fields: &[(&str, &str)]) -> Vec<FixtureArg> {
    let mut args = vec![text(type_name)];

    for (name, field_type) in fields {
        args.push(text(name));
        args.push(text(field_type));
    }

    args
}

/// Builds synthetic `Task_New` field values for one `AmbientArea` task.
pub(crate) fn ambient_area_task_values(sound_def: &str) -> Vec<FixtureArg> {
    let mut values = Vec::new();

    for _ in 0..6 {
        values.push(float(0.0));
    }

    for _ in 0..3 {
        values.push(float(10.0));
    }

    for _ in 0..2 {
        values.push(float(0.0));
    }

    values.push(text(sound_def));

    values
}

/// Builds the required `DefineMission` manifest callback arguments.
pub(crate) fn manifest_args() -> Vec<FixtureArg> {
    vec![
        int(1),
        text("Mission 1"),
        text("Description"),
        text(""),
        int(-1),
        text("missions/location0/level1"),
        text("missions/location0/common"),
        text("missions/location0/level1"),
        text("location0"),
        text("level1"),
        text("mission1.spr"),
    ]
}
