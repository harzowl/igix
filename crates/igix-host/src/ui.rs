//! Shared Bevy UI node helpers for host overlays.

use bevy::prelude::{Node, PositionType, Val};

/// Returns a default node anchored with absolute positioning.
pub(crate) fn absolute_node() -> Node {
    Node {
        position_type: PositionType::Absolute,
        ..Node::default()
    }
}

/// Returns a default node with full-width percentage sizing.
pub(crate) fn full_width_node() -> Node {
    Node {
        width: Val::Percent(100.0),
        ..Node::default()
    }
}

/// Returns a default node filling the full overlay area.
pub(crate) fn full_screen_node() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        ..Node::default()
    }
}
