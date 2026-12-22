//! Script-driven cutscene letterbox, camera filter and handheld overlay UI.

use bevy::image::Image;
use bevy::prelude::{
    Assets, BackgroundColor, BorderColor, Color, Commands, Component, Entity, ImageNode, Node,
    NodeImageMode, PositionType, Query, Res, ResMut, Resource, Text, UiRect, UiTargetCamera,
    UiTransform, Val, Val2, Visibility, With, px,
};
use bevy::text::FontSource;
use igix_gameplay::flow::{CutsceneCameraPose, CutsceneFilterMode};
use igix_render::RenderSceneData;
use igix_world::BitmapFontScene;

use crate::cutscene_filter::{
    CutsceneFilterAnimation, CutsceneFilterAsset, CutsceneFilterMaterial, band_label_text,
    band_label_visible, filter_layer_visible, handicam_timecode,
};
use crate::cutscene_overlay_elements::{
    BandLabelQuery, BitmapLabelQuery, OverlayLabelText, OverlayPartQuery,
};
use crate::cutscene_overlay_metrics::{
    HANDICAM_FONT_HEIGHT_PX, HANDICAM_FONT_WIDTH_PX, overlay_font_size_px,
};
use crate::cutscene_overlay_text::{
    BitmapTextColor, BitmapTextStyle, RenderedBitmapText, transparent_label_image,
};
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

/// Handheld battery quad width as viewport-width percent.
const HANDICAM_BATTERY_WIDTH_VW: f32 = 7.0;

/// Handheld battery grid-column offset in logical pixels.
const HANDICAM_BATTERY_OFFSET_X_PX: f32 = 4.0;

/// Handheld battery grid-row offset in logical pixels.
const HANDICAM_BATTERY_OFFSET_Y_PX: f32 = 2.0;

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

    /// Handheld crossed-out battery indicator image node.
    HandicamBattery,

    /// Band-filter camera mode label node.
    BandLabel,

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

/// Marker for the handheld crossed-out battery indicator image node.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct CutsceneHandicamBattery;

/// Which retail camera-overlay label a bitmap label entity renders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CutsceneBitmapLabelKind {
    /// Handheld camera timestamp.
    Handicam,

    /// Band-filter `CAMERA N` caption.
    Band,
}

/// Base translation of one bitmap label from its anchored percentage position.
#[derive(Debug, Clone, Copy)]
pub(crate) struct BitmapLabelOffset {
    /// Horizontal translation in logical pixels.
    pub(crate) x: f32,

    /// Vertical translation in logical pixels.
    pub(crate) y: f32,
}

/// Percentage anchor and pixel offset used to spawn one bitmap label node.
#[derive(Debug, Clone, Copy)]
struct BitmapLabelAnchor {
    /// Left anchor in display-width percent.
    left_percent: f32,

    /// Top anchor in display-height percent.
    top_percent: f32,

    /// Pixel offset applied through the UI transform.
    offset: BitmapLabelOffset,
}

/// Per-entity cache for one bitmap-font overlay label image.
#[derive(Component, Debug)]
pub(crate) struct CutsceneBitmapLabel {
    /// Label kind selecting its source text rule.
    pub(crate) kind: CutsceneBitmapLabelKind,

    /// Base translation from the anchored percentage position in logical pixels.
    pub(crate) base_offset: BitmapLabelOffset,

    /// Last text rasterized into this label's image.
    pub(crate) rendered: String,
}

/// Resource holding the loaded retail bitmap font used by overlay labels.
#[derive(Resource, Debug, Clone)]
pub(crate) struct CutsceneOverlayFont {
    /// Decoded atlas, glyph table and character map.
    pub(crate) font: BitmapFontScene,
}

