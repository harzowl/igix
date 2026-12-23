//! Entry point assembling all dynamic placements for one world scene.

use super::*;

impl SceneDynamics {
    /// Builds all runtime dynamics for one assembled world.
    pub(crate) fn build(
        mission: &MissionData,
        models: &ModelLoad,
        placements: &[ModelPlacement],
        origin_engine: EnginePosition,
        definitions: Option<&igix_gameplay::definitions::GameplayDefinitions>,
    ) -> Self {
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
        )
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

        Self {
            animation_sets: models.animation_sets.clone(),
            skins,
            placements: dynamic,
            trains,
            vehicles,
        }
    }
}
