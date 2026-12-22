//! Vertical support probing for skinned character placements.

use std::collections::HashSet;

use igix_core::{EnginePosition, RenderPosition};

use crate::geometry::{AxisAlignedBounds, rebase_engine};
use crate::model::{ModelMesh, ModelPlacement};
use crate::terrain::{TerrainMeshGroup, TerrainScene};

/// Probe distance above the authored character position, in metres.
const PROBE_ABOVE: f32 = 0.5;

/// Probe distance below the authored character position, in metres.
const PROBE_BELOW: f32 = 4.0;

/// Probe distance above an authored spawn point, in metres.
const SPAWN_PROBE_ABOVE: f32 = 0.5;

/// Probe distance below an authored spawn point, in metres.
const SPAWN_PROBE_BELOW: f32 = 4.0;

/// Horizontal determinant below which a triangle is treated as vertical.
const MIN_TRIANGLE_DETERMINANT: f32 = 1.0e-9;

/// Barycentric edge tolerance for floor triangle inclusion.
const EDGE_TOLERANCE: f32 = 1.0e-4;

/// Immutable geometry view used while probing supports for characters.
struct FloorProbe<'a> {
    /// Static placements whose transformed triangles can support a body.
    placements: &'a [ModelPlacement],

    /// Shared model meshes referenced by placements.
    models: &'a [ModelMesh],

    /// Terrain draw groups used as a fallback support surface.
    terrain: &'a TerrainScene,
}

/// Grounds every skinned character's lowest local point on the highest support in range.
pub(crate) fn ground_character_placements(
    placements: &mut [ModelPlacement],
    models: &[ModelMesh],
    terrain: &TerrainScene,
    origin_engine: EnginePosition,
    carried_tasks: &HashSet<usize>,
) {
    let updates = {
        let probe = FloorProbe {
            placements,
            models,
            terrain,
        };

        placements
            .iter()
            .enumerate()
            .filter(|(_, placement)| placement.kind.anchors_at_feet())
            .filter_map(|(index, placement)| {
                if carried_tasks.contains(&placement.raw_task_index) {
                    return Some((index, None));
                }

                grounded_feet(&probe, placement, origin_engine).map(|feet| (index, Some(feet)))
            })
            .collect::<Vec<_>>()
    };

    for (index, feet_y) in updates {
        let placement = &mut placements[index];
        let mesh = &models[placement.mesh_index];

        match feet_y {
            Some(feet_y) => apply_grounded_feet(placement, mesh, feet_y),
            None => apply_authored_position(placement, mesh, origin_engine),
        }
    }
}

/// Returns the highest support surface under one spawn point within its probe span.
pub(crate) fn spawn_support_height(
    placements: &[ModelPlacement],
    models: &[ModelMesh],
    terrain: &TerrainScene,
    x: f32,
    z: f32,
) -> Option<f32> {
    let probe = FloorProbe {
        placements,
        models,
        terrain,
    };

    probe.highest_surface(None, x, z, SPAWN_PROBE_ABOVE, -SPAWN_PROBE_BELOW)
}

/// Computes the support height for one character, falling back to its declared height.
fn grounded_feet(
    probe: &FloorProbe<'_>,
    placement: &ModelPlacement,
    origin_engine: EnginePosition,
) -> Option<f32> {
    let mesh = probe.models.get(placement.mesh_index)?;

    mesh.bounds?;

    let declared = rebase_engine(placement.source_position.to_engine(), origin_engine);
    let top = declared.y + PROBE_ABOVE;
    let bottom = declared.y - PROBE_BELOW;
    let support = probe.highest_surface(
        Some(placement.raw_task_index),
        declared.x,
        declared.z,
        top,
        bottom,
    );

    Some(support.unwrap_or(declared.y))
}

/// Moves one character placement so its lowest local point rests on `feet_y`.
fn apply_grounded_feet(placement: &mut ModelPlacement, mesh: &ModelMesh, feet_y: f32) {
    let Some(bounds) = mesh.bounds else {
        return;
    };

    placement.transform.translation.y = feet_y - bounds.min.y;

    let local_bounds = mesh.local_bounds();

    placement.render_bounds = placement.transform.transform_bounds(&local_bounds);
}

/// Restores one carried character placement to its authored task position.
fn apply_authored_position(
    placement: &mut ModelPlacement,
    mesh: &ModelMesh,
    origin_engine: EnginePosition,
) {
    placement.transform.translation =
        rebase_engine(placement.source_position.to_engine(), origin_engine);

    let local_bounds = mesh.local_bounds();

    placement.render_bounds = placement.transform.transform_bounds(&local_bounds);
}

