//! Layout and node bookkeeping records for status screen updates.

use bevy::prelude::{Handle, Image};

/// One icon placement inside a status slot.
pub(super) struct IconPlacement {
    /// Uploaded icon texture handle.
    pub(super) handle: Handle<Image>,

    /// Source icon width in logical pixels.
    pub(super) width: f32,

    /// Source icon height in logical pixels.
    pub(super) height: f32,
}

/// Planned values for one visible normal status slot.
pub(super) struct SlotPlan {
    /// Full localized text already truncated to the revealed prefix.
    pub(super) text: String,

    /// Opening vertical reveal fraction.
    pub(super) reveal_fraction: f32,

    /// Opening scroll offset.
    pub(super) scroll_offset: f32,

    /// Combined panel alpha.
    pub(super) panel_alpha: f32,

    /// Optional icon placement.
    pub(super) icon: Option<IconPlacement>,

    /// Whether the icon should draw.
    pub(super) icon_visible: bool,

    /// Panel vertical height basis in logical pixels.
    pub(super) line_height: f32,
}
