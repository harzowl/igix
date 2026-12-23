//! Script-driven cutscene filter-mode numbering tests.

use igix_qvm::RecordedCall;

use crate::flow::{CutsceneFilterMode, MissionFlowRuntime};
use crate::tests::fixtures::{manifest_args, recorded};
use crate::tests::flow_support::{
    EditCameraEffects, cutscene_call, cutscene_declaration, edit_camera_call,
    edit_camera_declaration, runtime_from_calls,
};

/// Builds one CutScene task owning the supplied number of camera child units.
fn cutscene_task(task_id: i32, children: usize) -> RecordedCall {
    cutscene_call(
        task_id,
        "!CutScene_10.isFinished",
        [0.0, 1.0, 0.7, 0.0, 0.0],
        children,
    )
}

/// Builds the authored filter values used by the level-style cutscene fixture.
fn fixture_effects(filter: &str) -> EditCameraEffects<'_> {
    EditCameraEffects {
        filter,
        color: [0.6, 1.0, 0.8],
        noise: 0.1,
        shake: 0.0,
        time_of_day: -1.0,
    }
}

/// Loads one three-entry fixture cutscene.
fn fixture_runtime() -> MissionFlowRuntime {
    let calls = vec![
        recorded("DefineMission", &manifest_args()),
        edit_camera_declaration(),
        cutscene_declaration(),
        edit_camera_call(
            1,
            [0.0; 3],
            1.0,
            true,
            fixture_effects("CAMERAFILTER_TYPE_BAND"),
        ),
        edit_camera_call(
            2,
            [0.0; 3],
            1.0,
            true,
            fixture_effects("CAMERAFILTER_TYPE_BAND_UPDATE"),
        ),
        edit_camera_call(
            3,
            [0.0; 3],
            1.0,
            true,
            fixture_effects("CAMERAFILTER_TYPE_BAND_UPDATE"),
        ),
        cutscene_task(10, 3),
    ];

    runtime_from_calls(&calls)
}

#[test]
fn cutscene_cycles_camera_filter_mode_on_authored_band_update_entries() {
    let mut runtime = fixture_runtime();

    runtime.advance(0.5).expect("band entry tick");

    let band_pose = runtime.cutscene_camera_pose().expect("band pose");

    assert_eq!(band_pose.filter_mode, CutsceneFilterMode::Band);
    assert_eq!(band_pose.filter_mode_number, 1);
    assert_eq!(band_pose.camera_keyframe_index, 0);

    runtime.advance(1.0).expect("first band-update tick");

    let first_update = runtime.cutscene_camera_pose().expect("first update pose");

    assert_eq!(first_update.filter_mode, CutsceneFilterMode::BandUpdate);
    assert_eq!(first_update.filter_mode_number, 2);
    assert_eq!(first_update.camera_keyframe_index, 1);

    runtime.advance(1.0).expect("second band-update tick");

    let second_update = runtime.cutscene_camera_pose().expect("second update pose");

    assert_eq!(second_update.filter_mode_number, 3);
    assert_eq!(second_update.camera_keyframe_index, 2);
}
