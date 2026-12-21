//! Retail locomotion clip id tables mapped to eight directional input slots.

/// One locomotion direction slot mapped to its authored animation clip id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct DirectionalClipSlot {
    /// Forward input axis sign selecting this slot.
    pub(super) forward: i8,

    /// Side input axis sign selecting this slot.
    pub(super) right: i8,

    /// Animation clip id bound to this direction in the IFF animation set.
    pub(super) clip_id: i32,
}

/// Player animation slot clip ids for eight cardinal and diagonal directions.
pub(super) const RUN_CLIPS: [DirectionalClipSlot; 8] = [
    DirectionalClipSlot {
        forward: 1,
        right: 0,
        clip_id: 4,
    },
    DirectionalClipSlot {
        forward: 1,
        right: 1,
        clip_id: 37,
    },
    DirectionalClipSlot {
        forward: 1,
        right: -1,
        clip_id: 35,
    },
    DirectionalClipSlot {
        forward: -1,
        right: 0,
        clip_id: 64,
    },
    DirectionalClipSlot {
        forward: -1,
        right: 1,
        clip_id: 70,
    },
    DirectionalClipSlot {
        forward: -1,
        right: -1,
        clip_id: 68,
    },
    DirectionalClipSlot {
        forward: 0,
        right: 1,
        clip_id: 11,
    },
    DirectionalClipSlot {
        forward: 0,
        right: -1,
        clip_id: 10,
    },
];

/// Alternate gait animation slot clip ids for eight directions.
pub(super) const WALK_CLIPS: [DirectionalClipSlot; 8] = [
    DirectionalClipSlot {
        forward: 1,
        right: 0,
        clip_id: 57,
    },
    DirectionalClipSlot {
        forward: 1,
        right: 1,
        clip_id: 74,
    },
    DirectionalClipSlot {
        forward: 1,
        right: -1,
        clip_id: 72,
    },
    DirectionalClipSlot {
        forward: -1,
        right: 0,
        clip_id: 75,
    },
    DirectionalClipSlot {
        forward: -1,
        right: 1,
        clip_id: 77,
    },
    DirectionalClipSlot {
        forward: -1,
        right: -1,
        clip_id: 76,
    },
    DirectionalClipSlot {
        forward: 0,
        right: 1,
        clip_id: 81,
    },
    DirectionalClipSlot {
        forward: 0,
        right: -1,
        clip_id: 80,
    },
];

/// Crouched animation slot clip ids for eight directions.
pub(super) const CROUCH_CLIPS: [DirectionalClipSlot; 8] = [
    DirectionalClipSlot {
        forward: 1,
        right: 0,
        clip_id: 17,
    },
    DirectionalClipSlot {
        forward: 1,
        right: 1,
        clip_id: 41,
    },
    DirectionalClipSlot {
        forward: 1,
        right: -1,
        clip_id: 39,
    },
    DirectionalClipSlot {
        forward: -1,
        right: 0,
        clip_id: 27,
    },
    DirectionalClipSlot {
        forward: -1,
        right: 1,
        clip_id: 49,
    },
    DirectionalClipSlot {
        forward: -1,
        right: -1,
        clip_id: 47,
    },
    DirectionalClipSlot {
        forward: 0,
        right: 1,
        clip_id: 29,
    },
    DirectionalClipSlot {
        forward: 0,
        right: -1,
        clip_id: 28,
    },
];
