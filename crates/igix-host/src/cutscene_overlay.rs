//! Script-driven cutscene letterbox, camera filter and handheld overlay UI.

use bevy::image::Image;
use bevy::prelude::{
    Assets, BackgroundColor, BorderColor, Color, Commands, Component, Entity, Node, PositionType,
    Query, Res, Text, TextColor, TextFont, UiRect, UiTargetCamera, UiTransform, Val, Val2,
    Visibility, With, px,
};
use bevy::text::{FontSize, FontSource};
use igix_gameplay::flow::{CutsceneCameraPose, CutsceneFilterMode};

use crate::cutscene_filter::{
    CutsceneFilterAsset, CutsceneFilterMaterial, band_label_text, band_label_visible,
    filter_layer_visible, handicam_timecode,
};
use crate::cutscene_overlay_metrics::{handicam_text_translation, overlay_font_size_px};
use crate::gameplay::ViewerGameplay;
use crate::ui::{absolute_node, full_screen_node, full_width_node};

/// Handheld timestamp right anchor in display-width percent.
const HANDICAM_TEXT_RIGHT_ANCHOR_PERCENT: f32 = 90.0;

/// Handheld timestamp bottom anchor in display-height percent.
const HANDICAM_TEXT_BOTTOM_ANCHOR_PERCENT: f32 = 80.0;

/// Handheld corner bracket fractions from the active display edges.
const HANDICAM_X_FRACTION: f32 = 10.0;

/// Handheld timetable vertical fractions from the active display edges.
const HANDICAM_Y_TOP_FRACTION: f32 = 20.0;

/// Handheld timetable vertical fraction from the bottom display edge.
const HANDICAM_Y_BOTTOM_FRACTION: f32 = 20.0;

/// Handheld corner bracket arm length in logical pixels.
const HANDICAM_CORNER_LENGTH_PX: f32 = 50.0;

/// Handheld corner bracket thickness in logical pixels.
const HANDICAM_CORNER_BORDER_PX: f32 = 2.0;

/// Band filter label left anchor in display-width percent.
const BAND_LABEL_X_PERCENT: f32 = 90.0;

/// Band filter label top anchor in display-height percent.
const BAND_LABEL_Y_PERCENT: f32 = 20.0;

/// Band filter label left offset from the reference overlay configuration.
const BAND_LABEL_OFFSET_X_PX: f32 = -50.0;

/// Reference overlay text grey byte used by band and handicam labels.
const FILTER_LABEL_GREY: u8 = 100;

/// Visible letterbox threshold in screen percent.
const LETTERBOX_VISIBLE_PERCENT: f32 = 0.01;

/// Inset of the binocular overlay mask from the non-letterbox viewport edges.
const BINOCULAR_INSET_PERCENT: f32 = 8.0;

/// Binocular mask border width in logical pixels.
const BINOCULAR_BORDER_PX: f32 = 6.0;

/// Builds the reference grey filter label colour using the 1/128 primitive scale.
pub(crate) fn filter_label_color() -> Color {
    let grey = f32::from(FILTER_LABEL_GREY) / 128.0;

    Color::linear_rgb(grey, grey, grey)
}

/// One corner of the handheld viewfinder bracket frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HandicamCorner {
    /// Top-left viewfinder corner.
    TopLeft,

    /// Top-right viewfinder corner.
    TopRight,

    /// Bottom-left viewfinder corner.
    BottomLeft,

    /// Bottom-right viewfinder corner.
    BottomRight,
}

/// Component identifying one cutscene overlay UI part.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CutsceneOverlayPart {
    /// Full-screen scanline, band or handicam filter layer.
    Filter,

    /// One handheld viewfinder corner bracket.
    HandicamCorner {
        /// Corner identifier.
        corner: HandicamCorner,
    },

    /// Handheld timestamp text node.
    HandicamText,

    /// Top letterbox bar.
    LetterboxTop,

    /// Bottom letterbox bar.
    LetterboxBottom,

    /// Scripted binocular overlay frame mask.
    Binocular,
}

/// Marker for the handheld timestamp text entity.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct CutsceneHandicamText;

