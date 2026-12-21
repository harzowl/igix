//! Unit tests for shared IGIX core primitives.

use super::{
    BoundaryDiagnostic, DiagnosticStage, EnginePosition, MissionPath, RawPosition, RenderPosition,
    read_u16_le, read_u32_be, read_u32_le,
};

#[test]
fn raw_position_converts_to_engine_space() {
    let raw = RawPosition {
        x: 4096.0,
        y: 8192.0,
        z: 12288.0,
    };

    assert_eq!(
        raw.to_engine(),
        EnginePosition {
            x: 1.0,
            y: 3.0,
            z: -2.0,
        }
    );
}

#[test]
fn engine_position_rebases_to_render_local_space() {
    let origin = EnginePosition {
        x: 5990.0,
        y: 42583.0,
        z: -13636.0,
    };
    let position = EnginePosition {
        x: 5991.5,
        y: 42584.0,
        z: -13638.25,
    };

    assert_eq!(
        position.rebase(origin),
        RenderPosition {
            x: 1.5,
            y: 1.0,
            z: -2.25,
        }
    );
}

#[test]
fn mission_path_accepts_relative_location_and_level() {
    let path = MissionPath::parse("location0/level1").expect("valid mission path");

    assert_eq!(path.as_str(), "location0/level1");
    assert_eq!(path.to_string(), "location0/level1");
}

#[test]
fn mission_path_rejects_unsafe_or_malformed_values() {
    for value in [
        "",
        "/location0/level1",
        "location0/../level1",
        "location0/./level1",
        "location0//level1",
        "location0\\level1",
        "C:/location0/level1",
        "location0/level 1",
    ] {
        assert!(MissionPath::parse(value).is_err(), "accepted {value:?}");
    }
}

#[test]
fn byte_reads_are_bounds_checked() {
    let bytes = [0x34, 0x12, 0x78, 0x56, 0xbc, 0x9a];

    assert_eq!(read_u16_le(&bytes, 0), Some(0x1234));
    assert_eq!(read_u32_le(&bytes, 2), Some(0x9abc_5678));
    assert_eq!(read_u16_le(&bytes, 5), None);
    assert_eq!(read_u32_le(&bytes, 3), None);
    assert_eq!(read_u32_le(&bytes, usize::MAX), None);
    assert_eq!(read_u32_be(&bytes, 0), Some(0x3412_7856));
    assert_eq!(read_u32_be(&bytes, 4), None);
}

#[test]
fn boundary_diagnostic_formats_stage_input_reason_and_offset() {
    let diagnostic = BoundaryDiagnostic::builder()
        .stage(DiagnosticStage::Bootstrap)
        .input("mission.qvm")
        .reason("unknown callback")
        .offset(42)
        .build();

    assert_eq!(
        diagnostic.to_string(),
        "bootstrap: mission.qvm: unknown callback (at byte 42)"
    );
}
