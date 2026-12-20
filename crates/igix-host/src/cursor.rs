//! Retail pointer sprite rendered as the in-game software cursor.

use bevy::asset::Assets;
use bevy::image::Image;
use bevy::math::Vec2;
use bevy::prelude::{
    Commands, Component, Entity, GlobalZIndex, ImageNode, Node, NodeImageMode, PositionType, Query,
    Res, Single, UiTargetCamera, Visibility, Window, With, px,
};
use bevy::window::PrimaryWindow;
use igix_render::RenderSceneData;

use crate::runtime::ViewerState;

/// Retail cursor task horizontal draw offset from the pointer position.
pub(crate) const CURSOR_HOTSPOT_OFFSET_X: f32 = -2.0;

/// Retail cursor task vertical draw offset from the pointer position.
pub(crate) const CURSOR_HOTSPOT_OFFSET_Y: f32 = 0.0;

/// Global UI depth keeping the cursor above menus, HUD and boot overlays.
const CURSOR_Z_INDEX: i32 = 1000;

/// Marker for the movable retail pointer image node.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct GameCursor;

/// Computes the sprite top-left position from the logical pointer position.
#[must_use]
pub(crate) fn cursor_sprite_origin(cursor: Option<Vec2>) -> Option<Vec2> {
    cursor.map(|position| {
        Vec2::new(
            position.x + CURSOR_HOTSPOT_OFFSET_X,
            position.y + CURSOR_HOTSPOT_OFFSET_Y,
        )
    })
}

/// Spawns the hidden retail pointer node when the scene carries its image.
pub(crate) fn spawn_game_cursor(
    commands: &mut Commands,
    camera: Entity,
    scene: &RenderSceneData,
    images: &mut Assets<Image>,
) {
    let Some(image) = scene.cursor_image() else {
        return;
    };
    let size = image.texture_descriptor.size;
    let handle = images.add(image.clone());

    commands.spawn((
        ImageNode::new(handle).with_mode(NodeImageMode::Stretch),
        Node {
            position_type: PositionType::Absolute,
            left: px(0.0),
            top: px(0.0),
            width: px(size.width as f32),
            height: px(size.height as f32),
            ..Node::default()
        },
        GlobalZIndex(CURSOR_Z_INDEX),
        UiTargetCamera(camera),
        Visibility::Hidden,
        GameCursor,
    ));
}

/// Tracks the logical pointer position and capture state on the pointer node.
pub(crate) fn update_game_cursor(
    window: Single<&Window, With<PrimaryWindow>>,
    state: Res<ViewerState>,
    mut cursor: Query<(&mut Node, &mut Visibility), With<GameCursor>>,
) {
    for (mut node, mut visibility) in &mut cursor {
        if !state.software_cursor_visible() {
            *visibility = Visibility::Hidden;

            continue;
        }

        let Some(origin) = cursor_sprite_origin(window.cursor_position()) else {
            *visibility = Visibility::Hidden;

            continue;
        };

        node.left = px(origin.x);
        node.top = px(origin.y);
        *visibility = Visibility::Inherited;
    }
}
