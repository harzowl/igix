# Gameplay definitions and typed mission data

`igix-gameplay` is the Bevy-free data layer between script execution and gameplay runtime systems. It loads retail definition scripts through the generic QVM script runtime with script-named native bindings that build typed definitions directly, and projects mission task records using their `Task_DeclareParameters` declarations.

## Definition loading

`load_gameplay_definitions(root)` runs the retail scripts in startup order through one shared `ScriptRuntime<DefinitionState>` whose native handlers (`DefineWeaponType`, `DefineAmmoType`, `DefineHumanPlayer*`, `SetActiveMaterial`, `DefineQMaterial`, `DefineGameMaterial`, `Task_New`) update definition builders directly; nested `TagItem` children attach to their active parent callback frame, script constants enter the runtime registry, and engine enum constants are registered read-only:

1. `weapons/*/weapon.qvm` baseline `DefineWeaponType` records and their script constants.
2. `ammo/*/ammo.qvm` `DefineAmmoType` records with calibre keys, colours, tracer flag, pickup model and script constants.
3. `humanplayer/humanplayer.qvm` general tuning, ordered weapon cycle, nine weapon categories and reserve limits.
4. `common/anims/000.iff` skeleton-0 root translation tracks sampled over each clip duration into per-direction run, alternate-gait and crouch locomotion velocities.
5. `material/material.qvm` `SetActiveMaterial`/`DefineQMaterial`/`DefineGameMaterial` active material records, including six QMaterial components and both surface impact blocks.
6. `weapons/weaponconfig.qvm` 50-field `WeaponConfig` task records plus direct `TagItemReal32`/`TagItemString16`/`TagItemInt32` children; final values override the matching seeds while `weapon_seeds` preserves baseline values and source paths.
7. `common/sounds/sounds.qvm` `DefineGroup`, `DefineSound`, `DefineGraph` and `DefineTriggerOnce` callbacks assembled into ordered declaration-tree definitions.

`load_sound_definitions(root, logical_path)` parses another sound script, and `load_mission_sound_definitions(root, level_resource_path)` decodes an optional mission `sounds/sounds.qvm`. Symbol constants such as `WEAPON_ID_*` and `AMMO_ID_*` are registered into the runtime binding registry as their defining callbacks run and resolve lazily in later callbacks; unknown symbols, wrong arity, malformed values and duplicate ids fail with structured `GameplayError` categories recorded by the native handler wrapper. Sound definitions run on their own sound-binding runtime and build the declaration tree from nested callback frames.

## Typed mission gameplay projection

`project_mission_gameplay(&MissionData)` maps every raw `Task_New` to a `GameplayTaskRecord`:

- Records carry task header metadata, type name, `GameplayTaskFamily` (`MissionFlow`, `Trigger`, `Pickup`, `Effect`, `Ai`, `Patrol`, `Object`, `Vehicle`, `StationaryGun`, `Animation`, `Audio`, `Other`), declared fields and trailing values.
- Declared fields are consumed by width (`ObjectPos`, `RGB`, `Real32x9`, `Real32x3`, `Real64x3` consume three values; scalar/string types consume one) and converted to typed `GameplayFieldValue` variants while keeping raw `DataValue` snapshots in every field.
- `VarString` expressions keep their exact source text; enum constants remain `Symbol` values; undeclared tasks preserve raw trailing arguments rather than inventing fields.
- Missing declared values, conflicting declarations and value/type mismatches fail closed with input and script PC diagnostics.

## Tests

Unit tests cover definition extraction, override precedence, named extras, sound groups/catalogs, player symbol resolution, typed mission fields and fail-closed malformed input. Opt-in `#[ignore]` corpus tests check measured counts for 24 weapons/seeds, 14 ammo records, 24 materials, 18 cycle entries, 9 categories, 5 ammo limits, 361/10/7 common sound callbacks and level-1 mission projection coverage.

## Mission flow runtime

`MissionFlowRuntime` consumes projected mission tasks and owns a 30 Hz expression-driven state machine without per-mission logic. Native task-type state schemas (`mission/task_state.rs`) publish zero-initialised script-visible state fields such as `CutScene_1203.nTick`, `Door_402.isClosed`, `AlarmControl_98.isAlarm` and `HumanSoldier_422.isDead` for every mission task instance, so fail-closed AI and flow scripts resolve their task-state symbols before subsystem handlers update them:

- Task symbols use the engine `<type>_<task id>` name format and publish through a shared mission global symbol table read by flow and AI runtimes.
- `LevelFlow` evaluate its complete/failed expressions into `isComplete`, `isFailed`, `nTick` and emit `Completed { next_mission_id }` or `Failed` outcomes using the manifest next-mission chain.
- `LevelTimer` evaluates `On`/`Reset`, accumulates `nTick` and exposes running HUD state.
- `StatusMessage` latches `Send` into `isSendt` with the first send tick; `CutScene` tracks run/reset ticks and emits completion transitions; `ConditionalContainer` emits edge changes; `DefineComputerObjective` tracks up to six expression-driven objectives; `EditVariable` accumulates expression deltas; `AreaActivate` exposes activity state.
- `ConditionalContainer` executes `Run at start` and `Run at stop` action expressions only on rising/falling condition edges, while flow tasks evaluate their state/VarString expressions each tick with standard script constants such as `GAME_FREQUENCY`, `WORLD_METER` and `MATH_PI`.
- Script commands used by flow expressions are native expression handlers in `flow/commands.rs` that return recovered values and update flow-script state: mission id, player-input/menu/music enable flags, music/SFX volumes, cut-scene deletion requests, LevelFlow failure/USA/break-key queries, subtitle registration and status-message clearing. The host gates player input on `Game_DisablePlayerInput`/`Game_EnablePlayerInput` and exposes the resulting flow state to gameplay/HUD consumers.
- `step()` advances one reference 1/30 s step, `advance(delta_seconds)` scales timers, cutscene ticks and edit-variable accumulation by real elapsed time, `hud()` exposes objectives/messages/timers/tick/outcome, `set_symbol()` feeds external state such as player death or key flags, and `restart()` resets all flow state, symbols and script-command state for full mission reloads.

## Player controller

`PlayerController` provides the first-person controller: stance-dependent eye heights above grounded feet (1.618 m standing, 1.278 m crouched, each combining the recovered 0.928 m grounded body-origin height with the recovered 0.69 m or 0.35 m target offset above the task origin), eight-direction run, alternate-gait and crouch root-motion velocities loaded from the retail player animation set and scaled by loaded `HumanPlayerGeneral` movement scale, jump/gravity/fall damage using the loaded vertical scale, the recovered three-height triangle-sweep collision (standing samples at 0.1/0.4/1.8 m, crouched at 0.1/0.2/1.3 m, skipping the lowest sample while grounded, projecting along wall normals and pushing out by the recovered 0.0025 m skin, with downward ground probing and grounded snap up to 0.5 m), view-cone interaction targets with hold progress, contextual third-person orbit only during interactions, stationary-gun view override offsets (0.2 m lateral, 0.5 m forward), pitch clamping to ±75 degrees, free-fly pause preserving state, and HUD/status snapshots separate from debug overlays. `step_delta` advances by real frame delta without a fixed-rate cap, jump launch is edge-triggered and uses the loaded vertical speed converted with the recovered raw-tick-to-metres-per-second factor (`5 / 18`), seeds persistent horizontal velocity from the normalized root-motion direction scaled by the loaded forward speed, accelerates airborne input by the loaded side-speed scale without drag, applies recovered fall acceleration and clears horizontal velocity on landing, and `camera_pose` resolves the current frame pose immediately after look input using the renderer right-axis convention. Ground movement follows the animation grid for forward, backward, strafe and diagonal inputs, including the crouched grid, instead of a single forward/side speed assumption. `step()` remains the reference 1/30 s fixed-step wrapper for deterministic tests.

## Gameplay runtimes

The `systems` module provides Bevy-free deterministic runtime foundations: ten-channel 4800 Hz animation timing with six-tick blends, interpolation mechanism state machines, shared data-driven weapon/inventory/hitscan/damage rules, AI perception/team/patrol/event states, a mission AI QVM script runtime with mission/common profile loading on the generic `ScriptRuntime` with script-named native `AIAction_*`/`AIFunction_*` bindings, recovered event/action constants, action capture, nested default-handler dispatch and deterministic RNG, car/aircraft/train/turret/stationary-gun kinematics, sprite particle/explosion descriptors with real-delta lifetimes, and a fixed 32-voice spatial audio mixer with linear/log attenuation, lateral pan, pitch clamp and 11-point graph envelopes. Weapon definitions and ammo drive runtime state without hardcoded weapon tables.

## Playtest verification refinements

The host derives triangle collision geometry from loaded model collision meshes (skipping portal-marked faces) plus an on-demand terrain control-tree collider, and passes that collision world into the real-delta player controller and camera occlusion; it advances player motion, mouse look, camera pose and gameplay systems every rendered frame, with yaw and strafe signs matching the free-fly camera. Completed missions can advance through the manifest next-mission id by locating the matching mission script under the data root, reloading mission data, flow, player spawn and AI state. Streamed audio voices use a four-second ring buffer with a 90% prefill target and decoder reset on loop rewind. Mission expressions tolerate absent or empty field values as zero-valued placeholders until the owning task subsystem updates them; flow/UI intrinsic calls resolve to native handlers with recovered return values, and all 14 location0 missions load, step and dispatch every AI event type in the opt-in corpus suite. Physics-object, menu/LOD and cut-scene subtitle script families outside the current gameplay path remain future bindings, alongside per-object state updates for doors, switches, terminals, generators and actors.