impl FloorProbe<'_> {
    /// Returns the highest support surface under `(x, z)` inside the probe span.
    fn highest_surface(
        &self,
        skip_task: Option<usize>,
        x: f32,
        z: f32,
        top: f32,
        bottom: f32,
    ) -> Option<f32> {
        let mut best = self.highest_model_surface(skip_task, x, z, top, bottom);

        update_best(
            &mut best,
            highest_terrain_surface(self.terrain, x, z, top, bottom),
        );

        best
    }

    /// Returns the highest transformed model triangle under `(x, z)` inside range.
    fn highest_model_surface(
        &self,
        skip_task: Option<usize>,
        x: f32,
        z: f32,
        top: f32,
        bottom: f32,
    ) -> Option<f32> {
        let mut best = None;

        for placement in self.placements {
            if placement.kind.anchors_at_feet()
                || placement.kind == crate::model::PlacementKind::EnemyWeapon
                || skip_task == Some(placement.raw_task_index)
                || !bounds_overlap(&placement.render_bounds, x, z, top, bottom)
            {
                continue;
            }

            let Some(mesh) = self.models.get(placement.mesh_index) else {
                continue;
            };

            update_best(
                &mut best,
                highest_mesh_surface(placement, mesh, x, z, top, bottom),
            );
        }

        best
    }
}

/// Returns the highest triangle hit across one placement's mesh sections.
fn highest_mesh_surface(
    placement: &ModelPlacement,
    mesh: &ModelMesh,
    x: f32,
    z: f32,
    top: f32,
    bottom: f32,
) -> Option<f32> {
    mesh.sections
        .iter()
        .filter_map(|section| highest_section_surface(placement, section, x, z, top, bottom))
        .reduce(f32::max)
}

/// Returns the highest transformed triangle hit in one model section.
fn highest_section_surface(
    placement: &ModelPlacement,
    section: &crate::model::ModelMeshSection,
    x: f32,
    z: f32,
    top: f32,
    bottom: f32,
) -> Option<f32> {
    let mut best = None;

    for triangle in section.indices.as_chunks::<3>().0 {
        let a = transform_vertex(placement, &section.vertices[triangle[0] as usize]);
        let b = transform_vertex(placement, &section.vertices[triangle[1] as usize]);
        let c = transform_vertex(placement, &section.vertices[triangle[2] as usize]);

        update_best(&mut best, triangle_surface_y(x, z, top, bottom, a, b, c));
    }

    best
}

/// Transforms one section vertex into render-local position.
fn transform_vertex(
    placement: &ModelPlacement,
    vertex: &crate::model::ModelVertex,
) -> RenderPosition {
    placement.transform.transform_point(vertex.position)
}

/// Returns the highest terrain triangle under `(x, z)` inside range.
fn highest_terrain_surface(
    terrain: &TerrainScene,
    x: f32,
    z: f32,
    top: f32,
    bottom: f32,
) -> Option<f32> {
    let mut best = None;

    for group in &terrain.geometry.mesh_groups {
        if !bounds_overlap(&group.bounds, x, z, top, bottom) {
            continue;
        }

        update_best(
            &mut best,
            highest_terrain_group_surface(group, x, z, top, bottom),
        );
    }

    best
}

/// Returns the highest triangle hit in one terrain draw group.
fn highest_terrain_group_surface(
    group: &TerrainMeshGroup,
    x: f32,
    z: f32,
    top: f32,
    bottom: f32,
) -> Option<f32> {
    let mut best = None;

    for triangle in group.indices.as_chunks::<3>().0 {
        let a = group.vertices[triangle[0] as usize].position;
        let b = group.vertices[triangle[1] as usize].position;
        let c = group.vertices[triangle[2] as usize].position;

        update_best(&mut best, triangle_surface_y(x, z, top, bottom, a, b, c));
    }

    best
}

/// Keeps the higher of the current best support and one candidate height.
fn update_best(best: &mut Option<f32>, candidate: Option<f32>) {
    if let Some(y) = candidate {
        *best = Some(best.map_or(y, |current| current.max(y)));
    }
}

/// Computes the vertical intersection with one triangle projected onto X/Z.
fn triangle_surface_y(
    x: f32,
    z: f32,
    top: f32,
    bottom: f32,
    a: RenderPosition,
    b: RenderPosition,
    c: RenderPosition,
) -> Option<f32> {
    let edge0_x = b.x - a.x;
    let edge0_z = b.z - a.z;
    let edge1_x = c.x - a.x;
    let edge1_z = c.z - a.z;
    let determinant = edge0_x * edge1_z - edge1_x * edge0_z;

    if determinant.abs() <= MIN_TRIANGLE_DETERMINANT {
        return None;
    }

    let relative_x = x - a.x;
    let relative_z = z - a.z;
    let u = (relative_x * edge1_z - relative_z * edge1_x) / determinant;
    let v = (edge0_x * relative_z - edge0_z * relative_x) / determinant;

    if u < -EDGE_TOLERANCE || v < -EDGE_TOLERANCE || u + v > 1.0 + EDGE_TOLERANCE {
        return None;
    }

    let y = a.y + u * (b.y - a.y) + v * (c.y - a.y);

    (bottom..=top).contains(&y).then_some(y)
}

/// Reports whether an axis-aligned bound covers the probe column and height span.
fn bounds_overlap(bounds: &AxisAlignedBounds, x: f32, z: f32, top: f32, bottom: f32) -> bool {
    x >= bounds.min.x
        && x <= bounds.max.x
        && z >= bounds.min.z
        && z <= bounds.max.z
        && bounds.max.y >= bottom
        && bounds.min.y <= top
}

#[cfg(test)]
mod tests;
