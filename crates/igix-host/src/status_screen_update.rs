//! Per-frame normal status-message slot layout and typewriter updates.

use bevy::ecs::change_detection::Mut;
use bevy::ecs::query::QueryData;
use bevy::image::Image;
use bevy::prelude::{
    BackgroundColor, Color, Handle, ImageNode, Node, Query, Res, Single, Text, Val, Visibility,
    Window, With, px,
};
use bevy::window::PrimaryWindow;

use crate::gameplay::ViewerGameplay;
use crate::status_hud::status_message_text;
use crate::status_screen::{
    NormalMessageAnimation, STATUS_LINE_HEIGHT_PX, STATUS_SLOT_COUNT, STATUS_VISIBLE_LINES,
    StatusScreenImages, StatusScreenPart, normal_message_animation, normalize_status_sprite,
};

/// Reference horizontal base position as display-width fraction (`1 / 64`).
const BASE_X_FRACTION: f32 = 0.015625;

/// Reference vertical base position as display-height fraction (`1 / 48`).
const BASE_Y_FRACTION: f32 = 0.020833_334;

/// Vertical step between active status message rows in logical pixels.
const SLOT_Y_STEP_PX: f32 = 42.0;

/// Reference panel half-width in logical pixels.
const PANEL_HALF_WIDTH_PX: f32 = 117.5;

/// Reference fallback panel line height in logical pixels.
const PANEL_LINE_HEIGHT_PX: f32 = 37.0;

/// Reference text wrapping width for normal messages in logical pixels.
const NORMAL_WRAP_WIDTH_PX: f32 = 229.0;

/// Horizontal text offset from the slot origin in logical pixels.
const TEXT_OFFSET_X_PX: f32 = 3.0;

/// Vertical text offset from the slot origin in logical pixels.
const TEXT_OFFSET_Y_PX: f32 = 2.0;

/// One icon placement inside a status slot.
struct IconPlacement {
    /// Uploaded icon texture handle.
    handle: Handle<Image>,

    /// Source icon width in logical pixels.
    width: f32,

    /// Source icon height in logical pixels.
    height: f32,
}

/// Planned values for one visible normal status slot.
struct SlotPlan {
    /// Full localized text already truncated to the revealed prefix.
    text: String,

    /// Opening vertical reveal fraction.
    reveal_fraction: f32,

    /// Opening scroll offset.
    scroll_offset: f32,

    /// Combined panel alpha.
    panel_alpha: f32,

    /// Optional icon placement.
    icon: Option<IconPlacement>,

    /// Whether the icon should draw.
    icon_visible: bool,

    /// Panel vertical height basis in logical pixels.
    line_height: f32,
}

/// Borrowed UI components queried for each status-screen slot part.
#[derive(QueryData)]
#[query_data(mutable)]
pub(crate) struct StatusScreenQuery {
    /// Slot part marker selecting panel, icon, window or text behavior.
    pub(crate) part: &'static StatusScreenPart,

    /// Slot node positioned and sized by the layout formulas.
    pub(crate) node: &'static mut Node,

    /// Slot part visibility toggled from the planned state.
    pub(crate) visibility: &'static mut Visibility,

    /// Panel background colour when the entity is a status panel.
    pub(crate) background: Option<&'static mut BackgroundColor>,

    /// Icon image node when the entity is a status icon.
    pub(crate) image: Option<&'static mut ImageNode>,

    /// Typewriter text when the entity is a status text node.
    pub(crate) text: Option<&'static mut Text>,
}

/// Display dimensions used to place status-screen slot parts.
#[derive(Debug, Clone, Copy)]
struct ScreenSpace {
    /// Logical display width in pixels.
    width: f32,

    /// Logical display height in pixels.
    height: f32,
}

/// Mutable UI components borrowed for one status-screen slot part.
struct SlotUi<'a> {
    /// Positioned slot node.
    node: &'a mut Node,

    /// Slot part visibility.
    visibility: &'a mut Visibility,

    /// Panel background when the part is a panel.
    background: Option<Mut<'a, BackgroundColor>>,

    /// Icon image when the part is an icon.
    image: Option<Mut<'a, ImageNode>>,

    /// Typewriter text when the part is text.
    text: Option<Mut<'a, Text>>,
}

/// Updates the normal status-message list from active flow messages.
pub(crate) fn update_status_screen(
    gameplay: Option<Res<ViewerGameplay>>,
    sprites: Option<Res<StatusScreenImages>>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut parts: Query<StatusScreenQuery>,
) {
    let _span = tracing::trace_span!("host_status_screen").entered();
    let space = ScreenSpace {
        width: window.width(),
        height: window.height(),
    };
    let plans = build_slot_plans(gameplay.as_deref(), sprites.as_deref());

    for item in &mut parts {
        let StatusScreenQueryItem {
            part,
            mut node,
            mut visibility,
            background,
            image,
            text,
        } = item;
        let mut ui = SlotUi {
            node: &mut node,
            visibility: &mut visibility,
            background,
            image,
            text,
        };

        apply_status_part(part, &plans, space, &mut ui);
    }
}

