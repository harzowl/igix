//! Selectable model variant collection for presentation object tasks.

use igix_mission::{MissionData, ObjectPosition, OrientationAngles};

use crate::model::PlacementKind;

use super::usable_model;

/// Pending selectable model variants for one presentation object task.
pub(crate) struct PresentationVariantGroup {
    /// Raw task index owning the object.
    pub raw_task_index: usize,

    /// Unique usable model stems authored for all states of the task.
    pub models: Vec<String>,

    /// Placement kind of the presentation object.
    pub kind: PlacementKind,

    /// Raw task position.
    pub position: ObjectPosition,

    /// Raw task orientation angles.
    pub orientation: OrientationAngles,

    /// Preferred initial placement model stem when one task places multiple models.
    pub preferred_model: Option<String>,
}

impl PresentationVariantGroup {
    /// Collects selectable Switch, Terminal and ExplodeObject model variants.
    pub(crate) fn collect(mission: &MissionData) -> Vec<Self> {
        let mut groups = Vec::new();

        collect_switch_variants(mission, &mut groups);
        collect_terminal_variants(mission, &mut groups);
        collect_explode_variants(mission, &mut groups);
        collect_security_camera_variants(mission, &mut groups);
        collect_static_model_variants(mission, &mut groups);

        groups
    }
}

/// Collects variants authored on additional static model task families.
fn collect_static_model_variants(
    mission: &MissionData,
    groups: &mut Vec<PresentationVariantGroup>,
) {
    for record in &mission.model_state.static_models {
        if record.variant_models.is_empty() {
            continue;
        }

        let mut models = Vec::new();

        push_unique_model(&mut models, &record.model);

        for model in &record.variant_models {
            push_unique_model(&mut models, model);
        }

        push_presentation_group(
            groups,
            record.header.raw_task_index,
            PlacementKind::from_task_placement(record.kind.placement()),
            record.position,
            record.orientation,
            models,
            None,
        );
    }
}

/// Collects switch state model stems in authored order.
fn collect_switch_variants(mission: &MissionData, groups: &mut Vec<PresentationVariantGroup>) {
    for switch in &mission.static_state.switches {
        let mut models = Vec::new();

        for model in [
            &switch.on_model,
            &switch.on_pressed_model,
            &switch.off_model,
            &switch.off_pressed_model,
            &switch.destroyed_model,
        ] {
            push_unique_model(&mut models, model);
        }

        push_presentation_group(
            groups,
            switch.header.raw_task_index,
            PlacementKind::Switch,
            switch.position,
            switch.orientation,
            models,
            None,
        );
    }
}

/// Collects terminal intact and destroyed model stems.
fn collect_terminal_variants(mission: &MissionData, groups: &mut Vec<PresentationVariantGroup>) {
    for terminal in &mission.static_state.terminals {
        let mut models = Vec::new();

        push_unique_model(&mut models, &terminal.body.model);
        push_unique_model(&mut models, &terminal.body.destroyed_model);
        push_presentation_group(
            groups,
            terminal.header.raw_task_index,
            PlacementKind::Terminal,
            terminal.position,
            terminal.orientation,
            models,
            None,
        );
    }
}

/// Collects explode-object intact and destroyed model stems.
fn collect_explode_variants(mission: &MissionData, groups: &mut Vec<PresentationVariantGroup>) {
    for object in &mission.effect_state.explode_objects {
        let mut models = Vec::new();

        push_unique_model(&mut models, &object.destruction.model);
        push_unique_model(&mut models, &object.destruction.destroyed_model);
        push_presentation_group(
            groups,
            object.header.raw_task_index,
            PlacementKind::ExplodeObject,
            object.position,
            object.orientation,
            models,
            None,
        );
    }
}

/// Collects security-camera model and destroyed-camera variants.
fn collect_security_camera_variants(
    mission: &MissionData,
    groups: &mut Vec<PresentationVariantGroup>,
) {
    for camera in &mission.effect_state.security_cameras {
        let mut models = Vec::new();
        let body = &camera.camera_body;

        push_unique_model(&mut models, &body.camera_model);
        push_unique_model(&mut models, &body.camera_destroyed_model);

        let orientation = OrientationAngles {
            first: body.camera_alpha,
            second: 0.0,
            third: body.holder_gamma + body.camera_gamma,
        };

        push_presentation_group(
            groups,
            camera.header.raw_task_index,
            PlacementKind::SecurityCamera,
            camera.holder_position,
            orientation,
            models,
            Some(body.camera_model.clone()),
        );
    }
}

/// Appends one presentation group when at least one usable model exists.
fn push_presentation_group(
    groups: &mut Vec<PresentationVariantGroup>,
    raw_task_index: usize,
    kind: PlacementKind,
    position: ObjectPosition,
    orientation: OrientationAngles,
    models: Vec<String>,
    preferred_model: Option<String>,
) {
    if models.is_empty() {
        return;
    }

    groups.push(PresentationVariantGroup {
        raw_task_index,
        models,
        kind,
        position,
        orientation,
        preferred_model,
    });
}

/// Appends one trimmed model stem when usable and not already present.
fn push_unique_model(models: &mut Vec<String>, model: &str) {
    let trimmed = model.trim();
    let duplicate = models
        .iter()
        .any(|existing| existing.eq_ignore_ascii_case(trimmed));

    if usable_model(trimmed) && !duplicate {
        models.push(trimmed.to_owned());
    }
}
