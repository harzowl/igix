<!-- Generated from the IGIX settings schema. Do not edit. -->

# IGIX configuration

IGIX reads its settings from `igix.toml` in the platform config directory.
The default is `<config-dir>/igix/igix.toml`; a missing default file is created from the compiled defaults, and missing settings are added to an existing default file without replacing existing values. Runtime overrides are never written.
The schema rejects unknown keys by dotted path.

## Precedence

1. Dedicated command-line option.
2. `--set section.field=value`.
3. `IGIX_*` environment variable.
4. `[section] field = ...` in `igix.toml`.
5. Built-in default.

A dedicated option and `--set` for the same field are rejected together.

## Paths

Filesystem paths used by IGIX.

### `--game-dir <GAME_DIR>`

- Environment: `IGIX_GAME_DIR`
- TOML: `paths.game_dir`
- Override: `--set paths.game_dir=<VALUE>`
- Required

Directory containing the retail `missions/`, `common/` and data folders.

Required. There is no default or automatic discovery. The directory is
read only; `IGI.exe` is not required or fingerprinted. Use `--game-dir`
or `IGIX_GAME_DIR` to supply it directly.

## Viewer

Mission selection for the viewer session.

### `--mission <MISSION>`

- Environment: `IGIX_MISSION`
- TOML: `viewer.mission`
- Override: `--set viewer.mission=<VALUE>`
- Default: location0/level1

Mission path relative to `<game-dir>/missions`.

Defaults to `location0/level1`; pass `--mission` or `IGIX_MISSION` to
select another mission. Absolute paths, backslashes, colons, empty
segments and dot segments are rejected by viewer validation.

## Controls

Free-fly camera and input defaults owned by the viewer.

### `controls.move_speed`

- TOML: `controls.move_speed`
- Override: `--set controls.move_speed=<VALUE>`
- Default: 10

Base free-fly speed in metres per second.

Must be finite and greater than zero. Shift applies the boost
multiplier to this base speed.

### `controls.boost_multiplier`

- TOML: `controls.boost_multiplier`
- Override: `--set controls.boost_multiplier=<VALUE>`
- Default: 4

Multiplier applied to movement speed while Shift is held.

Must be finite and at least one.

### `controls.vertical_speed`

- TOML: `controls.vertical_speed`
- Override: `--set controls.vertical_speed=<VALUE>`
- Default: 8

Vertical movement speed in metres per second.

Must be finite and greater than zero. Space ascends and Left Ctrl
descends along world up and down.

### `controls.min_speed`

- TOML: `controls.min_speed`
- Override: `--set controls.min_speed=<VALUE>`
- Default: 1

Smallest base movement speed reachable with the mouse wheel.

Must be finite, greater than zero and no greater than `max_speed`.

### `controls.max_speed`

- TOML: `controls.max_speed`
- Override: `--set controls.max_speed=<VALUE>`
- Default: 200

Largest base movement speed reachable with the mouse wheel.

Must be finite and at least `min_speed`.

### `controls.wheel_step_factor`

- TOML: `controls.wheel_step_factor`
- Override: `--set controls.wheel_step_factor=<VALUE>`
- Default: 1.25

Multiplicative step applied per mouse-wheel notch.

Must be finite and greater than one.

### `controls.mouse_sensitivity`

- TOML: `controls.mouse_sensitivity`
- Override: `--set controls.mouse_sensitivity=<VALUE>`
- Default: 0.0022

Mouse-look sensitivity in radians per relative pointer pixel.

Must be finite and greater than zero.

### `controls.mouse_invert`

- TOML: `controls.mouse_invert`
- Override: `--set controls.mouse_invert=<VALUE>`
- Default: false

Whether vertical mouse motion is inverted after profile seeding.

Defaults to false when no profile script exists.

## Inputs

Remappable viewer input bindings owned by IGIX.

One key or mouse token can bind only one action; conflicts fail before
window launch.

### `inputs.move_forward`

- TOML: `inputs.move_forward`
- Override: `--set inputs.move_forward=<VALUE>`
- Default: W

Forward gameplay and free-fly movement.

### `inputs.move_backward`

- TOML: `inputs.move_backward`
- Override: `--set inputs.move_backward=<VALUE>`
- Default: S

Backward gameplay and free-fly movement.

### `inputs.move_left`

- TOML: `inputs.move_left`
- Override: `--set inputs.move_left=<VALUE>`
- Default: A

