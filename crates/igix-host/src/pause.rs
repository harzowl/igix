//! In-mission pause menu state, navigation and action execution.

use bevy::app::AppExit;
use bevy::ecs::system::SystemParam;
use bevy::input::ButtonInput;
use bevy::prelude::{KeyCode, MessageWriter, MouseButton, Query, Res, ResMut, Single, Time};
use bevy::ui::RelativeCursorPosition;
use bevy::window::CursorOptions;

use crate::gameplay::ViewerGameplay;
use crate::pause_ui::{PauseRow, sync_pause_cursor};
use crate::runtime::ViewerState;

/// Primary menu entry labels in retail top-to-bottom order.
pub(crate) const PAUSE_MENU_ITEMS: [&str; 5] = [
    "Resume Game",
    "Restart Mission",
    "Sound",
    "Controls",
    "Quit to Main Menu",
];

/// Static sound submenu text shown until the audio settings screen is bound.
pub(crate) const SOUND_MENU_LINES: &str =
    "Sound\n\nAudio output uses the system mixer.\nAdditional sound controls are provisional.";

/// Static controls submenu text listing the active viewer bindings.
pub(crate) const CONTROLS_MENU_LINES: &str = "Controls\n\nW A S D  Move\nMouse  Look\nSpace  Jump\nCtrl / C  Crouch\nE  Interact\nF1  Toggle HUD\nF2  Free-fly pause\nF3  Debug details\nEsc  Pause / back";

/// Pause-panel expansion duration in seconds (four 30 Hz menu updates).
pub(crate) const PAUSE_EXPAND_SECONDS: f32 = 4.0 / 30.0;

/// Active pause-menu screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PauseMenuView {
    /// Primary pause menu entries.
    Main,

    /// Read-only sound submenu placeholder.
    Sound,

    /// Read-only controls reference submenu.
    Controls,
}

impl PauseMenuView {
    /// Returns the header caption shown above the divider.
    #[must_use]
    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Main => "Game Paused",
            Self::Sound => "Sound",
            Self::Controls => "Controls",
        }
    }

    /// Returns the number of selectable rows in this view.
    #[must_use]
    pub(crate) fn row_count(self) -> usize {
        match self {
            Self::Main => PAUSE_MENU_ITEMS.len(),
            Self::Sound | Self::Controls => 1,
        }
    }

    /// Returns the visible caption for one selectable row.
    #[must_use]
    pub(crate) fn row_label(self, index: usize) -> Option<&'static str> {
        match self {
            Self::Main => PAUSE_MENU_ITEMS.get(index).copied(),
            Self::Sound | Self::Controls => (index == 0).then_some("Back"),
        }
    }

    /// Returns optional explanatory body text under the selectable rows.
    #[must_use]
    pub(crate) fn body_text(self) -> Option<&'static str> {
        match self {
            Self::Main => None,
            Self::Sound => Some(SOUND_MENU_LINES),
            Self::Controls => Some(CONTROLS_MENU_LINES),
        }
    }
}

/// Pause menu visibility, current screen and selected row.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PauseMenuState {
    /// Active screen, or `None` while gameplay is not paused by the menu.
    view: Option<PauseMenuView>,

    /// Selected row index within the active screen.
    selected: usize,

    /// Whether the visible screen is closing horizontally back to zero width.
    closing: bool,

    /// Seconds elapsed toward the current open or close animation target.
    animation_elapsed: f32,
}

