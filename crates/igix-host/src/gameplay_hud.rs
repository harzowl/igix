//! Retail bottom-left health silhouette and bottom-right weapon HUD.

use crate::runtime::startup::hud_text_shadow;
use bevy::ecs::query::{QueryData, QueryFilter};
use bevy::image::Image;
use bevy::math::{Rect, Vec2};
use bevy::prelude::{
    AlignItems, Assets, Commands, Component, Entity, ImageNode, JustifyContent, Node,
    NodeImageMode, Query, Res, Text, TextColor, TextFont, UiTargetCamera, Val, Visibility, With,
    Without, px,
};
use bevy::text::{FontSize, FontSource, Justify, TextLayout};
use bevy::ui::{UiTransform, Val2};
use igix_gameplay::definitions::{AmmoDisplayType, SightDisplayType};
use igix_gameplay::player::WeaponHud;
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

/// Horizontal inset of the bottom-right weapon HUD in logical pixels.
const WEAPON_HUD_RIGHT_PX: f32 = 24.0;

/// Vertical inset of the bottom-right weapon HUD in logical pixels.
const WEAPON_HUD_BOTTOM_PX: f32 = 20.0;

/// Weapon HUD font size in logical pixels.
const WEAPON_HUD_FONT_SIZE_PX: f32 = 22.0;

/// Marker for the bottom-right active weapon and ammo text.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct WeaponHudText;

/// Marker for the centered crosshair layer controlled by sight display mode.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct WeaponCrosshair;

/// Crosshair glyph font size in logical pixels.
const CROSSHAIR_FONT_SIZE_PX: f32 = 26.0;

/// Selects the gameplay HUD root while excluding the cropped health fill sprite.
#[derive(QueryFilter)]
pub(crate) struct GameplayHudRootFilter {
    /// Restricts updates to entities carrying the HUD root marker.
    pub(crate) root: With<GameplayHudRoot>,

    /// Keeps the health fill sprite out of root visibility updates.
    pub(crate) without_fill: Without<HealthBarFill>,
}

/// Selects crosshair glyphs disjoint from root and health-fill visibility queries.
#[derive(QueryFilter)]
pub(crate) struct WeaponCrosshairFilter {
    /// Restricts updates to entities carrying the crosshair marker.
    pub(crate) crosshair: With<WeaponCrosshair>,

    /// Keeps the HUD root out of crosshair visibility updates.
    pub(crate) without_root: Without<GameplayHudRoot>,

    /// Keeps the health fill sprite out of crosshair visibility updates.
    pub(crate) without_fill: Without<HealthBarFill>,
}

/// Mutable health fill components driven by the clamped player health ratio.
#[derive(QueryData)]
#[query_data(mutable)]
pub(crate) struct HealthFillQuery {
    /// Cropped fill node sized from the clamped health fraction.
    pub(crate) node: &'static mut Node,

    /// Fill sprite image and source crop rectangle.
    pub(crate) image: &'static mut ImageNode,

    /// Fill sprite translation relative to the fixed health anchor.
    pub(crate) transform: &'static mut UiTransform,

    /// Visibility hidden when player health reaches zero.
    pub(crate) visibility: &'static mut Visibility,
}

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

impl HealthFillLayout {
    /// Computes the cropped fill quad layout matching the recovered draw formula.
    #[must_use]
    pub(crate) fn new(health: f32) -> Self {
        let health = health.clamp(0.0, 1.0);
        let height = HEALTH_FILL_HEIGHT * health;

        Self {
            height,
            rect_top: HEALTH_FILL_HEIGHT - height,
            translation: Vec2::new(
                -HEALTH_BAR_ANCHOR_OFFSET - HEALTH_FILL_WIDTH * 0.5,
                HEALTH_FILL_HEIGHT * 0.5 - HEALTH_BAR_ANCHOR_OFFSET - HEALTH_FILL_HEIGHT * health,
            ),
        }
    }
}

