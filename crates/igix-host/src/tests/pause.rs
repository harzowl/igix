//! Pause menu state, navigation and expansion timing tests.

use crate::pause::{
    PAUSE_EXPAND_SECONDS, PAUSE_MENU_ITEMS, PauseAction, PauseMenuState, PauseMenuView,
};
use crate::pause_ui::panel_scale;

#[test]
fn pause_menu_opens_navigates_submenus_and_resumes() {
    let mut pause = PauseMenuState::new();

    assert!(!pause.is_open());
    pause.open();
    assert_eq!(pause.view(), Some(PauseMenuView::Main));
    assert_eq!(pause.selected(), 0);

    pause.step(-1);
    assert_eq!(pause.selected(), PAUSE_MENU_ITEMS.len() - 1);
    pause.step(1);
    assert_eq!(pause.selected(), 0);

    pause.select(2);
    assert_eq!(pause.activate(), PauseAction::None);
    assert_eq!(pause.view(), Some(PauseMenuView::Sound));
    assert_eq!(pause.selected(), 0);
    assert_eq!(pause.activate(), PauseAction::None);
    assert_eq!(pause.view(), Some(PauseMenuView::Main));

    pause.select(3);

    let _ = pause.activate();
    assert_eq!(pause.view(), Some(PauseMenuView::Controls));
    assert!(!pause.back());
    assert_eq!(pause.view(), Some(PauseMenuView::Main));

    pause.select(1);
    assert_eq!(pause.activate(), PauseAction::Restart);
    assert!(!pause.is_open());

    pause.open();
    pause.select(4);
    assert_eq!(pause.activate(), PauseAction::Quit);
    assert!(!pause.is_open());

    pause.open();
    assert_eq!(pause.activate(), PauseAction::Resume);
    assert!(!pause.is_open());
}

#[test]
fn pause_panel_expands_over_four_thirty_hz_updates() {
    let mut pause = PauseMenuState::new();

    pause.open();
    assert_eq!(pause.expansion(), 0.0);

    pause.advance(PAUSE_EXPAND_SECONDS * 0.5);
    assert!((pause.expansion() - 0.5).abs() < 1.0e-5);

    pause.advance(PAUSE_EXPAND_SECONDS);
    assert_eq!(pause.expansion(), 1.0);

    pause.show_submenu(PauseMenuView::Controls);
    assert_eq!(pause.expansion(), 0.0);
    assert_eq!(panel_scale(0.0), bevy::math::Vec2::new(0.001, 1.0));
    assert_eq!(panel_scale(1.0), bevy::math::Vec2::new(1.0, 1.0));
}

#[test]
fn pause_panel_closes_horizontally_back_to_center() {
    let mut pause = PauseMenuState::new();

    pause.open();
    pause.advance(PAUSE_EXPAND_SECONDS);
    pause.select(0);
    assert_eq!(pause.activate(), PauseAction::Resume);
    assert!(!pause.is_open());
    assert_eq!(pause.view(), Some(PauseMenuView::Main));
    assert_eq!(pause.expansion(), 1.0);

    pause.advance(PAUSE_EXPAND_SECONDS * 0.5);
    assert!((pause.expansion() - 0.5).abs() < 1.0e-5);
    assert_eq!(pause.view(), Some(PauseMenuView::Main));

    pause.advance(PAUSE_EXPAND_SECONDS);
    assert_eq!(pause.view(), None);
    assert_eq!(pause.expansion(), 0.0);
}