/// Spawns the hidden cutscene overlay subtree for the viewer camera.
pub(crate) fn spawn_cutscene_overlay(
    commands: &mut Commands,
    camera: Entity,
    scene: &RenderSceneData,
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
    let bitmap_font = scene.overlay_font();
    let handicam_label_image = bitmap_font.map(|_| images.add(transparent_label_image()));
    let band_label_image = bitmap_font.map(|_| images.add(transparent_label_image()));

    if let Some(font) = bitmap_font {
        commands.insert_resource(CutsceneOverlayFont { font: font.clone() });
    }

    commands.insert_resource(CutsceneFilterAsset {
        material: material.clone(),
        line_data,
    });
    spawn_overlay_root(
        commands,
        camera,
        scene,
        material,
        font,
        overlay_font_size,
        handicam_label_image,
        band_label_image,
        images,
    );
}

/// Spawns the overlay root and all fixed overlay child groups.
fn spawn_overlay_root(
    commands: &mut Commands,
    camera: Entity,
    scene: &RenderSceneData,
    material: bevy::prelude::Handle<CutsceneFilterMaterial>,
    font: FontSource,
    overlay_font_size: f32,
    handicam_label_image: Option<bevy::prelude::Handle<Image>>,
    band_label_image: Option<bevy::prelude::Handle<Image>>,
    images: &mut Assets<Image>,
) {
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
            spawn_handicam(
                root,
                font.clone(),
                overlay_font_size,
                handicam_label_image,
                scene.camera_battery_image(),
                images,
            );
            spawn_band_label(root, band_label_image, font, overlay_font_size);
            spawn_binocular_mask(root);
            spawn_letterbox_bar(root, true);
            spawn_letterbox_bar(root, false);
        });
}

/// Spawns the handheld corner brackets, battery indicator and timestamp text.
fn spawn_handicam(
    root: &mut bevy::prelude::ChildSpawnerCommands<'_>,
    font: FontSource,
    overlay_font_size: f32,
    bitmap_image: Option<bevy::prelude::Handle<Image>>,
    battery_image: Option<&Image>,
    images: &mut Assets<Image>,
) {
    for corner in [
        HandicamCorner::TopLeft,
        HandicamCorner::TopRight,
        HandicamCorner::BottomLeft,
        HandicamCorner::BottomRight,
    ] {
        spawn_handicam_corner(root, corner);
    }

    let anchor = BitmapLabelAnchor {
        left_percent: HANDICAM_TEXT_RIGHT_ANCHOR_PERCENT,
        top_percent: HANDICAM_TEXT_BOTTOM_ANCHOR_PERCENT,
        offset: BitmapLabelOffset {
            x: -HANDICAM_FONT_WIDTH_PX,
            y: -HANDICAM_FONT_HEIGHT_PX,
        },
    };

    if let Some(image) = bitmap_image {
        spawn_bitmap_label(
            root,
            image,
            CutsceneBitmapLabelKind::Handicam,
            CutsceneOverlayPart::HandicamText,
            anchor,
        );
    } else {
        spawn_fallback_label(
            root,
            font,
            overlay_font_size,
            anchor,
            (CutsceneHandicamText, CutsceneOverlayPart::HandicamText),
        );
    }

    spawn_handicam_battery_image(root, battery_image, images);
}

/// Spawns the optional retail handicam battery image node.
fn spawn_handicam_battery_image(
    root: &mut bevy::prelude::ChildSpawnerCommands<'_>,
    battery_image: Option<&Image>,
    images: &mut Assets<Image>,
) {
    let Some(battery) = battery_image else {
        return;
    };
    let size = battery.texture_descriptor.size;
    let aspect = if size.width > 0 {
        size.height as f32 / size.width as f32
    } else {
        0.5
    };
    let handle = images.add(battery.clone());

    spawn_handicam_battery(root, handle, aspect);
}

/// Builds one anchored absolute node for an overlay label entity.
fn label_node(anchor: BitmapLabelAnchor) -> Node {
    Node {
        left: Val::Percent(anchor.left_percent),
        top: Val::Percent(anchor.top_percent),
        ..absolute_node()
    }
}

/// Builds the pixel translation for one anchored overlay label entity.
fn label_transform(anchor: BitmapLabelAnchor) -> UiTransform {
    UiTransform::from_translation(Val2::px(anchor.offset.x, anchor.offset.y))
}