/// Marker for the band-filter `CAMERA N` label entity.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct CutsceneBandLabel;

/// Marker for the root node of the cutscene overlay subtree.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct CutsceneOverlayRoot;

/// Spawns the hidden cutscene overlay subtree for the viewer camera.
pub(crate) fn spawn_cutscene_overlay(
    commands: &mut Commands,
    camera: Entity,
    materials: &mut Assets<CutsceneFilterMaterial>,
    images: &mut Assets<Image>,
    display_height: u32,
    font: FontSource,
) {
    let line_data = images.add(crate::cutscene_filter_line::line_table_image(
        display_height,
    ));
    let material = materials.add(CutsceneFilterMaterial::new(line_data.clone()));
    let overlay_font_size = overlay_font_size_px();

    commands.insert_resource(CutsceneFilterAsset {
        material: material.clone(),
        line_data,
    });
    commands
        .spawn((
            full_screen_node(),
            UiTargetCamera(camera),
            CutsceneOverlayRoot,
        ))
        .with_children(|root| {
            root.spawn((
                bevy::prelude::MaterialNode(material),
                full_screen_node(),
                Visibility::Hidden,
                CutsceneOverlayPart::Filter,
            ));
            spawn_handicam(root, font.clone(), overlay_font_size);
            spawn_band_label(root, font, overlay_font_size);
            spawn_binocular_mask(root);
            spawn_letterbox_bar(root, true);
            spawn_letterbox_bar(root, false);
        });
}

/// Builds the reference grey text components shared by cutscene overlay labels.
fn overlay_label_text(font: FontSource, overlay_font_size: f32) -> (Text, TextFont, TextColor) {
    (
        Text::default(),
        TextFont::from(font).with_font_size(FontSize::Px(overlay_font_size)),
        TextColor(filter_label_color()),
    )
}

/// Spawns the handheld corner brackets and timestamp text.
fn spawn_handicam(
    root: &mut bevy::prelude::ChildSpawnerCommands<'_>,
    font: FontSource,
    overlay_font_size: f32,
) {
    for corner in [
        HandicamCorner::TopLeft,
        HandicamCorner::TopRight,
        HandicamCorner::BottomLeft,
        HandicamCorner::BottomRight,
    ] {
        spawn_handicam_corner(root, corner);
    }

    root.spawn((
        overlay_label_text(font, overlay_font_size),
        Node {
            left: Val::Percent(HANDICAM_TEXT_RIGHT_ANCHOR_PERCENT),
            top: Val::Percent(HANDICAM_TEXT_BOTTOM_ANCHOR_PERCENT),
            ..absolute_node()
        },
        UiTransform::from_translation(handicam_text_translation()),
        Visibility::Hidden,
        CutsceneHandicamText,
        CutsceneOverlayPart::HandicamText,
    ));
}

/// Spawns one handheld viewfinder corner bracket.
fn spawn_handicam_corner(
    root: &mut bevy::prelude::ChildSpawnerCommands<'_>,
    corner: HandicamCorner,
) {
    let mut node = absolute_node();

    node.width = px(HANDICAM_CORNER_LENGTH_PX);
    node.height = px(HANDICAM_CORNER_LENGTH_PX);

    let edge = px(HANDICAM_CORNER_BORDER_PX);
    let zero = px(0.0);

    node.border = match corner {
        HandicamCorner::TopLeft => {
            node.left = Val::Percent(HANDICAM_X_FRACTION);
            node.top = Val::Percent(HANDICAM_Y_TOP_FRACTION);

            UiRect::new(edge, zero, edge, zero)
        }
        HandicamCorner::TopRight => {
            node.right = Val::Percent(HANDICAM_X_FRACTION);
            node.top = Val::Percent(HANDICAM_Y_TOP_FRACTION);

            UiRect::new(zero, edge, edge, zero)
        }
        HandicamCorner::BottomLeft => {
            node.left = Val::Percent(HANDICAM_X_FRACTION);
            node.bottom = Val::Percent(HANDICAM_Y_BOTTOM_FRACTION);

            UiRect::new(edge, zero, zero, edge)
        }
        HandicamCorner::BottomRight => {
            node.right = Val::Percent(HANDICAM_X_FRACTION);
            node.bottom = Val::Percent(HANDICAM_Y_BOTTOM_FRACTION);

            UiRect::new(zero, edge, zero, edge)
        }
    };

    root.spawn((
        node,
        BorderColor::all(Color::WHITE),
        Visibility::Hidden,
        CutsceneOverlayPart::HandicamCorner { corner },
    ));
}

