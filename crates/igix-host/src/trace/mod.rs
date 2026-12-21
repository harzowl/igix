//! Thin IGIX adapter over the shared `repo_tools::trace` runtime.
//!
//! Daily logs and optional Chrome Trace Event Format reports are owned by
//! `repo_tools::trace`; this module maps generated settings onto shared trace
//! options and exposes the host frame-timer hook.

use bevy::prelude::{App, Last, ResMut, Resource};
use igix_settings::{Settings, TraceTargets};
use repo_tools::config::default_data_dir;
use repo_tools::trace::{
    FrameTimer as SharedFrameTimer, TraceOptions, TraceSelection, TraceTargetGroup,
};

/// Program name used for daily log files and default trace report names.
const PROGRAM_NAME: &str = "igix";

/// Default filter: startup phases, state transitions and aggregate counts.
const DEFAULT_FILTER: &str = "info,\
     igix=debug,\
     igix_app=debug,\
     igix_gameplay=debug,\
     igix_host=debug,\
     igix_render=debug,\
     igix_world=debug";

/// Trace filter: coarse IGIX spans without Bevy render or ECS noise.
const TRACE_FILTER: &str = "warn,\
     igix=trace,\
     igix_app=trace,\
     igix_gameplay=trace,\
     igix_host=trace,\
     igix_render=trace,\
     igix_world=trace";

/// CPU trace target prefixes; render targets stay in the `gpu` group.
const CPU_TARGETS: &[&str] = &[
    "igix::",
    "igix_app",
    "igix_assets",
    "igix_core",
    "igix_formats",
    "igix_gameplay",
    "igix_host",
    "igix_mission",
    "igix_qvm",
    "igix_settings",
    "igix_task",
    "igix_test_support",
    "igix_world",
];

/// Render trace target prefixes selected by the `gpu` group.
const GPU_TARGETS: &[&str] = &["igix_render"];

/// Extension adapter building shared trace options from IGIX settings.
pub trait SettingsTraceExt {
    /// Maps these settings onto shared trace options.
    #[must_use]
    fn trace_options(&self) -> TraceOptions;
}

impl SettingsTraceExt for Settings {
    fn trace_options(&self) -> TraceOptions {
        let log_dir = default_data_dir(PROGRAM_NAME).join("logs");
        let target_groups = vec![
            TraceTargetGroup::builder()
                .name("cpu")
                .targets(
                    CPU_TARGETS
                        .iter()
                        .copied()
                        .map(str::to_owned)
                        .collect::<Vec<_>>(),
                )
                .build(),
            TraceTargetGroup::builder()
                .name("gpu")
                .targets(
                    GPU_TARGETS
                        .iter()
                        .copied()
                        .map(str::to_owned)
                        .collect::<Vec<_>>(),
                )
                .build(),
        ];

        TraceOptions::builder()
            .program_name(PROGRAM_NAME)
            .log_dir(log_dir)
            .console(true)
            .default_filter(DEFAULT_FILTER)
            .trace_filter(TRACE_FILTER)
            .maybe_trace_output(self.diagnostics.trace_out.clone())
            .selection(selection(self.diagnostics.trace))
            .target_groups(target_groups)
            .build()
    }
}

/// Maps one generated trace target setting onto shared trace selection.
fn selection(trace: TraceTargets) -> TraceSelection {
    match trace {
        TraceTargets::Off => TraceSelection::default(),
        TraceTargets::All => TraceSelection {
            enabled: true,
            record_all: true,
            record_frame: true,
            groups: Vec::new(),
        },
        TraceTargets::Cpu => TraceSelection {
            enabled: true,
            record_all: false,
            record_frame: true,
            groups: vec!["cpu".to_owned()],
        },
        TraceTargets::Gpu => TraceSelection {
            enabled: true,
            record_all: false,
            record_frame: true,
            groups: vec!["gpu".to_owned()],
        },
        TraceTargets::Frame => TraceSelection {
            enabled: true,
            record_all: false,
            record_frame: true,
            groups: Vec::new(),
        },
    }
}

/// Adds the shared frame-duration reporter when tracing is on.
pub(crate) fn add_frame_timer(app: &mut App) {
    if !repo_tools::trace::enabled() {
        return;
    }

    app.init_resource::<FrameTimer>()
        .add_systems(Last, record_frame);
}

/// Thin host wrapper around the shared repo-kit frame timer.
#[derive(Resource, Default)]
struct FrameTimer {
    /// Shared repo-kit frame timer.
    inner: SharedFrameTimer,
}