/// Spawns one retail bitmap-font label entity at its anchored position.
fn spawn_bitmap_label(
    root: &mut bevy::prelude::ChildSpawnerCommands<'_>,
    image: bevy::prelude::Handle<Image>,
    kind: CutsceneBitmapLabelKind,
    part: CutsceneOverlayPart,
    anchor: BitmapLabelAnchor,
) {
    root.spawn((
        ImageNode::new(image).with_mode(NodeImageMode::Stretch),
        label_node(anchor),
        label_transform(anchor),
        Visibility::Hidden,
        CutsceneBitmapLabel {
            kind,
            base_offset: anchor.offset,
            rendered: String::new(),
        },
        part,
    ));
}

/// Spawns a fallback text label node with an extra marker/part bundle.
fn spawn_fallback_label<B: bevy::prelude::Bundle>(
    root: &mut bevy::prelude::ChildSpawnerCommands<'_>,
    font: FontSource,
    overlay_font_size: f32,
    anchor: BitmapLabelAnchor,
    marker: B,
) {
    root.spawn((
        OverlayLabelText::new(font, overlay_font_size),
        label_node(anchor),
        label_transform(anchor),
        Visibility::Hidden,
        marker,
    ));
}

/// Spawns the crossed-out handicam battery indicator image node.
fn spawn_handicam_battery(
    root: &mut bevy::prelude::ChildSpawnerCommands<'_>,
    image: bevy::prelude::Handle<Image>,
    aspect: f32,
) {
    root.spawn((
        ImageNode::new(image)
            .with_mode(NodeImageMode::Stretch)
            .with_flip_y(),
        Node {
            left: Val::Percent(HANDICAM_X_FRACTION),
            top: Val::Percent(HANDICAM_Y_TOP_FRACTION),
            width: Val::Vw(HANDICAM_BATTERY_WIDTH_VW),
            height: Val::Vw(HANDICAM_BATTERY_WIDTH_VW * aspect),
            ..absolute_node()
        },
        UiTransform::from_translation(Val2::px(
            HANDICAM_BATTERY_OFFSET_X_PX,
            HANDICAM_BATTERY_OFFSET_Y_PX,
        )),
        Visibility::Hidden,
        CutsceneHandicamBattery,
        CutsceneOverlayPart::HandicamBattery,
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
    bitmap_image: Option<bevy::prelude::Handle<Image>>,
    font: FontSource,
    overlay_font_size: f32,
) {
    let anchor = BitmapLabelAnchor {
        left_percent: BAND_LABEL_X_PERCENT,
        top_percent: BAND_LABEL_Y_PERCENT,
        offset: BitmapLabelOffset {
            x: BAND_LABEL_OFFSET_X_PX,
            y: 0.0,
        },
    };

    if let Some(image) = bitmap_image {
        spawn_bitmap_label(
            root,
            image,
            CutsceneBitmapLabelKind::Band,
            CutsceneOverlayPart::BandLabel,
            anchor,
        );
    } else {
        spawn_fallback_label(
            root,
            font,
            overlay_font_size,
            anchor,
            (CutsceneBandLabel, CutsceneOverlayPart::BandLabel),
        );
    }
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
    animation: Res<CutsceneFilterAnimation>,
    mut parts: Query<OverlayPartQuery>,
    mut handicap_text: Query<&mut Text, With<CutsceneHandicamText>>,
    mut batteries: Query<&mut ImageNode, With<CutsceneHandicamBattery>>,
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
        band_label_visible: band_label_visible(pose),
    };

    for mut part in &mut parts {
        let overlay_part = *part.part;

        update_overlay_part(overlay_part, &context, &mut part.node, &mut part.visibility);
    }

    update_handicam_text(&mut handicap_text, pose);

    let battery_alpha = if pose.is_some_and(|pose| pose.filter_mode == CutsceneFilterMode::Handicam)
        && animation.handicam_battery_visible()
    {
        1.0
    } else {
        0.0
    };
    let target = Color::linear_rgba(1.0, 1.0, 1.0, battery_alpha);

    for mut image in &mut batteries {
        if image.color != target {
            image.color = target;
        }
    }
}

/// Read-only frame state shared by all overlay part updates.
struct OverlayContext {
    /// Active cutscene camera pose, when a cutscene is playing.
    pose: Option<CutsceneCameraPose>,

    /// Letterbox bar height in screen-height percentage per side.
    bar_height: f32,

    /// Whether the scripted binocular overlay is active.
    binocular: bool,

    /// Whether the band filter draws its `CAMERA N` label.
    band_label_visible: bool,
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
        CutsceneOverlayPart::HandicamCorner { .. }
        | CutsceneOverlayPart::HandicamText
        | CutsceneOverlayPart::HandicamBattery => {
            let target = visibility_for(
                pose.is_some_and(|pose| pose.filter_mode == CutsceneFilterMode::Handicam),
            );
            set_visibility(visibility, target);
        }
        CutsceneOverlayPart::BandLabel => {
            set_visibility(visibility, visibility_for(context.band_label_visible));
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
    mut band_label: Query<BandLabelQuery, With<CutsceneBandLabel>>,
) {
    let _span = tracing::trace_span!("host_cutscene_band_label").entered();
    let pose = gameplay
        .as_deref()
        .and_then(|gameplay| gameplay.session.cutscene_camera_pose());
    let visible = band_label_visible(pose);
    let rendered = pose.filter(|_| visible).map(|pose| band_label_text(&pose));

    if let Some(rendered) = &rendered {
        for mut item in band_label.iter_mut() {
            if item.text.0 != *rendered {
                item.text.0.clone_from(rendered);
            }
        }
    }
}

/// Rasterizes retail bitmap-font text into the active cutscene overlay label images.
pub(crate) fn update_cutscene_bitmap_labels(
    gameplay: Option<Res<ViewerGameplay>>,
    font: Option<Res<CutsceneOverlayFont>>,
    mut images: ResMut<Assets<Image>>,
    mut labels: Query<BitmapLabelQuery>,
) {
    let Some(font) = font else {
        return;
    };
    let pose = gameplay
        .as_deref()
        .and_then(|gameplay| gameplay.session.cutscene_camera_pose());

    for mut item in &mut labels {
        let Some(rendered_text) = rendered_label_text(item.label.kind, pose) else {
            continue;
        };

        if item.label.rendered == rendered_text {
            continue;
        }

        apply_rendered_label(
            &mut item.label,
            &mut item.image_node,
            &mut item.node,
            &mut item.transform,
            &font.font,
            &rendered_text,
            &mut images,
        );
    }
}

/// Returns the active retail text for one bitmap label kind when visible.
fn rendered_label_text(
    kind: CutsceneBitmapLabelKind,
    pose: Option<CutsceneCameraPose>,
) -> Option<String> {
    match kind {
        CutsceneBitmapLabelKind::Handicam => pose
            .filter(|pose| pose.filter_mode == CutsceneFilterMode::Handicam)
            .map(|pose| handicam_timecode(pose.playback_seconds)),
        CutsceneBitmapLabelKind::Band => pose
            .filter(|pose| band_label_visible(Some(*pose)))
            .map(|pose| band_label_text(&pose)),
    }
}

/// Renders one label string and updates its image texture, node size and offset.
fn apply_rendered_label(
    label: &mut CutsceneBitmapLabel,
    image_node: &mut ImageNode,
    node: &mut Node,
    transform: &mut UiTransform,
    font: &BitmapFontScene,
    rendered_text: &str,
    images: &mut Assets<Image>,
) {
    let rendered = RenderedBitmapText::render(
        font,
        rendered_text,
        BitmapTextColor::grey(FILTER_LABEL_GREY),
        BitmapTextStyle::RETAIL,
    );
    let width = rendered.width;
    let height = rendered.height;
    let origin_x = rendered.origin_x;
    let origin_y = rendered.origin_y;
    let image = rendered.into_image();
    let handle = image_node.image.clone();

    if images.get(&handle).is_some() {
        let _ = images.insert(handle.id(), image);
    } else {
        image_node.image = images.add(image);
    }

    node.width = px(width as f32);
    node.height = px(height as f32);
    transform.translation = Val2::px(
        label.base_offset.x + origin_x as f32,
        label.base_offset.y + origin_y as f32,
    );
    label.rendered.clear();
    label.rendered.push_str(rendered_text);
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