/// Spawns the band-filter `CAMERA N` text label.
fn spawn_band_label(
    root: &mut bevy::prelude::ChildSpawnerCommands<'_>,
    font: FontSource,
    overlay_font_size: f32,
) {
    root.spawn((
        overlay_label_text(font, overlay_font_size),
        Node {
            left: Val::Percent(BAND_LABEL_X_PERCENT),
            top: Val::Percent(BAND_LABEL_Y_PERCENT),
            ..absolute_node()
        },
        UiTransform::from_translation(Val2::px(BAND_LABEL_OFFSET_X_PX, 0.0)),
        Visibility::Hidden,
        CutsceneBandLabel,
    ));
}

/// Spawns the hidden scripted binocular viewport mask frame.
fn spawn_binocular_mask(root: &mut bevy::prelude::ChildSpawnerCommands<'_>) {
    root.spawn((
        Node {
            left: Val::Percent(BINOCULAR_INSET_PERCENT),
            right: Val::Percent(BINOCULAR_INSET_PERCENT),
            top: Val::Percent(BINOCULAR_INSET_PERCENT),
            bottom: Val::Percent(BINOCULAR_INSET_PERCENT),
            border: UiRect::all(px(BINOCULAR_BORDER_PX)),
            ..absolute_node()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.22)),
        BorderColor::all(Color::srgba(0.0, 0.0, 0.0, 0.72)),
        Visibility::Hidden,
        CutsceneOverlayPart::Binocular,
    ));
}

/// Spawns one top or bottom letterbox bar.
fn spawn_letterbox_bar(root: &mut bevy::prelude::ChildSpawnerCommands<'_>, top: bool) {
    let mut node = full_width_node();
    node.position_type = PositionType::Absolute;

    if top {
        node.top = Val::Percent(0.0);
    } else {
        node.bottom = Val::Percent(0.0);
    }

    let part = if top {
        CutsceneOverlayPart::LetterboxTop
    } else {
        CutsceneOverlayPart::LetterboxBottom
    };

    root.spawn((
        node,
        BackgroundColor(Color::BLACK),
        Visibility::Hidden,
        part,
    ));
}

/// Updates letterbox, filter and handheld overlays from active state.
pub(crate) fn update_cutscene_overlay(
    gameplay: Option<Res<ViewerGameplay>>,
    mut parts: Query<(&CutsceneOverlayPart, &mut Node, &mut Visibility)>,
    mut handicap_text: Query<&mut Text, With<CutsceneHandicamText>>,
) {
    let _span = tracing::trace_span!("host_cutscene_overlay").entered();
    let pose = gameplay
        .as_deref()
        .and_then(|gameplay| gameplay.session.cutscene_camera_pose());
    let bar_height = letterbox_bar_height(pose);
    let binocular = gameplay
        .as_deref()
        .is_some_and(|gameplay| gameplay.session.binocular_overlay_visible());

    let context = OverlayContext {
        pose,
        bar_height,
        binocular,
    };

    for (part, mut node, mut visibility) in &mut parts {
        update_overlay_part(*part, &context, &mut node, &mut visibility);
    }

    update_handicam_text(&mut handicap_text, pose);
}

/// Read-only frame state shared by all overlay part updates.
struct OverlayContext {
    /// Active cutscene camera pose, when a cutscene is playing.
    pose: Option<CutsceneCameraPose>,

    /// Letterbox bar height in screen-height percentage per side.
    bar_height: f32,

    /// Whether the scripted binocular overlay is active.
    binocular: bool,
}

