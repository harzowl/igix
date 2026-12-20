//! Console logging and optional Chrome Trace Event Format reporting.
//!
//! `--trace` installs a trace layer that records coarse IGIX spans and frame
//! durations without recording Bevy's internal spans. Set `RUST_LOG` to widen
//! the filter when detailed debugging is needed.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use bevy::prelude::{App, First, Last, ResMut, Resource};
use igix_settings::Settings;
use tracing::Level;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::Layer;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

mod layer;
mod writer;

use layer::{TraceGuard, TraceLayer};

/// Set once `init` opens a report; gates adding the frame timer.
static TRACE_ENABLED: AtomicBool = AtomicBool::new(false);

/// Target of the synthetic frame event.
const FRAME_TARGET: &str = "igix_host::frame";

/// Event name treated as a complete frame rather than a begin/end span.
const FRAME_NAME: &str = "frame";

/// A trace report or log destination could not be prepared.
#[derive(Debug)]
pub enum TraceError {
    /// The trace report parent directory could not be created.
    TraceDirectory {
        /// Underlying filesystem error.
        source: io::Error,
    },

    /// The trace report file could not be created.
    TraceReport {
        /// Underlying filesystem error.
        source: io::Error,
    },
}

impl fmt::Display for TraceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TraceDirectory { source } => {
                write!(formatter, "cannot create trace directory: {source}")
            }
            Self::TraceReport { source } => {
                write!(formatter, "cannot create trace report: {source}")
            }
        }
    }
}

impl std::error::Error for TraceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::TraceDirectory { source } | Self::TraceReport { source } => Some(source),
        }
    }
}

/// Keeps the optional trace report open until shutdown.
pub struct TraceGuards {
    /// Flushes and closes the trace report when dropped.
    _trace: Option<TraceGuard>,
}

/// Reports whether `init` opened a trace report and installed the frame timer.
#[must_use]
pub fn enabled() -> bool {
    TRACE_ENABLED.load(Ordering::Relaxed)
}

/// Installs the panic hook, console logging and optional trace report.
pub fn init(settings: &Settings) -> Result<TraceGuards, TraceError> {
    install_panic_hook();

    let targets = settings.diagnostics.trace;
    let trace_file = targets.enabled().then(|| trace_path(settings));
    let (trace_layer, trace_guard) = match &trace_file {
        Some(path) => {
            ensure_trace_parent(path)?;

            let (layer, guard) = TraceLayer::new(path, targets)
                .map_err(|source| TraceError::TraceReport { source })?;

            (Some(layer), Some(guard))
        }
        None => (None, None),
    };
    let console = tracing_subscriber::fmt::layer()
        .with_writer(io::stderr)
        .with_ansi(false)
        .with_filter(console_filter());

    tracing_subscriber::registry()
        .with(filter(targets.enabled()))
        .with(console)
        .with(trace_layer)
        .try_init()
        .ok();

    if let Some(path) = &trace_file {
        TRACE_ENABLED.store(true, Ordering::Relaxed);
        tracing::info!(file = %file_name(path), "writing trace report");
    }

    Ok(TraceGuards {
        _trace: trace_guard,
    })
}

/// Creates the parent folder of a trace report when missing.
fn ensure_trace_parent(path: &Path) -> Result<(), TraceError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| TraceError::TraceDirectory { source })?;
    }

    Ok(())
}

/// Logs a panic through tracing before the default hook prints it.
fn install_panic_hook() {
    let default = std::panic::take_hook();

    std::panic::set_hook(Box::new(move |info| {
        tracing::error!(target: "igix", %info, "panic");
        default(info);
    }));
}

/// Builds the `EnvFilter`; `RUST_LOG` overrides both defaults.
fn filter(trace: bool) -> EnvFilter {
    if let Ok(filter) = EnvFilter::try_from_default_env() {
        return filter;
    }

    if trace {
        return EnvFilter::new(
            "warn,\
             igix=trace,\
             igix_app=trace,\
             igix_gameplay=trace,\
             igix_host=trace,\
             igix_render=trace,\
             igix_world=trace",
        );
    }

    EnvFilter::new(
        "info,\
         igix=debug,\
         igix_app=debug,\
         igix_gameplay=debug,\
         igix_host=debug,\
         igix_render=debug,\
         igix_world=debug",
    )
}

/// Keeps frame trace events out of the console unless `RUST_LOG` asks for them.
fn console_filter() -> EnvFilter {
    EnvFilter::try_from_default_env().unwrap_or_else(|_| filter(false))
}

/// Returns the report path from `--trace-out` or the temporary directory.
fn trace_path(settings: &Settings) -> PathBuf {
    if let Some(path) = &settings.diagnostics.trace_out {
        return path.clone();
    }

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis());

    std::env::temp_dir()
        .join("igix")
        .join("traces")
        .join(format!("IGIX-{stamp}.json"))
}

/// Reduces a path to its last component so logs avoid host directories.
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || "trace".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// Remembers the previous frame end for complete frame events.
#[derive(Resource, Default)]
struct FrameTimer {
    /// Previous frame timestamp, absent on the first frame.
    last: Option<Instant>,
}

/// Remembers schedule entry time and previous end for phase timing.
#[derive(Resource, Default)]
struct FramePhaseClock {
    /// Time the current frame entered the `First` schedule.
    frame_start: Option<Instant>,

    /// Time the previous frame finished the `Last` schedule.
    last_end: Option<Instant>,
}

/// Marks the main schedule entry timestamp for frame phase metrics.
fn mark_frame_start(mut clock: ResMut<FramePhaseClock>) {
    clock.frame_start = Some(Instant::now());
}

/// Adds the frame-duration reporter when tracing is on.
pub(crate) fn add_frame_timer(app: &mut App) {
    if !enabled() {
        return;
    }

    app.init_resource::<FrameTimer>()
        .init_resource::<FramePhaseClock>()
        .add_systems(First, mark_frame_start)
        .add_systems(Last, record_frame);
}

/// Emits one complete frame event with elapsed microseconds since the last frame.
fn record_frame(mut timer: ResMut<FrameTimer>, mut clock: ResMut<FramePhaseClock>) {
    let now = Instant::now();

    if let Some(last) = timer.last.replace(now) {
        let us = now
            .duration_since(last)
            .as_micros()
            .min(u128::from(u64::MAX)) as u64;
        let wait_us = clock
            .last_end
            .zip(clock.frame_start)
            .map_or(0, |(last_end, start)| {
                start
                    .duration_since(last_end)
                    .as_micros()
                    .min(u128::from(u64::MAX)) as u64
            });
        let main_us = clock.frame_start.map_or(0, |start| {
            now.duration_since(start)
                .as_micros()
                .min(u128::from(u64::MAX)) as u64
        });

        tracing::event!(
            name: FRAME_NAME,
            target: FRAME_TARGET,
            Level::TRACE,
            frame_us = us,
            wait_us = wait_us,
            main_us = main_us
        );
    }

    clock.last_end = Some(now);
}

#[cfg(test)]
mod tests;
