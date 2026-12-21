//! Bottom-left localized status message and cutscene subtitle overlay.

use bevy::ecs::query::QueryData;
use bevy::image::Image;
use bevy::prelude::{
    AlignItems, Assets, Color, Commands, Component, Entity, JustifyContent, Node, Query, Res, Text,
    TextColor, TextFont, UiRect, UiTargetCamera, Val, Visibility,
};
use bevy::text::{FontSize, FontSource, Justify, TextLayout};

use igix_gameplay::GameplaySession;
use igix_render::RenderSceneData;

use crate::cutscene_overlay::letterbox_bar_height;
use crate::gameplay::ViewerGameplay;
use crate::ui::absolute_node;

/// Status subtitle font size in logical pixels.
const STATUS_FONT_SIZE_PX: f32 = 20.0;

/// Uniform inset of the status subtitle inside its bottom strip in percent.
const STATUS_INSET_PERCENT: f32 = 1.0;

/// Fallback subtitle strip height in screen percent outside letterboxed cutscenes.
const STATUS_FALLBACK_HEIGHT_PERCENT: f32 = 6.0;

/// Marker for the status subtitle text entity.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct StatusMessageText;

/// Marker for the status subtitle container node.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct StatusMessageRoot;

/// Host-local localized status-text adapter for gameplay sessions.
pub(crate) trait StatusMessageTextExt {
    /// Resolves localized status text with the reference `RM:` key fallback.
    fn status_message_text(&self, key: &str) -> String;
}

impl StatusMessageTextExt for GameplaySession {
    fn status_message_text(&self, key: &str) -> String {
        self.localized_message_text(key)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("RM: {key}"))
    }
}

/// Mutable subtitle strip components updated from active status messages.
#[derive(QueryData)]
#[query_data(mutable)]
pub(crate) struct StatusMessageRootQuery {
    /// Visibility shown only while subtitle text is present.
    pub(crate) visibility: &'static mut Visibility,

    /// Strip node whose height follows the active letterbox bar.
    pub(crate) node: &'static mut Node,
}

/// Spawns the cutscene subtitle strip and normal status-message list.
pub(crate) fn spawn_status_hud(
    commands: &mut Commands,
    camera: Entity,
    scene: &RenderSceneData,
    images: &mut Assets<Image>,
    font: FontSource,
) {
    crate::status_screen::spawn_status_screen(commands, camera, scene, images, font.clone());

    let mut node = absolute_node();
    node.width = Val::Percent(100.0);
    node.bottom = Val::Percent(0.0);
    node.height = Val::Percent(STATUS_FALLBACK_HEIGHT_PERCENT);
    node.justify_content = JustifyContent::FlexStart;
    node.align_items = AlignItems::FlexStart;
    node.padding = UiRect::all(Val::Percent(STATUS_INSET_PERCENT));
    commands
        .spawn((node, UiTargetCamera(camera), StatusMessageRoot))
        .with_child((
            Text::default(),
            TextFont::from(font).with_font_size(FontSize::Px(STATUS_FONT_SIZE_PX)),
            TextColor(Color::WHITE),
            TextLayout::justify(Justify::Left),
            StatusMessageText,
        ));
}

/// Updates active localized status messages from the mission flow HUD snapshot.
pub(crate) fn update_status_hud(
    gameplay: Option<Res<ViewerGameplay>>,
    mut root: Query<StatusMessageRootQuery, bevy::prelude::With<StatusMessageRoot>>,
    mut text: Query<&mut Text, bevy::prelude::With<StatusMessageText>>,
) {
    let _span = tracing::trace_span!("host_status_hud").entered();
    let Some(gameplay) = gameplay.as_deref() else {
        set_hud_text(
            &mut root,
            &mut text,
            String::new(),
            Val::Percent(STATUS_FALLBACK_HEIGHT_PERCENT),
        );

        return;
    };
    let session = &gameplay.session;
    let bar_height = letterbox_bar_height(session.cutscene_camera_pose());
    let strip_height = if bar_height > 0.01 {
        bar_height
    } else {
        STATUS_FALLBACK_HEIGHT_PERCENT
    };
    let target_height = Val::Percent(strip_height);
    let mut lines = Vec::new();

    for message in session
        .flow_hud()
        .messages
        .iter()
        .filter(|message| message.sent && !message.finished_display && message.cutscene_message)
    {
        let rendered = session.status_message_text(&message.label);

        if !rendered.trim().is_empty() {
            lines.push(rendered);
        }
    }

    set_hud_text(&mut root, &mut text, lines.join("\n"), target_height);
}

/// Applies subtitle text and the active bottom strip height.
fn set_hud_text(
    root: &mut Query<StatusMessageRootQuery, bevy::prelude::With<StatusMessageRoot>>,
    text: &mut Query<&mut Text, bevy::prelude::With<StatusMessageText>>,
    rendered: String,
    height: Val,
) {
    let target = if rendered.is_empty() {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };

    for mut item in root.iter_mut() {
        if *item.visibility != target {
            *item.visibility = target;
        }

        if item.node.height != height {
            item.node.height = height;
        }
    }

    for mut node in text.iter_mut() {
        if node.0 != rendered {
            node.0.clone_from(&rendered);
        }
    }
}
