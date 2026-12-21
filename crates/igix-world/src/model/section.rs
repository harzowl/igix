//! Retail REND section draw-state decoding.

use crate::material::MaterialDrawState;
use crate::texture::SceneTexture;

/// Builds a one-row test texture from alpha bytes for section classification.
#[cfg(test)]
pub(crate) fn alpha_texture(alphas: &[u8]) -> SceneTexture {
    use igix_formats_loop::Rgba8;

    use crate::material::TextureSampler;

    SceneTexture {
        name: "alpha".to_owned(),
        width: alphas.len() as u32,
        height: 1,
        pixels: alphas
            .iter()
            .map(|alpha| Rgba8 {
                red: 0,
                green: 0,
                blue: 0,
                alpha: *alpha,
            })
            .collect(),
        sampler: TextureSampler::model(),
        has_alpha: true,
    }
}

impl MaterialDrawState {
    /// Builds one model section's draw state from texture alpha and retail flags.
    ///
    /// Translucent textures use soft alpha blending while opaque textures keep the
    /// cutout mask. Deferred sections flagged additive in their REND header are
    /// unlit additive overlays instead of lit model sections.
    pub(super) fn from_section(texture: Option<&SceneTexture>, raw_header: &[u8]) -> Self {
        if section_is_unlit_additive(raw_header) {
            return Self::model_unlit_additive();
        }

        if texture.is_some_and(SceneTexture::uses_alpha_blending) {
            Self::model_sprite()
        } else {
            Self::model_section()
        }
    }
}

/// Reads the retail deferred unlit/additive flag from one REND header.
fn section_is_unlit_additive(raw_header: &[u8]) -> bool {
    match raw_header.len() {
        0x1c => {
            let deferred = u16::from_le_bytes([raw_header[0x16], raw_header[0x17]]) != 0;

            deferred && raw_header[0x18] & 1 != 0
        }
        0x20 => {
            let deferred = u16::from_le_bytes([raw_header[0x18], raw_header[0x19]]) != 0;

            deferred && raw_header[0x1c] & 1 != 0
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::alpha_texture;
    use crate::material::{BlendMode, MaterialDrawState};

    #[test]
    fn standard_model_sections_keep_lit_draw_states() {
        let opaque = alpha_texture(&[255, 255]);
        let translucent = alpha_texture(&[0, 255]);

        assert_eq!(
            MaterialDrawState::from_section(Some(&opaque), &[0; 0x1c]),
            MaterialDrawState::model_section()
        );
        assert_eq!(
            MaterialDrawState::from_section(Some(&translucent), &[0; 0x20]),
            MaterialDrawState::model_sprite()
        );
        assert!(!MaterialDrawState::model_unlit_additive().lighting_enabled);
    }

    #[test]
    fn deferred_additive_sections_disable_lighting_and_fog() {
        let opaque = alpha_texture(&[255, 255]);
        let mut format0 = [0_u8; 0x1c];
        let mut format3 = [0_u8; 0x20];

        format0[0x16] = 1;
        format0[0x18] = 1;
        format3[0x18] = 1;
        format3[0x1c] = 1;

        for header in [&format0[..], &format3[..]] {
            let state = MaterialDrawState::from_section(Some(&opaque), header);

            assert_eq!(state, MaterialDrawState::model_unlit_additive());
            assert_eq!(state.blend, BlendMode::Additive);
            assert!(!state.depth_write);
            assert!(!state.fog_enabled);
            assert!(!state.lighting_enabled);
        }
    }
}
