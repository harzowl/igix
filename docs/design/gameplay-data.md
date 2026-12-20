# Gameplay definitions and typed mission data

`igix-gameplay` is the Bevy-free data layer between script execution and gameplay runtime systems. It loads retail definition scripts through the QVM recording host and projects mission task records using their `Task_DeclareParameters` declarations.

## Definition loading

`load_gameplay_definitions(root)` runs the retail scripts in startup order:

1. `weapons/*/weapon.qvm` baseline `DefineWeaponType` records and their script constants.
2. `ammo/*/ammo.qvm` `DefineAmmoType` records with calibre keys, colours, tracer flag, pickup model and script constants.
3. `humanplayer/humanplayer.qvm` general tuning, ordered weapon cycle, nine weapon categories and reserve limits.
4. `material/material.qvm` `SetActiveMaterial`/`DefineQMaterial`/`DefineGameMaterial` active material records, including six QMaterial components and both surface impact blocks.
5. `weapons/weaponconfig.qvm` 50-field `WeaponConfig` task records plus direct `TagItemReal32`/`TagItemString16`/`TagItemInt32` children; final values override the matching seeds while `weapon_seeds` preserves baseline values and source paths.
6. `common/sounds/sounds.qvm` `DefineGroup`, `DefineSound`, `DefineGraph` and `DefineTriggerOnce` callbacks assembled into ordered declaration-tree definitions.

`load_sound_definitions(root, logical_path)` parses another sound script, and `load_mission_sound_definitions(root, level_resource_path)` decodes an optional mission `sounds/sounds.qvm`. Symbol constants such as `WEAPON_ID_*` and `AMMO_ID_*` resolve through the loaded catalogs; unknown symbols, wrong arity, malformed values and duplicate ids fail with structured `GameplayError` categories.

## Typed mission gameplay projection

`project_mission_gameplay(&MissionData)` maps every raw `Task_New` to a `GameplayTaskRecord`:

- Records carry task header metadata, type name, `GameplayTaskFamily` (`MissionFlow`, `Trigger`, `Pickup`, `Effect`, `Ai`, `Patrol`, `Object`, `Vehicle`, `StationaryGun`, `Animation`, `Audio`, `Other`), declared fields and trailing values.
- Declared fields are consumed by width (`ObjectPos`, `RGB`, `Real32x9`, `Real32x3`, `Real64x3` consume three values; scalar/string types consume one) and converted to typed `GameplayFieldValue` variants while keeping raw `DataValue` snapshots in every field.
- `VarString` expressions keep their exact source text; enum constants remain `Symbol` values; undeclared tasks preserve raw trailing arguments rather than inventing fields.
- Missing declared values, conflicting declarations and value/type mismatches fail closed with input and script PC diagnostics.

## Tests

Unit tests cover definition extraction, override precedence, named extras, sound groups/catalogs, player symbol resolution, typed mission fields and fail-closed malformed input. Opt-in `#[ignore]` corpus tests check measured counts for 24 weapons/seeds, 14 ammo records, 24 materials, 18 cycle entries, 9 categories, 5 ammo limits, 361/10/7 common sound callbacks and level-1 mission projection coverage.

## Mission flow runtime

`MissionFlowRuntime` consumes projected mission tasks and owns a 30 Hz expression-driven state machine without per-mission logic:

- `LevelFlow` evaluate its complete/failed expressions into `isComplete`, `isFailed`, `nTick` and emit `Completed { next_mission_id }` or `Failed` outcomes using the manifest next-mission chain.
- `LevelTimer` evaluates `On`/`Reset`, accumulates `nTick` and exposes running HUD state.
- `StatusMessage` latches `Send` into `isSendt` with the first send tick; `CutScene` tracks run/reset ticks and emits completion transitions; `ConditionalContainer` emits edge changes; `DefineComputerObjective` tracks up to six expression-driven objectives; `EditVariable` accumulates expression deltas; `AreaActivate` exposes activity state.
- `step()` returns the current outcome plus deterministic transition events, `hud()` exposes objectives/messages/timers/tick/outcome, `set_symbol()` feeds external state such as player death or key flags, and `restart()` resets all flow state and symbols for full mission reloads.

## Player controller

`PlayerController` provides the deterministic 30 Hz first-person layer: stance-dependent eye heights (0.69 m standing, 0.35 m crouched), forward/side speed scales from `HumanPlayerGeneral`, jump/gravity/fall damage, three-height axis-aligned collision sweep with wall blocking and step-up, view-cone interaction targets with hold progress, contextual third-person orbit only during interactions, stationary-gun view override offsets (0.2 m lateral, 0.5 m forward), pitch clamping to ±75 degrees, free-fly pause preserving state, and HUD/status snapshots separate from debug overlays.

## Gameplay runtimes

The `systems` module provides Bevy-free deterministic runtime foundations: ten-channel 4800 Hz animation timing with six-tick blends, interpolation mechanism state machines, shared data-driven weapon/inventory/hitscan/damage rules, AI perception/team/patrol/event states, car/aircraft/train/turret/stationary-gun kinematics, sprite particle/explosion descriptors with lifetimes, and a fixed 32-voice spatial audio mixer with linear/log attenuation, lateral pan, pitch clamp and 11-point graph envelopes. Weapon definitions and ammo drive runtime state without hardcoded weapon tables.

## Playtest verification refinements

The host now derives stage collision boxes from loaded world placement bounds and passes them into the 30 Hz player controller. Completed missions can advance through the manifest next-mission id by locating the matching mission script under the data root, reloading mission data, flow, player spawn and AI state. Streamed audio voices use a four-second ring buffer with a 90% prefill target and decoder reset on loop rewind. Real mission expressions tolerate absent/empty fields and intrinsic calls as zero-valued placeholders until the corresponding task bindings are completed.
