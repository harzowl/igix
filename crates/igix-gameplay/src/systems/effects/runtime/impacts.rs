//! Material and actor impact effect spawning helpers.

use igix_mission::ColorRgb;

use crate::definitions::MaterialImpactEffect;
use crate::player::WorldVector;

use super::super::config::{
    ENGINE_DECAL_LIFETIME_TICK_COUNT, ENGINE_IMPACT_FLASH_RADIUS, ENGINE_IMPACT_FLASH_TICK_COUNT,
};
use super::super::types::{ImpactBurst, ImpactDecal};
use super::EffectRuntime;

impl EffectRuntime {
    /// Spawns one material-driven impact flash, decal and optional sound event.
    pub fn spawn_material_impact(
        &mut self,
        position: WorldVector,
        normal: WorldVector,
        effect: &MaterialImpactEffect,
        lethal: bool,
    ) {
        let radius = if effect.decal_scale > 0.0 {
            effect.decal_scale.max(ENGINE_IMPACT_FLASH_RADIUS)
        } else {
            ENGINE_IMPACT_FLASH_RADIUS
        };

        self.impacts.push(ImpactBurst {
            position,
            normal,
            core: crate::systems::effects::types::ImpactBurstCore {
                lethal,
                secondary_texture: effect.secondary_texture.clone(),
                effect_resource: effect.effect_resource.clone(),
                sound_name: effect.impact_sound.clone(),
                duration_ticks: ENGINE_IMPACT_FLASH_TICK_COUNT,
                radius,
            },
            material: crate::systems::effects::types::ImpactBurstMaterial {
                material_index: Some(effect.material_index),
                material_name: Some(effect.material_name.clone()),
            },
            colour: effect.colour,
            decal: crate::systems::effects::types::ImpactBurstDecal {
                decal_texture: effect.decal_texture.clone(),
                decal_scale: effect.decal_scale,
            },
            age: crate::systems::effects::types::ImpactBurstAge {
                age_ticks: 0,
                age_fraction: 0.0,
            },
        });

        if !effect.decal_texture.trim().is_empty() && effect.decal_scale > 0.0 {
            self.decals.push(ImpactDecal {
                position,
                normal,
                texture: effect.decal_texture.clone(),
                scale: effect.decal_scale,
                age_ticks: 0,
                age_fraction: 0.0,
                life_ticks: ENGINE_DECAL_LIFETIME_TICK_COUNT,
            });
        }
    }

    /// Spawns one fallback impact flash for a non-material target such as an actor.
    pub fn spawn_actor_impact(
        &mut self,
        position: WorldVector,
        lethal: bool,
        material: Option<&MaterialImpactEffect>,
    ) {
        let (
            colour,
            decal_texture,
            decal_scale,
            effect_resource,
            sound_name,
            material_index,
            material_name,
        ) = match material {
            Some(effect) => (
                effect.colour,
                effect.decal_texture.clone(),
                effect.decal_scale,
                effect.effect_resource.clone(),
                effect.impact_sound.clone(),
                Some(effect.material_index),
                Some(effect.material_name.clone()),
            ),
            None => (
                ColorRgb {
                    red: 1.0,
                    green: 1.0,
                    blue: 1.0,
                },
                String::new(),
                0.0,
                String::new(),
                None,
                None,
                None,
            ),
        };

        self.impacts.push(ImpactBurst {
            position,
            normal: WorldVector::vertical(1.0),
            core: crate::systems::effects::types::ImpactBurstCore {
                lethal,
                secondary_texture: String::new(),
                effect_resource,
                sound_name,
                duration_ticks: ENGINE_IMPACT_FLASH_TICK_COUNT,
                radius: ENGINE_IMPACT_FLASH_RADIUS.max(decal_scale),
            },
            material: crate::systems::effects::types::ImpactBurstMaterial {
                material_index,
                material_name,
            },
            colour,
            decal: crate::systems::effects::types::ImpactBurstDecal {
                decal_texture: decal_texture.clone(),
                decal_scale,
            },
            age: crate::systems::effects::types::ImpactBurstAge {
                age_ticks: 0,
                age_fraction: 0.0,
            },
        });

        if !decal_texture.trim().is_empty() && decal_scale > 0.0 {
            self.decals.push(ImpactDecal {
                position,
                normal: WorldVector::vertical(1.0),
                texture: decal_texture,
                scale: decal_scale,
                age_ticks: 0,
                age_fraction: 0.0,
                life_ticks: ENGINE_DECAL_LIFETIME_TICK_COUNT,
            });
        }
    }
}
