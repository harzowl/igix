//! Clip-local time, root-motion sampling and animation event collection.

use igix_core::RenderPosition;

use super::{AnimationClip, AnimationEvent, AnimationSet, RawVector, RootKey};
use crate::model::mesh::RAW_UNITS_PER_METRE;

impl AnimationClip {
    /// Wraps cyclic clip time and clamps one-shot clip time into its duration.
    pub(crate) fn local_time(&self, time_seconds: f32) -> f32 {
        if !time_seconds.is_finite() {
            return 0.0;
        }

        if self.cyclic && self.duration > 0.0 {
            return time_seconds.rem_euclid(self.duration);
        }

        time_seconds.clamp(0.0, self.duration.max(0.0))
    }

    /// Samples this clip's root translation in raw model units at a clip-local time.
    pub(super) fn sample_root_translation(&self, time_seconds: f32) -> RawVector {
        let keys = &self.root_keys;

        if keys.is_empty() {
            return RawVector::default();
        }

        if keys.len() == 1 {
            return keys[0].position;
        }

        let local_time = self.local_time(time_seconds);

        if local_time <= keys[0].time {
            return keys[0].position;
        }

        for pair in keys.windows(2) {
            if local_time <= pair[1].time {
                return hermite_position(&pair[0], &pair[1], local_time);
            }
        }

        keys[keys.len() - 1].position
    }

    /// Collects events whose timestamps fall in one forward or reverse interval.
    pub(crate) fn events_between(
        &self,
        start_seconds: f32,
        end_seconds: f32,
    ) -> Vec<&AnimationEvent> {
        if !start_seconds.is_finite() || !end_seconds.is_finite() {
            return Vec::new();
        }

        let reverse = end_seconds < start_seconds;
        let lower = start_seconds.min(end_seconds);
        let upper = start_seconds.max(end_seconds);

        self.events
            .iter()
            .filter(|event| event_in_interval(event.time, lower, upper, reverse))
            .collect()
    }
}

impl AnimationSet {
    /// Samples one clip's root translation displacement from its first key in engine metres.
    pub(crate) fn root_motion_delta(
        &self,
        clip_id: i32,
        time_seconds: f32,
    ) -> Option<RenderPosition> {
        let clip = self.clip(clip_id)?;
        let first = clip.root_keys.first()?.position;
        let sampled = clip.sample_root_translation(time_seconds);
        let delta = RawVector::new(
            sampled.x - first.x,
            sampled.y - first.y,
            sampled.z - first.z,
        );

        Some(RenderPosition {
            x: delta.x / RAW_UNITS_PER_METRE,
            y: delta.z / RAW_UNITS_PER_METRE,
            z: -delta.y / RAW_UNITS_PER_METRE,
        })
    }
}

/// Evaluates cubic Hermite root translation between two adjacent keys.
fn hermite_position(start: &RootKey, end: &RootKey, time: f32) -> RawVector {
    let span = end.time - start.time;

    if span <= 1.0e-6 {
        return end.position;
    }

    let t = ((time - start.time) / span).clamp(0.0, 1.0);
    let time_squared = t * t;
    let time_cubed = time_squared * t;
    let base = 2.0 * time_cubed - 3.0 * time_squared;
    let hermite_base = base + 1.0;
    let hermite_start_slope = -base;
    let hermite_end_slope = t - 2.0 * time_squared + time_cubed;
    let hermite_end = time_cubed - time_squared;

    combine_hermite(
        start,
        end,
        span,
        HermiteBasisWeights {
            start: hermite_base,
            end: hermite_start_slope,
            start_tangent: hermite_end_slope,
            end_tangent: hermite_end,
        },
    )
}

/// Cubic Hermite basis weights for endpoint values and tangents.
#[derive(Debug, Clone, Copy)]
struct HermiteBasisWeights {
    /// Coefficient applied to the start value.
    start: f32,

    /// Coefficient applied to the end value.
    end: f32,

    /// Coefficient applied to the outgoing start tangent scaled by the span.
    start_tangent: f32,

    /// Coefficient applied to the incoming end tangent scaled by the span.
    end_tangent: f32,
}

/// Combines cubic Hermite basis weights with endpoint positions and tangents.
fn combine_hermite(
    start: &RootKey,
    end: &RootKey,
    span: f32,
    weights: HermiteBasisWeights,
) -> RawVector {
    RawVector {
        x: basis_component(
            start.position.x,
            end.position.x,
            start.outgoing_tangent.x,
            end.incoming_tangent.x,
            span,
            weights,
        ),
        y: basis_component(
            start.position.y,
            end.position.y,
            start.outgoing_tangent.y,
            end.incoming_tangent.y,
            span,
            weights,
        ),
        z: basis_component(
            start.position.z,
            end.position.z,
            start.outgoing_tangent.z,
            end.incoming_tangent.z,
            span,
            weights,
        ),
    }
}

/// Computes one Hermite component from endpoint positions and tangents.
fn basis_component(
    start_value: f32,
    end_value: f32,
    outgoing_tangent: f32,
    incoming_tangent: f32,
    span: f32,
    weights: HermiteBasisWeights,
) -> f32 {
    outgoing_tangent * span * weights.start_tangent
        + start_value * weights.start
        + incoming_tangent * span * weights.end_tangent
        + end_value * weights.end
}

/// Applies the recovered endpoint-inclusive or endpoint-exclusive interval rules.
fn event_in_interval(event_time: f32, lower: f32, upper: f32, reverse: bool) -> bool {
    if lower == upper {
        return event_time == lower;
    }

    if reverse {
        return event_time >= lower && event_time < upper;
    }

    event_time > lower && event_time <= upper
}
