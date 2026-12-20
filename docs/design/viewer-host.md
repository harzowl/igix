# Viewer host and launch

`igix-host` owns the Bevy window, schedules, free-fly camera, pointer capture, debug HUD and clean exit path. `apps/igix-app` orchestrates settings, data validation, mission loading, world assembly and render planning before it asks the host to open a window. Bevy stays confined to `igix-render` and `igix-host`; the app depends only on the `igix` facade.

## Launch order and exit contract

`ViewerSession::prepare` validates settings values and the mission path and builds the camera, HUD and window configuration without creating a Bevy app. The app calls it only after settings loading, data-root validation, mission bootstrap, static world assembly and `RenderSceneData::from_world` have all succeeded. `ViewerSession::launch` then builds the Bevy app with `DefaultPlugins`, `StaticRenderPlugin` and the host plugin, so the window opens already pointed at the loaded scene.

Exit codes follow one contract:

- `0` for a successful viewer run, `--help` and `--version`.
- `2` for CLI, configuration-file, settings-value and mission-path errors.
- `1` for data-root, mission, format, scene, render or runtime failures.

Fatal pre-window failures print a single structured diagnostic to stderr in the shared `stage: input: reason` vocabulary and never reach the window stage. `DataRoot::open` validates a readable data root and `missions/` directory without requiring, opening or fingerprinting `IGI.exe`. The configuration surface is generated in [configuration.md](../configuration.md); the host consumes those fields rather than defining a second settings list.

## Window, camera and frame loop

The host opens one resizable window titled `IGIX - <mission>`. Default size, VSync and initial HUD visibility come from the settings schema. VSync enabled maps to Bevy's `AutoVsync` present mode; disabled maps to `AutoNoVsync`. Closing the window quits cleanly.

The camera starts at the render-local `HumanPlayer` spawn pose with the extracted yaw and pitch. It uses the renderer baseline vertical FOV through `baseline_projection`, so resizing updates aspect-driven widescreen framing without stretching. Movement applies the real frame delta from Bevy's `Time`; the camera's transform is updated before transform propagation and renderer tracking read it in `PostUpdate`. The clear colour comes from the mission sky through `RenderSceneData`.

## Controls and capture

`W` and `S` move along the view direction, `A` and `D` strafe, `Space` ascends and `Left Ctrl` descends along world up. Mouse motion adjusts yaw and pitch with the settings sensitivity; `Shift` applies the boost multiplier to horizontal movement speed; the mouse wheel scales the base speed multiplicatively within the configured minimum and maximum. `F1` toggles the HUD.

`Esc` opens the in-mission pause menu while captured gameplay is active: pointer capture is released, the cursor becomes visible, and the simulation is paused without losing state. Each gameplay frame the host applies live switch, terminal and explode-object model selections to the renderer's presentation variant entities, syncs each authored soldier's gameplay position, heading, weapon stand/moving/firing clip state and scripted fallback clip to dynamic character selection components by raw soldier task index, and applies authored config-scaled AI gunfire/grenade blast damage to the player health HUD after advancing the session. The pause overlay shows a centered double-bordered green panel over a dimmed scene with the title `Game Paused`, the entries `Resume Game`, `Restart Mission`, `Sound`, `Controls` and `Quit to Main Menu`, with the retail pointer sprite installed as the native OS cursor. It expands horizontally from the center while keeping its vertical size over four recovered 30 Hz menu updates (about 0.133 s), and closes back horizontally toward the center over the same duration while gameplay resumes. `Resume Game` or `Esc` returns to gameplay and recaptures the pointer; `Restart Mission` uses the gameplay retry path; `Sound` and `Controls` open provisional submenus with a `Back` row; `Quit to Main Menu` exits the application cleanly. Up/down/W/S navigate, Enter/Space activates, Left/Backspace returns from submenus, and pointer rows highlight and activate on click. In free-fly or non-gameplay viewer mode `Esc` keeps the original release/quit semantics: it releases capture and shows the click-to-recapture hint, and while released another `Esc` or `Q` quits. Closing the window always quits. The pointer is captured when the viewer is ready in a focused window or when the focused window is clicked. Capture hides the cursor and requests `CursorGrabMode::Locked`; the host consumes relative mouse motion directly and never warps the cursor. The host decodes the retail `menusystem` `pointer.spr` 20x22 sprite and installs it as a native OS custom cursor using the decoded image with hotspot `(2, 0)` matching the recovered `(-2, 0)` top-left offset whenever capture is released; pointer capture hides the OS cursor, and synthetic data roots without the sprite fall back to the default OS arrow cursor. While captured, holding the primary mouse button fires the active player weapon, `R` starts a reload and `Tab` cycles to the next loaded weapon-cycle entry. Focus loss releases capture, clears held keys, mouse buttons, accumulated motion and wheel deltas, and stops camera movement. Focus gain alone does not recapture; the next click does. Held keys and motion are ignored while pointer capture is inactive.

