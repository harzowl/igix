//! Camera-ordered alpha-blended model sprite batches.

use bevy::mesh::{Indices, Mesh, VertexAttributeValues};
use bevy::prelude::{Assets, Entity, Handle, Query, Res, ResMut, Resource, Transform, Vec3};
use igix_core::RenderPosition;

use crate::systems::CameraTracking;

/// One counter-clockwise GPU triangle in a sprite batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SpriteTriangle {
    /// First vertex index.
    pub(crate) first: u32,

    /// Second vertex index.
    pub(crate) second: u32,

    /// Third vertex index.
    pub(crate) third: u32,
}

/// CPU geometry retained for one static or dynamic sprite batch mesh.
struct SpriteBatch {
    /// Mesh asset whose index buffer is reordered as the view changes.
    mesh: Handle<Mesh>,

    /// Entity whose transform places the batch in render-local space.
    entity: Entity,

    /// Whether the entity transform may change each frame.
    dynamic: bool,

    /// Triangle centroids in batch-local space.
    centroids: Vec<Vec3>,

    /// Counter-clockwise GPU triangles.
    triangles: Vec<SpriteTriangle>,

    /// Last uploaded flattened triangle order.
    indices: Vec<u32>,
}

/// Camera position and sort forward used to order static sprite batches.
#[derive(Debug, Clone, Copy, PartialEq)]
struct SpriteSortView {
    /// Camera position in render-local metres when the batches were sorted.
    camera: Vec3,

    /// Camera forward vector projected for sprite depth ordering.
    forward: Vec3,
}

/// Runtime state for alpha-blended sprite batches sorted back to front.
#[derive(Resource, Default)]
pub(crate) struct SpriteRuntime {
    /// Retained sprite batches with mutable triangle ordering.
    batches: Vec<SpriteBatch>,

    /// Last camera position and forward vector used to sort static batches.
    last_view: Option<SpriteSortView>,

    /// Whether any batch moves independently of the camera.
    dynamic: bool,
}

/// Initial CPU geometry for one sprite batch.
pub(crate) struct SpriteBatchInit {
    /// Mesh asset whose index buffer will be reordered.
    pub(crate) mesh: Handle<Mesh>,

    /// Entity whose transform places the mesh.
    pub(crate) entity: Entity,

    /// Whether the entity transform may change each frame.
    pub(crate) dynamic: bool,

    /// World-space or local-space vertex positions.
    pub(crate) positions: Vec<RenderPosition>,

    /// Counter-clockwise GPU triangles.
    pub(crate) triangles: Vec<SpriteTriangle>,
}

impl SpriteBatchInit {
    /// Extracts initial sorting data from one built sprite batch mesh.
    pub(crate) fn from_mesh(
        mesh: Handle<Mesh>,
        entity: Entity,
        dynamic: bool,
        asset: &Mesh,
    ) -> Option<Self> {
        let Some(VertexAttributeValues::Float32x3(positions)) =
            asset.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            return None;
        };
        let Some(Indices::U32(indices)) = asset.indices() else {
            return None;
        };
        let positions = positions
            .iter()
            .map(|position| RenderPosition {
                x: position[0],
                y: position[1],
                z: position[2],
            })
            .collect();
        let triangles = indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|chunk| SpriteTriangle {
                first: chunk[0],
                second: chunk[1],
                third: chunk[2],
            })
            .collect();

        Some(Self {
            mesh,
            entity,
            dynamic,
            positions,
            triangles,
        })
    }
}

impl SpriteRuntime {
    /// Creates runtime state from spawned sprite batch geometry.
    pub(crate) fn new(initial: Vec<SpriteBatchInit>) -> Self {
        let dynamic = initial.iter().any(|batch| batch.dynamic);
        let batches = initial
            .into_iter()
            .map(|batch| {
                let centroids = batch
                    .triangles
                    .iter()
                    .map(|triangle| triangle_centroid(&batch.positions, *triangle))
                    .collect();
                let indices = flatten_triangles(&batch.triangles);

                SpriteBatch {
                    mesh: batch.mesh,
                    entity: batch.entity,
                    dynamic: batch.dynamic,
                    centroids,
                    triangles: batch.triangles,
                    indices,
                }
            })
            .collect();

        Self {
            batches,
            last_view: None,
            dynamic,
        }
    }
}

