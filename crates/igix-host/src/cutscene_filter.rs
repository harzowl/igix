//! Data-driven cutscene camera-filter UI material and frame uniforms.

use bevy::asset::Asset;
use bevy::image::Image;
use bevy::prelude::{Assets, Handle, Res, ResMut, Resource, Single, Vec4, Window, With};
use bevy::reflect::TypePath;
use bevy::render::render_resource::{
    AsBindGroup, BlendComponent, BlendFactor, BlendOperation, BlendState, RenderPipelineDescriptor,
    ShaderType,
};
use bevy::shader::ShaderRef;
use bevy::ui_render::prelude::{UiMaterial, UiMaterialKey};
use bevy::window::PrimaryWindow;
use igix_gameplay::flow::{CutsceneCameraPose, CutsceneFilterMode};

use crate::cutscene_filter_line::{line_table_image, line_table_size};
pub(crate) use crate::cutscene_filter_state::CutsceneFilterAnimation;
use crate::cutscene_filter_state::playback_tick;
use crate::gameplay::ViewerGameplay;

/// UI stack offset keeping the full-screen filter beneath all other UI overlays.
const FILTER_STACK_Z_OFFSET: f32 = -100_000.0;

/// Embedded shader path for the cutscene camera-filter overlay.
const FILTER_SHADER: &str = "embedded://igix_host/runtime/shaders/cutscene_filter.wgsl";

/// Engine alpha byte packed into line and handicam filter colours.
const FILTER_ALPHA_BYTE: u8 = 0x4c;

/// Engine line and handicam filter colour alpha in zero-to-one units.
pub(crate) const FILTER_ALPHA: f32 = FILTER_ALPHA_BYTE as f32 / 255.0;

/// Reference handheld timecode frame rate.
const HANDICAM_FRAME_RATE: f64 = 24.0;

/// Retail handicam tape clock at cutscene local playback time zero (11:42:00).
const HANDICAM_TAPE_BASE_SECONDS: f64 = 702.0;

/// Numeric hidden filter mode sent to the UI shader.
const MODE_HIDDEN: f32 = 0.0;

/// Numeric line filter mode sent to the UI shader.
const MODE_LINE: f32 = 1.0;

/// Numeric band filter mode sent to the UI shader.
const MODE_BAND: f32 = 2.0;

/// Numeric handicam filter mode sent to the UI shader.
const MODE_HANDICAM: f32 = 3.0;

/// Render blend state selected for the active camera-filter mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum FilterBlend {
    /// Multiplicative scene tint used by band filters.
    Multiply,

    /// Source-over alpha blending used by line and handicam filters.
    Alpha,
}

impl FilterBlend {
    /// Maps one authored filter mode onto its reference render blend state.
    fn for_mode(mode: CutsceneFilterMode) -> Self {
        match mode {
            CutsceneFilterMode::Line | CutsceneFilterMode::Handicam => Self::Alpha,
            CutsceneFilterMode::None
            | CutsceneFilterMode::Band
            | CutsceneFilterMode::BandUpdate => Self::Multiply,
        }
    }
}

/// Uniform block consumed by the cutscene filter shader.
#[derive(Debug, Clone, Copy, PartialEq, ShaderType)]
pub(crate) struct CutsceneFilterUniform {
    /// Filter mode, authored noise, mode alpha/offset and row/band counter.
    params: Vec4,

    /// Zero-to-one QVM filter colour in RGB and scanline alpha in W.
    color: Vec4,

    /// Physical display width, height, playback seconds and line row spacing.
    screen: Vec4,
}

impl CutsceneFilterUniform {
    /// Builds the hidden filter uniform for one display size.
    fn hidden(width: f32, height: f32) -> Self {
        let mut screen = Vec4::ZERO;

        screen.x = width;
        screen.y = height;

        Self {
            params: Vec4::X * MODE_HIDDEN,
            color: Vec4::W * FILTER_ALPHA,
            screen,
        }
    }

    /// Builds the active filter uniform from one pose and animation state.
    pub(crate) fn from_pose(
        pose: &CutsceneCameraPose,
        width: f32,
        height: f32,
        animation: &CutsceneFilterAnimation,
    ) -> Self {
        let mode = pose.filter_mode.filter_mode_value();
        let (extra_alpha, extra_count, line_spacing) = match pose.filter_mode {
            CutsceneFilterMode::Band | CutsceneFilterMode::BandUpdate => (
                animation.noise_offset(),
                animation.band_counter() as f32,
                0.0,
            ),
            CutsceneFilterMode::Line => (
                animation.line_alpha(),
                animation.line_rows() as f32,
                animation.line_spacing(),
            ),
            CutsceneFilterMode::None | CutsceneFilterMode::Handicam => (0.0, 0.0, 0.0),
        };

        let mut screen = Vec4::ZERO;

        screen.x = width;
        screen.y = height;
        screen.z = pose.playback_seconds as f32;
        screen.w = line_spacing;

        Self {
            params: Vec4::new(mode, pose.effects.noise as f32, extra_alpha, extra_count),
            color: Vec4::new(
                pose.filter_color.red as f32,
                pose.filter_color.green as f32,
                pose.filter_color.blue as f32,
                FILTER_ALPHA,
            ),
            screen,
        }
    }

