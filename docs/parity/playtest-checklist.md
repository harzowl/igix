# Maintainer playtest checklist

The maintainer is the acceptance oracle. Automated checks and agents can prepare the handoff and record evidence, but they cannot confirm parity. The full acceptance contract is [issue #13](https://github.com/harzowl/igix/issues/13) and [ADR 0006](../adr/0006-acceptance-matrix.md).

## Hard gates

1. **Default repository gate:** `tools/check.sh` passes from a clean checkout. It runs formatting, hygiene, parity ledger validation and closure, generated configuration-reference freshness, clippy, cargo-deny, workspace tests and doc tests.
2. **Opt-in retail-corpus suite:** `IGIX_CORPUS_DIR=<data-root> cargo test --workspace -- --ignored` passes locally. It runs the full `location0/level1` structural invariants from issue #13 and the all-14 bootstrap smoke. Corpus tests stay ignored in the default gate and fail with a setup message when the variable is missing.
3. **Maintainer playtest gate:** the maintainer completes S0–S8 on the release build and reports each pass or mismatch with the [playtest template](playtest-template.md). No blocking mismatch may remain open.

The launch command is:

```sh
cargo run --release -p igix-app -- --game-dir <data-root>
```

Agent/preflight checks run the release binary inside headless Sway rather than the maintainer desktop session:

```sh
tools/check.sh
IGIX_CORPUS_DIR=<data-root> cargo test --workspace --no-fail-fast -- --ignored
cargo build --release -p igix-app
# Optional headless launch smoke (uses WLR_BACKENDS=headless and a private wrapper runtime):
SWAY_BIN=<sway> tools/playtest-headless-sway.sh <data-root> location0/level1
```

Use the default mission `location0/level1`, or pass `--mission location0/level1`. The equivalent built binary is `target/release/igix`; game data can also come from `IGIX_GAME_DIR` or `igix.toml`.

## Route S0–S8

- **S0 - Launch and load summary.** The window opens only after load. The HUD shows `location0/level1`, the level1 load counts required by issue #13, spawn camera and speed, updating frame time/FPS, zero warnings/errors and the capture hint. Stderr has no fatal diagnostic.
- **S1 - Spawn view.** The camera starts at the spawn origin. Terrain, building and prop geometry, doors, textures, sky, lighting and fog are visible and coherent; there is no missing-world or missing-texture state.
- **S2 - Terrain material boundary.** Fly low across a boundary between terrain materials. Inspect base textured terrain, additive secondary material regions and lightmap modulation for coherent coverage, UV alignment and intact surfaces.
- **S3 - Buildings, props and doors orbit.** Orbit building clusters, rigid props and doors at close and medium range. Verify transforms and full orientation, model-to-texture mapping, diffuse vertex lighting and fog behavior.
- **S4 - Alpha and transparent surfaces.** Inspect chain-link, fence cutouts and other alpha-tested or blended surfaces. Check additive and multiplicative terrain/surface behavior and overlapping transparent surfaces for missing or clearly broken rendering.
- **S5 - Sky and horizon.** Look toward the open horizon. Verify clear colour, dome gradient, both cloud layers, scroll/wrap, tint, opacity, near fade and sky rendering behind terrain.
- **S6 - High-altitude overview.** Climb above the map and fly around its extent. Verify terrain continuity, model placement coverage, sky/terrain horizon integration and no gross coordinate drift or missing regions.
- **S7 - Controls, HUD, focus and resize.** Exercise `W`/`S`, `A`/`D`, `Space`, `Left Ctrl`, mouse look, `Shift` boost, wheel speed, `F3` debug HUD toggle, `Esc` release/recapture, `Q` and second `Esc` quit, click-to-recapture, focus-loss input clearing and resizable widescreen aspect. Confirm the HUD updates and stays legible.
- **S8 - Clean quit.** Quit with the documented keys and by closing the window. There is no crash, hang or panic.

## Gameplay route and general maintainer checklist

The release build launches the default mission `location0/level1` through the same CLI contract and starts integrated gameplay from the recovered mission and definition scripts. Use `--mission` to check representative missions as the generic runtimes expand across all 14 missions. Keep every capability provisional until maintainer sign-off.

- [ ] **G0 - Gameplay startup and definitions.** Load mission scripts and retail weapon/ammo/player/material/sound/weapon-config definitions with no hardcoded tables; F3 debug HUD toggle starts hidden and stays off during normal play, F2 free-fly pause preserves state, and capture/exit semantics work.
- [ ] **G1 - Mission flow.** Objectives, timers, status messages, conditional containers, cutscenes and `LevelFlow` completion/failure update from mission expressions; each mission plays its authored intro cutscene camera timeline on load (player input/look held) with authored letterbox/viewport scaling, camera filters/shake, localized subtitles, conditional cutscene sounds and AnimTask-driven vehicle/train motion, `Esc` skips it through the scripted break-key container stop path restoring menu/music/input and clearing transient cutscene effects, later intro/outro cutscenes keep advancing their authored timelines and object/effect events, Enter retries a failed mission back to its intro cutscene, and completion exposes the manifest next-mission id.
- [ ] **G2 - Player control and camera.** WASD/F/Ctrl/Space first-person movement, crouch/stance, jump/fall, collision/step-up, view-cone interaction prompts/progress, contextual third-person orbit and stationary-gun view override match the agreed controller contract; no normal view-toggle key.
- [ ] **G3 - Animation and mechanisms.** Character/object clips, events, blends and mechanisms (doors/switches/elevators/rotating/destructibles) follow recovered task data and observable transforms; cutscene-driven door open motion, elevator travel, explodable object destruction effects and binocular/gun-holder visibility affect presentation.
- [ ] **G4 - Combat and pickups.** Shared player/AI weapon cadence, clip/burst, spread/recoil, reload, switching, pickups, hitscan/projectiles, material feedback, damage and death use loaded weapon/ammo/material data; grenade/flashbang blast extras, mine timing/radii, medipack factor and knife range come from loaded definitions; known engine-native gaps (grenade fuse/launch offset, mine placement policy, missile payload mapping, pickup UI/audio/lock/duplicate-amount confirmation) are recorded in the ledger.
- [ ] **G5 - AI.** Scripted patrol, perception, alarm/event, alert/engage/dead transitions, fall-flat prone gating and panic routing follow mission AI data with deterministic behavior; the engine-native per-node 20x20 occupancy reservation grid for cover/panic candidate selection remains an explicit follow-up gap pending exact grid-to-world evidence or playtest confirmation.
- [ ] **G6 - Vehicles, trains, aircraft and guns.** Scripted car/heli/plane/train motion, spline train placement, AI turrets and player M2HB mount/detach/aim/fire/recoil behave from data without player driving of non-mountable vehicles.
- [ ] **G7 - Effects.** Authored smoke/weather/mine-field/explosion/material-impact parameters drive particle descriptors, decals, impact/footstep/landing/rain sounds and explosion bursts; billboard sprite cards, oriented decal quads, one-pixel screen-space tracer lines and recovered bucket/line-list rain or snow-card weather batches select authored LOOP frames, colours, recovered alpha/additive/darkening blends, emission order preserved across separate effect entities, 30 Hz frame advancement, 12×12 weather cell-grid replication
      with viewport frustum culling, traceline corner probes, geometry-clipped camera-band slabs and fade values, with ordering relative to other transparent world batches and final visual parity confirmed by playtest and any missing-art fallback visibly labelled.
- [ ] **G8 - Audio.** ILSF samples, sound definitions/graphs/triggers, 32-voice mixer, spatial attenuation/pan, pitch clamp, conditional cutscene sound playback, scripted music enable/volume and SFX volume work through the host output path with silent fallback when no external player or audio device exists.
- [ ] **G9 - Representative missions.** Load default mission 1 and representative further missions with `--mission`, confirm no hardcoded mission logic and record fidelity gaps as linked follow-up issues.

General maintainer list: verify the release binary opens after-load only, runs at a usable frame rate, shows legible gameplay HUD separately from F3 debug, responds to all agreed controls, preserves state across F2 free-fly, reloads cleanly on retry/Enter, exits cleanly, and records pass/mismatch with capability IDs and commit.

Visual fidelity differences are diagnostic only unless they break a gate-level completeness or functionality item or the maintainer marks a linked mismatch blocking.

## Capability mapping for reports

Use the ledger IDs below when reporting checkpoint results. A capability is confirmed only after its matching pass is recorded in `parity/confirmations.toml` with an evidence URL.

- **S0:** `viewer.settings_schema`, `viewer.config_precedence`, `viewer.generated_config_reference`, `viewer.data_root_validation`, `viewer.startup_fail_closed`, `viewer.mission_selection`, `viewer.window_presentation`, `viewer.debug_hud`, `assets.data_root_layout`, `assets.mount_order`, `assets.resource_lookup`, `formats.ilff.*`, `formats.loop.*`, `formats.mtp.*`, `formats.mef.*`, `formats.terrain.*`, `formats.qvm.*`, `mission.bootstrap.*`, `mission.extract.*`.
- **S1:** `terrain.static_inputs`, `terrain.leaf_geometry`, `render.transforms`, `render.mesh_sections`, `render.colour_pipeline`, `render.vertex_lighting`, `render.fog`, `render.sky_dome`, `render.camera_projection`.
- **S2:** `terrain.material_assignment`, `terrain.multi_pass_render`, `formats.terrain.control_tree`, `formats.terrain.geometry_blocks`, `formats.loop.terrain_atlas`.
- **S3:** `render.mesh_sections`, `render.transforms`, `render.vertex_lighting`, `render.fog`, `formats.mef.inner_ilff`, `formats.mef.vertex_layouts`, `formats.mef.section_indices`, `formats.mef.unknown_fields`, `formats.mtp.form_chunks`, `formats.mtp.model_texture_map`.
- **S4:** `render.alpha_passes`, `render.pass_order`, `formats.loop.texture_formats`.
- **S5:** `render.sky_dome`, `render.sky_clouds`, `formats.loop.sky_layers`, `render.fog`.
- **S6:** `terrain.control_tree_visibility`, `terrain.leaf_geometry`, `terrain.static_inputs`, `render.transforms`, `render.pass_order`.
- **S7:** `viewer.free_fly_controls`, `viewer.mouse_capture_focus`, `viewer.defaults`, `viewer.debug_hud`, `viewer.window_presentation`, `render.camera_projection`.
- **S8:** `viewer.window_presentation`, `viewer.startup_fail_closed`.

The wildcard entries in S0 cover every seeded format and mission bootstrap/extraction capability; list the individual IDs in the report when confirming them.

## Evidence recording

1. The maintainer opens the handoff playtest issue using the issue template in [playtest-template.md](playtest-template.md) and records the build commit.
2. After each checkpoint or mismatch, the maintainer posts the structured comment template. Report only project-level observations: no local paths, hostnames, GPU or display-server details and no captured assets or screenshots in the repository or public records.
3. For each passed report, the maintainer records a confirmation entry in `parity/confirmations.toml` with `id`, `capability`, `by`, `date`, an `evidence` URL on the playtest issue and a short `note`, and sets the capability ledger status to `confirmed` with its `confirmation` id. Agents do not add or edit confirmations to self-confirm behavior.
4. A mismatch opens a `type:bug` issue naming the capability IDs, checkpoint, build, expected/observed behavior and the maintainer's blocking `yes/no` flag. A previously confirmed capability reverts to `provisional` and links the mismatch.
5. Run `python3 tools/parity/check.py --closure` and `tools/check.sh` before requesting acceptance closure.

## Ledger closure

`python3 tools/parity/check.py --closure` fails while any seeded capability is `not-started`. Every provisional capability must have implementation paths, provenance, at least one anchored automated test and gap notes; every confirmed capability must have a matching maintainer confirmation record and evidence URL. The playtest issue remains open until the maintainer posts a passing S0–S8 run or all blocking mismatches are resolved.