/// Spawns the gameplay HUD layer with health sprites and weapon status text.
pub(crate) fn spawn_gameplay_hud(
    commands: &mut Commands,
    camera: Entity,
    scene: &RenderSceneData,
    images: &mut Assets<Image>,
    font: FontSource,
) {
    let crosshair = scene
        .hud_sprites()
        .and_then(|sprites| sprites.crosshair.as_ref())
        .map(|image| images.add(image.clone()));
    let sprites = scene.hud_sprites().map(|sprites| {
        (
            images.add(sprites.background.clone()),
            images.add(sprites.fill.clone()),
        )
    });
    let metrics = HealthFillLayout::new(1.0);

    commands
        .spawn((
            Node {
                ..crate::ui::full_screen_node()
            },
            UiTargetCamera(camera),
            GameplayHudRoot,
        ))
        .with_children(|root| {
            if let Some((background, fill)) = sprites {
                spawn_health_background(root, background);
                spawn_health_fill(root, fill, metrics);
            }

            spawn_weapon_text(root, font.clone());
            spawn_weapon_crosshair(root, font, crosshair);
        });
}

/// Spawns the centered sight crosshair toggled by loaded weapon metadata.
pub(crate) fn spawn_weapon_crosshair(
    root: &mut bevy::prelude::ChildSpawnerCommands<'_>,
    font: FontSource,
    sprite: Option<bevy::prelude::Handle<Image>>,
) {
    root.spawn((
        Node {
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..crate::ui::full_screen_node()
        },
        Visibility::Hidden,
        WeaponCrosshair,
    ))
    .with_children(|center| {
        if let Some(image) = sprite {
            center.spawn(ImageNode::new(image));
        } else {
            center.spawn((
                Text::new("+"),
                TextFont::from(font).with_font_size(FontSize::Px(CROSSHAIR_FONT_SIZE_PX)),
                TextColor(bevy::prelude::Color::WHITE),
                hud_text_shadow(),
            ));
        }
    });
}

/// Spawns the bottom-right active weapon name and ammunition text.
fn spawn_weapon_text(root: &mut bevy::prelude::ChildSpawnerCommands<'_>, font: FontSource) {
    root.spawn(Node {
        right: px(WEAPON_HUD_RIGHT_PX),
        bottom: px(WEAPON_HUD_BOTTOM_PX),
        ..crate::ui::absolute_node()
    })
    .with_child((
        Text::default(),
        TextFont::from(font).with_font_size(FontSize::Px(WEAPON_HUD_FONT_SIZE_PX)),
        TextColor(bevy::prelude::Color::WHITE),
        TextLayout::justify(Justify::Right),
        hud_text_shadow(),
        WeaponHudText,
    ));
}

/// Formats one weapon HUD snapshot into display lines.
#[must_use]
pub(crate) fn weapon_hud_text(weapon: &WeaponHud) -> String {
    let Some(ammo) = weapon_ammo_line(weapon) else {
        return weapon.name.clone();
    };

    format!("{}\n{ammo}", weapon.name)
}

/// Formats the ammunition line selected by the loaded display mode.
fn weapon_ammo_line(weapon: &WeaponHud) -> Option<String> {
    let body = match weapon.ammo_display {
        AmmoDisplayType::None => return None,
        AmmoDisplayType::Clip => {
            format!("{} / {}", weapon.clip.max(0), weapon.reserve.unwrap_or(0))
        }
        AmmoDisplayType::Normal
        | AmmoDisplayType::Barrel
        | AmmoDisplayType::Shell
        | AmmoDisplayType::Grenade => weapon.reserve.unwrap_or(weapon.clip.max(0)).to_string(),
    };

    match weapon.ammo_display_name.as_deref() {
        Some(name) if !name.is_empty() => Some(format!("{name} {body}")),
        _ => Some(body),
    }
}

/// Reports whether loaded sight metadata requests a crosshair.
#[must_use]
pub(crate) fn weapon_crosshair_visible(weapon: &WeaponHud) -> bool {
    weapon.sight_display == SightDisplayType::Crosshair
}

