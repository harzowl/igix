//! Legacy material draw-state descriptors shared by terrain, models and sky.

/// Display-space floating colour copied from mission RGB script values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneColor {
    /// Red channel in script scale before clamping.
    pub red: f32,

    /// Green channel in script scale before clamping.
    pub green: f32,

    /// Blue channel in script scale before clamping.
    pub blue: f32,
}

impl SceneColor {
    /// Creates a colour from three script channel values.
    #[must_use]
    pub fn new(red: f32, green: f32, blue: f32) -> Self {
        Self { red, green, blue }
    }

    /// Returns the colour with each channel clamped into the display range.
    #[must_use]
    pub fn clamped(self) -> Self {
        Self {
            red: self.red.clamp(0.0, 1.0),
            green: self.green.clamp(0.0, 1.0),
            blue: self.blue.clamp(0.0, 1.0),
        }
    }

    /// Converts the clamped channels into 8-bit display bytes.
    #[must_use]
    pub fn to_rgba8(self, alpha: u8) -> crate::texture::Rgba8 {
        let clamped = self.clamped();

        crate::texture::Rgba8 {
            red: scale_channel(clamped.red),
            green: scale_channel(clamped.green),
            blue: scale_channel(clamped.blue),
            alpha,
        }
    }
}

/// Converts a normalized 0..=1 channel into rounded 0..=255 display units.
fn scale_channel(value: f32) -> u8 {
    (value * 255.0 + 0.5).clamp(0.0, 255.0) as u8
}

/// Fixed-function blend role selected for one legacy draw pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlendMode {
    /// Replaces destination colour with source colour and writes depth.
    Opaque,

    /// Blends source over destination by source alpha.
    AlphaBlend,

    /// Adds source colour to destination for additive terrain and light passes.
    Additive,

    /// Multiplies destination by source colour for terrain lightmaps.
    Multiply,
}

/// Back-face culling state applied to a legacy pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CullMode {
    /// Draws both triangle orientations.
    None,

    /// Rejects counter-clockwise back faces in legacy winding order.
    Back,
}

/// Alpha-test rule applied in the fragment stage before blending.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlphaTest {
    /// Keeps every fragment regardless of alpha.
    Disabled,

    /// Rejects fragments whose 8-bit alpha is not greater than the threshold.
    Greater {
        /// Comparison threshold in 0..=255 alpha units.
        threshold: u8,
    },
}

/// Texture coordinate wrap mode for U or V sampling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureAddressMode {
    /// Repeats texture coordinates outside the unit square.
    Repeat,

    /// Clamps coordinates to the edge texel.
    ClampToEdge,
}

/// Texture minification, magnification or mip selection filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureFilterMode {
    /// Interpolates adjacent texels.
    Linear,

    /// Selects the nearest texel without interpolation.
    Nearest,
}

/// Sampler state matching the recovered legacy texture-path policies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureSampler {
    /// Wrap rule for U coordinates.
    pub address_u: TextureAddressMode,

    /// Wrap rule for V coordinates.
    pub address_v: TextureAddressMode,

    /// Minification filter.
    pub min_filter: TextureFilterMode,

    /// Magnification filter.
    pub mag_filter: TextureFilterMode,

    /// Mip selection filter.
    pub mip_filter: TextureFilterMode,
}

impl TextureSampler {
    /// Returns the repeating linear-filtered model sampler.
    #[must_use]
    pub fn model() -> Self {
        Self::linear(TextureAddressMode::Repeat)
    }

    /// Returns the clamped linear-filtered terrain and lightmap sampler.
    #[must_use]
    pub fn terrain() -> Self {
        Self::linear(TextureAddressMode::ClampToEdge)
    }

    /// Returns the clamped linear-filtered sprite and HUD sampler.
    #[must_use]
    pub fn sprite() -> Self {
        Self::linear(TextureAddressMode::ClampToEdge)
    }

    /// Builds the linear min/mag/mip filter pair with one address mode on both axes.
    fn linear(address: TextureAddressMode) -> Self {
        Self {
            address_u: address,
            address_v: address,
            min_filter: TextureFilterMode::Linear,
            mag_filter: TextureFilterMode::Linear,
            mip_filter: TextureFilterMode::Linear,
        }
    }
}

/// Explicit pipeline state for one legacy material draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaterialDrawState {
    /// Blend equation used by the pass.
    pub blend: BlendMode,

    /// Face-culling mode used by the pass.
    pub cull: CullMode,

    /// Whether depth comparison is enabled.
    pub depth_test: bool,

    /// Whether the pass writes the depth buffer.
    pub depth_write: bool,

    /// Fragment alpha rejection rule.
    pub alpha_test: AlphaTest,

    /// Whether legacy vertex fog is enabled.
    pub fog_enabled: bool,

    /// Whether diffuse vertex lighting is enabled.
    pub lighting_enabled: bool,

    /// Whether a second texture stage uses the secondary UV set.
    pub two_stage_texture: bool,

    /// Sampler state used by the primary texture stage.
    pub sampler: TextureSampler,
}

