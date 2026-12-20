//! Retail bottom-left health silhouette HUD drawn from decoded status sprites.

use bevy::image::Image;
use bevy::math::{Rect, Vec2};
use bevy::prelude::{
    Assets, Commands, Component, Entity, ImageNode, Node, NodeImageMode, PositionType, Query, Res,
    UiTargetCamera, Val, Visibility, With, px,
};
use bevy::ui::{UiTransform, Val2};
use igix_render::RenderSceneData;

use crate::gameplay::ViewerGameplay;

/// Horizontal screen fraction of the retail health anchor (6.25% width).
const HEALTH_X_PERCENT: f32 = 6.25;

/// Vertical screen fraction of the retail health anchor (89.58333% height).
const HEALTH_Y_PERCENT: f32 = 89.583_336;

/// Green silhouette background sprite width in source pixels.
const HEALTH_BACKGROUND_WIDTH: f32 = 64.0;

/// Green silhouette background sprite height in source pixels.
const HEALTH_BACKGROUND_HEIGHT: f32 = 78.0;

/// Orange striped health fill sprite width in source pixels.
const HEALTH_FILL_WIDTH: f32 = 23.0;

/// Orange striped health fill sprite height in source pixels.
const HEALTH_FILL_HEIGHT: f32 = 70.0;

/// Offset applied to the bar anchor before centering the fill quad.
const HEALTH_BAR_ANCHOR_OFFSET: f32 = 2.0;

/// Marker for the full-screen gameplay HUD layer.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct GameplayHudRoot;

/// Marker for the cropped orange striped health figure image node.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct HealthBarFill;

/// Computed layout for the health figure at one clamped health fraction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HealthFillLayout {
    /// Visible cropped figure height in logical pixels.
    pub height: f32,

    /// Source-image top crop coordinate in pixels.
    pub rect_top: f32,

    /// UI translation relative to the fixed percentage anchor.
    pub translation: Vec2,
}

/// Computes the cropped fill quad layout matching the recovered draw formula.
#[must_use]
pub(crate) fn health_fill_layout(health: f32) -> HealthFillLayout {
    let health = health.clamp(0.0, 1.0);
    let height = HEALTH_FILL_HEIGHT * health;

    HealthFillLayout {
        height,
        rect_top: HEALTH_FILL_HEIGHT - height,
        translation: Vec2::new(
            -HEALTH_BAR_ANCHOR_OFFSET - HEALTH_FILL_WIDTH * 0.5,
            HEALTH_FILL_HEIGHT * 0.5 - HEALTH_BAR_ANCHOR_OFFSET - HEALTH_FILL_HEIGHT * health,
        ),
    }
}

/// Spawns the retail health silhouette overlay when decoded sprites exist.
pub(crate) fn spawn_gameplay_hud(
    commands: &mut Commands,
    camera: Entity,
    scene: &RenderSceneData,
    images: &mut Assets<Image>,
) {
    let Some(sprites) = scene.hud_sprites() else {
        return;
    };

    let background = images.add(sprites.background.clone());
    let fill = images.add(sprites.fill.clone());
    let metrics = health_fill_layout(1.0);

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..Node::default()
            },
            UiTargetCamera(camera),
            GameplayHudRoot,
        ))
        .with_children(|root| {
            spawn_health_background(root, background);
            spawn_health_fill(root, fill, metrics);
        });
}

/// Spawns the fixed green ring, bracket and tick-guide sprite.
fn spawn_health_background(
    root: &mut bevy::prelude::ChildSpawnerCommands<'_>,
    background: bevy::prelude::Handle<Image>,
) {
    root.spawn((
        ImageNode::new(background).with_mode(NodeImageMode::Stretch),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(HEALTH_X_PERCENT),
            top: Val::Percent(HEALTH_Y_PERCENT),
            width: px(HEALTH_BACKGROUND_WIDTH),
            height: px(HEALTH_BACKGROUND_HEIGHT),
            ..Node::default()
        },
        UiTransform::from_translation(Val2::px(
            -HEALTH_BACKGROUND_WIDTH * 0.5,
            -HEALTH_BACKGROUND_HEIGHT * 0.5,
        )),
    ));
}

/// Spawns the orange striped figure cropped by the current health fraction.
fn spawn_health_fill(
    root: &mut bevy::prelude::ChildSpawnerCommands<'_>,
    fill: bevy::prelude::Handle<Image>,
    metrics: HealthFillLayout,
) {
    let image = ImageNode::new(fill)
        .with_mode(NodeImageMode::Stretch)
        .with_rect(Rect::new(
            0.0,
            metrics.rect_top,
            HEALTH_FILL_WIDTH,
            HEALTH_FILL_HEIGHT,
        ));

    root.spawn((
        image,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(HEALTH_X_PERCENT),
            top: Val::Percent(HEALTH_Y_PERCENT),
            width: px(HEALTH_FILL_WIDTH),
            height: px(metrics.height),
            ..Node::default()
        },
        UiTransform::from_translation(Val2::px(metrics.translation.x, metrics.translation.y)),
        Visibility::Inherited,
        HealthBarFill,
    ));
}

/// Updates the cropped health silhouette from the active player health ratio.
pub(crate) fn update_gameplay_hud(
    gameplay: Option<Res<ViewerGameplay>>,
    mut fill: Query<
        (&mut Node, &mut ImageNode, &mut UiTransform, &mut Visibility),
        With<HealthBarFill>,
    >,
) {
    let health = gameplay
        .map(|gameplay| gameplay.session.health().clamp(0.0, 1.0))
        .unwrap_or(1.0);
    let metrics = health_fill_layout(health);

    for (mut node, mut image, mut transform, mut visibility) in &mut fill {
        node.height = px(metrics.height);
        image.rect = Some(Rect::new(
            0.0,
            metrics.rect_top,
            HEALTH_FILL_WIDTH,
            HEALTH_FILL_HEIGHT,
        ));
        transform.translation = Val2::px(metrics.translation.x, metrics.translation.y);
        *visibility = if health <= 0.0 {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
}
