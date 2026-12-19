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

The viewer launches in gameplay mode at the mission spawn pose. Gameplay `W` and `S` move along horizontal view yaw, `A` and `D` strafe, mouse motion adjusts yaw and pitch with the settings sensitivity, `Shift` runs, and `V` toggles first-person and third-person views. First-person places the camera at standing eye height; third-person offsets the camera behind and above the player anchor.

`F2` toggles developer free-fly mode, carrying the current camera pose into the free-fly camera and returning to the preserved player pose when toggled back. In free-fly mode `W` and `S` move along the view direction, `A` and `D` strafe, `Space` ascends and `Left Ctrl` descends along world up, `Shift` applies the boost multiplier to horizontal movement speed, and the mouse wheel scales the base speed multiplicatively within the configured minimum and maximum. `F1` toggles HUD visibility and `F3` toggles the detailed debug overlay.

`Esc` releases the captured pointer and shows the click-to-recapture hint. While released, another `Esc` or `Q` quits; closing the window always quits. The pointer is captured when the viewer is ready in a focused window or when the focused window is clicked. Capture hides the cursor and requests `CursorGrabMode::Locked`; the host consumes relative mouse motion directly and never warps the cursor. Focus loss releases capture, clears held keys, mouse buttons, accumulated motion and wheel deltas, and stops camera movement. Focus gain alone does not recapture; the next click does. Held keys and motion are ignored while pointer capture is inactive.

## Debug HUD

The HUD is a text-only Bevy UI overlay targeted at the host camera. It is visible by default, can start hidden through settings and toggles with `F1`. By default it shows a compact gameplay HUD with mission, active mode, camera view, player/camera pose and frame timing. `F3` toggles the detailed debug overlay, whose content is driven by one load summary captured at startup and current runtime state; it never reparses files or rebuilds asset lists per frame.

The overlay shows the selected mission path, load counts for tasks, typed placements, `HumanPlayer` spawns, models, textures, mesh sections, terrain cells/triangles/materials/tile maps/textures and sky layers, plus camera position, yaw, pitch, current speed, smoothed frame time and FPS, warning/error status, the bounded latest diagnostic and the capture hint. HUD camera labels and truncated diagnostics use plain ASCII (`deg` and `...`) and render in the bundled HUD font stack embedded in the viewer binary: Alexandria is the English primary font, Kelly Slab is the other-language primary font used when Alexandria lacks coverage, and Arimo is the secondary font, with a 2 px drop shadow. Frame timing uses an exponential moving average over real frame deltas. Full structured warnings and errors go to stderr and logs; the HUD keeps only a short summary and one bounded latest line.

## Build and runtime notes

The host enables Bevy windowing, UI, text, input, logging and font features. It enables winit's dynamic Wayland loading so builds do not require Wayland development headers. Linux runs still need the normal Bevy/winit runtime window libraries for Wayland or X11 and xkbcommon, plus a Vulkan-capable graphics driver supplied by the system. The Nix development shell provides those window libraries, the Vulkan loader and the host graphics-driver library and ICD directories when present. No Nix-specific path or host setup is baked into source, docs or tests.

## Provisional behavior and deferred work

Viewer defaults for speed, boost, vertical speed, wheel steps, sensitivity, HUD visibility and window size are provisional tuning values, not parity constants. Camera feel, pointer capture on the selected desktop backend, HUD legibility, resize behavior and clean quit remain provisional until the maintainer playtest. Full gameplay combat, AI, vehicles, collision, weapons, audio, menus, in-app settings pages, fullscreen switching, automatic config writes and other missions remain outside this host slice.