impl PauseMenuState {
    /// Creates a closed pause menu.
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            view: None,
            selected: 0,
            closing: false,
            animation_elapsed: 0.0,
        }
    }

    /// Opens the primary menu with the resume row selected.
    pub(crate) fn open(&mut self) {
        self.view = Some(PauseMenuView::Main);
        self.selected = 0;
        self.closing = false;
        self.animation_elapsed = 0.0;
    }

    /// Starts the horizontal close contraction while keeping the view visible.
    pub(crate) fn begin_close(&mut self) {
        if self.view.is_none() {
            return;
        }

        self.closing = true;
        self.selected = 0;
        self.animation_elapsed = PAUSE_EXPAND_SECONDS;
    }

    /// Closes the menu immediately and clears selection.
    pub(crate) fn close(&mut self) {
        self.view = None;
        self.selected = 0;
        self.closing = false;
        self.animation_elapsed = 0.0;
    }

    /// Reports whether the pause menu is open and accepting input.
    #[must_use]
    pub(crate) fn is_open(&self) -> bool {
        self.view.is_some() && !self.closing
    }

    /// Returns the active screen when open.
    #[must_use]
    pub(crate) fn view(&self) -> Option<PauseMenuView> {
        self.view
    }

    /// Returns the selected single-row index.
    #[must_use]
    pub(crate) fn selected(&self) -> usize {
        self.selected
    }

    /// Selects a row clamped to the active screen row count.
    pub(crate) fn select(&mut self, index: usize) {
        let Some(view) = self.view else {
            return;
        };

        let last = view.row_count().saturating_sub(1);

        self.selected = index.min(last);
    }

    /// Moves selection by one row while wrapping inside the active screen.
    pub(crate) fn step(&mut self, delta: isize) {
        let Some(view) = self.view else {
            return;
        };

        let count = view.row_count();

        if count == 0 {
            return;
        }

        let current = self.selected as isize;

        self.selected = (current + delta).rem_euclid(count as isize) as usize;
    }

    /// Opens one submenu with its single row selected.
    pub(crate) fn show_submenu(&mut self, view: PauseMenuView) {
        self.view = Some(view);
        self.selected = 0;
        self.closing = false;
        self.animation_elapsed = 0.0;
    }

    /// Moves back one level and returns whether the menu closed.
    pub(crate) fn back(&mut self) -> bool {
        match self.view {
            Some(PauseMenuView::Sound | PauseMenuView::Controls) => {
                self.view = Some(PauseMenuView::Main);
                self.selected = 0;
                self.closing = false;
                self.animation_elapsed = 0.0;

                false
            }
            Some(PauseMenuView::Main) => {
                self.begin_close();

                true
            }
            None => false,
        }
    }

    /// Advances the panel open or close clock by a real frame delta.
    pub(crate) fn advance(&mut self, delta_seconds: f32) {
        if self.view.is_none() || !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return;
        }

        if self.closing {
            self.animation_elapsed = (self.animation_elapsed - delta_seconds).max(0.0);

            if self.animation_elapsed <= 0.0 {
                self.close();
            }
        } else {
            self.animation_elapsed =
                (self.animation_elapsed + delta_seconds).min(PAUSE_EXPAND_SECONDS);
        }
    }

    /// Returns the linear 0..=1 horizontal center-expansion scale.
    #[must_use]
    pub(crate) fn expansion(&self) -> f32 {
        (self.animation_elapsed / PAUSE_EXPAND_SECONDS).clamp(0.0, 1.0)
    }

    /// Activates the selected row and reports the resulting command.
    pub(crate) fn activate(&mut self) -> PauseAction {
        let Some(view) = self.view else {
            return PauseAction::None;
        };

        match (view, self.selected) {
            (PauseMenuView::Main, 0) => {
                self.begin_close();

                PauseAction::Resume
            }
            (PauseMenuView::Main, 1) => {
                self.begin_close();

                PauseAction::Restart
            }
            (PauseMenuView::Main, 2) => {
                self.show_submenu(PauseMenuView::Sound);

                PauseAction::None
            }
            (PauseMenuView::Main, 3) => {
                self.show_submenu(PauseMenuView::Controls);

                PauseAction::None
            }
            (PauseMenuView::Main, 4) => {
                self.close();

                PauseAction::Quit
            }
            (PauseMenuView::Sound | PauseMenuView::Controls, 0) => {
                let _ = self.back();

                PauseAction::None
            }
            (_, _) => PauseAction::None,
        }
    }
}

/// Read-only input and clock resources sampled by the pause system.
#[derive(SystemParam)]
pub(crate) struct PauseResources<'w> {
    /// Held keyboard keys.
    keys: Res<'w, ButtonInput<KeyCode>>,

    /// Held mouse buttons.
    buttons: Res<'w, ButtonInput<MouseButton>>,

    /// Frame clock for the panel expansion.
    time: Res<'w, Time>,
}

/// Disposition chosen from the pause menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PauseAction {
    /// No state change beyond menu navigation.
    None,

    /// Close the menu and continue the paused simulation.
    Resume,

    /// Reset the mission through the gameplay retry path.
    Restart,

    /// Exit the application cleanly.
    Quit,
}

/// Applies pause-menu Esc, keyboard navigation, pointer rows and actions.
pub(crate) fn handle_pause_input(
    mut gameplay: Option<ResMut<ViewerGameplay>>,
    mut state: ResMut<ViewerState>,
    resources: PauseResources<'_>,
    rows: Query<(&RelativeCursorPosition, &PauseRow)>,
    mut cursor: Single<&mut CursorOptions>,
    mut app_exit: MessageWriter<AppExit>,
) {
    let _span = tracing::trace_span!("host_pause_input").entered();

    let Some(gameplay) = gameplay.as_deref_mut() else {
        return;
    };

    if gameplay.free_fly {
        return;
    }

    gameplay.pause.advance(resources.time.delta_secs());

    if gameplay.pause.view().is_some() && !gameplay.pause.is_open() {
        return;
    }

    let escape = resources.keys.just_pressed(KeyCode::Escape);

    if escape {
        if gameplay.session.cutscene_active() {
            return;
        }

        if !gameplay.pause.is_open() && !gameplay.session.menu_enabled() {
            return;
        }

        apply_escape(gameplay, &mut state, &mut cursor);

        return;
    }

    if !gameplay.pause.is_open() {
        return;
    }

    if back_key_pressed(&resources.keys) && is_submenu(gameplay.pause.view()) {
        let _ = gameplay.pause.back();
        sync_pause_cursor(&mut cursor, &state);

        return;
    }

    let action = navigate_and_activate(gameplay, &resources.keys, &resources.buttons, &rows);

    apply_action(gameplay, &mut state, action, &mut app_exit);
    sync_pause_cursor(&mut cursor, &state);
}

