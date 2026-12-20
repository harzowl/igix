//! Shared Bevy UI node builders for viewer overlays.

use bevy::prelude::{Node, PositionType, Val};

/// Creates an absolutely positioned node with default extents.
pub(crate) fn absolute_node() -> Node {
    Node {
        position_type: PositionType::Absolute,
        ..Node::default()
    }
}

/// Creates a full-width default-flow node.
pub(crate) fn full_width_node() -> Node {
    Node {
        width: Val::Percent(100.0),
        ..Node::default()
    }
}

/// Creates an absolutely positioned full-screen overlay node.
pub(crate) fn fullscreen_node() -> Node {
    Node {
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        ..absolute_node()
    }
}
