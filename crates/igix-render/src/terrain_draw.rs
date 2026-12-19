//! Material handles and entity spawning for newly active terrain draws.

use std::collections::BTreeMap;

use bevy::mesh::Mesh;
use bevy::prelude::{Assets, Commands, Handle, Mesh3d, MeshMaterial3d, Transform, Visibility};

use crate::material::{TerrainAdditiveMaterial, TerrainBaseMaterial, TerrainLightmapMaterial};
use crate::spawn::TerrainDrawEntity;
use crate::terrain_runtime::{TerrainDrawKey, TerrainDrawSlot};

/// Material handle selected for one newly spawned terrain draw.
pub(crate) enum CreatedTerrainMaterial {
    /// Opaque terrain base material.
    Base {
        /// Base material handle.
        handle: Handle<TerrainBaseMaterial>,
    },

    /// Additive terrain secondary material.
    Additive {
        /// Additive material handle.
        handle: Handle<TerrainAdditiveMaterial>,
    },

    /// Multiplicative terrain lightmap material.
    Lightmap {
        /// Lightmap material handle.
        handle: Handle<TerrainLightmapMaterial>,
    },
}

impl CreatedTerrainMaterial {
    /// Spawns one mesh entity bound to this material handle.
    pub(crate) fn spawn_draw(
        self,
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        draws: &mut BTreeMap<TerrainDrawKey, TerrainDrawSlot>,
        key: TerrainDrawKey,
        mesh: Mesh,
        fingerprint: u64,
    ) {
        match self {
            Self::Base { handle } => {
                spawn_material_draw(commands, meshes, draws, key, mesh, handle, fingerprint);
            }
            Self::Additive { handle } => {
                spawn_material_draw(commands, meshes, draws, key, mesh, handle, fingerprint);
            }
            Self::Lightmap { handle } => {
                spawn_material_draw(commands, meshes, draws, key, mesh, handle, fingerprint);
            }
        }
    }
}

/// Spawns one mesh entity bound to a newly created terrain material.
fn spawn_material_draw<M: bevy::pbr::Material>(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    draws: &mut BTreeMap<TerrainDrawKey, TerrainDrawSlot>,
    key: TerrainDrawKey,
    mesh: Mesh,
    material: Handle<M>,
    fingerprint: u64,
) {
    let mesh = meshes.add(mesh);
    let entity = commands
        .spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material),
            Transform::default(),
            Visibility::default(),
            TerrainDrawEntity,
        ))
        .id();

    draws.insert(
        key,
        TerrainDrawSlot {
            entity,
            mesh,
            fingerprint,
        },
    );
}
