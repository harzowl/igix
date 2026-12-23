//! Conditional sound playback requests and retail sound sample resolution.

use std::collections::HashMap;

use igix_assets::{AssetErrorKind, DataRoot, SharedBytes};
use igix_formats_ilff::ResourceArchive;

use crate::error::{GameplayError, GameplayErrorKind};
use crate::player::WorldVector;

/// Logical retail audio channel applied to one sound request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundChannel {
    /// Positional or non-positional sound effect.
    Effects,

    /// Streaming voice or cutscene speech request.
    Speech,
}

/// Logical channel, gain and pitch controls for one sound request.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundPlaybackMix {
    /// Logical channel driving profile gain selection.
    pub channel: SoundChannel,

    /// Base linear gain in 0..=1.
    pub volume: f32,

    /// Playback pitch multiplier derived from authored sound envelopes.
    pub pitch: f32,
}

/// Spatial, looping and timing controls for one sound request.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundPlaybackSpatial {
    /// Minimum audible distance in metres.
    pub min_distance: f32,

    /// Maximum audible distance in metres.
    pub max_distance: f32,

    /// Whether playback repeats until stopped.
    pub looping: bool,

    /// Optional authored duration limit in seconds.
    pub duration_seconds: Option<f32>,

    /// Whether the request uses the simple streaming path.
    pub simple: bool,

    /// Whether playback ignores listener position and panning.
    pub relative_to_microphone: bool,

    /// Render-local emitter position including authored offset.
    pub position: WorldVector,
}

/// Runtime sound parameter table consumed by loaded graph and trigger definitions.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SoundPlaybackParameters {
    /// Float parameter values indexed by authored parameter code.
    floats: Vec<f32>,

    /// Dynamic key parameter strings indexed by authored parameter code.
    keys: Vec<Option<String>>,
}

impl SoundPlaybackParameters {
    /// Creates an empty parameter table.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds a parameter table containing only float parameters.
    #[must_use]
    pub fn from_floats(values: &[f32]) -> Self {
        Self {
            floats: values.to_vec(),
            keys: Vec::new(),
        }
    }

    /// Sets one float parameter value.
    pub fn set_float(&mut self, index: usize, value: f32) {
        if self.floats.len() <= index {
            self.floats.resize(index + 1, 0.0);
        }

        self.floats[index] = value;
    }

    /// Sets one dynamic key parameter string.
    pub fn set_key(&mut self, index: usize, value: String) {
        if self.keys.len() <= index {
            self.keys.resize(index + 1, None);
        }

        self.keys[index] = Some(value);
    }

    /// Returns one float parameter value when the code is valid and present.
    #[must_use]
    pub fn float(&self, index: i32) -> Option<f32> {
        usize::try_from(index)
            .ok()
            .and_then(|index| self.floats.get(index).copied())
    }

    /// Returns one dynamic key parameter string when present and non-empty.
    #[must_use]
    pub fn key(&self, index: i32) -> Option<&str> {
        usize::try_from(index)
            .ok()
            .and_then(|index| self.keys.get(index))
            .and_then(Option::as_deref)
            .filter(|key| !key.trim().is_empty())
    }
}

/// Render-local basis mapping emitter-local sound offset axes into world axes.
///
/// The engine owner-transform handler either supplies no matrix (cars,
/// helicopters, trains and positioned one-shot owners) or a 3x3 orientation
/// matrix (radars, sirens and rotating objects). These columns are the
/// render-local equivalents of that matrix.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundSourceOrientation {
    /// World direction of the emitter-local X axis.
    pub x_axis: WorldVector,

    /// World direction of the emitter-local Y (up) axis.
    pub y_axis: WorldVector,

    /// World direction of the emitter-local Z axis.
    pub z_axis: WorldVector,
}

