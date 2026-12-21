//! Deterministic content fingerprints for reconstructed terrain batches.

use std::collections::BTreeMap;

use igix_world::{TerrainMeshGroup, TerrainPass};

use crate::terrain_runtime::TerrainDrawKey;

/// FNV-1a hash offset used for deterministic terrain mesh fingerprints.
const FINGERPRINT_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;

/// FNV-1a hash prime used for deterministic terrain mesh fingerprints.
const FINGERPRINT_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Mixes one 64-bit value into a running FNV-1a fingerprint.
fn hash_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FINGERPRINT_PRIME);
    }

    hash
}

/// Mixes one f32 value into a running fingerprint.
fn hash_f32(hash: u64, value: f32) -> u64 {
    hash_u64(hash, u64::from(value.to_bits()))
}

/// Computes a content fingerprint for one terrain mesh group.
fn hash_group(group: &TerrainMeshGroup) -> u64 {
    let mut hash = FINGERPRINT_OFFSET;

    hash = hash_u64(hash, group.cell_index as u64);
    hash = hash_u64(hash, u64::from(group.level));
    hash = hash_u64(hash, group.material_index as i64 as u64);
    hash = hash_u64(
        hash,
        match group.pass {
            TerrainPass::Base => 0,
            TerrainPass::Additive => 1,
            TerrainPass::Lightmap => 2,
        },
    );
    hash = hash_u64(hash, group.base_texture_index as u64);
    hash = hash_u64(hash, group.secondary_texture_index as u64);
    hash = hash_u64(hash, u64::from(group.cell_primary));
    hash = hash_u64(
        hash,
        group.lightmap.map_or(u64::MAX, |binding| {
            (binding.texture_index as u64) << 32 | binding.task_index as u32 as u64
        }),
    );

    for vertex in &group.vertices {
        hash = hash_vertex(hash, vertex);
    }

    for index in &group.indices {
        hash = hash_u64(hash, u64::from(*index));
    }

    hash
}

/// Mixes one terrain vertex position, UVs, morph and mask fields into a hash.
fn hash_vertex(hash: u64, vertex: &igix_world::TerrainMeshVertex) -> u64 {
    let mut hash = hash;

    for value in [
        vertex.position.x,
        vertex.position.y,
        vertex.position.z,
        vertex.coarse_position.x,
        vertex.coarse_position.y,
        vertex.coarse_position.z,
        vertex.base_uv.u,
        vertex.base_uv.v,
        vertex.lightmap_uv.u,
        vertex.lightmap_uv.v,
        vertex.morph_origin.x,
        vertex.morph_origin.y,
        vertex.morph_origin.z,
        vertex.morph_unit,
        vertex.morph_displacement,
        vertex.uv_scale,
        vertex.lightmap_uv_scale,
    ] {
        hash = hash_f32(hash, value);
    }

    hash = hash_u64(hash, u64::from(vertex.mask_mode));

    hash_u64(hash, u64::from(vertex.uv_axis_mode))
}

/// Per-batch terrain content fingerprints for one group list.
pub(crate) struct TerrainFingerprints {
    /// Fingerprint keyed by terrain draw pass and texture index.
    batches: BTreeMap<TerrainDrawKey, u64>,
}

impl TerrainFingerprints {
    /// Computes per-batch content fingerprints for one group list.
    pub(crate) fn compute(
        groups: &[TerrainMeshGroup],
        terrain_base: usize,
        lightmap_base: usize,
    ) -> Self {
        let mut batches: BTreeMap<TerrainDrawKey, u64> = BTreeMap::new();

        for group in groups {
            let signature = hash_group(group);

            if matches!(group.pass, TerrainPass::Base | TerrainPass::Additive) {
                let key = TerrainDrawKey::new(group.pass, terrain_base + group.base_texture_index);
                let entry = batches.entry(key).or_insert(FINGERPRINT_OFFSET);

                *entry = hash_u64(*entry, signature);
            }

            if let Some(binding) = group.lightmap {
                let key = TerrainDrawKey::new(
                    TerrainPass::Lightmap,
                    lightmap_base + binding.texture_index,
                );
                let entry = batches.entry(key).or_insert(FINGERPRINT_OFFSET);

                *entry = hash_u64(*entry, signature);
            }
        }

        Self { batches }
    }

    /// Returns the fingerprint recorded for one terrain draw key.
    pub(crate) fn get(&self, key: &TerrainDrawKey) -> Option<&u64> {
        self.batches.get(key)
    }
}
