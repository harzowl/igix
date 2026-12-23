//! Read-only snapshot of recovered script configuration state.

use super::host::AiScriptHost;

/// AI script settings alarm trigger, control, access and view length.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AiScriptSettingsAlarm {
    /// Alarm trigger task id or `-1`.
    pub alarm_trigger_id: i32,

    /// Alarm control task id or `-1`.
    pub alarm_control_id: i32,

    /// Alarm access mode compared against before/after-combat constants.
    pub alarm_access: i32,

    /// Current active flag of the configured alarm-control task.
    pub alarm_control_status: i32,

    /// Alarm vision length in raw units.
    pub alarm_view_length: f64,
}

/// AI script settings gunner id and status.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AiScriptSettingsGunner {
    /// Configured stationary-gun task id or `-1`.
    pub gunner_id: i32,

    /// Whether the configured stationary-gun task is occupied.
    pub gunner_status: i32,
}

/// AI script settings primary view length and angles.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AiScriptSettingsView {
    /// Primary vision length in raw units.
    pub view_length: f64,

    /// Primary vision alpha in radians.
    pub view_alpha_radians: f64,

    /// Primary vision gamma in radians.
    pub view_gamma_radians: f64,
}

/// AI script settings secondary view length and angles.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AiScriptSettingsSecondary {
    /// Secondary vision length in raw units.
    pub secondary_view_length: f64,

    /// Secondary alarm vision length in raw units.
    pub secondary_alarm_view_length: f64,

    /// Secondary vision alpha in radians.
    pub secondary_view_alpha_radians: f64,

    /// Secondary vision gamma in radians.
    pub secondary_view_gamma_radians: f64,
}

/// AI script settings integer and real slot counts.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AiScriptSettingsScript {
    /// Number of stored script integer slots.
    pub script_integer_count: usize,

    /// Number of stored script real slots.
    pub script_real_count: usize,
}

/// AI script settings animation, invulnerability, events and response state.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AiScriptSettingsCore {
    /// Configured death animation clip id or `-1`.
    pub death_animation: i32,

    /// Raw invulnerability setting.
    pub invulnerability: i32,

    /// Recovered instant-death flag.
    pub instant_death: bool,

    /// Registered priority event ids in ascending numeric order.
    pub priority_events: Vec<i32>,

    /// Stored weighted animation clip ids in entry order.
    pub animation_clip_ids: Vec<i32>,

    /// Minimum animation event interval in 30 Hz ticks.
    pub animation_interval_min_ticks: i32,

    /// Maximum animation event interval in 30 Hz ticks.
    pub animation_interval_max_ticks: i32,

    /// Remaining ticks before the next AIEVENT_ANIMATION dispatch.
    pub animation_interval_remaining_ticks: i32,

    /// Whether the last event sent an alert response.
    pub response_sent: bool,
}

/// Public snapshot of one agent's AI script configuration and script slots.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AiScriptSettings {
    /// AI script settings alarm trigger, control, access and view length.
    pub alarm: AiScriptSettingsAlarm,

    /// AI script settings gunner id and status.
    pub gunner: AiScriptSettingsGunner,

    /// AI script settings animation, invulnerability, events and response state.
    pub core: AiScriptSettingsCore,

    /// AI script settings primary view length and angles.
    pub view: AiScriptSettingsView,

    /// AI script settings secondary view length and angles.
    pub secondary_view: AiScriptSettingsSecondary,

    /// AI script settings integer and real slot counts.
    pub script: AiScriptSettingsScript,
}

impl AiScriptSettings {
    /// Captures all script configuration fields from one host state.
    pub(super) fn from_host(host: &AiScriptHost) -> Self {
        let mut priority_events: Vec<i32> = host.core.event_priorities.iter().copied().collect();

        priority_events.sort();

        Self {
            alarm: AiScriptSettingsAlarm {
                alarm_trigger_id: host.alarm.alarm_trigger_id,
                alarm_control_id: host.alarm.alarm_control_id,
                alarm_access: host.alarm.alarm_access,
                alarm_control_status: host.alarm.alarm_control_status,
                alarm_view_length: host.alarm.alarm_view_length,
            },
            gunner: AiScriptSettingsGunner {
                gunner_id: host.gunner.gunner_id,
                gunner_status: host.gunner.gunner_status,
            },
            core: AiScriptSettingsCore {
                death_animation: host.core.death_animation,
                invulnerability: host.core.invulnerability,
                instant_death: host.core.instant_death,
                priority_events,
                animation_clip_ids: host
                    .core
                    .animation
                    .entries
                    .iter()
                    .map(|entry| entry.clip_id)
                    .collect(),
                animation_interval_min_ticks: host.core.animation.interval_min_ticks,
                animation_interval_max_ticks: host.core.animation.interval_max_ticks,
                animation_interval_remaining_ticks: host.core.animation.interval_remaining_ticks,
                response_sent: host.response_state.response_sent,
            },
            view: AiScriptSettingsView {
                view_length: host.view.view_length,
                view_alpha_radians: host.view.view_alpha_radians,
                view_gamma_radians: host.view.view_gamma_radians,
            },
            secondary_view: AiScriptSettingsSecondary {
                secondary_view_length: host.secondary_view.secondary_view_length,
                secondary_alarm_view_length: host.secondary_view.secondary_alarm_view_length,
                secondary_view_alpha_radians: host.secondary_view.secondary_view_alpha_radians,
                secondary_view_gamma_radians: host.secondary_view.secondary_view_gamma_radians,
            },
            script: AiScriptSettingsScript {
                script_integer_count: host.script.script_integers.len(),
                script_real_count: host.script.script_reals.len(),
            },
        }
    }
}
