//! Unlit vertex-coloured sky dome mesh and six-stop gradient evaluation.

use bevy::mesh::{Indices, Mesh};
use igix_world::{SceneColor, SkyScene};

use super::empty_triangle_mesh;

/// Dome radius in render-local metres, enclosing the static map extent.
const SKY_DOME_RADIUS: f32 = 100_000.0;

/// Longitude divisions around the dome.
const SKY_LONGITUDE_SEGMENTS: u32 = 20;

/// Latitude bands between the poles of the dome.
const SKY_LATITUDE_SEGMENTS: u32 = 15;

/// Number of gradient stops expected from `SkyScene::dome_stops`.
const REQUIRED_STOP_COUNT: usize = 6;

/// Builds the unlit vertex-coloured sky dome from the six gradient stops.
#[must_use]
pub(crate) fn sky_dome_mesh(sky: &SkyScene) -> Mesh {
    let mut positions = Vec::new();
    let mut colours = Vec::new();

    push_sky_pole(&mut positions, &mut colours, sky, 1.0);

    for ring in 1..SKY_LATITUDE_SEGMENTS {
        push_sky_ring(&mut positions, &mut colours, sky, ring);
    }

    push_sky_pole(&mut positions, &mut colours, sky, -1.0);

    let indices = build_sky_indices(&positions);
    let mut mesh = empty_triangle_mesh();

    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colours);
    mesh.insert_indices(Indices::U32(indices));

    mesh
}

/// Appends one pole vertex and its gradient colour.
fn push_sky_pole(
    positions: &mut Vec<[f32; 3]>,
    colours: &mut Vec<[f32; 4]>,
    sky: &SkyScene,
    pole: f32,
) {
    push_gradient_vertex(positions, colours, sky, [0.0, pole, 0.0]);
}

/// Appends one latitude ring of longitudes with their gradient colours.
fn push_sky_ring(
    positions: &mut Vec<[f32; 3]>,
    colours: &mut Vec<[f32; 4]>,
    sky: &SkyScene,
    ring: u32,
) {
    let latitude = std::f32::consts::FRAC_PI_2
        - std::f32::consts::PI * (ring as f32) / (SKY_LATITUDE_SEGMENTS as f32);
    let (sin_lat, cos_lat) = latitude.sin_cos();

    for column in 0..SKY_LONGITUDE_SEGMENTS {
        let longitude = std::f32::consts::TAU * (column as f32) / (SKY_LONGITUDE_SEGMENTS as f32);
        let (sin_lon, cos_lon) = longitude.sin_cos();
        let direction = [cos_lon * cos_lat, sin_lat, -sin_lon * cos_lat];

        push_gradient_vertex(positions, colours, sky, direction);
    }
}

/// Appends one scaled dome direction vertex and its gradient colour.
fn push_gradient_vertex(
    positions: &mut Vec<[f32; 3]>,
    colours: &mut Vec<[f32; 4]>,
    sky: &SkyScene,
    direction: [f32; 3],
) {
    positions.push([
        direction[0] * SKY_DOME_RADIUS,
        direction[1] * SKY_DOME_RADIUS,
        direction[2] * SKY_DOME_RADIUS,
    ]);
    colours.push(sky_gradient(sky, direction));
}

/// Builds inward-facing cap and band triangle indices over the dome vertices.
fn build_sky_indices(positions: &[[f32; 3]]) -> Vec<u32> {
    let mut indices = Vec::new();
    let ring_count = SKY_LATITUDE_SEGMENTS - 1;
    let bottom_pole = positions.len() - 1;

    for column in 0..SKY_LONGITUDE_SEGMENTS {
        let next = (column + 1) % SKY_LONGITUDE_SEGMENTS;

        push_inward_triangle(&mut indices, positions, 0, 1 + column, 1 + next);
    }

    for ring in 0..ring_count - 1 {
        let top = 1 + ring * SKY_LONGITUDE_SEGMENTS;
        let bottom = top + SKY_LONGITUDE_SEGMENTS;

        for column in 0..SKY_LONGITUDE_SEGMENTS {
            let next = (column + 1) % SKY_LONGITUDE_SEGMENTS;
            let top_left = top + column;
            let top_right = top + next;
            let bottom_left = bottom + column;
            let bottom_right = bottom + next;

            push_inward_triangle(&mut indices, positions, top_left, bottom_left, top_right);
            push_inward_triangle(
                &mut indices,
                positions,
                top_right,
                bottom_left,
                bottom_right,
            );
        }
    }

    let last_ring = 1 + (ring_count - 1) * SKY_LONGITUDE_SEGMENTS;

    for column in 0..SKY_LONGITUDE_SEGMENTS {
        let next = (column + 1) % SKY_LONGITUDE_SEGMENTS;

        push_inward_triangle(
            &mut indices,
            positions,
            bottom_pole as u32,
            last_ring + column,
            last_ring + next,
        );
    }

    indices
}