impl SoundSourceOrientation {
    /// Identity orientation matching the render-local axes.
    #[must_use]
    pub const fn identity() -> Self {
        Self {
            x_axis: WorldVector::X_AXIS,
            y_axis: WorldVector::Y_AXIS,
            z_axis: WorldVector::Z_AXIS,
        }
    }

    /// Builds one orientation from render-local basis columns.
    #[must_use]
    pub const fn from_axes(x_axis: WorldVector, y_axis: WorldVector, z_axis: WorldVector) -> Self {
        Self {
            x_axis,
            y_axis,
            z_axis,
        }
    }

    /// Converts authored raw z-up Euler angles into a render-local sound basis.
    ///
    /// Matches the engine `Rz(third) * Ry(second) * Rx(first)` raw owner matrix
    /// followed by the raw-to-render axis mapping `(x, z, -y)`.
    #[must_use]
    pub fn from_raw_angles(angles: igix_mission::OrientationAngles) -> Self {
        let matrix = crate::coords::RawEulerMatrix::from_angles(angles);

        Self {
            x_axis: WorldVector::new(matrix.first_row.x, matrix.third_row.x, -matrix.second_row.x),
            y_axis: WorldVector::new(matrix.first_row.z, matrix.third_row.z, -matrix.second_row.z),
            z_axis: WorldVector::new(
                -matrix.first_row.y,
                -matrix.third_row.y,
                matrix.second_row.y,
            ),
        }
    }

    /// Rotates one render-local local offset into world axes.
    #[must_use]
    pub fn rotate(self, offset: WorldVector) -> WorldVector {
        self.x_axis
            .scale(offset.x)
            .offset_by(self.y_axis.scale(offset.y))
            .offset_by(self.z_axis.scale(offset.z))
    }
}

/// How a playback request supplies the sound task's local position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SoundPlaybackPlacement {
    /// `SetSoundInstancePosition` supplies an explicit world position.
    ///
    /// A root leaf definition has its authored local offset overwritten, while
    /// descendants of a named group keep their authored offsets.
    Positioned,

    /// The owning task's sound-transform handler supplies position and
    /// optional orientation, keeping every leaf's authored local offset.
    OwnerTransformed {
        /// Optional owner orientation applied to the leaf offset.
        orientation: Option<SoundSourceOrientation>,
    },
}

impl Default for SoundPlaybackPlacement {
    fn default() -> Self {
        Self::Positioned
    }
}

/// Playback route flags selecting simple streaming and non-spatial routing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundPlaybackFlags {
    /// Whether the request uses the simple direct-streaming path.
    pub simple: bool,

    /// Whether playback ignores listener position and panning.
    pub relative_to_microphone: bool,

    /// Profile gain channel applied during host mixing.
    pub channel: SoundChannel,

    /// Engine placement route for authored sound-definition offsets.
    pub placement: SoundPlaybackPlacement,
}

/// One resolved gameplay sound request ready for host playback.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundPlaybackRequest {
    /// Script task id owning the sound condition.
    pub source_task_id: i32,

    /// Leaf index within a named sound group.
    pub leaf_index: usize,

    /// Monotonic task playback start generation.
    pub generation: u64,

    /// Resolved sample bank key.
    pub sample_key: String,

    /// Logical channel, gain and pitch controls.
    pub mix: SoundPlaybackMix,

    /// Spatial, looping and timing controls.
    pub spatial: SoundPlaybackSpatial,
}

/// Retail sound sample lookup combining common and mission sound archives.
#[derive(Debug, Clone)]
pub(crate) struct SoundSampleBank {
    /// Data root backing loose mission sound files.
    root: DataRoot,

    /// Manifest level resource path such as `missions/location0/level1`.
    level_resource_path: String,

    /// Common archive samples keyed by lowercase basename without extension.
    common: HashMap<String, SharedBytes>,

    /// Mission archive samples keyed by lowercase basename without extension.
    mission: HashMap<String, SharedBytes>,
}