impl MaterialDrawState {
    /// Returns the opaque model-section cutout state with an alpha mask.
    #[must_use]
    pub fn model_section() -> Self {
        Self {
            blend: BlendMode::Opaque,
            cull: CullMode::Back,
            depth_test: true,
            depth_write: true,
            alpha_test: AlphaTest::Greater { threshold: 127 },
            fog_enabled: true,
            lighting_enabled: true,
            two_stage_texture: false,
            sampler: TextureSampler::model(),
        }
    }

    /// Returns the soft alpha-blended sprite model-section state.
    ///
    /// Fully transparent texels discard before depth writes so intersecting
    /// sprite cards resolve per-pixel occlusion while retaining soft edges.
    #[must_use]
    pub fn model_sprite() -> Self {
        let mut state = Self::model_section();

        state.blend = BlendMode::AlphaBlend;
        state.depth_write = true;
        state.alpha_test = AlphaTest::Greater { threshold: 0 };

        state
    }

    /// Returns the unlit additive overlay model-section state.
    ///
    /// Retail deferred sections flagged additive disable hardware lighting
    /// and fog modulation and blend as an unlit overlay with no depth writes.
    #[must_use]
    pub fn model_unlit_additive() -> Self {
        let mut state = Self::model_section();

        state.blend = BlendMode::Additive;
        state.depth_write = false;
        state.alpha_test = AlphaTest::Greater { threshold: 1 };
        state.fog_enabled = false;
        state.lighting_enabled = false;

        state
    }

    /// Returns the opaque back-face-culled terrain base pass state.
    #[must_use]
    pub fn terrain_base() -> Self {
        Self {
            blend: BlendMode::Opaque,
            cull: CullMode::Back,
            depth_test: true,
            depth_write: true,
            alpha_test: AlphaTest::Disabled,
            fog_enabled: true,
            lighting_enabled: false,
            two_stage_texture: false,
            sampler: TextureSampler::terrain(),
        }
    }

    /// Returns the additive back-face-culled terrain secondary pass state with depth writes off.
    #[must_use]
    pub fn terrain_additive() -> Self {
        Self {
            blend: BlendMode::Additive,
            cull: CullMode::Back,
            depth_test: true,
            depth_write: false,
            alpha_test: AlphaTest::Disabled,
            fog_enabled: true,
            lighting_enabled: false,
            two_stage_texture: false,
            sampler: TextureSampler::terrain(),
        }
    }

    /// Returns the multiplicative back-face-culled terrain lightmap pass state with depth writes off.
    #[must_use]
    pub fn terrain_lightmap() -> Self {
        Self {
            blend: BlendMode::Multiply,
            cull: CullMode::Back,
            depth_test: true,
            depth_write: false,
            alpha_test: AlphaTest::Disabled,
            fog_enabled: false,
            lighting_enabled: false,
            two_stage_texture: false,
            sampler: TextureSampler::terrain(),
        }
    }

    /// Returns the unlit depth-free sky dome state.
    #[must_use]
    pub fn sky_dome() -> Self {
        Self {
            blend: BlendMode::Opaque,
            cull: CullMode::Back,
            depth_test: false,
            depth_write: false,
            alpha_test: AlphaTest::Disabled,
            fog_enabled: false,
            lighting_enabled: false,
            two_stage_texture: false,
            sampler: TextureSampler::terrain(),
        }
    }

    /// Returns the depth-free alpha-blended cloud-layer state.
    #[must_use]
    pub fn sky_cloud() -> Self {
        Self {
            blend: BlendMode::AlphaBlend,
            cull: CullMode::None,
            depth_test: false,
            depth_write: false,
            alpha_test: AlphaTest::Disabled,
            fog_enabled: false,
            lighting_enabled: false,
            two_stage_texture: false,
            sampler: TextureSampler::model(),
        }
    }
}

/// Draw pass role carried by one terrain geometry group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerrainPass {
    /// Opaque base pass for the first material group.
    Base,

    /// Additive secondary pass for later material groups.
    Additive,

    /// Multiplicative lightmap pass bound through lightmap render entries.
    Lightmap,
}

/// Named draw states for the three terrain passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerrainPassStates {
    /// Opaque base terrain pass state.
    pub base: MaterialDrawState,

    /// Additive secondary terrain pass state.
    pub additive: MaterialDrawState,

    /// Multiplicative lightmap terrain pass state.
    pub lightmap: MaterialDrawState,
}

impl TerrainPassStates {
    /// Creates the baseline terrain pass descriptor triple.
    #[must_use]
    pub fn baseline() -> Self {
        Self {
            base: MaterialDrawState::terrain_base(),
            additive: MaterialDrawState::terrain_additive(),
            lightmap: MaterialDrawState::terrain_lightmap(),
        }
    }

    /// Returns the draw state corresponding to one terrain pass role.
    #[must_use]
    pub fn state(&self, pass: TerrainPass) -> MaterialDrawState {
        match pass {
            TerrainPass::Base => self.base,
            TerrainPass::Additive => self.additive,
            TerrainPass::Lightmap => self.lightmap,
        }
    }
}
