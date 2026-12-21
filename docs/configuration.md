<!-- Generated from the IGIX settings schema. Do not edit. -->

# IGIX configuration

IGIX reads its settings from `igix.toml` in the platform config directory.
The default is `<config-dir>/igix/igix.toml`; a missing default file is created from the compiled defaults.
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

## Input

Remappable viewer input bindings owned by IGIX.

### `input.move_up`

- TOML: `input.move_up`
- Override: `--set input.move_up=<VALUE>`
- Default: W

Forward gameplay and free-fly movement.

### `input.move_down`

- TOML: `input.move_down`
- Override: `--set input.move_down=<VALUE>`
- Default: S

Backward gameplay and free-fly movement.

### `input.move_left`

- TOML: `input.move_left`
- Override: `--set input.move_left=<VALUE>`
- Default: A

Left gameplay and free-fly strafing.

### `input.move_right`

- TOML: `input.move_right`
- Override: `--set input.move_right=<VALUE>`
- Default: D

Right gameplay and free-fly strafing.

### `input.jump`

- TOML: `input.jump`
- Override: `--set input.jump=<VALUE>`
- Default: Space

Jump or free-fly ascent.

### `input.crouch`

- TOML: `input.crouch`
- Override: `--set input.crouch=<VALUE>`
- Default: LeftCtrl,C

Crouch or free-fly descent.

### `input.interact`

- TOML: `input.interact`
- Override: `--set input.interact=<VALUE>`
- Default: E

Interaction with the world.

### `input.fire`

- TOML: `input.fire`
- Override: `--set input.fire=<VALUE>`
- Default: MouseLeft

Primary weapon fire.

### `input.reload`

- TOML: `input.reload`
- Override: `--set input.reload=<VALUE>`
- Default: R

Weapon reload.

### `input.next_weapon`

- TOML: `input.next_weapon`
- Override: `--set input.next_weapon=<VALUE>`
- Default: Tab

Selects the next owned weapon.

### `input.prev_weapon`

- TOML: `input.prev_weapon`
- Override: `--set input.prev_weapon=<VALUE>`
- Default: O

Selects the previous owned weapon.

## Weapon Categories

Weapon category input bindings owned by IGIX.

### `weapon_categories.slot_1`

- TOML: `weapon_categories.slot_1`
- Override: `--set weapon_categories.slot_1=<VALUE>`
- Default: 1

Selects weapon category one.

### `weapon_categories.slot_2`

- TOML: `weapon_categories.slot_2`
- Override: `--set weapon_categories.slot_2=<VALUE>`
- Default: 2

Selects weapon category two.

### `weapon_categories.slot_3`

- TOML: `weapon_categories.slot_3`
- Override: `--set weapon_categories.slot_3=<VALUE>`
- Default: 3

Selects weapon category three.

### `weapon_categories.slot_4`

- TOML: `weapon_categories.slot_4`
- Override: `--set weapon_categories.slot_4=<VALUE>`
- Default: 4

Selects weapon category four.

### `weapon_categories.slot_5`

- TOML: `weapon_categories.slot_5`
- Override: `--set weapon_categories.slot_5=<VALUE>`
- Default: 5

Selects weapon category five.

### `weapon_categories.slot_6`

- TOML: `weapon_categories.slot_6`
- Override: `--set weapon_categories.slot_6=<VALUE>`
- Default: 6

Selects weapon category six.

### `weapon_categories.slot_7`

- TOML: `weapon_categories.slot_7`
- Override: `--set weapon_categories.slot_7=<VALUE>`
- Default: 7

Selects weapon category seven.

### `weapon_categories.slot_8`

- TOML: `weapon_categories.slot_8`
- Override: `--set weapon_categories.slot_8=<VALUE>`
- Default: 8

Selects weapon category eight.

### `weapon_categories.slot_9`

- TOML: `weapon_categories.slot_9`
- Override: `--set weapon_categories.slot_9=<VALUE>`
- Default: 9

Selects weapon category nine.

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
