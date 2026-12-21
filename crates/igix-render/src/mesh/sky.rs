//! Unlit vertex-coloured sky dome mesh and six-stop gradient evaluation.

use bevy::mesh::{Indices, Mesh};
use igix_core::RenderPosition;
use igix_world::{SceneColor, SceneDirection, SkyScene};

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
    let position_values: Vec<[f32; 3]> = positions
        .iter()
        .map(|position| [position.x, position.y, position.z])
        .collect();
    let colour_values: Vec<[f32; 4]> = colours
        .iter()
        .map(|colour| [colour.red, colour.green, colour.blue, 1.0])
        .collect();
    let mut mesh = empty_triangle_mesh();

    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, position_values);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colour_values);
    mesh.insert_indices(Indices::U32(indices));

    mesh
}

/// Appends one pole vertex and its gradient colour.
fn push_sky_pole(
    positions: &mut Vec<RenderPosition>,
    colours: &mut Vec<SceneColor>,
    sky: &SkyScene,
    pole: f32,
) {
    push_gradient_vertex(
        positions,
        colours,
        sky,
        SceneDirection {
            x: 0.0,
            y: pole,
            z: 0.0,
        },
    );
}

/// Appends one latitude ring of longitudes with their gradient colours.
fn push_sky_ring(
    positions: &mut Vec<RenderPosition>,
    colours: &mut Vec<SceneColor>,
    sky: &SkyScene,
    ring: u32,
) {
    let latitude = std::f32::consts::FRAC_PI_2
        - std::f32::consts::PI * (ring as f32) / (SKY_LATITUDE_SEGMENTS as f32);
    let (sin_lat, cos_lat) = latitude.sin_cos();

    for column in 0..SKY_LONGITUDE_SEGMENTS {
        let longitude = std::f32::consts::TAU * (column as f32) / (SKY_LONGITUDE_SEGMENTS as f32);
        let (sin_lon, cos_lon) = longitude.sin_cos();
        let direction = SceneDirection {
            x: cos_lon * cos_lat,
            y: sin_lat,
            z: -sin_lon * cos_lat,
        };

        push_gradient_vertex(positions, colours, sky, direction);
    }
}

/// Appends one scaled dome direction vertex and its gradient colour.
fn push_gradient_vertex(
    positions: &mut Vec<RenderPosition>,
    colours: &mut Vec<SceneColor>,
    sky: &SkyScene,
    direction: SceneDirection,
) {
    positions.push(RenderPosition {
        x: direction.x * SKY_DOME_RADIUS,
        y: direction.y * SKY_DOME_RADIUS,
        z: direction.z * SKY_DOME_RADIUS,
    });
    colours.push(sky_gradient(sky, direction));
}

/// Builds inward-facing cap and band triangle indices over the dome vertices.
fn build_sky_indices(positions: &[RenderPosition]) -> Vec<u32> {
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
    positions: &[RenderPosition],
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
    let centroid = RenderPosition {
        x: (point_a.x + point_b.x + point_c.x) / 3.0,
        y: (point_a.y + point_b.y + point_c.y) / 3.0,
        z: (point_a.z + point_b.z + point_c.z) / 3.0,
    };
    let facing = normal.x * centroid.x + normal.y * centroid.y + normal.z * centroid.z;

    if facing > 0.0 {
        indices.extend_from_slice(&[first, third, second]);
    } else {
        indices.extend_from_slice(&[first, second, third]);
    }
}

/// Subtracts two render-local positions to produce an edge direction.
fn subtract(right: RenderPosition, left: RenderPosition) -> SceneDirection {
    SceneDirection {
        x: right.x - left.x,
        y: right.y - left.y,
        z: right.z - left.z,
    }
}

/// Computes the cross product of two direction vectors.
fn cross(first: SceneDirection, second: SceneDirection) -> SceneDirection {
    SceneDirection {
        x: first.y * second.z - first.z * second.y,
        y: first.z * second.x - first.x * second.z,
        z: first.x * second.y - first.y * second.x,
    }
}

/// Starting stop index and blend ratio for one latitude band.
struct GradientSpan {
    /// Index into `SkyScene::dome_stops` of the band's first low stop.
    base: usize,

    /// Blend weight applied between the band's low and high stop pairs.
    ratio: f32,
}

/// Evaluates the six-stop latitude/longitude dome gradient for one direction.
pub(crate) fn sky_gradient(sky: &SkyScene, direction: SceneDirection) -> SceneColor {
    if sky.dome_environment.dome_stops.len() < REQUIRED_STOP_COUNT {
        return SceneColor {
            red: 0.0,
            green: 0.0,
            blue: 0.0,
        };
    }

    let latitude = direction.y.clamp(-1.0, 1.0).asin();
    let phase = measured_phase(direction.x, -direction.z);
    let blend = (phase - 1.0).abs().min(1.0);
    let span = gradient_span(sky.dome_environment.dome_angle_radians, latitude);
    let low = mix_colour(
        sky.dome_environment.dome_stops[span.base],
        sky.dome_environment.dome_stops[span.base + 1],
        blend,
    );
    let high = mix_colour(
        sky.dome_environment.dome_stops[span.base + 2],
        sky.dome_environment.dome_stops[span.base + 3],
        blend,
    );
    let mixed = mix_colour(low, high, 1.0 - span.ratio);

    SceneColor::new(
        mixed.red.clamp(0.0, 1.0),
        mixed.green.clamp(0.0, 1.0),
        mixed.blue.clamp(0.0, 1.0),
    )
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
fn gradient_span(angle: f32, latitude: f32) -> GradientSpan {
    if latitude >= angle {
        let denominator = (std::f32::consts::FRAC_PI_2 - angle).max(1.0e-5);
        let ratio = ((latitude - angle) / denominator).clamp(0.0, 1.0);

        return GradientSpan { base: 0, ratio };
    }

    let half_angle = (angle * 0.5).max(1.0e-5);
    let ratio = if latitude < half_angle {
        0.0
    } else {
        (latitude / half_angle - 1.0).clamp(0.0, 1.0)
    };

    GradientSpan { base: 2, ratio }
}

/// Linearly interpolates two scene colours.
fn mix_colour(first: SceneColor, second: SceneColor, factor: f32) -> SceneColor {
    SceneColor::new(
        first.red + (second.red - first.red) * factor,
        first.green + (second.green - first.green) * factor,
        first.blue + (second.blue - first.blue) * factor,
    )
}
