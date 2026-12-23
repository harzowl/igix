//! Terrain probing and depth-slab tests for viewport weather.

use bevy::math::Vec3;
use bevy::prelude::Transform;
use igix_gameplay::player::{CollisionBox, CollisionWorld, WorldVector};

use super::effects::{quad_centre, sample_camera, sample_weather, unique_weather_cells};
use crate::tests::approx;
use crate::weather_effects::{
    WeatherBatch, WeatherCellPlacement, WeatherProbeBand, collision_terrain_height,
    weather_cell_pitch,
};

#[test]
fn weather_terrain_probe_honours_traceline_band_and_collision() {
    let collision = CollisionWorld::from_boxes(&[CollisionBox {
        min: WorldVector::new(-10.0, -1.0, -10.0),
        max: WorldVector::new(10.0, 0.0, 10.0),
    }]);
    let band = WeatherProbeBand {
        above_camera: 50.0,
        below_camera: 20.0,
    };
    let height = collision_terrain_height(&collision, 0.0, 0.0, band, 10.0)
        .expect("terrain hit inside authored band");

    assert!(approx(height, 0.0));

    let narrow = WeatherProbeBand {
        above_camera: 1.0,
        below_camera: 1.0,
    };

    assert!(collision_terrain_height(&collision, 0.0, 0.0, narrow, 10.0).is_none());
}

#[test]
fn weather_terrain_depth_slabs_follow_camera_band() {
    let camera = sample_camera();
    let state = sample_weather(true);
    let batch = WeatherBatch::with_terrain(&state, &camera, 6.0, |_x, _z, band| {
        assert!(approx(band.above_camera, 50.0));
        assert!(approx(band.below_camera, 20.0));

        Some(0.0)
    })
    .expect("terrain weather batch");
    let visible_cells = unique_weather_cells(&batch.cells);

    assert!(visible_cells > 0 && visible_cells < 12 * 12);
    assert_eq!(batch.cells.len(), visible_cells * 2);
    assert_eq!(batch.slab_counts.high, visible_cells);
    assert_eq!(batch.slab_counts.middle, visible_cells);
    assert_eq!(batch.slab_counts.low, 0);
    assert_eq!(batch.positions.len(), 80 * 2);

    let pitch = weather_cell_pitch();

    assert!(pitch > 2.65 && pitch < 2.67);

    for cell in &batch.cells {
        let expected_y = match cell.slab {
            0 => 6.0,
            1 => 0.0,
            _ => panic!("flat terrain at zero must not draw below-ground slab"),
        };

        assert!(approx(cell.translation.y, expected_y));
        assert!(cell.particle_count > 0 && cell.particle_count <= 80);
        assert!(cell.translation.z <= camera.snapshot.position.z + weather_cell_pitch());
    }

    assert_contiguous_grid_columns(&batch.cells);

    for particle in 0..batch.positions.len() / 2 {
        let centre = quad_centre(&batch, particle);

        assert!(centre.y >= 0.0 && centre.y <= 6.5);
    }
}

#[test]
fn weather_terrain_probe_clips_slabs_under_roof_geometry() {
    let collision = CollisionWorld::from_boxes(&[
        CollisionBox {
            min: WorldVector::new(-100.0, -1.0, -100.0),
            max: WorldVector::new(100.0, 0.0, 100.0),
        },
        CollisionBox {
            min: WorldVector::new(-100.0, 3.0, -100.0),
            max: WorldVector::new(-4.0, 4.0, 100.0),
        },
    ]);
    let camera = sample_camera();
    let state = sample_weather(true);
    let pitch = weather_cell_pitch();
    let probe = |x: f32, z: f32, band: WeatherProbeBand| {
        collision_terrain_height(&collision, x, z, band, camera.snapshot.position.y)
    };
    let batch =
        WeatherBatch::with_terrain(&state, &camera, 6.0, probe).expect("roofed weather batch");
    let (open_counts, roofed_counts) = roofed_and_open_counts(&batch, pitch);

    assert!(!roofed_counts.is_empty());
    assert!(!open_counts.is_empty());
    assert!(roofed_counts.iter().all(|count| *count > 0 && *count <= 80));
    assert!(open_counts.iter().all(|count| *count > 0 && *count <= 80));
    assert!(roofed_counts.iter().min() < open_counts.iter().max());
    assert_roofed_slab_counts(&batch);
}

