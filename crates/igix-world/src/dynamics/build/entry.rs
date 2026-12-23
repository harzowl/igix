//! Entry point assembling all dynamic placements for one world scene.

use super::*;

use crate::error::WorldError;

impl SceneDynamics {
    /// Builds all runtime dynamics for one assembled world.
    pub(crate) fn build(
        mission: &MissionData,
        models: &ModelLoad,
        placements: &[ModelPlacement],
        origin_engine: EnginePosition,
        definitions: Option<&igix_gameplay::definitions::GameplayDefinitions>,
    ) -> Result<Self, WorldError> {
        let patrol_speeds = definitions.map(|definitions| PatrolSpeeds {
            walk: definitions.locomotion.walk.forward.forward as f32,
            run: definitions.locomotion.run.forward.forward as f32,
        });
        let patrols = PatrolLookup::new(mission, origin_engine, patrol_speeds);
        let skeleton_indices = skeleton_indices(models);
        let skins = models
            .skins
            .iter()
            .map(|skin| skin.as_ref().map(|skin| Arc::new(skin.clone())))
            .collect();
        let explode_magic_objects = collect_explode_magic_objects(models, placements);
        let rocket_pods = collect_rocket_pods(models, placements);
        let mut dynamic = Vec::new();
        let container_controlled = conditional_container_descendants(mission);
        let presentation_tasks: HashSet<usize> = models
            .presentation_objects
            .iter()
            .map(|object| object.raw_task_index)
            .collect();

        append_static_models(
            &mut dynamic,
            mission,
            models,
            placements,
            &patrols,
            &skeleton_indices,
        );

        let trains = append_trains(&mut dynamic, models, placements);
        let vehicles = super::super::vehicle_runtime::VehicleDescriptors::build(
            mission,
            placements,
            &models.models,
            definitions,
            origin_engine,
        )?
        .into_vec();

        append_runtime_parent_props(&mut dynamic, mission, placements);

        append_scripted_objects(
            &mut dynamic,
            placements,
            &container_controlled,
            &presentation_tasks,
        );
        append_dynamic_attachments(&mut dynamic, models, placements);
        append_character_weapons(&mut dynamic, models, placements);

        dynamic.sort_by_key(|placement| placement.placement_index);

        Ok(Self {
            animation_sets: models.animation_sets.clone(),
            skins,
            placements: dynamic,
            trains,
            vehicles,
            explode_magic_objects,
            rocket_pods,
        })
    }
}

/// One validated magic attachment paired with its placement identity.
struct ResolvedMagicAttachment<'a, T> {
    /// Placement index in the resolved model list.
    placement_index: usize,

    /// Loaded placement receiving the behavior.
    placement: &'a ModelPlacement,

    /// Typed validated behavior configuration.
    value: T,
}

/// Resolves loaded magic attachment placements with validated typed configuration.
fn resolved_magic_attachments<'a, T>(
    models: &ModelLoad,
    placements: &'a [ModelPlacement],
    resolve: impl Fn(&igix_mission::MagicObjectParameters) -> Option<T>,
) -> Vec<ResolvedMagicAttachment<'a, T>> {
    let mut resolved = Vec::new();

    for (placement_index, placement) in placements.iter().enumerate() {
        let key = AttachmentPlacementKey::new(
            placement.raw_task_index,
            placement.model_instance_index,
            placement.attachment_path.clone(),
        );
        let Some(behavior) = models.attachment_behaviors.get(&key) else {
            continue;
        };
        let Some(value) = resolve(behavior) else {
            continue;
        };

        resolved.push(ResolvedMagicAttachment {
            placement_index,
            placement,
            value,
        });
    }

    resolved
}

/// Collects loaded exploding magic attachment descriptors from placed attachments.
fn collect_explode_magic_objects(
    models: &ModelLoad,
    placements: &[ModelPlacement],
) -> Vec<super::super::explode_magic::ExplodeMagicObjectDescriptor> {
    resolved_magic_attachments(
        models,
        placements,
        super::super::explode_magic::ExplodeMagicObjectConfig::from_magic,
    )
    .into_iter()
    .map(|resolved| {
        let placement = resolved.placement;

        super::super::explode_magic::ExplodeMagicObjectDescriptor {
            placement_index: resolved.placement_index,
            raw_task_index: placement.raw_task_index,
            model_instance_index: placement.model_instance_index,
            attachment_path: placement.attachment_path.clone(),
            intact_model: placement.model_name.clone(),
            position: placement.transform.translation,
            radius: placement.local_radius,
            config: resolved.value,
        }
    })
    .collect()
}

/// Collects loaded rocket-pod attachment descriptors from placed attachments.
fn collect_rocket_pods(
    models: &ModelLoad,
    placements: &[ModelPlacement],
) -> Vec<super::super::rocket_pod::RocketPodDescriptor> {
    resolved_magic_attachments(
        models,
        placements,
        super::super::RocketPodConfig::from_magic,
    )
    .into_iter()
    .map(|resolved| {
        let placement = resolved.placement;

        super::super::rocket_pod::RocketPodDescriptor {
            placement_index: resolved.placement_index,
            raw_task_index: placement.raw_task_index,
            initial: placement.transform,
            config: resolved.value,
        }
    })
    .collect()
}