/// Applies one borrowed status-screen slot part to its planned UI state.
fn apply_status_part(
    part: &StatusScreenPart,
    plans: &[Option<SlotPlan>],
    space: ScreenSpace,
    ui: &mut SlotUi<'_>,
) {
    match *part {
        StatusScreenPart::Panel { index } => {
            if let Some(background) = ui.background.as_deref_mut() {
                update_panel(
                    index,
                    plans,
                    space.width,
                    space.height,
                    ui.node,
                    ui.visibility,
                    background,
                );
            }
        }
        StatusScreenPart::Icon { index } => {
            if let Some(image) = ui.image.as_deref_mut() {
                update_icon(
                    index,
                    plans,
                    space.width,
                    space.height,
                    ui.node,
                    ui.visibility,
                    image,
                );
            }
        }
        StatusScreenPart::TextWindow { index } => {
            update_text_window(
                index,
                plans,
                space.width,
                space.height,
                ui.node,
                ui.visibility,
            );
        }
        StatusScreenPart::Text { index } => {
            if let Some(text) = ui.text.as_deref_mut() {
                update_text(index, plans, ui.node, ui.visibility, text);
            }
        }
    }
}

/// Builds slot plans for active normal status messages in send order.
fn build_slot_plans(
    gameplay: Option<&ViewerGameplay>,
    sprites: Option<&StatusScreenImages>,
) -> Vec<Option<SlotPlan>> {
    let mut plans: Vec<Option<SlotPlan>> = (0..STATUS_SLOT_COUNT).map(|_| None).collect();
    let Some(gameplay) = gameplay else {
        return plans;
    };
    let session = &gameplay.session;
    let hud = session.flow_hud();
    let mut messages: Vec<_> = hud
        .messages
        .iter()
        .filter(|message| message.sent && !message.finished_display && !message.cutscene_message)
        .collect();

    messages.sort_by_key(|message| (message.sent_tick, message.task_id));

    for (index, message) in messages.into_iter().take(STATUS_SLOT_COUNT).enumerate() {
        let full = status_message_text(session, &message.label);
        let elapsed = hud.tick.saturating_sub(message.sent_tick);
        let animation = normal_message_animation(elapsed, full.chars().count());
        let icon = resolve_icon(sprites, &message.sprite);

        plans[index] = Some(slot_plan(full, animation, icon));
    }

    plans
}

/// Builds one slot plan from its text, animation and icon.
fn slot_plan(
    full: String,
    animation: NormalMessageAnimation,
    icon: Option<IconPlacement>,
) -> SlotPlan {
    let line_height = icon
        .as_ref()
        .map_or(PANEL_LINE_HEIGHT_PX, |icon| icon.height.max(1.0));

    SlotPlan {
        text: full.chars().take(animation.revealed_chars).collect(),
        reveal_fraction: animation.reveal_fraction,
        scroll_offset: animation.scroll_offset,
        panel_alpha: animation.panel_alpha,
        icon,
        icon_visible: animation.icon_visible,
        line_height,
    }
}

/// Resolves one authored status sprite token against decoded icon textures.
fn resolve_icon(sprites: Option<&StatusScreenImages>, token: &str) -> Option<IconPlacement> {
    let sprites = sprites?;
    let key = normalize_status_sprite(token)?;
    let icon = sprites.get(&key)?;

    Some(IconPlacement {
        handle: icon.handle.clone(),
        width: icon.width,
        height: icon.height,
    })
}

/// Resolves one active slot plan, hiding the slot part when absent.
fn active_slot_plan<'a>(
    plans: &'a [Option<SlotPlan>],
    index: usize,
    node: &mut Node,
    visibility: &mut Visibility,
) -> Option<&'a SlotPlan> {
    let plan = plans.get(index).and_then(Option::as_ref);

    if plan.is_none() {
        hide(node, visibility);
    }

    plan
}

