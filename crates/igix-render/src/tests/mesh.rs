use bevy::math::Vec3;
use bevy::mesh::{Indices, VertexAttributeValues};
use bevy::render::render_resource::PrimitiveTopology;
use igix_core::RenderPosition;
use igix_world::{SceneColor, SceneDirection, TerrainPass};

use crate::mesh::{
    BatchAtlasRect, BatchColour, ModelBatchVertex, cloud_quad_mesh, model_batch_mesh,
    model_section_group_mesh, model_section_mesh, sky_dome_mesh, sky_gradient, terrain_group_mesh,
};
use crate::tests::approx;
use crate::tests::fixture;

#[test]
fn model_section_mesh_reverses_legacy_winding_and_preserves_attributes() {
    let scene = fixture::synthetic_scene();
    let section = &scene.geometry.models[0].sections[0];
    let mesh = model_section_mesh(section);

    assert_eq!(mesh.primitive_topology(), PrimitiveTopology::TriangleList);
    assert_eq!(mesh.count_vertices(), 3);

    let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_POSITION)
    else {
        panic!("position attribute expected");
    };

    assert_eq!(positions[0], [0.0, 0.0, 0.0]);
    assert_eq!(positions[1], [1.0, 0.0, 0.0]);
    assert_eq!(positions[2], [0.0, 1.0, 0.0]);

    let Some(VertexAttributeValues::Float32x3(normals)) =
        mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_NORMAL)
    else {
        panic!("normal attribute expected");
    };

    assert_eq!(normals[0], [0.0, 0.0, 1.0]);

    let Some(VertexAttributeValues::Float32x2(uv_a)) =
        mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_UV_0)
    else {
        panic!("primary uv attribute expected");
    };

    let Some(VertexAttributeValues::Float32x2(uv_b)) =
        mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_UV_1)
    else {
        panic!("secondary uv attribute expected");
    };

    assert_eq!(uv_a[1], [1.0, 0.0]);
    assert_eq!(uv_b[1], [0.0, 1.0]);
    assert_eq!(mesh.indices(), Some(&Indices::U32(vec![0, 2, 1])));
}

#[test]
fn model_section_mesh_reversed_legacy_triangle_faces_stored_normal() {
    let mut section = fixture::synthetic_scene().geometry.models[0].sections[0].clone();

    section.indices = vec![0, 2, 1];

    let mesh = model_section_mesh(&section);

    assert_eq!(mesh.indices(), Some(&Indices::U32(vec![0, 1, 2])));

    let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_POSITION)
    else {
        panic!("position attribute expected");
    };
    let Some(VertexAttributeValues::Float32x3(normals)) =
        mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_NORMAL)
    else {
        panic!("normal attribute expected");
    };
    let corner_a = Vec3::from_array(positions[0]);
    let corner_b = Vec3::from_array(positions[1]);
    let corner_c = Vec3::from_array(positions[2]);
    let face_normal = (corner_b - corner_a).cross(corner_c - corner_a);

    assert!(face_normal.dot(Vec3::from_array(normals[0])) > 0.0);
}

#[test]
fn model_section_group_mesh_offsets_and_reverses_merged_sections() {
    let scene = fixture::synthetic_scene();
    let first = &scene.geometry.models[0].sections[0];
    let second = &scene.geometry.models[0].sections[1];
    let mesh = model_section_group_mesh(&[first, second]);

    assert_eq!(mesh.count_vertices(), 6);
    assert_eq!(mesh.indices(), Some(&Indices::U32(vec![0, 2, 1, 3, 5, 4])));
}

#[test]
fn model_batch_mesh_reverses_world_space_batch_winding() {
    let vertex = ModelBatchVertex {
        position: RenderPosition {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        normal: igix_world::SceneNormal {
            x: 0.0,
            y: 1.0,
            z: 0.0,
        },
        rect: BatchAtlasRect {
            offset_u: 0.0,
            offset_v: 0.0,
            scale_u: 1.0,
        },
        uv: igix_world::TextureCoordinate { u: 0.0, v: 0.0 },
        uv_b: igix_world::TextureCoordinate { u: 0.0, v: 0.0 },
        colour: BatchColour {
            red: 1.0,
            green: 1.0,
            blue: 1.0,
            alpha: 1.0,
        },
    };
    let mesh = model_batch_mesh(&[vertex; 3], &[0, 1, 2]);

    assert_eq!(mesh.count_vertices(), 3);
    assert_eq!(mesh.indices(), Some(&Indices::U32(vec![0, 2, 1])));

    let Some(VertexAttributeValues::Float32x3(rect)) =
        mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_NORMAL)
    else {
        panic!("atlas rect normal slot expected");
    };
    let Some(VertexAttributeValues::Float32x4(normals)) =
        mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_TANGENT)
    else {
        panic!("surface normal tangent slot expected");
    };

    assert_eq!(rect[0], [0.0, 0.0, 1.0]);
    assert_eq!(normals[0], [0.0, 1.0, 0.0, 0.0]);
}