/// Spawns the fixed green ring, bracket and tick-guide sprite.
fn spawn_health_background(
    root: &mut bevy::prelude::ChildSpawnerCommands<'_>,
    background: bevy::prelude::Handle<Image>,
) {
    root.spawn((
        ImageNode::new(background).with_mode(NodeImageMode::Stretch),
        Node {
            left: Val::Percent(HEALTH_X_PERCENT),
            top: Val::Percent(HEALTH_Y_PERCENT),
            width: px(HEALTH_BACKGROUND_WIDTH),
            height: px(HEALTH_BACKGROUND_HEIGHT),
            ..crate::ui::absolute_node()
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
            left: Val::Percent(HEALTH_X_PERCENT),
            top: Val::Percent(HEALTH_Y_PERCENT),
            width: px(HEALTH_FILL_WIDTH),
            height: px(metrics.height),
            ..crate::ui::absolute_node()
        },
        UiTransform::from_translation(Val2::px(metrics.translation.x, metrics.translation.y)),
        Visibility::Inherited,
        HealthBarFill,
    ));
}

/// Updates the cropped health silhouette from the active player health ratio.
pub(crate) fn update_gameplay_hud(
    gameplay: Option<Res<ViewerGameplay>>,
    mut root: Query<&mut Visibility, GameplayHudRootFilter>,
    mut fill: Query<HealthFillQuery, With<HealthBarFill>>,
    mut weapon_text: Query<&mut Text, With<WeaponHudText>>,
    mut crosshair: Query<&mut Visibility, WeaponCrosshairFilter>,
) {
    let _span = tracing::trace_span!("host_gameplay_hud").entered();
    let session = gameplay.as_deref().map(|gameplay| &gameplay.session);
    let weapon = session.and_then(|session| session.player_weapon_hud());

    sync_hud_root_visibility(&mut root, session);

    let health = session
        .map(|session| session.health().clamp(0.0, 1.0))
        .unwrap_or(1.0);
    let weapon_rendered = weapon.as_ref().map(weapon_hud_text).unwrap_or_default();
    let crosshair_visible = weapon.as_ref().is_some_and(weapon_crosshair_visible);
    update_health_fill(&mut fill, health);
    update_weapon_hud_text(&mut weapon_text, &weapon_rendered);
    update_weapon_crosshair(&mut crosshair, crosshair_visible);
}

/// Applies loaded sight visibility to every centered crosshair layer.
pub(crate) fn update_weapon_crosshair(
    crosshair: &mut Query<&mut Visibility, WeaponCrosshairFilter>,
    visible: bool,
) {
    let target = if visible {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };

    for mut visibility in crosshair.iter_mut() {
        if *visibility != target {
            *visibility = target;
        }
    }
}

/// Applies one clamped health ratio to every health-fill sprite entity.
fn update_health_fill(fill: &mut Query<HealthFillQuery, With<HealthBarFill>>, health: f32) {
    let metrics = HealthFillLayout::new(health);
    let target_height = px(metrics.height);
    let target_rect = Rect::new(0.0, metrics.rect_top, HEALTH_FILL_WIDTH, HEALTH_FILL_HEIGHT);
    let target_translation = Val2::px(metrics.translation.x, metrics.translation.y);
    let target_visibility = if health <= 0.0 {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };

    for mut item in &mut *fill {
        if item.node.height != target_height {
            item.node.height = target_height;
        }

        if item.image.rect != Some(target_rect) {
            item.image.rect = Some(target_rect);
        }

        if item.transform.translation != target_translation {
            item.transform.translation = target_translation;
        }

        if *item.visibility != target_visibility {
            *item.visibility = target_visibility;
        }
    }
}

/// Applies formatted weapon and ammunition text to every weapon HUD label.
fn update_weapon_hud_text(
    weapon_text: &mut Query<&mut Text, With<WeaponHudText>>,
    weapon_rendered: &str,
) {
    for mut text in &mut *weapon_text {
        if text.0 != weapon_rendered {
            text.0 = weapon_rendered.to_owned();
        }
    }
}

/// Hides the gameplay HUD while a scripted cutscene owns the viewport.
fn sync_hud_root_visibility(
    root: &mut Query<&mut Visibility, GameplayHudRootFilter>,
    session: Option<&igix_gameplay::GameplaySession>,
) {
    let target = if session.is_some_and(|session| session.cutscene_active()) {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };

    for mut visibility in root.iter_mut() {
        if *visibility != target {
            *visibility = target;
        }
    }
}
