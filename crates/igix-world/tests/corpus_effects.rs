//! Opt-in retail corpus checks for authored effect sprite and decal art.

mod support;

use igix_world::WorldScene;

/// Loads one retail level into a static world scene.
fn world_scene(level_path: &str) -> WorldScene {
    support::world_scene(level_path)
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_loads_authored_effect_sprites_material_decals_and_snow_texture() {
    let scene = world_scene("location0/level1");
    let art = &scene.presentation.effect_art;

    assert_eq!(art.sprites.len(), 5);

    assert!(art.sprite("concrete1.spr").is_some());

    let blood = art.sprite("blood1.spr").expect("blood sprite");

    assert_eq!(blood.frames.len(), 7);
    assert_eq!(blood.texture.width, 224);
    assert_eq!(blood.texture.height, 32);

    let smoke = art.sprite("smoke1.spr").expect("smoke sprite");

    assert_eq!(smoke.frames.len(), 1);
    assert_eq!(smoke.texture.width, 128);
    assert_eq!(smoke.texture.height, 128);

    let fireball = art.sprite("fireball.spr").expect("fireball sprite");

    assert_eq!(fireball.texture.width, 32);
    assert_eq!(fireball.texture.height, 32);
    assert!(art.decal("bullethole_concrete.tex").is_some());
    assert!(art.decal("dent_concrete.tex").is_some());
    assert!(art.decal("bullethole_metal.tex").is_some());
    assert_eq!(art.decals.len(), 7);

    let snow = art.snow.as_ref().expect("snow texture");

    assert_eq!(snow.name, "snow.tex");
    assert_eq!(snow.width, 16);
    assert_eq!(snow.height, 16);
}
