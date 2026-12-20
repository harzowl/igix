//! Bevy UI overlay for the retail-style in-mission pause menu.

use bevy::math::Vec2;
use bevy::prelude::{
    AlignItems, BackgroundColor, BorderColor, ChildSpawnerCommands, Color, Commands, Component,
    Entity, FlexDirection, Handle, JustifyContent, Node, PositionType, Query, Res, Text, TextColor,
    TextFont, UiRect, UiTargetCamera, Val, Visibility, With, Without, px,
};
use bevy::text::{Font, FontSize, FontSource};
use bevy::ui::{RelativeCursorPosition, UiTransform};
use bevy::window::CursorOptions;

use crate::gameplay::ViewerGameplay;
use crate::pause::PauseMenuView;
use crate::runtime::ViewerState;
use crate::runtime::startup::hud_text_shadow;
use crate::window::sync_cursor;

/// Number of selectable row entities allocated for all pause screens.
const PAUSE_ROW_COUNT: usize = 5;

/// Disjoint filter for header text entities.
type HeaderFilter = (
    With<PauseHeader>,
    Without<PauseRowLabel>,
    Without<PauseBody>,
    Without<PauseRoot>,
);

/// Disjoint filter for row node visibility entities.
type RowNodeFilter = (
    Without<PauseRowLabel>,
    Without<PauseBody>,
    Without<PauseHeader>,
    Without<PauseRoot>,
);

/// Disjoint filter for row label text entities.
type RowLabelFilter = (
    Without<PauseHeader>,
    Without<PauseBody>,
    Without<PauseRow>,
    Without<PauseRoot>,
);

/// Disjoint filter for submenu body text entities.
type BodyFilter = (
    With<PauseBody>,
    Without<PauseHeader>,
    Without<PauseRowLabel>,
    Without<PauseRoot>,
);

/// Pause menu title font size in logical pixels.
const PAUSE_TITLE_FONT_SIZE_PX: f32 = 30.0;

/// Pause menu entry font size in logical pixels.
const PAUSE_ROW_FONT_SIZE_PX: f32 = 26.0;

/// Pause submenu body font size in logical pixels.
const PAUSE_BODY_FONT_SIZE_PX: f32 = 18.0;

/// Marker for the full-screen pause root node.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct PauseRoot;

/// Marker for the pause panel title text.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct PauseHeader;

/// Marker for the expanding double-bordered panel node.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct PausePanel;

/// Marker binding one selectable row node to its menu index.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct PauseRow {
    /// Row index within the active screen.
    pub(crate) index: usize,
}

/// Marker binding one row label text entity to its menu index.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct PauseRowLabel {
    /// Row index matching the parent selectable node.
    pub(crate) index: usize,
}

/// Marker for the submenu explanatory text entity.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct PauseBody;

/// Spawns the hidden pause overlay under the viewer camera.
pub(crate) fn spawn_pause_menu(
    commands: &mut Commands,
    camera: Entity,
    primary: Handle<Font>,
    secondary: Handle<Font>,
) {
    let title_font = FontSource::Handle(primary.clone());
    let row_font = FontSource::Handle(primary);
    let body_font = FontSource::Handle(secondary);

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..Node::default()
            },
            BackgroundColor(Color::srgba(0.0, 0.04, 0.0, 0.42)),
            UiTargetCamera(camera),
            Visibility::Hidden,
            PauseRoot,
        ))
        .with_children(|root| {
            spawn_bordered_panel(root, &title_font, &row_font, &body_font);
        });
}