    /// Returns the uniform values for unit-test inspection.
    #[cfg(test)]
    pub(crate) fn parts(&self) -> (Vec4, Vec4, Vec4) {
        (self.params, self.color, self.screen)
    }
}

/// Host-local shader encoding adapter for authored cutscene filter modes.
pub(crate) trait CutsceneFilterModeValue {
    /// Maps the authored QVM filter mode onto the numeric shader mode code.
    fn filter_mode_value(self) -> f32;
}

impl CutsceneFilterModeValue for CutsceneFilterMode {
    fn filter_mode_value(self) -> f32 {
        match self {
            Self::None => MODE_HIDDEN,
            Self::Line => MODE_LINE,
            Self::Band | Self::BandUpdate => MODE_BAND,
            Self::Handicam => MODE_HANDICAM,
        }
    }
}

/// UI material asset for the cutscene camera filter overlay.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(FilterBlend)]
pub(crate) struct CutsceneFilterMaterial {
    /// Uniform values uploaded to the fragment shader.
    #[uniform(0)]
    uniform: CutsceneFilterUniform,

    /// Per-frame line filter streak table.
    #[texture(1, sample_type = "u_int")]
    line_data: Handle<Image>,

    /// Render blend state selected for the active filter mode.
    blend: FilterBlend,
}

impl From<&CutsceneFilterMaterial> for FilterBlend {
    /// Projects material blend selection into the pipeline specialization key.
    fn from(material: &CutsceneFilterMaterial) -> Self {
        material.blend
    }
}

impl CutsceneFilterMaterial {
    /// Creates the hidden filter material bound to its streak lookup image.
    pub(crate) fn new(line_data: Handle<Image>) -> Self {
        Self {
            uniform: CutsceneFilterUniform::hidden(1.0, 1.0),
            line_data,
            blend: FilterBlend::Multiply,
        }
    }

    /// Replaces the uploaded state when uniform or blend mode changed.
    fn set_state(&mut self, uniform: CutsceneFilterUniform, blend: FilterBlend) {
        self.uniform = uniform;
        self.blend = blend;
    }

    /// Replaces the streak lookup image handle after a resize rebuild.
    fn set_line_data(&mut self, line_data: Handle<Image>) {
        self.line_data = line_data;
    }
}

impl UiMaterial for CutsceneFilterMaterial {
    /// Uses the embedded cutscene filter fragment shader.
    fn fragment_shader() -> ShaderRef {
        FILTER_SHADER.into()
    }

    /// Draws the camera filter beneath labels, notifications and letterbox UI.
    fn stack_z_offset() -> f32 {
        FILTER_STACK_Z_OFFSET
    }

    /// Selects multiplicative scene tint or source-over alpha blending.
    fn specialize(descriptor: &mut RenderPipelineDescriptor, key: UiMaterialKey<Self>) {
        if let Some(target) = descriptor
            .fragment
            .as_mut()
            .and_then(|fragment| fragment.targets.first_mut())
            .and_then(|target| target.as_mut())
        {
            target.blend = Some(match key.bind_group_data {
                FilterBlend::Multiply => BlendState {
                    color: BlendComponent {
                        src_factor: BlendFactor::Dst,
                        dst_factor: BlendFactor::Zero,
                        operation: BlendOperation::Add,
                    },
                    alpha: BlendComponent {
                        src_factor: BlendFactor::Zero,
                        dst_factor: BlendFactor::One,
                        operation: BlendOperation::Add,
                    },
                },
                FilterBlend::Alpha => BlendState::ALPHA_BLENDING,
            });
        }
    }
}

/// Handle resource owning the single spawned cutscene filter material.
#[derive(Debug, Resource)]
pub(crate) struct CutsceneFilterAsset {
    /// Material handle attached to the filter overlay node.
    pub(crate) material: Handle<CutsceneFilterMaterial>,

    /// Streak lookup image handle bound to the filter material.
    pub(crate) line_data: Handle<Image>,
}

/// Returns whether the active camera filter layer should draw.
pub(crate) fn filter_layer_visible(pose: Option<CutsceneCameraPose>) -> bool {
    pose.is_some_and(|pose| pose.filter_mode != CutsceneFilterMode::None)
}

/// Returns whether the active band filter draws its `CAMERA N` label.
pub(crate) fn band_label_visible(pose: Option<CutsceneCameraPose>) -> bool {
    pose.is_some_and(|pose| {
        matches!(
            pose.filter_mode,
            CutsceneFilterMode::Band | CutsceneFilterMode::BandUpdate
        ) && pose.effects.noise > 0.0
    })
}

/// Formats the active band filter label from the engine mode counter.
pub(crate) fn band_label_text(pose: &CutsceneCameraPose) -> String {
    format!("CAMERA {}", pose.filter_mode_number)
}

