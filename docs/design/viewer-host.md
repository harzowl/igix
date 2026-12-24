# Viewer host and launch

- `igix-host` owns the window, schedules, free-fly camera, pointer capture, debug HUD and exit.
- `apps/igix-app` orchestrates settings, validation, mission/world load and render planning.
- It does this before asking the host to open a window.
- Bevy stays confined to `igix-render` and `igix-host`.
- The app depends only on the `igix` facade.

## Launch order and exit contract

- `ViewerSession::prepare` validates settings values and the mission path.
- It builds the camera, HUD and window configuration without creating a Bevy app.
- The app calls it only after settings loading, data-root validation and mission bootstrap.
- It also follows static world assembly and `RenderSceneData::from_world` success.
- `ViewerSession::launch` builds the app with `DefaultPlugins`, `PipelinedRenderingPlugin`.
- The plugins are `StaticRenderPlugin` and the host plugin; the window opens at the loaded scene.
- Pipelined rendering runs the render schedule on its own thread, overlapping the next main update.
- The single-threaded task pool avoids starting extra worker threads.
- Exit codes follow one contract:
- `0` for a successful viewer run, `--help` and `--version`.
- `2` for CLI, configuration-file, settings-value and mission-path errors.
- `1` for data-root, mission, format, scene, render or runtime failures.
- Fatal pre-window failures print one structured diagnostic to stderr.
- It uses the shared `stage: input: reason` vocabulary and never reaches the window stage.
- `DataRoot::open` validates a readable data root and `missions/` directory.
- It does not require, open or fingerprint `IGI.exe`.
- The configuration surface is generated in [configuration.md](../configuration.md).
- The host consumes those fields rather than defining a second settings list.

## Window, camera and frame loop

- The host opens one resizable window titled `IGIX - <mission>`.
- Default size, VSync and initial HUD visibility come from the settings schema.
- VSync enabled maps to Bevy's `AutoVsync` present mode; disabled maps to `AutoNoVsync`.
- Closing the window quits cleanly.
- The camera starts at the render-local `HumanPlayer` spawn pose with extracted yaw and pitch.
- It uses the renderer baseline vertical FOV through `baseline_projection`.
- Resizing therefore updates aspect-driven widescreen framing without stretching.
- Movement applies the real frame delta from Bevy's `Time`.
- The camera transform updates before propagation; renderer tracking reads it in `PostUpdate`.
- The clear colour comes from the mission sky through `RenderSceneData`.

## Controls and capture

