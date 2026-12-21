//! Clip-local time, root-motion sampling and animation event collection.

use super::{AnimationClip, AnimationEvent, RawVector, RootKey};

/// Wraps cyclic clip time and clamps one-shot clip time into its duration.
pub(crate) fn clip_local_time(clip: &AnimationClip, time_seconds: f32) -> f32 {
    if !time_seconds.is_finite() {
        return 0.0;
    }

    if clip.cyclic && clip.duration > 0.0 {
        return time_seconds.rem_euclid(clip.duration);
    }

    time_seconds.clamp(0.0, clip.duration.max(0.0))
}

/// Samples one clip's root translation in raw model units at a clip-local time.
pub(super) fn sample_root_translation(clip: &AnimationClip, time_seconds: f32) -> RawVector {
    let keys = &clip.root_keys;

    if keys.is_empty() {
        return RawVector::default();
    }

    if keys.len() == 1 {
        return keys[0].position;
    }

    let local_time = clip_local_time(clip, time_seconds);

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

/// Evaluates cubic Hermite root translation between two adjacent keys.
fn hermite_position(start: &RootKey, end: &RootKey, time: f32) -> RawVector {
    let span = end.time - start.time;

    if span <= 1.0e-6 {
        return end.position;
    }

    let t = ((time - start.time) / span).clamp(0.0, 1.0);
    let t2 = t * t;
    let t3 = t2 * t;
    let base = 2.0 * t3 - 3.0 * t2;
    let h00 = base + 1.0;
    let h01 = -base;
    let h10 = t - 2.0 * t2 + t3;
    let h11 = t3 - t2;

    combine_hermite(
        start,
        end,
        span,
        HermiteBasisWeights {
            start: h00,
            end: h01,
            start_tangent: h10,
            end_tangent: h11,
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

/// Collects events whose timestamps fall in one forward or reverse interval.
pub(crate) fn collect_clip_events(
    clip: &AnimationClip,
    start_seconds: f32,
    end_seconds: f32,
) -> Vec<&AnimationEvent> {
    if !start_seconds.is_finite() || !end_seconds.is_finite() {
        return Vec::new();
    }

    let reverse = end_seconds < start_seconds;
    let lower = start_seconds.min(end_seconds);
    let upper = start_seconds.max(end_seconds);

    clip.events
        .iter()
        .filter(|event| event_in_interval(event.time, lower, upper, reverse))
        .collect()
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
