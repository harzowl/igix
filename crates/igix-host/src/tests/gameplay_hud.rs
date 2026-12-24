//! Bottom-left health silhouette layout tests.

use bevy::app::Update;
use bevy::math::Vec2;
use bevy::prelude::{
    App, Children, Commands, Handle, ImageNode, Node, NodeImageMode, Query, Startup, Visibility,
    With,
};
use bevy::text::FontSource;

use crate::gameplay_hud::{
    HealthFillLayout, WeaponCrosshair, WeaponCrosshairFilter, spawn_weapon_crosshair,
    update_gameplay_hud, update_weapon_crosshair, weapon_crosshair_visible, weapon_hud_text,
};
use igix_gameplay::definitions::{AmmoDisplayType, SightDisplayType};
use igix_gameplay::player::WeaponHud;

#[test]
fn gameplay_hud_system_queries_are_disjoint() {
    let mut app = App::new();

    app.add_systems(Update, update_gameplay_hud);
    app.update();
}

/// Runs one crosshair visibility update and returns the resulting visibility.
fn crosshair_visibility(initial: Visibility, mode: Option<bool>) -> Visibility {
    let mut app = App::new();

    match mode {
        Some(visible) => {
            app.add_systems(
                Update,
                move |mut crosshair: Query<&mut Visibility, WeaponCrosshairFilter>| {
                    update_weapon_crosshair(&mut crosshair, visible);
                },
            );
        }
        None => {
            app.add_systems(Update, update_gameplay_hud);
        }
    }

    let crosshair = app.world_mut().spawn((WeaponCrosshair, initial)).id();

    app.update();

    *app.world()
        .entity(crosshair)
        .get::<Visibility>()
        .expect("visibility")
}

#[test]
fn spawned_crosshair_image_uses_intrinsic_sprite_size() {
    let mut app = App::new();

    app.add_systems(Startup, |mut commands: Commands| {
        commands.spawn(Node::default()).with_children(|root| {
            spawn_weapon_crosshair(
                root,
                FontSource::Handle(Handle::default()),
                Some(Handle::default()),
            );
        });
    });
    app.update();

    let crosshair = app
        .world_mut()
        .query_filtered::<bevy::prelude::Entity, With<WeaponCrosshair>>()
        .single(app.world())
        .expect("crosshair layer");
    let children = app
        .world()
        .entity(crosshair)
        .get::<Children>()
        .expect("crosshair children");
    let child = children.first().expect("crosshair child");
    let image = app
        .world()
        .entity(*child)
        .get::<ImageNode>()
        .expect("crosshair image");

    assert!(matches!(image.image_mode, NodeImageMode::Auto));
}

#[test]
fn crosshair_visibility_tracks_active_weapon_sight_mode() {
    assert_eq!(
        crosshair_visibility(Visibility::Hidden, Some(true)),
        Visibility::Inherited
    );
    assert_eq!(
        crosshair_visibility(Visibility::Inherited, Some(false)),
        Visibility::Hidden
    );
}

#[test]
fn gameplay_hud_hides_crosshair_without_active_weapon() {
    assert_eq!(
        crosshair_visibility(Visibility::Inherited, None),
        Visibility::Hidden
    );
}

#[test]
fn health_fill_crops_vertically_from_the_top_by_health_fraction() {
    let full = HealthFillLayout::new(1.0);

    assert_eq!(full.height, 70.0);
    assert_eq!(full.rect_top, 0.0);
    assert_eq!(full.translation, Vec2::new(-13.5, -37.0));

    let half = HealthFillLayout::new(0.5);

    assert_eq!(half.height, 35.0);
    assert_eq!(half.rect_top, 35.0);
    assert_eq!(half.translation, Vec2::new(-13.5, -2.0));

    let empty = HealthFillLayout::new(0.0);

    assert_eq!(empty.height, 0.0);
    assert_eq!(empty.rect_top, 70.0);
    assert_eq!(empty.translation, Vec2::new(-13.5, 33.0));

    assert_eq!(HealthFillLayout::new(2.0), full);
    assert_eq!(HealthFillLayout::new(-1.0), empty);
}

#[test]
fn weapon_hud_formats_loaded_name_and_ammo_counts() {
    let loaded = WeaponHud {
        name: "Glock 17".to_owned(),
        clip: 16,
        reserve: Some(49),
        ammo_display_name: Some("<919>".to_owned()),
        sight_display: SightDisplayType::Crosshair,
        ammo_display: AmmoDisplayType::Clip,
    };

    assert_eq!(weapon_hud_text(&loaded), "Glock 17\n<919> 16 / 49");
    assert!(weapon_crosshair_visible(&loaded));

    let melee = WeaponHud {
        name: "Knife".to_owned(),
        clip: 0,
        reserve: None,
        ammo_display_name: None,
        sight_display: SightDisplayType::None,
        ammo_display: AmmoDisplayType::None,
    };

    assert_eq!(weapon_hud_text(&melee), "Knife");
    assert!(!weapon_crosshair_visible(&melee));
}

#[test]
fn weapon_hud_uses_loaded_normal_ammo_display_count() {
    let medipack = WeaponHud {
        name: "Medipack".to_owned(),
        clip: 3,
        reserve: Some(50),
        ammo_display_name: Some("<MEDAMMO>".to_owned()),
        sight_display: SightDisplayType::None,
        ammo_display: AmmoDisplayType::Normal,
    };

    assert_eq!(weapon_hud_text(&medipack), "Medipack\n<MEDAMMO> 50");
}