- Generated settings bind gameplay, free-fly, weapon-category, alternate-fire, Peek and optics.
- Settings are `[inputs]`, `[inputs.weapon_categories]` and `[actions]`.
- They define IGIX defaults and accept a comma-separated string or a TOML list of key/mouse tokens.
- Setting an action to `"profile"` inherits that action from the loaded `GOInRemap` entries.
- `"none"` or an empty list unbinds it.
- One key or mouse token can bind only one action.
- An unsupported token, loaded profile remap or binding conflict fails before window launch.
- The generated settings reference lists the default bindings.
- Key, mouse and wheel token examples: `W`, `LeftCtrl`, `LeftAlt`, `Space`, `F3`, `Numpad0`.
- More examples: `MouseLeft`, `MouseRight`, `WheelUp` and `WheelDown`.
- `Shift` boost, wheel scaling, pointer capture and `F2`, `F3` are viewer-owned.
- `Esc`, `Q` and `Enter` are also viewer-owned.
- The configuration scripts define no actions for them.
- Mouse motion adjusts yaw and pitch with settings sensitivity and optional inversion.
- `Shift` applies the boost multiplier to horizontal movement speed.
- The mouse wheel scales base speed multiplicatively within configured minimum and maximum.
- `F3` toggles the debug HUD.
- Peek and optic zoom actions are sampled as held inputs.
- One-shot fire, alternate-fire, weapon-selection, reload, jump, binocular and wheel zoom latch.
- Latching holds until the next fixed 30 Hz combat tick so quick taps or scrolls are not dropped.
- Alternate fire is sampled once per press.
- It toggles MP5SD aim or Dragunov scope mode there.
- It also triggers one M16A2 M203 secondary shot per press.
- Settings precedence is CLI option, `--set`, environment, edited `igix.toml` and profile seed.
- The remaining precedence level is the built-in default.
- An untouched auto-generated default config file counts as compiled defaults, not an override.
- Input bindings use the configured value unless the action explicitly selects `"profile"`.
- Profile display size and gamma seed the window and camera color grading.
- Explicit viewer settings remain authoritative.
- Profile audio enables and volumes seed initial flow music/SFX state before mission scripts.
- Speech values remain in the active profile and settings until speech playback is implemented.
- `Esc` opens the in-mission pause menu while captured gameplay is active.
- Pointer capture releases, the cursor becomes visible, and simulation pauses without losing state.
- Each gameplay frame the host applies live switch, terminal and explode-object model selections.
- It applies them to the renderer's presentation variant entities.
- The host syncs each soldier's gameplay position and heading to character selection components.
- It syncs stand/moving/firing clip state and fallback clip by raw soldier task index.
- It rebuilds transient combat effect entities from the session's effect descriptors.
- It applies config-scaled AI gunfire/grenade blast damage to the health HUD after advancing.
- Combat effects use unlit blended materials for smoke, explosion, tracer and decal descriptors.
- Tracers project recovered near-clipped one-pixel screen-space lines with ammo-gradient fractions.
- Tracer alpha is depth-attenuated; decals use authored material textures.
- Cutscene presentation draws letterbox bars and QVM mode/colour/noise filters through a UI shader.
- The filters are line/band/handicam and the shader is ordered beneath all other UI overlays.
- The band pass multiplies the scene; grey CAMERA N label, brackets and timecode stay unfiltered.
- Localized subtitles, notifications, binocular mask and letterbox also remain unfiltered.
- Band passes draw multiplicative 5% alternating band blocks with 2-pixel gradient rows.
- A CAMERA N label cycles by authored BAND_UPDATE keyframes.
- Line/handicam passes alpha-blend 4-pixel scanlines and the three-word PRNG line streak table.
- The streak table is driven by authored Noise.
- Cutscene labels/timecode decode retail `computer/font1.fnt` bitmap glyphs with baked outlines.
- They keep the reference 117x20 font box, retail advances and 100/128 grey primitive colour.
- They anchor at the reference 90%/80% display fractions and -50 px band-label offset.
- The battery overlay decodes `common/sprites/sprites.res` at retail geometry with vertical flip.
- It uses keyframe-local blink and 128/128 tint.
- Bitmap text supports bold, italic and outline styling.
- It falls back to the embedded Arimo host font only when the retail bitmap font is absent.
- Subtitles and notifications keep the gameplay font stack, all from loaded flow/camera state.
- Overlays clip inside the active non-letterbox viewport.
- Scripted door/elevator poses and AI gun-holder visibility publish to dynamic renderer placements.
- `Game_CutsceneDelete` clears transient effect entities.
- Host audio decodes ILSF samples and maintains spatial voices and looping music with profile gains.
- It converts authored DefineSound raw z-up offsets into render-local metres.
- Conversion uses root-leaf overwrite and group-child retention.
- It uses owner-orientation rotation for radar/siren/rotating sources.
- It attenuates by authored min/max metres with lateral pan.
- It preserves authored SoundDef looping for conditional, ambient, object and world sources.
- Transient event sounds stop at sample end, and door/elevator move loops release when motion ends.
- It clears stale gameplay voices, one-shots and queued PCM on cutscene entry.
- Same-frame cutscene requests are kept.
- It suppresses animation-trigger and world sources whose owning task has a disabled ancestor.
- It queues animation-trigger events crossed by first-person view-model playback at the listener.
- It clamps mixed PCM and feeds a Bevy `AudioPlugin` streaming source on the default output device.
- `--mute-audio` disables `AudioPlugin` and output entirely for headless/test runs.
- Exact retail effect sprites, muzzle flash, decals and recoil remain provisional.
- Direct audio-device output and menu music screens also remain provisional.
- The pause overlay shows a centered double-bordered green panel over a dimmed scene.
- Its title is `Game Paused` with `Resume Game`, `Restart Mission`, `Sound`, `Controls`.
- The last entry is `Quit to Main Menu`; the retail pointer sprite is the native OS cursor.
- It expands horizontally from center keeping vertical size over four recovered 30 Hz menu updates.
- That is about 0.133 s; it closes back horizontally over the same duration while gameplay resumes.
- `Resume Game` or `Esc` returns to gameplay and recaptures the pointer.
- `Restart Mission` uses the gameplay retry path and restarts vehicles.
- It resets audio voices/music caches and weather simulations on the mission revision.
- `Sound` and `Controls` open provisional submenus with a `Back` row.
- `Quit to Main Menu` exits the application cleanly.
- Up/down/W/S navigate, Enter/Space activates and Left/Backspace returns from submenus.
- Pointer rows highlight and activate on click.
- In free-fly or non-gameplay viewer mode `Esc` keeps the original release/quit semantics.
- It releases capture and shows the click-to-recapture hint.
- While released another `Esc` or `Q` quits; closing the window always quits.
- The pointer is captured when the viewer is ready in a focused window or that window is clicked.
- Capture hides the cursor and requests `CursorGrabMode::Locked`.
- The host consumes relative mouse motion directly and never warps the cursor.
- The host decodes retail `menusystem` `pointer.spr` 20x22 into a native OS custom cursor.
- It uses hotspot `(2, 0)` matching the recovered `(-2, 0)` offset when capture releases.
- Pointer capture hides the OS cursor; roots without the sprite use the default OS arrow.
- While captured, configured fire input fires the active player weapon.
- Reload starts on its configured key.
- Next and previous weapon actions cycle loaded owned entries.
- Weapon-category inputs select category slots, skipping unowned and empty non-selectable weapons.
- Focus loss releases capture and clears held keys, mouse buttons, motion and wheel deltas.
- Focus loss stops camera movement; focus gain alone does not recapture, the next click does.
- Held keys and motion are ignored while pointer capture is inactive.