Left gameplay and free-fly strafing.

### `inputs.move_right`

- TOML: `inputs.move_right`
- Override: `--set inputs.move_right=<VALUE>`
- Default: D

Right gameplay and free-fly strafing.

### `inputs.jump`

- TOML: `inputs.jump`
- Override: `--set inputs.jump=<VALUE>`
- Default: Space

Jump or free-fly ascent.

### `inputs.crouch`

- TOML: `inputs.crouch`
- Override: `--set inputs.crouch=<VALUE>`
- Default: ["LeftCtrl", "C"]

Crouch or free-fly descent.

### `inputs.interact`

- TOML: `inputs.interact`
- Override: `--set inputs.interact=<VALUE>`
- Default: E

Interaction with the world.

### `inputs.fire`

- TOML: `inputs.fire`
- Override: `--set inputs.fire=<VALUE>`
- Default: MouseLeft

Primary weapon fire.

### `inputs.reload`

- TOML: `inputs.reload`
- Override: `--set inputs.reload=<VALUE>`
- Default: R

Weapon reload.

### `inputs.next_weapon`

- TOML: `inputs.next_weapon`
- Override: `--set inputs.next_weapon=<VALUE>`
- Default: Tab

Selects the next owned weapon.

### `inputs.prev_weapon`

- TOML: `inputs.prev_weapon`
- Override: `--set inputs.prev_weapon=<VALUE>`
- Default: O

Selects the previous owned weapon.

## Inputs Weapon Categories

Weapon category input bindings.

One key or mouse token can bind only one action; conflicts with other
input bindings fail before window launch.

### `inputs.weapon_categories.slot_1`

- TOML: `inputs.weapon_categories.slot_1`
- Override: `--set inputs.weapon_categories.slot_1=<VALUE>`
- Default: 1

Selects the knife.

### `inputs.weapon_categories.slot_2`

- TOML: `inputs.weapon_categories.slot_2`
- Override: `--set inputs.weapon_categories.slot_2=<VALUE>`
- Default: 2

Cycles pistols.

### `inputs.weapon_categories.slot_3`

- TOML: `inputs.weapon_categories.slot_3`
- Override: `--set inputs.weapon_categories.slot_3=<VALUE>`
- Default: 3

Cycles submachine guns.

### `inputs.weapon_categories.slot_4`

- TOML: `inputs.weapon_categories.slot_4`
- Override: `--set inputs.weapon_categories.slot_4=<VALUE>`
- Default: 4

Cycles assault rifles.

### `inputs.weapon_categories.slot_5`

- TOML: `inputs.weapon_categories.slot_5`
- Override: `--set inputs.weapon_categories.slot_5=<VALUE>`
- Default: 5

Cycles shotguns.

### `inputs.weapon_categories.slot_6`

- TOML: `inputs.weapon_categories.slot_6`
- Override: `--set inputs.weapon_categories.slot_6=<VALUE>`
- Default: 6

Selects the sniper rifle.

### `inputs.weapon_categories.slot_7`

- TOML: `inputs.weapon_categories.slot_7`
- Override: `--set inputs.weapon_categories.slot_7=<VALUE>`
- Default: 7

Cycles grenades.

### `inputs.weapon_categories.slot_8`

- TOML: `inputs.weapon_categories.slot_8`
- Override: `--set inputs.weapon_categories.slot_8=<VALUE>`
- Default: 8

Selects the LAW.

### `inputs.weapon_categories.slot_9`

- TOML: `inputs.weapon_categories.slot_9`
- Override: `--set inputs.weapon_categories.slot_9=<VALUE>`
- Default: 9

Selects the medipack.

## Actions

Weapon fire, optics and Peek input bindings owned by IGIX.

One key or mouse token can bind only one action; conflicts fail before
window launch.

### `actions.alternate_fire`

- TOML: `actions.alternate_fire`
- Override: `--set actions.alternate_fire=<VALUE>`
- Default: MouseRight

Alternate weapon fire, aim or scope hold.

### `actions.peek`

- TOML: `actions.peek`
- Override: `--set actions.peek=<VALUE>`
- Default: LeftAlt

Held Peek lean action.

### `actions.binoculars`

- TOML: `actions.binoculars`
- Override: `--set actions.binoculars=<VALUE>`
- Default: B

Toggles the loaded binocular view.