/// Updates the cutscene filter material uniform and line table from active state.
pub(crate) fn update_cutscene_filter_material(
    gameplay: Option<Res<ViewerGameplay>>,
    asset: Option<ResMut<CutsceneFilterAsset>>,
    mut materials: ResMut<Assets<CutsceneFilterMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut animation: ResMut<CutsceneFilterAnimation>,
    window: Single<&Window, With<PrimaryWindow>>,
) {
    let _span = tracing::trace_span!("host_cutscene_filter_material").entered();
    let width = window.physical_width() as f32;
    let height = window.physical_height() as f32;
    let Some(asset) = asset else {
        return;
    };
    ensure_line_table_size(
        &asset,
        &mut materials,
        &mut images,
        window.physical_height(),
    );

    let pose = gameplay.and_then(|gameplay| gameplay.session.cutscene_camera_pose());

    update_cutscene_animation(
        pose.as_ref(),
        &asset,
        &mut images,
        &mut animation,
        width,
        height,
    );

    let FilterState { uniform, blend } = filter_state(pose.as_ref(), &animation, width, height);
    let changed = materials
        .get(&asset.material)
        .is_none_or(|material| material.uniform != uniform || material.blend != blend);

    if changed && let Some(mut material) = materials.get_mut(&asset.material) {
        material.set_state(uniform, blend);
    }
}

/// Advances playback and refreshes line-frame weather noise for one pose.
fn update_cutscene_animation(
    pose: Option<&CutsceneCameraPose>,
    asset: &CutsceneFilterAsset,
    images: &mut Assets<Image>,
    animation: &mut CutsceneFilterAnimation,
    width: f32,
    height: f32,
) {
    let Some(pose) = pose else {
        animation.reset();

        return;
    };
    let tick = playback_tick(pose.playback_seconds);

    animation.advance_for_pose(pose, tick);

    if pose.filter_mode != CutsceneFilterMode::Line {
        return;
    }

    let Some(mut image) = images.get_mut(&asset.line_data) else {
        return;
    };
    let state = animation.build_line_frame(pose.effects.noise as f32, width, height, &mut image);

    animation.set_line_state(state);
}

/// Resolves filter uniform and blend mode for the current or hidden pose.
fn filter_state(
    pose: Option<&CutsceneCameraPose>,
    animation: &CutsceneFilterAnimation,
    width: f32,
    height: f32,
) -> FilterState {
    let Some(pose) = pose else {
        return FilterState {
            uniform: CutsceneFilterUniform::hidden(width, height),
            blend: FilterBlend::Multiply,
        };
    };

    FilterState {
        uniform: CutsceneFilterUniform::from_pose(pose, width, height, animation),
        blend: FilterBlend::for_mode(pose.filter_mode),
    }
}

/// Resolved filter uniform and blend pair for one frame.
struct FilterState {
    /// Uniform uploaded to the cutscene filter material.
    uniform: CutsceneFilterUniform,

    /// Blend mode selected for the active filter.
    blend: FilterBlend,
}

/// Rebuilds the fixed-width line streak table whenever physical height changes.
fn ensure_line_table_size(
    asset: &CutsceneFilterAsset,
    materials: &mut Assets<CutsceneFilterMaterial>,
    images: &mut Assets<Image>,
    physical_height: u32,
) {
    let target = line_table_size(physical_height);
    let matches = images.get(&asset.line_data).is_some_and(|image| {
        let size = image.texture_descriptor.size;

        size.width == target.x && size.height == target.y
    });

    if matches {
        return;
    }

    let image = line_table_image(physical_height);

    if images.get(&asset.line_data).is_some() {
        let _ = images.insert(asset.line_data.id(), image);
    } else {
        let handle = images.add(image);

        if let Some(mut material) = materials.get_mut(&asset.material) {
            material.set_line_data(handle);
        }
    }
}

/// Builds a fresh-pose filter uniform for host unit-test inspection.
#[cfg(test)]
pub(crate) fn uniform_for_pose(
    pose: &CutsceneCameraPose,
    width: f32,
    height: f32,
) -> CutsceneFilterUniform {
    let mut animation = CutsceneFilterAnimation::default();

    animation.advance_for_pose(pose, playback_tick(pose.playback_seconds));

    CutsceneFilterUniform::from_pose(pose, width, height, &animation)
}

/// Formats authored playback time as a 24 fps handheld timestamp.
pub(crate) fn handicam_timecode(playback_seconds: f64) -> String {
    let elapsed = playback_seconds.max(0.0) + HANDICAM_TAPE_BASE_SECONDS;
    let total_frames = (elapsed * HANDICAM_FRAME_RATE).floor() as u64;
    let frames_per_second = HANDICAM_FRAME_RATE as u64;
    let frames = total_frames % frames_per_second;
    let total_seconds = total_frames / frames_per_second;
    let seconds = total_seconds % 60;
    let total_minutes = total_seconds / 60;
    let minutes = total_minutes % 60;
    let hours = total_minutes / 60;

    format!("{hours:02} : {minutes:02} : {seconds:02} : {frames:02}")
}