## Gameplay HUD

When the loaded world carries decoded status-screen sprites, the host renders the retail bottom-left health silhouette in a gameplay UI layer under the camera. The green ring/bracket background sprite sits at the recovered 6.25% width and 89.5833% height anchor; the orange striped figure is bottom-anchored and cropped from the top by the current health fraction. The debug HUD remains a separate F1-toggleable layer.

## Gameplay view model

When gameplay definitions resolve the first cycle weapon, the world loader builds the retail HumanView `005_01_1` arm/hand mesh with skeleton 5 posed by that weapon's stand clip and attaches the weapon's `gun_model` mesh rigidly at recovered HumanView bone 3 using the evaluated bone position and rotation. No arbitrary hand or weapon placement constants are used: the posed hand mesh and bone-attached weapon already live in camera-local engine space with forward along `-Z`. The renderer copies the active camera transform onto the view-model batches before transform propagation so the view model moves in the same frame as the camera, applies the recovered HumanView projection width (`tan 30 deg` relative to the world `tan 45 deg` width) to camera-local X/Y coordinates so the view model matches retail first-person framing, uses frustum culling disabled, keeps each section's retail lighting state and disables fog. Aim/fall offsets, sway/recoil, weapon switching and first-person fire animations remain provisional. Enemy characters use the same loaded `gun_model` from their primary `Gun` task; the world loader derives the hand bone from each skeleton's terminal right-side arm chain and the renderer follows the parent character animation pose with the enemy weapon model each frame.

## Debug HUD

The debug HUD is a text-only Bevy UI overlay targeted at the host camera. It is visible by default, can start hidden through settings and toggles with `F1`. Its content is driven by one load summary captured at startup and current runtime state; it never reparses files or rebuilds asset lists per frame.

The overlay shows the selected mission path, load counts for tasks, typed placements, `HumanPlayer` spawns, models, textures, mesh sections, terrain cells/triangles/materials/tile maps/textures and sky layers, plus camera position, yaw, pitch, current speed, smoothed frame time and FPS, warning/error status, the bounded latest diagnostic and the capture hint. HUD camera labels and truncated diagnostics use plain ASCII (`deg` and `...`) and render in the bundled HUD font stack embedded in the viewer binary: Alexandria is the English primary font, Kelly Slab is the other-language primary font used when Alexandria lacks coverage, and Arimo is the secondary font, with a 2 px drop shadow. Frame timing uses an exponential moving average over real frame deltas. Full structured warnings and errors go to stderr and logs; the HUD keeps only a short summary and one bounded latest line.

## Build and runtime notes

The host enables Bevy windowing, UI, text, input, logging and font features. It enables winit's dynamic Wayland loading so builds do not require Wayland development headers. Linux runs still need the normal Bevy/winit runtime window libraries for Wayland or X11 and xkbcommon, plus a Vulkan-capable graphics driver supplied by the system. The Nix development shell provides those window libraries, the Vulkan loader and the host graphics-driver library and ICD directories when present. No Nix-specific path or host setup is baked into source, docs or tests.

## Provisional behavior and deferred work

Viewer defaults for speed, boost, vertical speed, wheel steps, sensitivity, HUD visibility and window size are provisional tuning values, not parity constants. Camera feel, pointer capture on the selected desktop backend, HUD legibility, resize behavior and clean quit remain provisional until the maintainer playtest. Main-menu screens, full in-app settings pages, fullscreen switching, automatic config writes, other missions and LOD or animated-lighting behavior remain outside this host slice.