/// Collects middle-slab particle counts on roofed and open sides of the box edge.
fn roofed_and_open_counts(batch: &WeatherBatch, pitch: f32) -> (Vec<usize>, Vec<usize>) {
    let mut open_counts = Vec::new();
    let mut roofed_counts = Vec::new();

    for cell in &batch.cells {
        if cell.slab != 1 {
            continue;
        }

        if cell.translation.x + pitch * 0.5 <= -4.0 {
            roofed_counts.push(cell.particle_count);
        } else if cell.translation.x - pitch * 0.5 > -4.0 {
            open_counts.push(cell.particle_count);
        }
    }

    (open_counts, roofed_counts)
}

/// Asserts the ground-plus-roof band keeps only the upper two slabs.
fn assert_roofed_slab_counts(batch: &WeatherBatch) {
    for cell in &batch.cells {
        match cell.slab {
            0 => assert!(cell.particle_count > 0 && cell.particle_count <= 80),
            1 => {}
            _ => panic!("ground-plus-roof band must not draw the lowest slab"),
        }
    }
}

#[test]
fn weather_terrain_probe_uses_band_bottom_without_hit() {
    let camera = sample_camera();
    let state = sample_weather(true);
    let batch = WeatherBatch::with_terrain(&state, &camera, 6.0, |_x, _z, _band| None)
        .expect("empty-collision weather batch");
    let visible_cells = unique_weather_cells(&batch.cells);

    assert!(visible_cells > 0);
    assert_eq!(batch.cells.len(), visible_cells * 3);
    assert_eq!(batch.slab_counts.high, visible_cells);
    assert_eq!(batch.slab_counts.middle, visible_cells);
    assert_eq!(batch.slab_counts.low, visible_cells);
    assert!(
        batch
            .cells
            .iter()
            .all(|cell| cell.particle_count > 0 && cell.particle_count <= 80)
    );
}

/// Asserts that visible grid cells cover consecutive columns on both axes.
fn assert_contiguous_grid_columns(cells: &[WeatherCellPlacement]) {
    let mut columns_x = Vec::new();
    let mut columns_z = Vec::new();

    for cell in cells {
        if !columns_x.contains(&cell.grid_x) {
            columns_x.push(cell.grid_x);
        }

        if !columns_z.contains(&cell.grid_z) {
            columns_z.push(cell.grid_z);
        }
    }

    columns_x.sort_unstable();
    columns_z.sort_unstable();
    assert!(!columns_x.is_empty() && columns_x.len() <= 12);
    assert!(!columns_z.is_empty() && columns_z.len() <= 12);

    for pair in columns_x.windows(2) {
        assert_eq!(pair[1] - pair[0], 1);
    }

    for pair in columns_z.windows(2) {
        assert_eq!(pair[1] - pair[0], 1);
    }
}

#[test]
fn weather_viewport_culling_rejects_behind_columns_and_keeps_tall_ones() {
    let camera = sample_camera();
    let state = sample_weather(true);
    let batch = WeatherBatch::with_terrain(&state, &camera, 6.0, |_, _, _| Some(0.0))
        .expect("flat terrain batch");
    let visible_cells = unique_weather_cells(&batch.cells);

    assert!(!batch.cells.is_empty());

    for cell in &batch.cells {
        assert!(cell.translation.z <= camera.snapshot.position.z + weather_cell_pitch());
    }

    let tall = WeatherBatch::with_terrain(&state, &camera, 6.0, |_, _, _| Some(-10.0))
        .expect("tall column batch");

    assert!(!tall.cells.is_empty());
    assert_eq!(unique_weather_cells(&tall.cells), visible_cells);
    assert_eq!(tall.cells.len(), visible_cells * 3);
    assert_eq!(tall.slab_counts.high, visible_cells);
    assert_eq!(tall.slab_counts.middle, visible_cells);
    assert_eq!(tall.slab_counts.low, visible_cells);

    let view = crate::weather_effects::WeatherCamera::from_transform(&Transform::IDENTITY);

    assert!(view.point_visible(Vec3::new(0.0, 0.0, -5.0)));
    assert!(!view.point_visible(Vec3::new(0.0, 0.0, 5.0)));
    assert!(!view.point_visible(Vec3::new(100.0, 0.0, -5.0)));
    assert!(!view.point_visible(Vec3::new(0.0, 9.0, -5.0)));
    assert!(!view.point_visible(Vec3::new(0.0, -9.0, -5.0)));
    assert!(view.volume_visible(Vec3::new(0.0, 0.0, -5.0), Vec3::new(1.0, 9.0, 1.0)));
}