/// Reorders sprite triangles back to front when camera yaw or moving sprites change.
pub(crate) fn update_sprite_runtime(
    tracking: Res<CameraTracking>,
    runtime: Option<ResMut<SpriteRuntime>>,
    transforms: Query<&Transform>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(mut runtime) = runtime else {
        return;
    };
    let _span = tracing::trace_span!("sprite_runtime_update").entered();

    let camera = tracking.snapshot.position;
    let forward = sprite_sort_forward(tracking.snapshot.forward);
    let view = SpriteSortView { camera, forward };
    let view_changed = runtime.last_view != Some(view);

    if !runtime.dynamic && !view_changed {
        return;
    }

    if view_changed {
        runtime.last_view = Some(view);
    }

    reorder_sprite_batches(
        &mut runtime.batches,
        &transforms,
        &mut meshes,
        camera,
        forward,
        view_changed,
    );
}

/// Reorders every eligible sprite batch from the current camera view.
fn reorder_sprite_batches(
    batches: &mut [SpriteBatch],
    transforms: &Query<&Transform>,
    meshes: &mut Assets<Mesh>,
    camera: Vec3,
    forward: Vec3,
    view_changed: bool,
) {
    for batch in batches {
        if !batch.dynamic && !view_changed {
            continue;
        }

        let (rotation, translation) = transforms
            .get(batch.entity)
            .map_or((bevy::math::Quat::IDENTITY, Vec3::ZERO), |transform| {
                (transform.rotation, transform.translation)
            });
        let local_forward = rotation.inverse() * forward;
        let local_camera = rotation.inverse() * (camera - translation);
        let indices = sorted_triangle_indices(
            &batch.centroids,
            &batch.triangles,
            local_camera,
            local_forward,
        );

        if indices == batch.indices {
            continue;
        }

        let Some(mut mesh) = meshes.get_mut(&batch.mesh) else {
            continue;
        };

        mesh.insert_indices(Indices::U32(indices.clone()));
        batch.indices = indices;
    }
}

/// Flattens triangle triples into a triangle-list index buffer.
fn flatten_triangles(triangles: &[SpriteTriangle]) -> Vec<u32> {
    let mut indices = Vec::with_capacity(triangles.len() * 3);

    for triangle in triangles {
        indices.extend_from_slice(&[triangle.first, triangle.second, triangle.third]);
    }

    indices
}

/// Projects the camera forward vector onto the horizontal plane for sprite sorting.
///
/// Alpha-blended sprite cards are vertical model planes, so relative depth across
/// their shared vertical intersections depends on camera yaw rather than pitch.
/// Sorting by a pitched view vector lets upper and lower triangles of different
/// radial cards swap order as the viewer tilts, changing the blended result;
/// dropping pitch keeps the card order stable while per-pixel depth writes still
/// resolve intersections. The unprojected vector is retained for a camera looking
/// straight up or down, where no horizontal heading remains.
fn sprite_sort_forward(forward: Vec3) -> Vec3 {
    let horizontal = crate::vectors::vec3_horizontal(forward.x, forward.z);

    if horizontal.length_squared() > 1.0e-8 {
        horizontal.normalize()
    } else {
        forward
    }
}

/// Computes one triangle centroid from vertex positions.
fn triangle_centroid(positions: &[RenderPosition], triangle: SpriteTriangle) -> Vec3 {
    let point = |index: u32| {
        positions
            .get(index as usize)
            .map_or(Vec3::ZERO, |position| {
                Vec3::new(position.x, position.y, position.z)
            })
    };

    (point(triangle.first) + point(triangle.second) + point(triangle.third)) / 3.0
}

/// Sorts triangle triples farthest to nearest along one view basis.
pub(crate) fn sorted_triangle_indices(
    centroids: &[Vec3],
    triangles: &[SpriteTriangle],
    camera: Vec3,
    forward: Vec3,
) -> Vec<u32> {
    let mut order: Vec<(f32, usize)> = centroids
        .iter()
        .enumerate()
        .map(|(index, centroid)| ((*centroid - camera).dot(forward), index))
        .collect();

    order.sort_by(|left, right| {
        right
            .0
            .total_cmp(&left.0)
            .then_with(|| left.1.cmp(&right.1))
    });

    let mut indices = Vec::with_capacity(triangles.len() * 3);

    for (_, index) in order {
        let triangle = triangles[index];
        indices.extend_from_slice(&[triangle.first, triangle.second, triangle.third]);
    }

    indices
}