## Gameplay HUD

- With decoded status-screen sprites, the host renders the retail bottom-left health silhouette.
- It draws in a gameplay UI layer under the camera at the bottom left.
- The green ring/bracket background sprite sits at the 6.25% width and 89.5833% height anchor.
- The orange striped figure is bottom-anchored and cropped from the top by health fraction.
- The same layer renders a bottom-right text HUD with the active loaded weapon display name.
- It shows `clip / reserve` counts, or `--` for weapons without an ammo record such as the knife.
- It updates from the active per-weapon runtime.
- It centers the loaded status-screen crosshair sprite.
- It shows that crosshair only when the active weapon's sight display type requests it.
- Exact retail weapon label/icon layout and ammo widget styles remain provisional.
- The debug HUD is a separate F3-toggleable layer, hidden by default.

## Gameplay view model

- Per loaded weapon-cycle weapon, the loader builds a retail HumanView `005_01_1` arm/hand mesh.
- It uses skeleton 5 posed by that weapon's stand clip.
- It attaches the weapon's `gun_model` mesh rigidly at recovered HumanView bone 3.
- Attachment uses the evaluated bone position and rotation.
- Dynamic gun attachments (`GunClip`/`CABarrel`/`Gunx2`, bone 52) stay separate from the body.
- Those use gun event slot four and follow per-clip skeleton bone poses.
- `GunMovingPart`/`CAClip` through slot five on bone 55 also follow per-clip bone poses.
- Slides, barrels and magazines animate with fire, reload and other weapon actions.
- Static weapon, enemy weapon and effect meshes recursively merge visible `ATTA` attachments.
- Merging composes local transforms kept from the attachments.
- Static placements keep separate attachment placements for magic-object behaviors.
- The standalone HumanView path retains the stand clip's root translation.
- Placed world characters keep the skeleton origin fixed without offsetting skinned bones.
- Shared model textures are deduplicated across variants.
- No arbitrary hand or weapon placement constants are used.
- Each posed hand mesh and attached weapon lives in camera-local space with forward `-Z`.
- The renderer copies the active camera transform onto all view-model batches before propagation.
- The view model therefore moves in the same frame as the camera.
- It adds the gameplay landing reaction offset on top of the dipped camera eye.
- It applies the recovered HumanView projection width (`tan 30 deg` vs world `tan 45 deg`) to X/Y.
- The view model therefore matches retail first-person framing.
- It disables frustum culling, keeps each section's retail lighting state and disables fog.
- The host spawns a dedicated overlay `Camera3d` with order 1 and no colour clear.
- The overlay copies the main camera's transform and projection.
- View-model batches render only on its render layer with a freshly cleared depth buffer.
- Bullet-hole decals, particles, tracers and geometry never draw over the weapon or muzzle.
- All viewer and gameplay UI targets that topmost overlay camera so UI runs above the weapon.
- The host toggles the matching weapon-id variant visible each frame from the active weapon runtime.
- Selecting another owned weapon switches both the posed hand clip and displayed gun model.
- Loaded clips (`StandAnim`, `MoveAnim`, `FireAnim1..3`, `ReloadAnim`) drive first-person skinning.
- They use the recovered player action state.
- Looping stand, walk, run and crouch actions crossfade over the `PrepareBoneRigTrack` 0.2 s blend.
- The blend is six 30 Hz updates with per-bone quaternion slerp when movement starts or stops.
- Looping actions wrap at their loaded duration.
- Firing restarts at keyframe zero for every shot and holds at the loaded clip end.
- Reloading one-shot actions hold at their loaded clip end.
- Movement, reload input, fire input or queued weapon switch do not cut them.
- Authored clip event triggers during view-model playback queue loaded animation-trigger sounds.
- Those sounds play from the listener, including the Glock reload clip's `glock_reload_1..3`.
- Peek applies the recovered body-state `0x2c` lean offsets to the swept camera eye.
- Landings apply the recovered single half-sine camera dip.
- The view model drops an additional `0.075` share of the dip before both return together.
- Weapon switching plays the recovered non-skippable holster/equip pose.
- The hand and weapon rotate to authored lower targets (`-35°` X and `-20°` Z).
- That takes eleven recovered 30 Hz updates at `3.3333°/1.905°/update`.
- The equipped weapon swaps at the lowered midpoint, then returns over eleven more updates.
- Movement, fire, reload and further switch inputs cannot interrupt either phase.
- The pose angle is sampled continuously from real frame delta with recovered rates and duration.
- The motion stays smooth at any frame rate while state transitions retain their 30 Hz timing.
- Sway/recoil and aim sway remain provisional.
- Enemy characters use the same loaded `gun_model` from their primary `Gun` task.
- The world loader derives the skeleton's terminal unskinned auxiliary bone as the weapon bone.
- The renderer follows the parent character animation pose with the enemy weapon model each frame.