/// Applies one slot panel's opening rectangle and visibility.
fn update_panel(
    index: usize,
    plans: &[Option<SlotPlan>],
    width: f32,
    height: f32,
    node: &mut Node,
    visibility: &mut Visibility,
    background: &mut BackgroundColor,
) {
    let Some(plan) = active_slot_plan(plans, index, node, visibility) else {
        return;
    };
    let base_x = width * BASE_X_FRACTION;
    let base_y = height * BASE_Y_FRACTION + index as f32 * SLOT_Y_STEP_PX;
    let left = base_x + PANEL_HALF_WIDTH_PX * (1.0 - plan.scroll_offset);
    let line_height = plan.line_height;
    let top = base_y + line_height * 0.5 - line_height * 0.5 * plan.reveal_fraction;
    let target_width = px(2.0 * PANEL_HALF_WIDTH_PX * plan.scroll_offset);
    let target_height = px(line_height * plan.reveal_fraction);
    let color = panel_color(plan.panel_alpha);

    set_rect(node, left, top, target_width, target_height);

    if background.0 != color {
        background.0 = color;
    }

    let target = if plan.reveal_fraction > 0.0 && plan.scroll_offset > 0.0 {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    set_visibility(visibility, target);
}

/// Applies one slot icon's sprite, rectangle and visibility.
fn update_icon(
    index: usize,
    plans: &[Option<SlotPlan>],
    width: f32,
    height: f32,
    node: &mut Node,
    visibility: &mut Visibility,
    image: &mut ImageNode,
) {
    let Some(plan) = active_slot_plan(plans, index, node, visibility) else {
        return;
    };
    let Some(icon) = plan.icon.as_ref() else {
        hide(node, visibility);

        return;
    };
    let left = width * BASE_X_FRACTION;
    let top = height * BASE_Y_FRACTION + index as f32 * SLOT_Y_STEP_PX;

    set_rect(node, left, top, px(icon.width), px(icon.height));

    if image.image != icon.handle {
        image.image = icon.handle.clone();
    }

    let target = if plan.icon_visible {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    set_visibility(visibility, target);
}

/// Applies one slot clipped text window rectangle and visibility.
fn update_text_window(
    index: usize,
    plans: &[Option<SlotPlan>],
    width: f32,
    height: f32,
    node: &mut Node,
    visibility: &mut Visibility,
) {
    let Some(plan) = active_slot_plan(plans, index, node, visibility) else {
        return;
    };

    if plan.text.is_empty() {
        set_visibility(visibility, Visibility::Hidden);

        return;
    }

    let icon_width = plan.icon.as_ref().map_or(0.0, |icon| icon.width);
    let left = width * BASE_X_FRACTION + icon_width + TEXT_OFFSET_X_PX;
    let top = height * BASE_Y_FRACTION + index as f32 * SLOT_Y_STEP_PX + TEXT_OFFSET_Y_PX;
    let window_height = STATUS_LINE_HEIGHT_PX * STATUS_VISIBLE_LINES as f32;

    set_rect(node, left, top, px(NORMAL_WRAP_WIDTH_PX), px(window_height));
    set_visibility(visibility, Visibility::Inherited);
}

/// Applies one slot text node's typewriter content and visibility.
fn update_text(
    index: usize,
    plans: &[Option<SlotPlan>],
    node: &mut Node,
    visibility: &mut Visibility,
    text: &mut Text,
) {
    let Some(plan) = active_slot_plan(plans, index, node, visibility) else {
        return;
    };

    if text.0 != plan.text {
        text.0.clone_from(&plan.text);
    }

    let target = if plan.text.is_empty() {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    set_visibility(visibility, target);
}

/// Composes the reference black backing and dark-green translucent panel.
pub(crate) fn panel_color(panel_alpha: f32) -> Color {
    let alpha = panel_alpha.clamp(0.0, 1.0);
    let backing = 0.33_f32;
    let effective = backing + (1.0 - backing) * alpha;
    let green = if effective > 0.0 {
        (0.5_f32 * alpha / effective).clamp(0.0, 1.0)
    } else {
        0.0
    };

    Color::linear_rgba(0.0, green, 0.0, effective)
}

/// Writes one slot rectangle when it changed.
fn set_rect(node: &mut Node, left: f32, top: f32, width: Val, height: Val) {
    let left_value = px(left);
    let top_value = px(top);

    if node.left != left_value {
        node.left = left_value;
    }

    if node.top != top_value {
        node.top = top_value;
    }

    if node.width != width {
        node.width = width;
    }

    if node.height != height {
        node.height = height;
    }
}

/// Hides one slot part.
fn hide(node: &mut Node, visibility: &mut Visibility) {
    if node.left != Val::Px(0.0) {
        node.left = Val::Px(0.0);
    }

    if node.top != Val::Px(0.0) {
        node.top = Val::Px(0.0);
    }

    set_visibility(visibility, Visibility::Hidden);
}

/// Writes visibility only when changed.
fn set_visibility(visibility: &mut Visibility, target: Visibility) {
    if *visibility != target {
        *visibility = target;
    }
}