impl SoundSampleBank {
    /// Loads optional archive indexes for one mission.
    pub(crate) fn load(root: &DataRoot, level_resource_path: &str) -> Result<Self, GameplayError> {
        let common = load_archive(root, "common/sounds/sounds.res")?;
        let mission_path = format!("{level_resource_path}/sounds/sounds.res");
        let mission = load_archive(root, &mission_path)?;

        Ok(Self {
            root: root.clone(),
            level_resource_path: level_resource_path.to_owned(),
            common,
            mission,
        })
    }

    /// Rebinds the bank to a newly loaded mission level path.
    pub(crate) fn rebind(&mut self, level_resource_path: &str) -> Result<(), GameplayError> {
        let mission_path = format!("{level_resource_path}/sounds/sounds.res");
        let mission = load_archive(&self.root, &mission_path)?;

        self.level_resource_path = level_resource_path.to_owned();
        self.mission = mission;

        Ok(())
    }

    /// Resolves one sample key against mission loose files and archives.
    pub(crate) fn sample(&self, sample_key: &str) -> Result<Option<SharedBytes>, GameplayError> {
        let trimmed = sample_key.trim();

        if trimmed.is_empty() {
            return Ok(None);
        }

        let key = normalize_key(trimmed);

        if let Some(bytes) = self.mission.get(&key).or_else(|| self.common.get(&key)) {
            return Ok(Some(bytes.clone()));
        }

        for directory in [
            format!("{}/sounds", self.level_resource_path),
            "common/sounds".to_owned(),
        ] {
            for name in key_variants(trimmed) {
                let path = format!("{directory}/{name}.wav");

                match self.root.read_relative(&path) {
                    Ok(bytes) => return Ok(Some(bytes)),
                    Err(error) if error.kind() == AssetErrorKind::MissingFile => {}
                    Err(error) => return Err(GameplayError::from_asset(&error)),
                }
            }
        }

        Ok(None)
    }
}

/// Loads one optional `.res` archive into a lowercase basename sample map.
fn load_archive(
    root: &DataRoot,
    path: &str,
) -> Result<HashMap<String, SharedBytes>, GameplayError> {
    let bytes = match root.read_relative(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == AssetErrorKind::MissingFile => return Ok(HashMap::new()),
        Err(error) => return Err(GameplayError::from_asset(&error)),
    };
    let archive = ResourceArchive::parse(&bytes).map_err(|error| {
        GameplayError::without_offset(
            GameplayErrorKind::InvalidDeclaration,
            path,
            format!("invalid sound resource archive: {error}"),
        )
    })?;
    let mut samples = HashMap::new();

    for entry in archive.entries() {
        let normalized = entry.name().trim_matches('\0').replace('\\', "/");
        let basename = normalized.rsplit('/').next().unwrap_or(normalized.as_str());
        let key = normalize_key(basename);

        samples.insert(key, SharedBytes::from(entry.value().raw_bytes()));
    }

    Ok(samples)
}

/// Normalizes one sample key or basename to lowercase without `.wav`.
fn normalize_key(value: &str) -> String {
    let trimmed = value.trim().trim_matches('\0');
    let lower = trimmed.to_ascii_lowercase();

    lower.strip_suffix(".wav").unwrap_or(&lower).to_owned()
}

/// Returns candidate loose-file stems preserving authored case plus lowercase.
fn key_variants(value: &str) -> Vec<String> {
    let trimmed = value.trim().trim_matches('\0');
    let stripped = trimmed
        .strip_suffix(".wav")
        .or_else(|| trimmed.strip_suffix(".WAV"))
        .unwrap_or(trimmed);
    let lower = stripped.to_ascii_lowercase();
    let upper = stripped.to_ascii_uppercase();
    let mut variants = Vec::new();

    for candidate in [stripped.to_owned(), lower, upper] {
        if !candidate.is_empty() && !variants.contains(&candidate) {
            variants.push(candidate);
        }
    }

    variants
}