#[test]
fn terrain_passes_map_uvs_masks_and_lightmap_attributes() {
    let scene = fixture::synthetic_scene();
    let group = &scene.geometry.terrain.geometry.mesh_groups[0];
    let base = terrain_group_mesh(group, TerrainPass::Base);
    let lightmap = terrain_group_mesh(group, TerrainPass::Lightmap);

    assert_eq!(base.count_vertices(), 3);

    let Some(VertexAttributeValues::Float32x2(base_uv)) =
        base.attribute(bevy::mesh::Mesh::ATTRIBUTE_UV_0)
    else {
        panic!("base uv expected");
    };
    let Some(VertexAttributeValues::Float32x2(secondary_uv)) =
        base.attribute(bevy::mesh::Mesh::ATTRIBUTE_UV_1)
    else {
        panic!("secondary uv expected");
    };
    let Some(VertexAttributeValues::Float32x4(colours)) =
        base.attribute(bevy::mesh::Mesh::ATTRIBUTE_COLOR)
    else {
        panic!("terrain mask colour expected");
    };

    assert_eq!(base_uv[1], [0.25, 0.5]);
    assert_eq!(secondary_uv[1], [0.5, 2.0]);
    assert_eq!(colours[0], [1.0, 0.25, 0.0, 0.0]);

    let Some(VertexAttributeValues::Float32x2(lightmap_uv)) =
        lightmap.attribute(bevy::mesh::Mesh::ATTRIBUTE_UV_0)
    else {
        panic!("lightmap uv expected");
    };
    let Some(VertexAttributeValues::Float32x2(lightmap_params)) =
        lightmap.attribute(bevy::mesh::Mesh::ATTRIBUTE_UV_1)
    else {
        panic!("lightmap uv params expected");
    };
    let Some(VertexAttributeValues::Float32x4(lightmap_colour)) =
        lightmap.attribute(bevy::mesh::Mesh::ATTRIBUTE_COLOR)
    else {
        panic!("lightmap vertex colour expected");
    };

    assert_eq!(lightmap_uv[1], [0.125, 0.375]);
    assert_eq!(lightmap_params[1], [0.25, 0.0]);
    assert_eq!(lightmap_colour[0], [1.0, 0.25, 0.0, 0.0]);
}

#[test]
fn terrain_batch_mesh_offsets_indices_across_group_concatenation() {
    let scene = fixture::synthetic_scene();
    let group = &scene.geometry.terrain.geometry.mesh_groups[0];
    let mesh = crate::mesh::terrain_batch_mesh(&[group, group], TerrainPass::Base);

    assert_eq!(mesh.count_vertices(), 6);
    assert_eq!(mesh.indices(), Some(&Indices::U32(vec![0, 1, 2, 3, 4, 5])));
}

#[test]
fn sky_dome_mesh_is_closed_inward_facing_and_uses_gradient_colors() {
    let sky = fixture::synthetic_scene().presentation.sky;
    let mesh = sky_dome_mesh(&sky);
    let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_POSITION)
    else {
        panic!("sky positions expected");
    };
    let Some(VertexAttributeValues::Float32x4(colours)) =
        mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_COLOR)
    else {
        panic!("sky colours expected");
    };
    let Some(Indices::U32(indices)) = mesh.indices() else {
        panic!("sky u32 indices expected");
    };

    assert_eq!(positions.len(), 282);
    assert_eq!(indices.len(), 560 * 3);
    assert!(colours.iter().all(|colour| colour[3] == 1.0));
    assert!(positions.iter().all(|position| {
        let length_squared =
            position[0] * position[0] + position[1] * position[1] + position[2] * position[2];
        let radius = length_squared.sqrt();

        (radius - 100_000.0).abs() < 1.0
    }));
    assert_inward_triangles(positions, indices);
}

#[test]
fn sky_gradient_blends_latitude_stops_and_handles_missing_stops() {
    let mut sky = fixture::synthetic_scene().presentation.sky;
    let top = SceneColor::new(0.1, 0.2, 0.3);
    let middle = SceneColor::new(0.4, 0.5, 0.6);
    let bottom = SceneColor::new(0.7, 0.8, 0.9);

    sky.dome_environment.dome_stops = vec![top, top, middle, middle, bottom, bottom];

    let zenith = sky_gradient(
        &sky,
        SceneDirection {
            x: 0.0,
            y: 1.0,
            z: 0.0,
        },
    );
    let nadir = sky_gradient(
        &sky,
        SceneDirection {
            x: 0.0,
            y: -1.0,
            z: 0.0,
        },
    );

    assert!(approx(zenith.red, 0.1));
    assert!(approx(zenith.green, 0.2));
    assert!(approx(nadir.red, 0.7));
    assert!(approx(nadir.blue, 0.9));
    sky.dome_environment.dome_stops.truncate(5);
    assert_eq!(
        sky_gradient(
            &sky,
            SceneDirection {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            },
        ),
        SceneColor {
            red: 0.0,
            green: 0.0,
            blue: 0.0,
        }
    );
}

#[test]
fn cloud_quad_mesh_spans_clip_space() {
    let mesh = cloud_quad_mesh();
    let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_POSITION)
    else {
        panic!("cloud positions expected");
    };

    assert_eq!(positions.len(), 4);
    assert_eq!(positions[0], [-1.0, -1.0, 0.0]);
    assert_eq!(positions[3], [1.0, 1.0, 0.0]);
    assert_eq!(mesh.indices(), Some(&Indices::U32(vec![0, 1, 2, 2, 1, 3])));
}

/// Checks every sky dome triangle faces its dome centre.
fn assert_inward_triangles(positions: &[[f32; 3]], indices: &[u32]) {
    let (triangles, _remainder) = indices.as_chunks::<3>();

    for triangle in triangles {
        let corner_a = Vec3::from_array(positions[triangle[0] as usize]);
        let corner_b = Vec3::from_array(positions[triangle[1] as usize]);
        let corner_c = Vec3::from_array(positions[triangle[2] as usize]);
        let surface_normal = (corner_b - corner_a).cross(corner_c - corner_a);
        let triangle_center = (corner_a + corner_b + corner_c) / 3.0;

        assert!(surface_normal.dot(triangle_center) < 0.0);
    }
}