/// Updates one overlay part's layout and visibility from the active pose.
fn update_overlay_part(
    part: CutsceneOverlayPart,
    context: &OverlayContext,
    node: &mut Node,
    visibility: &mut Visibility,
) {
    let pose = context.pose;
    let bar_height = context.bar_height;

    match part {
        CutsceneOverlayPart::LetterboxTop | CutsceneOverlayPart::LetterboxBottom => {
            node.height = Val::Percent(bar_height);

            let target = visibility_for(bar_height > LETTERBOX_VISIBLE_PERCENT);
            set_visibility(visibility, target);
        }
        CutsceneOverlayPart::Filter => {
            let visible = viewport_height_percent(bar_height);

            set_percent(&mut node.top, bar_height);
            set_percent(&mut node.height, visible);
            set_visibility(visibility, visibility_for(filter_layer_visible(pose)));
        }
        CutsceneOverlayPart::HandicamCorner { .. } | CutsceneOverlayPart::HandicamText => {
            let target = visibility_for(
                pose.is_some_and(|pose| pose.filter_mode == CutsceneFilterMode::Handicam),
            );
            set_visibility(visibility, target);
        }
        CutsceneOverlayPart::Binocular => {
            let top = viewport_inset_percent(bar_height, BINOCULAR_INSET_PERCENT);

            set_percent(&mut node.top, top);
            set_percent(&mut node.bottom, top);
            set_visibility(visibility, visibility_for(context.binocular));
        }
    }
}

/// Returns the active non-letterbox viewport height in screen percent.
fn viewport_height_percent(bar_height: f32) -> f32 {
    (100.0 - 2.0 * bar_height).max(0.0)
}

/// Positions content by an inset percentage inside the active non-letterbox viewport.
fn viewport_inset_percent(bar_height: f32, inset_percent: f32) -> f32 {
    bar_height + viewport_height_percent(bar_height) * inset_percent / 100.0
}

/// Writes one percentage length only when changed.
fn set_percent(value: &mut Val, percent: f32) {
    let target = Val::Percent(percent);

    if *value != target {
        *value = target;
    }
}

/// Updates the handheld timecode text while the handheld filter is active.
fn update_handicam_text(
    handicap_text: &mut Query<&mut Text, With<CutsceneHandicamText>>,
    pose: Option<CutsceneCameraPose>,
) {
    let Some(pose) = pose else {
        return;
    };

    if pose.filter_mode != CutsceneFilterMode::Handicam {
        return;
    }

    let rendered = handicam_timecode(pose.playback_seconds);

    for mut text in handicap_text.iter_mut() {
        if text.0 != rendered {
            text.0.clone_from(&rendered);
        }
    }
}

/// Updates the band-filter mode label from the active engine mode counter.
pub(crate) fn update_cutscene_band_label(
    gameplay: Option<Res<ViewerGameplay>>,
    mut band_label: Query<(&mut Text, &mut Visibility), With<CutsceneBandLabel>>,
) {
    let _span = tracing::trace_span!("host_cutscene_band_label").entered();
    let pose = gameplay
        .as_deref()
        .and_then(|gameplay| gameplay.session.cutscene_camera_pose());
    let visible = band_label_visible(pose);
    let rendered = pose.filter(|_| visible).map(|pose| band_label_text(&pose));

    for (mut text, mut visibility) in band_label.iter_mut() {
        set_visibility(&mut visibility, visibility_for(visible));

        if let Some(rendered) = &rendered
            && text.0 != *rendered
        {
            text.0.clone_from(rendered);
        }
    }
}

/// Returns letterbox bar height as a screen-height percentage per side.
pub(crate) fn letterbox_bar_height(pose: Option<CutsceneCameraPose>) -> f32 {
    let viewport = pose
        .map_or(1.0, |pose| pose.viewport_height_factor as f32)
        .clamp(0.05, 1.0);

    (1.0 - viewport) * 50.0
}

/// Maps a boolean active state to UI visibility.
fn visibility_for(active: bool) -> Visibility {
    if active {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

/// Writes a visibility state only when it changes.
fn set_visibility(visibility: &mut Visibility, target: Visibility) {
    if *visibility != target {
        *visibility = target;
    }
}