/// Records one frame boundary through the shared frame timer.
fn record_frame(mut timer: ResMut<FrameTimer>) {
    let _ = timer.inner.record();
}

#[cfg(test)]
mod tests {
    use igix_settings::Settings;

    use super::*;

    #[test]
    fn selection_maps_generated_trace_targets() {
        assert_eq!(selection(TraceTargets::Off), TraceSelection::default());

        let all = selection(TraceTargets::All);
        assert!(all.enabled && all.record_all && all.record_frame);
        assert!(all.groups.is_empty());

        let cpu = selection(TraceTargets::Cpu);
        assert!(cpu.enabled && !cpu.record_all && cpu.record_frame);
        assert_eq!(cpu.groups, ["cpu"]);

        let gpu = selection(TraceTargets::Gpu);
        assert!(gpu.enabled && !gpu.record_all && gpu.record_frame);
        assert_eq!(gpu.groups, ["gpu"]);

        let frame = selection(TraceTargets::Frame);
        assert!(frame.enabled && !frame.record_all && frame.record_frame);
        assert!(frame.groups.is_empty());
    }

    #[test]
    #[serial_test::serial]
    fn options_use_shared_program_log_dir_filters_and_groups() {
        let mut settings = Settings::default();
        settings.diagnostics.trace = TraceTargets::Cpu;

        let options = settings.trace_options();

        assert_eq!(options.logging.program_name, "igix");
        assert_eq!(
            options.logging.log_dir,
            default_data_dir("igix").join("logs")
        );
        assert!(options.logging.console);
        assert_eq!(options.logging.default_filter, DEFAULT_FILTER);
        assert_eq!(options.logging.trace_filter, TRACE_FILTER);
        assert_eq!(options.effective_filter(), TRACE_FILTER);
        assert!(options.trace_output.is_none());
        assert_eq!(options.selection.groups, ["cpu"]);
        assert!(options.selection.record_frame);
        assert!(options.target_groups.iter().any(|group| group.name == "cpu"
            && group.targets.iter().any(|target| target == "igix_host")
            && group.targets.iter().all(|target| target != "igix_render")));
        assert!(options.target_groups.iter().any(|group| group.name == "gpu"
            && group.targets.iter().any(|target| target == "igix_render")));
    }

    #[test]
    fn trace_output_override_reaches_shared_options() {
        let mut settings = Settings::default();
        settings.diagnostics.trace = TraceTargets::Frame;
        settings.diagnostics.trace_out = Some(std::path::PathBuf::from("custom/trace.json"));

        let options = settings.trace_options();

        assert_eq!(
            options.trace_output,
            Some(std::path::PathBuf::from("custom/trace.json"))
        );
        assert!(options.selection.enabled);
        assert!(options.selection.groups.is_empty());
    }

    #[test]
    fn off_selection_uses_default_filter() {
        let mut settings = Settings::default();
        settings.diagnostics.trace = TraceTargets::Off;

        let options = settings.trace_options();

        assert_eq!(options.effective_filter(), DEFAULT_FILTER);
        assert_eq!(options.selection, TraceSelection::default());
    }

    #[test]
    #[serial_test::serial]
    fn builder_initializes_shared_trace_daily_log() {
        let root = tempfile::tempdir().expect("tempdir");

        temp_env::with_vars(
            [
                ("HOME", Some(root.path().to_str().expect("utf-8 home"))),
                (
                    "XDG_DATA_HOME",
                    Some(root.path().to_str().expect("utf-8 data home")),
                ),
            ],
            || {
                let loaded = Settings::builder()
                    .args(["igix", "--game-dir", "synthetic-data"])
                    .write_default_config(false)
                    .trace_with(|settings| settings.trace_options())
                    .load()
                    .expect("load with shared trace");
                let guards = loaded.guards.as_ref().expect("trace guards");
                let expected = guards.log_path().to_path_buf();
                let file_name = expected
                    .file_name()
                    .and_then(|name| name.to_str())
                    .expect("log file name");

                assert!(expected.starts_with(root.path()), "{}", expected.display());
                assert_eq!(
                    file_name,
                    format!("igix-{}.log", repo_tools::trace::current_utc_date())
                );
                assert!(guards.trace_path().is_none());
                drop(loaded);
                assert!(expected.is_file(), "{}", expected.display());
            },
        );
    }
}