## Debug HUD

- The debug HUD is a text-only Bevy UI overlay targeted at the host camera.
- It is hidden by default, can start visible through settings and toggles as one layer with `F3`.
- Its content is driven by one startup load summary plus current runtime state.
- It never reparses files or rebuilds asset lists per frame.
- HUD text refreshes are throttled to at most ten per second.
- Gameplay HUD, pause UI and root visibility writes only touch components when values change.
- Unchanged UI nodes therefore skip per-frame text layout and change propagation.
- The overlay shows the selected mission path, load counts for tasks and typed placements.
- It shows `HumanPlayer` spawns, models, textures, mesh sections and sky layers.
- It also shows terrain cells/triangles/materials/tile maps/textures.
- It shows camera position, yaw, pitch, current speed, smoothed frame time and FPS.
- It shows warning/error status, the bounded latest diagnostic and the capture hint.
- HUD camera labels and truncated diagnostics use plain ASCII (`deg` and `...`).
- They render in the bundled HUD font stack embedded in the viewer binary.
- Alexandria is the English primary font.
- Kelly Slab is the other-language primary font used when Alexandria lacks coverage.
- Arimo is the secondary font, with a 2 px drop shadow.
- Frame timing uses an exponential moving average over real frame deltas.
- Full structured warnings and errors go to stderr and logs.
- The HUD keeps only a short summary and one bounded latest line.

## Build and runtime notes

- The host enables Bevy windowing, UI, text, input, logging and font features.
- It enables winit's dynamic Wayland loading so builds do not require Wayland development headers.
- Linux runs still need normal Bevy/winit runtime window libraries for Wayland or X11 and xkbcommon.
- They also need a Vulkan-capable graphics driver supplied by the system.
- The Nix development shell provides those window libraries, the Vulkan loader and ICD directories.
- It provides the host graphics-driver library when present.
- No Nix-specific path or host setup is baked into source, docs or tests.

## Provisional behavior and deferred work

- Viewer defaults for speed, boost, vertical speed, wheel steps and sensitivity are provisional.
- HUD visibility and window size are also provisional tuning values, not parity constants.
- Camera feel, pointer capture, HUD legibility, resize and clean quit await maintainer playtest.
- Main-menu screens, settings pages, fullscreen switching and auto config writes stay outside.
- Other missions and LOD or mission-clock animated-lighting behavior stay outside this host slice.