/// Builds the double-bordered green panel and its contents.
fn spawn_bordered_panel(
    root: &mut ChildSpawnerCommands<'_>,
    title_font: &FontSource,
    row_font: &FontSource,
    body_font: &FontSource,
) {
    let green = menu_green();

    root.spawn((
        Node {
            width: Val::Percent(68.0),
            min_width: px(360.0),
            max_width: px(860.0),
            padding: UiRect::all(px(2.0)),
            border: UiRect::all(px(1.0)),
            ..Node::default()
        },
        BorderColor::all(green),
        UiTransform::IDENTITY,
        PausePanel,
    ))
    .with_children(|outer| {
        outer
            .spawn((
                Node {
                    width: Val::Percent(100.0),
                    padding: UiRect::px(26.0, 26.0, 10.0, 16.0),
                    border: UiRect::all(px(1.0)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    ..Node::default()
                },
                BorderColor::all(green),
                BackgroundColor(Color::srgba(0.0, 0.10, 0.02, 0.86)),
            ))
            .with_children(|panel| {
                spawn_title(panel, title_font, "Game Paused");
                spawn_divider(panel, green);
                spawn_rows(panel, row_font, green);
                spawn_body(panel, body_font, green);
            });
    });
}

/// Spawns the centered title text.
fn spawn_title(panel: &mut ChildSpawnerCommands<'_>, font: &FontSource, title: &str) {
    panel.spawn((
        Text::new(title),
        TextFont::from(font.clone()).with_font_size(FontSize::Px(PAUSE_TITLE_FONT_SIZE_PX)),
        TextColor(Color::srgb(0.88, 0.96, 0.86)),
        hud_text_shadow(),
        PauseHeader,
    ));
}

/// Spawns the horizontal green divider under the title.
fn spawn_divider(panel: &mut ChildSpawnerCommands<'_>, green: Color) {
    panel.spawn((
        Node {
            width: Val::Percent(100.0),
            height: px(1.0),
            margin: UiRect::px(0.0, 0.0, 4.0, 10.0),
            ..Node::default()
        },
        BackgroundColor(green),
    ));
}

/// Spawns selectable row nodes with hover and press interaction support.
fn spawn_rows(panel: &mut ChildSpawnerCommands<'_>, font: &FontSource, green: Color) {
    for index in 0..PAUSE_ROW_COUNT {
        panel
            .spawn((
                Node {
                    width: Val::Percent(100.0),
                    justify_content: JustifyContent::Center,
                    padding: UiRect::vertical(px(2.0)),
                    ..Node::default()
                },
                RelativeCursorPosition::default(),
                PauseRow { index },
            ))
            .with_child((
                Text::new(""),
                TextFont::from(font.clone()).with_font_size(FontSize::Px(PAUSE_ROW_FONT_SIZE_PX)),
                TextColor(green),
                hud_text_shadow(),
                PauseRowLabel { index },
            ));
    }
}

/// Spawns the hidden body text used by Sound and Controls submenus.
fn spawn_body(panel: &mut ChildSpawnerCommands<'_>, font: &FontSource, green: Color) {
    panel.spawn((
        Text::new(""),
        TextFont::from(font.clone()).with_font_size(FontSize::Px(PAUSE_BODY_FONT_SIZE_PX)),
        TextColor(green),
        hud_text_shadow(),
        Visibility::Hidden,
        PauseBody,
    ));
}

/// Updates pause overlay visibility, labels and selected-row highlighting.
pub(crate) fn update_pause_ui(
    gameplay: Option<Res<ViewerGameplay>>,
    mut root: Query<&mut Visibility, With<PauseRoot>>,
    mut header: Query<&mut Text, HeaderFilter>,
    mut row_nodes: Query<(&PauseRow, &mut Visibility), RowNodeFilter>,
    mut row_labels: Query<(&PauseRowLabel, &mut Text, &mut TextColor), RowLabelFilter>,
    mut body: Query<(&mut Text, &mut Visibility), BodyFilter>,
    mut panel: Query<&mut UiTransform, With<PausePanel>>,
) {
    let _span = tracing::trace_span!("host_pause_ui").entered();

    let Some(gameplay) = gameplay.as_deref() else {
        hide_overlay(&mut root);

        return;
    };

    let Some(view) = gameplay.pause.view() else {
        hide_overlay(&mut root);

        return;
    };

    show_overlay(&mut root, &mut header, &mut body, view);
    update_panel_expansion(gameplay.pause.expansion(), &mut panel);
    update_rows(&gameplay.pause, view, &mut row_nodes, &mut row_labels);
}

/// Hides the pause overlay when gameplay is absent or the menu is closed.
fn hide_overlay(root: &mut Query<&mut Visibility, With<PauseRoot>>) {
    for mut visibility in root {
        if *visibility != Visibility::Hidden {
            *visibility = Visibility::Hidden;
        }
    }
}

/// Shows the overlay and populates header and submenu body text.
fn show_overlay(
    root: &mut Query<&mut Visibility, With<PauseRoot>>,
    header: &mut Query<&mut Text, HeaderFilter>,
    body: &mut Query<(&mut Text, &mut Visibility), BodyFilter>,
    view: PauseMenuView,
) {
    // Children stay inherited so hiding the root also hides every menu text node.
    for mut visibility in root {
        if *visibility != Visibility::Inherited {
            *visibility = Visibility::Inherited;
        }
    }

    let title = view.title();

    for mut text in header {
        if text.0 != title {
            text.0 = title.to_owned();
        }
    }

    for (mut text, mut visibility) in body {
        if let Some(lines) = view.body_text() {
            if *visibility != Visibility::Inherited {
                *visibility = Visibility::Inherited;
            }

            if text.0 != lines {
                text.0 = lines.to_owned();
            }
        } else if *visibility != Visibility::Hidden {
            *visibility = Visibility::Hidden;
        }
    }
}

/// Returns the horizontal-only center expansion scale matching retail menu boxes.
#[must_use]
pub(crate) fn panel_scale(expansion: f32) -> Vec2 {
    Vec2::new(expansion.clamp(0.0, 1.0).max(0.001), 1.0)
}

/// Scales the panel horizontally around its center during the open expansion.
fn update_panel_expansion(expansion: f32, panel: &mut Query<&mut UiTransform, With<PausePanel>>) {
    let scale = panel_scale(expansion);

    for mut transform in panel {
        if transform.scale != scale {
            transform.scale = scale;
        }
    }
}

/// Updates row visibility, labels and selected colour for the active screen.
fn update_rows(
    pause: &crate::pause::PauseMenuState,
    view: PauseMenuView,
    nodes: &mut Query<(&PauseRow, &mut Visibility), RowNodeFilter>,
    labels: &mut Query<(&PauseRowLabel, &mut Text, &mut TextColor), RowLabelFilter>,
) {
    for (row, mut visibility) in nodes {
        let target = if view.row_label(row.index).is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };

        if *visibility != target {
            *visibility = target;
        }
    }

    for (label, mut text, mut colour) in labels {
        let Some(caption) = view.row_label(label.index) else {
            continue;
        };

        if text.0 != caption {
            text.0 = caption.to_owned();
        }

        let target = if label.index == pause.selected() {
            Color::srgb(0.92, 1.0, 0.90)
        } else {
            menu_green()
        };

        if colour.0 != target {
            colour.0 = target;
        }
    }
}

/// Syncs cursor visibility and grab mode with current pointer capture state.
pub(crate) fn sync_pause_cursor(cursor: &mut CursorOptions, state: &ViewerState) {
    sync_cursor(cursor, state.input.captured());
}

/// Returns the retail menu green used for borders, rows and divider.
fn menu_green() -> Color {
    Color::srgb(0.08, 0.82, 0.14)
}