### `actions.zoom_in`

- TOML: `actions.zoom_in`
- Override: `--set actions.zoom_in=<VALUE>`
- Default: WheelUp

Steps the active optic zoom toward its minimum field of view.

### `actions.zoom_out`

- TOML: `actions.zoom_out`
- Override: `--set actions.zoom_out=<VALUE>`
- Default: WheelDown

Steps the active optic zoom toward its maximum field of view.

## Hud

Debug HUD defaults owned by the viewer.

### `hud.visible`

- TOML: `hud.visible`
- Override: `--set hud.visible=<VALUE>`
- Default: false

Whether the debug HUD is visible when the viewer starts.

Defaults to false. F3 toggles visibility at runtime.

## Display

Window presentation defaults owned by the viewer.

### `display.width`

- TOML: `display.width`
- Override: `--set display.width=<VALUE>`
- Default: 1280

Initial window width in pixels.

Must be greater than zero. The window remains resizable.

### `display.height`

- TOML: `display.height`
- Override: `--set display.height=<VALUE>`
- Default: 720

Initial window height in pixels.

Must be greater than zero. The window remains resizable.

### `display.vsync`

- TOML: `display.vsync`
- Override: `--set display.vsync=<VALUE>`
- Default: true

Whether frame presentation waits for vertical synchronization.

Defaults to true. Turning it off uses Bevy's unsynchronized present
mode so tearing is possible.

### `display.gamma`

- TOML: `display.gamma`
- Override: `--set display.gamma=<VALUE>`
- Default: 1

Display gamma exponent applied to the rendered scene.

Values above one brighten midtones and values below one darken them.
Must be finite and greater than zero.

## Audio

Audio channel defaults owned by the viewer.

### `audio.speech_enabled`

- TOML: `audio.speech_enabled`
- Override: `--set audio.speech_enabled=<VALUE>`
- Default: true

Whether speech playback is enabled.

### `audio.speech_volume`

- TOML: `audio.speech_volume`
- Override: `--set audio.speech_volume=<VALUE>`
- Default: 1

Speech volume multiplier in zero through one.

### `audio.music_enabled`

- TOML: `audio.music_enabled`
- Override: `--set audio.music_enabled=<VALUE>`
- Default: true

Whether music playback is enabled before mission scripts override it.

### `audio.music_volume`

- TOML: `audio.music_volume`
- Override: `--set audio.music_volume=<VALUE>`
- Default: 1

Music volume multiplier in zero through one.

### `audio.fx_enabled`

- TOML: `audio.fx_enabled`
- Override: `--set audio.fx_enabled=<VALUE>`
- Default: true

Whether sound effects are enabled before mission scripts override them.

### `audio.fx_volume`

- TOML: `audio.fx_volume`
- Override: `--set audio.fx_volume=<VALUE>`
- Default: 1

Sound-effect volume multiplier in zero through one.

### `--mute-audio`

- TOML: `audio.mute_audio`
- Override: `--set audio.mute_audio=<VALUE>`
- Default: false

Whether host audio output and Bevy audio initialization are disabled.

Defaults to false. Passing `--mute-audio` keeps headless and automated
runs silent by never constructing or starting `AudioPlugin`.

## Diagnostics

Diagnostic output and tracing.

### `--trace [<TRACE>]`

- Environment: `IGIX_TRACE`
- TOML: `diagnostics.trace`
- Override: `--set diagnostics.trace=<VALUE>`
- Default: off

Which trace event groups to record.

`off` disables tracing, `all` records every IGIX span and frame, and
`cpu`, `gpu` and `frame` select one group. A bare `--trace` means all.

```sh
igix --trace all
```

Possible values:

- `off` - Tracing is disabled.
- `all` - Record every IGIX span and frame.
- `cpu` - Record CPU-side IGIX spans and frames.
- `gpu` - Record only render-side IGIX spans and frames.
- `frame` - Record only frame durations.

### `--trace-out <TRACE_OUT>`

- Environment: `IGIX_TRACE_OUT`
- TOML: `diagnostics.trace_out`
- Override: `--set diagnostics.trace_out=<VALUE>`
- Default: a timestamped file under the platform data directory's logs/traces/

Where `--trace` writes the report; a missing parent directory is created.

Defaults to a timestamped file under the platform data directory's
`logs/traces/` folder.

```sh
igix --trace-out trace.json
```
