//! Opt-in retail corpus checks for decoded status-screen HUD sprites.

mod support;

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_status_hud_sprites_match_retail_dimensions() {
    let scene = support::world_scene("location0/level1");

    assert!(scene.presentation.hud.has_health_sprites());

    let background = scene
        .presentation
        .hud
        .powerbar_background
        .as_ref()
        .expect("powerbar background sprite");
    let fill = scene
        .presentation
        .hud
        .powerbar
        .as_ref()
        .expect("powerbar fill sprite");

    assert_eq!((background.width, background.height), (64, 78));
    assert_eq!((fill.width, fill.height), (23, 70));
    assert_eq!(background.pixels.len(), 64 * 78);
    assert_eq!(fill.pixels.len(), 23 * 70);
    assert!(background.pixels.iter().any(|pixel| pixel.alpha == 0));
    assert!(fill.pixels.iter().any(|pixel| pixel.alpha > 0));
    assert!(fill.pixels.iter().any(|pixel| pixel.red > pixel.blue));
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_retail_pointer_sprite_matches_dimensions() {
    let scene = support::world_scene("location0/level1");

    assert!(scene.presentation.cursor.has_pointer_sprite());

    let pointer = scene
        .presentation
        .cursor
        .sprite
        .as_ref()
        .expect("retail pointer sprite");

    assert_eq!((pointer.width, pointer.height), (20, 22));
    assert_eq!(pointer.pixels.len(), 20 * 22);
    assert!(pointer.pixels.iter().any(|pixel| pixel.alpha == 0));
    assert!(pointer.pixels.iter().any(|pixel| pixel.alpha > 0));
}