/// Emits one triangle wound so its face normal points toward the dome centre.
fn push_inward_triangle(
    indices: &mut Vec<u32>,
    positions: &[[f32; 3]],
    first: u32,
    second: u32,
    third: u32,
) {
    let point_a = positions[first as usize];
    let point_b = positions[second as usize];
    let point_c = positions[third as usize];
    let edge_ab = subtract(point_b, point_a);
    let edge_ac = subtract(point_c, point_a);
    let normal = cross(edge_ab, edge_ac);
    let centroid = [
        (point_a[0] + point_b[0] + point_c[0]) / 3.0,
        (point_a[1] + point_b[1] + point_c[1]) / 3.0,
        (point_a[2] + point_b[2] + point_c[2]) / 3.0,
    ];
    let facing = normal[0] * centroid[0] + normal[1] * centroid[1] + normal[2] * centroid[2];

    if facing > 0.0 {
        indices.extend_from_slice(&[first, third, second]);
    } else {
        indices.extend_from_slice(&[first, second, third]);
    }
}

/// Subtracts two three-component positions.
fn subtract(right: [f32; 3], left: [f32; 3]) -> [f32; 3] {
    [right[0] - left[0], right[1] - left[1], right[2] - left[2]]
}

/// Computes the cross product of two three-component vectors.
fn cross(first: [f32; 3], second: [f32; 3]) -> [f32; 3] {
    [
        first[1] * second[2] - first[2] * second[1],
        first[2] * second[0] - first[0] * second[2],
        first[0] * second[1] - first[1] * second[0],
    ]
}

/// Evaluates the six-stop latitude/longitude dome gradient for one direction.
pub(crate) fn sky_gradient(sky: &SkyScene, direction: [f32; 3]) -> [f32; 4] {
    if sky.dome_stops.len() < REQUIRED_STOP_COUNT {
        return [0.0, 0.0, 0.0, 1.0];
    }

    let latitude = direction[1].clamp(-1.0, 1.0).asin();
    let phase = measured_phase(direction[0], -direction[2]);
    let blend = (phase - 1.0).abs().min(1.0);
    let (base, ratio) = gradient_span(sky.dome_angle_radians, latitude);
    let low = mix_colour(sky.dome_stops[base], sky.dome_stops[base + 1], blend);
    let high = mix_colour(sky.dome_stops[base + 2], sky.dome_stops[base + 3], blend);
    let mixed = mix_colour(low, high, 1.0 - ratio);

    [
        mixed.red.clamp(0.0, 1.0),
        mixed.green.clamp(0.0, 1.0),
        mixed.blue.clamp(0.0, 1.0),
        1.0,
    ]
}

/// Returns longitude phase in `0..2` from raw dome-plane direction components.
fn measured_phase(raw_x: f32, raw_y: f32) -> f32 {
    let mut phase = raw_y.atan2(raw_x) / std::f32::consts::PI;

    if phase < 0.0 {
        phase += 2.0;
    }

    phase
}

/// Selects the gradient stop pair and blend ratio for one latitude.
fn gradient_span(angle: f32, latitude: f32) -> (usize, f32) {
    if latitude >= angle {
        let denominator = (std::f32::consts::FRAC_PI_2 - angle).max(1.0e-5);
        let ratio = ((latitude - angle) / denominator).clamp(0.0, 1.0);

        return (0, ratio);
    }

    let half_angle = (angle * 0.5).max(1.0e-5);
    let ratio = if latitude < half_angle {
        0.0
    } else {
        (latitude / half_angle - 1.0).clamp(0.0, 1.0)
    };

    (2, ratio)
}

/// Linearly interpolates two scene colours.
fn mix_colour(first: SceneColor, second: SceneColor, factor: f32) -> SceneColor {
    SceneColor::new(
        first.red + (second.red - first.red) * factor,
        first.green + (second.green - first.green) * factor,
        first.blue + (second.blue - first.blue) * factor,
    )
}
