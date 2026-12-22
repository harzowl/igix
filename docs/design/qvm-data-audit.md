# QVM gameplay data audit

Tracking issue: [#368](https://github.com/harzowl/igix/issues/368).

This audit classifies every parsed QVM definition field and every gameplay
constant/fallback in `igix-gameplay`, `igix-world`, `igix-render` and
`igix-host`. Status meanings:

- **Consumed** — loaded from the data and used by a runtime path.
- **Engine-only** — recovered executable behavior that is not authored by QVM
  data, with the recovered source recorded in code.
- **Unused metadata** — parsed and preserved for diagnosis or future
  presentation, but the recovered executable has no gameplay read of the value.
- **Pending** — implementation or exact field semantics are unconfirmed; a
  linked issue owns the remaining work.
- **Excluded** — player profile/display/audio/input options and HUD
  rendering/layout, explicitly outside this audit.

Physical evidence comes from the local decompilation reference under
`projectigi-decomp` (`src/gameplay`, `src/effects`, `src/physics`, `src/ai`,
`src/config`, `src/system`) and the retail corpus tests. No game art,
executable bytes or decompiler dumps are committed.

## Weapon definitions

Source: `crates/igix-gameplay/src/definitions/weapon_core.rs`,
`weapon.rs`, `weapon_model.rs`; runtime: `host/player_fire.rs`,
`host/player_combat.rs`, `host/player_loadout.rs`, `host/pickup.rs`,
`host/ai_agents.rs`, `host/combat.rs`, `crates/igix-world/src/model/*`,
`crates/igix-host/src/character_animation.rs`.

| Field | Status | Consumer or classification |
| --- | --- | --- |
| `weapon_id` | Consumed | Loadout, selection, lookups, HUD, pickups. |
| `script_constant` | Consumed | Script symbol lookup, loadout, diagnostics. |
| `name` | Consumed | HUD display name. |
| `manufacturer` | Unused metadata | Stored presentation credit; no recovered gameplay read. |
| `description` | Pending #293 | Localized description token; UI consumer not implemented. |
| `weapon_type` | Consumed | Medipack fallback and weapon behavior classification. |
| `sight_display_type` | Consumed | HUD crosshair mode. |
| `ammo_display_type` | Consumed | HUD ammunition widget mode. |
| `mass_grams` | Pending #293 | Loaded metadata; exact gameplay consumer unconfirmed. |
| `calibre_id` | Consumed | Ammo record resolution and reserve inventory. |
| `damage_factor` | Consumed | Player hitscan damage, AI shot damage, mine/missile damage. |
| `penetration_power` | Consumed | Hitscan surface penetration check. |
| `reload_time` | Consumed | Reload tick duration. |
| `muzzle_velocity` | Consumed | Grenade/missile launch speed; M203 pending #293. |
| `bullets_per_round` | Consumed | Player per-pellet hitscan loop. |
| `rounds_per_minute` | Consumed | Shot interval ticks. |
| `rounds_per_clip` | Consumed | Magazine capacity. |
| `max_rounds_per_burst` | Consumed | Gates consecutive trigger shots and selects fire-loop sound; trigger release restores the burst allowance. |
| `min_random_spread` / `max_random_spread` | Consumed | Circular cone spread selection by trigger shot index. |
| `fixed_view_change_x/z`, `random_view_change_x/z` | Consumed | Fire recoil accumulation. |
| `type_of_weapon` | Unused metadata | Flavour token with no recovered gameplay read. |
| `effective_range` | Consumed | Hitscan/melee range, missile range, AI max shot range. |
| `weapon_users` | Unused metadata | Flavour token with no recovered gameplay read. |
| `weapon_length` / `barrel_length` | Pending #293 | Loaded metadata; consumer unconfirmed. |
| `gun_model` | Consumed | View/enemy/pickup model, grenade/missile physics matching, drop model. |
| `casing_model` | Pending #293 | No casing task/presentation exists yet; no fixed model substituted. |
| `fire_sound` / `fire_sound_loop_end` | Consumed | Single-shot random choice and automatic loop/stop samples. |
| `selectable_when_empty` | Consumed | Weapon cycling/selection eligibility. |
| `extras` — Grenade/Proximitymine/Missile/Medipack tags | Consumed | Required blast/mine/missile/medipack values parsed fail-closed. |
| `extras` — `Zoom - Min FOV (degrees)` | Pending #293 | Loaded; player aim/zoom state not implemented. |
| `extras` — `M203 - *` | Pending #293 | Loaded; secondary M203 action not implemented. |
| `extras` — `Binocular - *` | Pending #293 | Loaded; binocular control/view not implemented. |
| `animations.core.stand` | Consumed | View model and character stand clip. |
| `animations.core.moving` | Consumed | Character moving clip selection. |
| `animations.fire.fire_primary` | Consumed | Character firing clip selection. |
| `animations.core.reload` | Pending #293 | Reload presentation clip not selected yet. |
| `animations.fire.fire_secondary/tertiary` | Pending #293 | Alternate fire clips not selected yet. |
| `animations.upper.*` (7 clips) | Pending #293 | Upper-body layer animation not implemented. |
| `ai_detection_event_range` | Consumed | Player gunshot detection radius; unknown symbols fail closed. |
| `weapon_task_type` | Consumed | Special action dispatch (`TASKTYPE_PROXIMITYMINE`, `TASKTYPE_MEDIPACK`, `TASKTYPE_BINOCULAR`); special-gun variants share the loaded projectile path. |
| `projectile_task_type` | Consumed | Hitscan, melee, grenade, mine, missile dispatch. |
| `seed_script` / `scripting.config_script` | Consumed | Source diagnostics and override provenance. |
| `scripting.raw_fields` / `trailing` | Unused metadata | Lossless source preservation for diagnostics. |

## Ammunition definitions

Source: `crates/igix-gameplay/src/definitions/ammo.rs`; runtime:
`host/player_fire.rs`, `host/player_combat.rs`, `host/player_loadout.rs`,
`host/pickups.rs`, `crates/igix-world/src/static_objects.rs`.

| Field | Status | Consumer or classification |
| --- | --- | --- |
| `ammo_id` | Consumed | Inventory reserve and pickup resolution. |
| `script_constant` | Consumed | Mission `AddAmmo` and corpus lookup. |
| `display_name` | Consumed | HUD ammunition label. |
| `description` | Unused metadata | Localized text token with no gameplay read. |
| `calibre_id` | Consumed | Weapon-to-ammo matching. |
| `extra_float` | Pending #293 | Meaning unconfirmed in recovered executable; preserved without substitution. |
| `render_tracer` | Consumed | Tracer emission flag. |
| `pickup_model` | Consumed | Ammo pickup world model. |
| `final_token` | Pending #293 | Meaning unconfirmed in recovered executable; preserved without substitution. |
| `source_script` | Unused metadata | Diagnostic provenance. |
| `start_color` / `end_color` | Consumed | Tracer gradient colours. |

## Human player definitions

Source: `crates/igix-gameplay/src/definitions/player.rs`; runtime:
`player/controller.rs`, `host/player_loadout.rs`, `host/ai_agents.rs`,
`host/ai_script` and player combat.

| Field | Status | Consumer or classification |
| --- | --- | --- |
| `movement_scale` | Consumed | AI walk/run scaling and player motion scale. |
| `forward_speed_scale` | Consumed | Forward/back speed and horizontal jump speed. |
| `vertical_speed_scale` | Consumed | Jump launch speed. |
| `side_speed_scale` | Consumed | Sidestep speed and airborne acceleration. |
| `fall_scale_low` / `fall_scale_high` | Pending #300 | Recovered action state `0x2c` aims the weapon view model with these distances; IGIX has no dynamic view-model aim-offset layer yet. |
| `fall_tick_count` | Pending #300 | Tick divisor for the view-model aim-offset approach. |
| `fall_sound_scale` | Consumed | Player health threshold, landing damage scale and `player_fall_1..3` tier. |
| `fall_sound_limit` | Pending #300 | Recovered `HumanPlayerScriptHandlerJ` fence-shock damage multiplier; electric fence hazard runtime is not implemented. |
| `movement_tuning[17]` | Unused metadata | Written by `HumanPlayerDefineGeneralScript`; no recovered executable read of `gPlayerMovementTuning` exists. Preserved verbatim. |
| `action_tuning[17]` | Unused metadata | Written by `HumanPlayerDefineGeneralScript`; no recovered executable read of `gPlayerActionTuning` exists. Preserved verbatim. |
| `weapon_cycle` | Consumed | Owned weapon cycle/selection order. |
| `categories[9]` | Consumed | Weapon category selection. |
| `ammo_limits` | Consumed | Reserve inventory caps. |

## Material definitions

Source: `crates/igix-gameplay/src/definitions/material/{mod,parse}.rs`;
runtime: `systems/combat.rs`, `host/player_fire.rs`, `systems/effects`.

| Field | Status | Consumer or classification |
| --- | --- | --- |
| `index` / `source_script` | Consumed | Material lookup and diagnostics. |
| `q_material.*.raw` | Consumed | QMaterial display-space tint used by impact descriptors. |
| `q_material.*.real` / `.scaled` | Pending #296 | Parsed render/audio values whose recovered fixed-function consumers are not yet implemented. |
| `game_material.spec.name` | Consumed | Material lookup and diagnostic name. |
| `response_primary` | Consumed (provisional pairing #296) | Used as hitscan penetration threshold; exact retail response mapping pending maintainer playtest. |
| `response_secondary` | Consumed (provisional formula #296) | Used in damage response scale; exact pairing pending playtest. |
| `response_tertiary` | Pending #296 | Stored at material record `+0x48`; no recovered gameplay read found. |
| `flag` | Pending #296 | Stored at `+0x4c`; no recovered gameplay read found. |
| `tuning_value` | Consumed (provisional formula #296) | Used in damage response scale; formula pending playtest. |
| `footstep_sounds[6]` | Consumed | 12-step footstep cycle with 30 Hz player steps. |
| `landing_sound`, `rain_sound` | Consumed | Landing and wet-weather movement sounds. |
| `impact_sounds[6]` | Consumed | Bullet impact sound rotation with deterministic selector. |
| `hit_sound_a` / `hit_sound_b` | Pending #296 | Stored at `+0x214`/`+0x234`; no recovered playback consumer found. |
| `primary_task_type` / `secondary_task_type` | Pending #296 | Recovered routing to `GunShotEffect` callbacks; IGIX evaluates impact blocks inline and validates them as metadata. |
| `impact.flag_a` | Pending #296 | Recovered dust-particle gate; simplified impact runtime does not model dust sprites yet. |
| `impact.flag_b` | Pending #296 | Recovered Explosion0 secondary gate; simplified impact runtime does not model that burst yet. |
| `impact.primary/secondary_texture`, `decal_scale`, `effect_resource` | Consumed | Impact/decal descriptors and effect resources. |

## Physics object definitions

Source: `crates/igix-gameplay/src/definitions/physics.rs`; runtime:
`host/combat.rs`, `host/player_devices.rs`, `host/player_projectiles.rs`,
`crates/igix-world/src/dynamics/vehicle_runtime.rs`.

| Field | Status | Consumer or classification |
| --- | --- | --- |
| `task_type` | Consumed | Grenade/missile/mine/vehicle/rotor routing. |
| `spec.variant` | Pending #291 | Loaded physics variant code; exact gameplay consumer unconfirmed. |
| `spec.primary_tuning` | Consumed | Grenade mass and vehicle mass/inertia scale. |
| `spec.secondary/tertiary/quaternary_tuning` | Consumed | Grenade collision radius and vehicle dimensions/forces. |
| `spec.name` / `description` | Unused metadata | Localized labels with no recovered gameplay read. |
| `spec.model` | Consumed | Lookup key and duplicate-definition validation. |
| `spec.bones` | Consumed | Wheel anchors/rotor part resolution; leftover bone fields preserved metadata. |
| `spec.penultimate_tuning` | Consumed | Grenade maximum bounce count. |
| `spec.final_tuning` | Consumed | Grenade rest-speed threshold. |
| `spec.payload` | Consumed by type | Grenade fuse/mode; missile smoke/type/sprite/sound; vehicle/rotor payloads. Unknown trailing payload is preserved losslessly and tracked per owner issue (#291/#295/#296). |
| `effect_payload.smoke_mode` / `smoke_sprite` / `sound_name` | Consumed | Direct missile trail and launch effect. |
| `effect_payload.missile_type` | Consumed | Direct-flight missile selection; unsupported steering modes are explicitly skipped. |
| `effect_payload.explosion_mode` | Consumed | Normal grenade vs flashbang event selection. |
| `grenade_fuse_seconds()` | Consumed | Leading grenade payload value converted to player fuse seconds; missing/non-positive values fail closed. |

Recovered engine explosion values are now named engine-only constants rather
than unlabelled fallbacks:

| Value | Recovered source | Status |
| --- | --- | --- |
| Grenade `3` fragments, `1` fireball | `OnGrenadeUpdate` call to `CreateRandomizedExplosion0Task` | Engine-only. |
| Mine `5` fragments, `1` fireball | `ConfigureMineVisual` / `SpawnMineTask` / `TriggerExplodeObjectExplosion` | Engine-only. |
| Missile radius `10240/4096 = 2.5 m` | `UpdateMissileTask` call parameter | Engine-only. |
| Missile falloff `7168/4096 = 1.75 m` | `UpdateMissileTask` call parameter | Engine-only. |
| Missile `10` fragments, `5` fireballs | `UpdateMissileTask` call parameters | Engine-only. |
| Grenade gravity `44.601 raw/tick²` = `9.8 m/s²` | `InitializeGrenadePhysicsBody` / `UpdatePhysicsObjMotion` | Engine-only. |
| Grenade restitution/friction defaults | Simplified contact response | Pending full rigid-body contact solver in #296. |

## AI configuration and perception

Source: `definitions/ai_config.rs`, `systems/ai_combat`, `systems/ai.rs`,
`systems/ai_types.rs`, `host/ai.rs`, `host/ai_agents.rs`,
`systems/ai_script`; config task `common/ai/settings.qvm`.

All 34 declared `HumanAIConfigItem` fields are projected by name and consumed by
the AI combat/grenade/firing paths (`damage_scale`, `recoil_threshold`, movement
delays, targeting timeout, tracking/liedown distances, evasive probabilities,
hit probabilities/aim precision, firing sequence/shot delays, grenade
probabilities/distances/timings, close-combat hit/damage, and firing clip
percentages). Missing/malformed fields fail closed; duplicate profiles fail
closed.

Recovered engine defaults not declared by `settings.qvm`:

| Value | Recovered source | Status |
| --- | --- | --- |
| Primary cone 45° pitch, 50° yaw, 30 m normal/alarm | `InitializeHumanAiState` | Engine-only and applied. |
| Secondary cone 45° pitch, 80° yaw, 10 m normal/alarm | `InitializeHumanAiState` | Engine-only and applied. |
| Hearing 60 m | `InitializeHumanAIConfigItem` default | Engine-only and applied. |
| Aim tolerance 15° | Explicit alignment value pending full retail aim solver | Pending maintainer playtest; see #294/#368. |

AI script view settings (`SetViewLength`, `SetViewAlpha`, `SetViewGamma`,
`SetAlarmViewLength`, `SetSecondaryView*`) are all applied to primary and
secondary normal/alarm cones. `ViewAlpha` updates the vertical pitch limit and
all authored alarm/secondary lengths and angles are consumed; no loaded script
view field is silently dropped.

## Mission and static-object data

Mission extraction preserves every raw `Task_New` call and argument in
`MissionData::raw_tasks`; `GameplayTaskRecord` retains `raw_fields` and
`trailing` values losslessly, so unknown or undeclared QVM fields are never
silently discarded. Typed projections cover flow, triggers, effects, AI,
placement, vehicle, stationary gun, animation, audio and object families.

- Consumed mission/static fields are documented in
  `docs/design/mission-loading.md` and `docs/design/world-assembly.md`.
- Pending mission-flow fields are tracked by
  [#297](https://github.com/harzowl/igix/issues/297).
- Pending object task fields are tracked by
  [#291](https://github.com/harzowl/igix/issues/291).
- Pending magic-object fields are tracked by
  [#298](https://github.com/harzowl/igix/issues/298).
- Pending LOD/lighting/vehicle/train fields are tracked by
  [#295](https://github.com/harzowl/igix/issues/295).
- Pending AI/sound/animation-trigger fields are tracked by
  [#294](https://github.com/harzowl/igix/issues/294).
- Pending subtitle/menu QVM fields are tracked by
  [#299](https://github.com/harzowl/igix/issues/299).
- Pending broad data-driven follow-up is tracked by
  [#296](https://github.com/harzowl/igix/issues/296).

## Exclusions

- Player profile/display/audio/input options (`PlayerCore`, `PlayerDisplay`,
  `PlayerMouse`, `PlayerSpeech`, `PlayerMusic`, `PlayerFx`, `ActivePlayerProfile`)
  are excluded by #368.
- HUD rendering and layout are excluded by #368. Loaded HUD data values
  (`sight_display_type`, `ammo_display_type`, `display_name`) are still
  consumed by the gameplay HUD snapshot as recorded above.
