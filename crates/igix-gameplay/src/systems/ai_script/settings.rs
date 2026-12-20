//! Read-only snapshot of recovered script configuration state.

use super::host::AiScriptHost;

/// Public snapshot of one agent's AI script configuration and script slots.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AiScriptSettings {
    /// Alarm trigger task id or `-1`.
    pub alarm_trigger_id: i32,

    /// Alarm control task id or `-1`.
    pub alarm_control_id: i32,

    /// Alarm access mode compared against before/after-combat constants.
    pub alarm_access: i32,

    /// Current active flag of the configured alarm-control task.
    pub alarm_control_status: i32,

    /// Configured stationary-gun task id or `-1`.
    pub gunner_id: i32,

    /// Whether the configured stationary-gun task is occupied.
    pub gunner_status: i32,

    /// Configured death animation clip id or `-1`.
    pub death_animation: i32,

    /// Raw invulnerability setting.
    pub invulnerability: i32,

    /// Recovered instant-death flag.
    pub instant_death: bool,

    /// Primary vision length in raw units.
    pub view_length: f64,

    /// Alarm vision length in raw units.
    pub alarm_view_length: f64,

    /// Primary vision alpha in radians.
    pub view_alpha_radians: f64,

    /// Primary vision gamma in radians.
    pub view_gamma_radians: f64,

    /// Secondary vision length in raw units.
    pub secondary_view_length: f64,

    /// Secondary alarm vision length in raw units.
    pub secondary_alarm_view_length: f64,

    /// Secondary vision alpha in radians.
    pub secondary_view_alpha_radians: f64,

    /// Secondary vision gamma in radians.
    pub secondary_view_gamma_radians: f64,

    /// Registered priority event ids in ascending numeric order.
    pub priority_events: Vec<i32>,

    /// Number of stored script integer slots.
    pub script_integer_count: usize,

    /// Number of stored script real slots.
    pub script_real_count: usize,

    /// Stored weighted animation clip ids in entry order.
    pub animation_clip_ids: Vec<i32>,

    /// Whether the last event sent an alert response.
    pub response_sent: bool,
}

impl AiScriptSettings {
    /// Captures all script configuration fields from one host state.
    pub(super) fn from_host(host: &AiScriptHost) -> Self {
        let mut priority_events: Vec<i32> = host.event_priorities.iter().copied().collect();

        priority_events.sort();

        Self {
            alarm_trigger_id: host.alarm_trigger_id,
            alarm_control_id: host.alarm_control_id,
            alarm_access: host.alarm_access,
            alarm_control_status: host.alarm_control_status,
            gunner_id: host.gunner_id,
            gunner_status: host.gunner_status,
            death_animation: host.death_animation,
            invulnerability: host.invulnerability,
            instant_death: host.instant_death,
            view_length: host.view_length,
            alarm_view_length: host.alarm_view_length,
            view_alpha_radians: host.view_alpha_radians,
            view_gamma_radians: host.view_gamma_radians,
            secondary_view_length: host.secondary_view_length,
            secondary_alarm_view_length: host.secondary_alarm_view_length,
            secondary_view_alpha_radians: host.secondary_view_alpha_radians,
            secondary_view_gamma_radians: host.secondary_view_gamma_radians,
            priority_events,
            script_integer_count: host.script_integers.len(),
            script_real_count: host.script_reals.len(),
            animation_clip_ids: host
                .animation_entries
                .iter()
                .map(|entry| entry.clip_id)
                .collect(),
            response_sent: host.response_sent,
        }
    }
}
