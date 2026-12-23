//! Explosion event queue bridging gameplay blasts to world object runtimes.

use super::GameplaySession;
use super::combat::GrenadeBlast;
use crate::player::WorldVector;

/// One radial explosion emitted by gameplay for world-object blast handling.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExplosionEvent {
    /// Explosion centre in render-local metres.
    pub position: WorldVector,

    /// Blast radius in metres.
    pub radius: f64,

    /// Falloff distance beyond the radius in metres.
    pub falloff: f64,

    /// Blast damage scale passed to object accumulators.
    pub damage: f32,
}

impl GameplaySession {
    /// Queues one radial explosion event for host/world object blast consumers.
    pub fn record_explosion_event(
        &mut self,
        position: WorldVector,
        radius: f64,
        falloff: f64,
        damage: f32,
    ) {
        if !radius.is_finite() || !falloff.is_finite() || !damage.is_finite() {
            return;
        }

        self.session_effects
            .pending_explosion_events
            .push(ExplosionEvent {
                position,
                radius: radius.max(0.0),
                falloff: falloff.max(0.0),
                damage: damage.max(0.0),
            });
    }

    /// Spawns one blast effect and queues its radial explosion event.
    pub(super) fn spawn_blast_explosion_event(
        &mut self,
        position: WorldVector,
        blast: &GrenadeBlast,
    ) {
        let config = blast.engine_explosion_config();

        self.session_effects
            .effects
            .spawn_explosion(position, &config);
        self.record_explosion_event(position, blast.radius, blast.falloff, blast.damage_factor);
    }

    /// Drains radial explosion events queued since the previous host frame.
    pub fn drain_explosion_events(&mut self) -> Vec<ExplosionEvent> {
        std::mem::take(&mut self.session_effects.pending_explosion_events)
    }

    /// Emits one destroyed magic-object effect and sound from loaded fields.
    pub fn apply_magic_object_destruction(
        &mut self,
        sound_name: &str,
        position: WorldVector,
        horizontal_scale: f32,
        vertical_scale: f32,
        fragment_count: i32,
        fireball_count: i32,
    ) {
        let fragments = u32::try_from(fragment_count.max(0)).unwrap_or(u32::MAX);
        let fireballs = u32::try_from(fireball_count.max(0)).unwrap_or(u32::MAX);

        self.session_effects.effects.spawn_magic_explosion(
            position,
            horizontal_scale,
            vertical_scale,
            fragments,
            fireballs,
            sound_name,
        );

        if !sound_name.trim().is_empty() {
            self.queue_effect_sound(sound_name, position, false);
        }
    }
}