/// Opens or backs out of the pause menu in response to Esc.
fn apply_escape(
    gameplay: &mut ViewerGameplay,
    state: &mut ViewerState,
    cursor: &mut CursorOptions,
) {
    if gameplay.pause.is_open() {
        if gameplay.pause.back() {
            resume_after_menu(gameplay, state);
        }
    } else if state.input.captured() {
        state.input.release_capture();
        gameplay.pause.open();
        gameplay.session.set_paused(true);
    }

    sync_pause_cursor(cursor, state);
}

/// Reports whether the active screen is a nested submenu.
fn is_submenu(view: Option<PauseMenuView>) -> bool {
    matches!(view, Some(PauseMenuView::Sound | PauseMenuView::Controls))
}

/// Applies navigation keys and pointer activation to the open menu.
fn navigate_and_activate(
    gameplay: &mut ViewerGameplay,
    keys: &ButtonInput<KeyCode>,
    buttons: &ButtonInput<MouseButton>,
    rows: &Query<(&RelativeCursorPosition, &PauseRow)>,
) -> PauseAction {
    apply_keyboard_navigation(&mut gameplay.pause, keys);

    let pointer_pressed = apply_pointer_rows(&mut gameplay.pause, buttons, rows);
    let activate = keys.just_pressed(KeyCode::Enter)
        || keys.just_pressed(KeyCode::Space)
        || keys.just_pressed(KeyCode::NumpadEnter)
        || pointer_pressed;

    if !activate {
        return PauseAction::None;
    }

    gameplay.pause.activate()
}

/// Executes a menu command against the gameplay session and viewer state.
fn apply_action(
    gameplay: &mut ViewerGameplay,
    state: &mut ViewerState,
    action: PauseAction,
    app_exit: &mut MessageWriter<AppExit>,
) {
    match action {
        PauseAction::None => {}
        PauseAction::Resume => resume_after_menu(gameplay, state),
        PauseAction::Restart => restart_after_menu(gameplay, state),
        PauseAction::Quit => {
            gameplay.session.set_paused(false);
            app_exit.write(AppExit::Success);
        }
    }
}

/// Reports whether a navigation key requests returning to the parent menu.
fn back_key_pressed(keys: &ButtonInput<KeyCode>) -> bool {
    keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::Backspace)
}

/// Applies vertical navigation keys to the active menu screen.
fn apply_keyboard_navigation(pause: &mut PauseMenuState, keys: &ButtonInput<KeyCode>) {
    let up = keys.just_pressed(KeyCode::ArrowUp)
        || keys.just_pressed(KeyCode::KeyW)
        || keys.just_pressed(KeyCode::Numpad8);
    let down = keys.just_pressed(KeyCode::ArrowDown)
        || keys.just_pressed(KeyCode::KeyS)
        || keys.just_pressed(KeyCode::Numpad2);

    if up {
        pause.step(-1);
    }

    if down {
        pause.step(1);
    }
}

/// Applies hover selection and pressed activation from UI row interactions.
fn apply_pointer_rows(
    pause: &mut PauseMenuState,
    buttons: &ButtonInput<MouseButton>,
    rows: &Query<(&RelativeCursorPosition, &PauseRow)>,
) -> bool {
    let clicked = buttons.just_pressed(MouseButton::Left);

    for (cursor, row) in rows {
        if !cursor.cursor_over() {
            continue;
        }

        pause.select(row.index);

        if clicked {
            return true;
        }
    }

    false
}

/// Resumes gameplay and recaptures the pointer after the menu closes.
fn resume_after_menu(gameplay: &mut ViewerGameplay, state: &mut ViewerState) {
    gameplay.free_fly = false;
    gameplay.session.set_paused(false);
    state.input.resume_capture();
    gameplay.refresh_status();
}

/// Restarts the mission through the existing retry path and resumes play.
fn restart_after_menu(gameplay: &mut ViewerGameplay, state: &mut ViewerState) {
    gameplay.session.retry();
    resume_after_menu(gameplay, state);
}
