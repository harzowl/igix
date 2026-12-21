//! Bevy UI overlay for the retail-style in-mission pause menu.

use bevy::ecs::query::{QueryData, QueryFilter};
use bevy::math::Vec2;
use bevy::prelude::{
    AlignItems, BackgroundColor, BorderColor, ChildSpawnerCommands, Color, Commands, Component,
    Entity, FlexDirection, Handle, JustifyContent, Node, Query, Res, Text, TextColor, TextFont,
    UiRect, UiTargetCamera, Val, Visibility, With, Without, px,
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

/// Selects header text entities that do not belong to another pause UI role.
#[derive(QueryFilter)]
pub(crate) struct HeaderFilter {
    /// Restricts the query to entities marked as the pause header.
    pub(crate) header: With<PauseHeader>,

    /// Excludes selectable row label text from the header query.
    pub(crate) without_row_label: Without<PauseRowLabel>,

    /// Excludes submenu body text from the header query.
    pub(crate) without_body: Without<PauseBody>,

    /// Excludes the full-screen pause root from the header query.
    pub(crate) without_root: Without<PauseRoot>,
}

/// Selects selectable row node entities outside other pause UI roles.
#[derive(QueryFilter)]
pub(crate) struct RowNodeFilter {
    /// Excludes row label text from selectable row node updates.
    pub(crate) without_row_label: Without<PauseRowLabel>,

    /// Excludes submenu body text from selectable row node updates.
    pub(crate) without_body: Without<PauseBody>,

    /// Excludes the pause header from selectable row node updates.
    pub(crate) without_header: Without<PauseHeader>,

    /// Excludes the full-screen pause root from selectable row node updates.
    pub(crate) without_root: Without<PauseRoot>,
}

/// Selects row label text entities outside other pause UI roles.
#[derive(QueryFilter)]
pub(crate) struct RowLabelFilter {
    /// Excludes the pause header from row label updates.
    pub(crate) without_header: Without<PauseHeader>,

    /// Excludes submenu body text from row label updates.
    pub(crate) without_body: Without<PauseBody>,

    /// Excludes selectable row nodes from row label updates.
    pub(crate) without_row: Without<PauseRow>,

    /// Excludes the full-screen pause root from row label updates.
    pub(crate) without_root: Without<PauseRoot>,
}

/// Selects submenu body text entities outside other pause UI roles.
#[derive(QueryFilter)]
pub(crate) struct BodyFilter {
    /// Restricts the query to entities marked as submenu body text.
    pub(crate) body: With<PauseBody>,

    /// Excludes the pause header from submenu body updates.
    pub(crate) without_header: Without<PauseHeader>,

    /// Excludes selectable row label text from submenu body updates.
    pub(crate) without_row_label: Without<PauseRowLabel>,

    /// Excludes the full-screen pause root from submenu body updates.
    pub(crate) without_root: Without<PauseRoot>,
}

/// Mutable selectable row node paired with its menu index.
#[derive(QueryData)]
#[query_data(mutable)]
pub(crate) struct PauseRowNodeQuery {
    /// Menu row marker carrying the row index used to resolve its caption.
    pub(crate) row: &'static PauseRow,

    /// Visibility toggled from whether the active screen defines this row.
    pub(crate) visibility: &'static mut Visibility,
}

/// Mutable row label text, colour and menu index for one selectable row.
#[derive(QueryData)]
#[query_data(mutable)]
pub(crate) struct PauseRowLabelQuery {
    /// Row label marker carrying the index that selects its caption.
    pub(crate) label: &'static PauseRowLabel,

    /// Label text replaced with the caption of the active menu screen.
    pub(crate) text: &'static mut Text,

    /// Highlight colour toggled for the selected row.
    pub(crate) colour: &'static mut TextColor,
}

/// Mutable submenu body text and visibility components.
#[derive(QueryData)]
#[query_data(mutable)]
pub(crate) struct PauseBodyQuery {
    /// Explanatory body text populated for Sound or Controls screens.
    pub(crate) text: &'static mut Text,

    /// Visibility shown only while the active screen has body text.
    pub(crate) visibility: &'static mut Visibility,
}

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

/// Cursor-relative position and menu index for one interactive pause row.
#[derive(QueryData)]
pub(crate) struct PauseRowCursorQuery {
    /// Pointer position relative to the row node used for hover checks.
    pub(crate) cursor: &'static RelativeCursorPosition,

    /// Menu row marker carrying the row's selection index.
    pub(crate) row: &'static PauseRow,
}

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
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..crate::ui::full_screen_node()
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
                    padding: UiRect::px(26.0, 26.0, 10.0, 16.0),
                    border: UiRect::all(px(1.0)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    ..crate::ui::full_width_node()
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
            height: px(1.0),
            margin: UiRect::px(0.0, 0.0, 4.0, 10.0),
            ..crate::ui::full_width_node()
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
                    justify_content: JustifyContent::Center,
                    padding: UiRect::vertical(px(2.0)),
                    ..crate::ui::full_width_node()
                },
                RelativeCursorPosition::default(),
                PauseRow { index },
            ))
            .with_child((
                Text::default(),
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
        Text::default(),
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
    mut row_nodes: Query<PauseRowNodeQuery, RowNodeFilter>,
    mut row_labels: Query<PauseRowLabelQuery, RowLabelFilter>,
    mut body: Query<PauseBodyQuery, BodyFilter>,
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
    body: &mut Query<PauseBodyQuery, BodyFilter>,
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

    for mut item in body {
        if let Some(lines) = view.body_text() {
            if *item.visibility != Visibility::Inherited {
                *item.visibility = Visibility::Inherited;
            }

            if item.text.0 != lines {
                item.text.0 = lines.to_owned();
            }
        } else if *item.visibility != Visibility::Hidden {
            *item.visibility = Visibility::Hidden;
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
    nodes: &mut Query<PauseRowNodeQuery, RowNodeFilter>,
    labels: &mut Query<PauseRowLabelQuery, RowLabelFilter>,
) {
    for mut item in nodes {
        let target = if view.row_label(item.row.index).is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };

        if *item.visibility != target {
            *item.visibility = target;
        }
    }

    for mut item in labels {
        let Some(caption) = view.row_label(item.label.index) else {
            continue;
        };

        if item.text.0 != caption {
            item.text.0 = caption.to_owned();
        }

        let target = if item.label.index == pause.selected() {
            Color::srgb(0.92, 1.0, 0.90)
        } else {
            menu_green()
        };

        if item.colour.0 != target {
            item.colour.0 = target;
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
