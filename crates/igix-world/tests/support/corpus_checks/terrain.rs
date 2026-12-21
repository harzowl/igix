use igix_world::{TerrainPass, WorldScene};

pub fn verify_terrain(scene: &WorldScene) {
    let terrain = &scene.geometry.terrain;
    let root = &terrain.geometry.cells[1];
    let leaves = terrain
        .geometry
        .cells
        .iter()
        .filter(|cell| cell.leaf)
        .count();

    assert_eq!(root.index, 1);
    assert_eq!(root.parent, None);
    assert_eq!(root.level, 0);
    assert_eq!(leaves, 2_160);
    assert!(
        terrain
            .geometry
            .cells
            .iter()
            .skip(1)
            .any(|cell| cell.active_mask != 0)
    );
    verify_terrain_mesh_groups(scene, terrain);
    verify_terrain_masks(terrain);
    verify_terrain_pass_states(terrain);
    verify_terrain_winding(terrain);
    verify_terrain_batch_textures(terrain);
    verify_terrain_table_counts(scene, terrain);
}

/// Verifies terrain mesh groups reference valid textures and triangle indices.
fn verify_terrain_mesh_groups(scene: &WorldScene, terrain: &igix_world::TerrainScene) {
    assert!(terrain.geometry.mesh_groups.iter().all(|group| {
        group.base_texture_index < scene.geometry.terrain_textures.len()
            && group.secondary_texture_index < scene.geometry.terrain_textures.len()
            && group.lightmap.is_none_or(|binding| {
                binding.texture_index < scene.geometry.lightmap_textures.len()
            })
            && !group.vertices.is_empty()
            && group.indices.len() % 3 == 0
    }));
    assert!(
        terrain
            .geometry
            .mesh_groups
            .iter()
            .any(|group| group.pass == TerrainPass::Additive)
    );
}

/// Verifies terrain table, lightmap and square-texture counts.
fn verify_terrain_table_counts(scene: &WorldScene, terrain: &igix_world::TerrainScene) {
    assert_eq!(terrain.geometry.modifiers.len(), 9);
    assert_eq!(terrain.geometry.height_maps.len(), 3);
    assert!(terrain.geometry.discards.is_empty());
    assert_eq!(terrain.lighting.lightmaps.len(), 268);
    assert_eq!(scene.geometry.lightmap_textures.len(), 268);
    assert!(
        scene
            .geometry
            .lightmap_textures
            .iter()
            .all(|texture| texture.width == texture.height)
    );
}

fn verify_terrain_pass_states(terrain: &igix_world::TerrainScene) {
    assert_eq!(
        terrain.lighting.pass_states.base.blend,
        igix_world::BlendMode::Opaque
    );
    assert_eq!(
        terrain.lighting.pass_states.base.cull,
        igix_world::CullMode::Back
    );

    assert_eq!(
        terrain.lighting.pass_states.additive.blend,
        igix_world::BlendMode::Additive
    );
    assert_eq!(
        terrain.lighting.pass_states.additive.cull,
        igix_world::CullMode::Back
    );

    assert_eq!(
        terrain.lighting.pass_states.lightmap.blend,
        igix_world::BlendMode::Multiply
    );
    assert_eq!(
        terrain.lighting.pass_states.lightmap.cull,
        igix_world::CullMode::Back
    );
    assert!(
        !terrain.lighting.pass_states.additive.depth_write
            && !terrain.lighting.pass_states.lightmap.depth_write
    );
}

fn verify_terrain_winding(terrain: &igix_world::TerrainScene) {
    let mut upward = 0_usize;
    let mut total = 0_usize;

    assert!(terrain.geometry.mesh_groups.iter().all(|group| {
        group.indices.as_chunks::<3>().0.iter().all(|triangle| {
            let first = group.vertices[triangle[0] as usize].position;
            let second = group.vertices[triangle[1] as usize].position;
            let third = group.vertices[triangle[2] as usize].position;
            let edge_one_z = second.z - first.z;
            let edge_one_x = second.x - first.x;
            let edge_two_z = third.z - first.z;
            let edge_two_x = third.x - first.x;
            let normal_y = edge_one_z * edge_two_x - edge_one_x * edge_two_z;

            total += 1;
            if normal_y >= 0.0 {
                upward += 1;
            }

            normal_y.is_finite()
        })
    }));
    assert!(
        upward > 0 && upward * 2 >= total,
        "terrain cut must keep finite source-wound faces across coarse and detailed cells"
    );
}

pub fn verify_camera_morph_vertices(groups: &[igix_world::TerrainMeshGroup]) {
    assert!(groups.iter().any(|group| {
        group.vertices.iter().any(|vertex| {
            vertex.position != vertex.coarse_position
                || vertex.morph_displacement != 0.0
                || vertex.morph_unit > 0.0
        })
    }));
}

/// Returns whether any terrain vertex uses one of the supplied mask modes.
fn has_vertex_mask(terrain: &igix_world::TerrainScene, masks: &[u8]) -> bool {
    terrain.geometry.mesh_groups.iter().any(|group| {
        group
            .vertices
            .iter()
            .any(|vertex| masks.contains(&vertex.mask_mode))
    })
}

pub fn verify_terrain_masks(terrain: &igix_world::TerrainScene) {
    assert!(has_vertex_mask(terrain, &[1, 3]));
    verify_camera_morph_vertices(&terrain.geometry.mesh_groups);
    assert!(has_vertex_mask(terrain, &[2, 4, 5]));
    assert!(
        terrain
            .geometry
            .mesh_groups
            .iter()
            .any(|group| group.base_texture_index != group.secondary_texture_index)
    );
}

pub fn verify_terrain_batch_textures(terrain: &igix_world::TerrainScene) {
    let base_textures = terrain.pass_texture_indices(TerrainPass::Base);
    let additive_textures = terrain.pass_texture_indices(TerrainPass::Additive);
    let lightmap_textures = terrain.lightmap_texture_indices();

    assert!(base_textures.len() > 1);
    assert!(additive_textures.len() > 1);
    assert!(lightmap_textures.len() > 1);
}
