# Research 171: Player movement, collision, views, interaction and HUD

Ticket: #171, "Research player movement, collision, views and interaction".

## Answer

IGI's normal play view is first-person. The shipped game has no remappable
third-person, fly or free-camera action, and no normal gameplay toggle for
them. Third-person exists in three narrow forms:

1. A contextual orbit camera used while the player is in a timed interaction
   or traversal state such as lock-picking a door, searching a cabinet, using a
   terminal, climbing a ladder or sliding on a wire.
2. A death/follow camera entered when the player is killed.
3. A developer orbit camera toggled by a debug key combination that is gated
   to the final mission slot and a debug-hotkeys flag.

Mounted-gun and view-override presentations are a separate view mode, not an
ordinary third-person camera. The first-person view remains aligned to the
view model and aim transform during normal movement, crouch, jump, fall and
weapon handling.

The player runtime is a 30 Hz, root-motion-driven character state machine with
49 action states plus a separate 13-state weapon state machine. Movement uses
an animated root delta, a three-height capsule-like sweep against scene
geometry, a ground/roof probe, human-vs-human separation and attached
traversal states for ladders, ropes and wires. Interaction is not a fixed
key-prompt list: every tick the player broadcasts a view cone and reach volume;
nearby object tasks test their own contact volumes, the best candidate becomes
the tracked object, the tracked object draws a pulsing HUD icon and pressing
Activate returns the object's action mode. The HUD is a separate render/event
layer attached to the local player and its weapon task, with health, weapon,
ammo, crosshair, interaction icon, interaction progress bar, objective timer
and message queue.

For IGIX, gameplay camera modes should be explicit player-state outputs layered
above the existing free-fly developer camera, not a replacement for it.
Gameplay input should use a 30 Hz action snapshot matching the retail action
names, while the Bevy host keeps pointer capture, focus loss, resize and debug
overlays. The retail contextual third-person camera is worth implementing as a
first-class mode because it is used by ordinary interactions and traversal, but
it is not a general player-selectable view.

## Evidence and confidence

Findings use four evidence tiers, following the research #164/#166 convention.

- `[repo]`: current IGIX repository code and documentation, confirmed by direct
  reading.
- `[corpus]`: aggregate facts and behavior checks from the read-only retail PC
  data, configuration scripts and executable. Only counts, values, schemas and
  paraphrased behavior are reported; no data files, payloads, dumps or
  disassembly are copied.
- `[recon]`: behavioral reconstruction from nonmatching recovery notes and
  working-tree fixes. State flow, task roles and most thresholds are high
  confidence; some callback details and constants remain medium or provisional.
- `[pending]`: not established by pinned evidence or requiring retail playtest /
  further data decoding before parity can be claimed.

Direct checks against the retail executable and data resolved conflicts in the
secondary notes where they disagreed. No variation or adaptation of the game
was used as evidence, and OpenIGI was not used for confirmed claims. The
maintainer remains the parity oracle; this report and any future tests are
specification and regression evidence only.

## Current IGIX boundary

`[repo]` The repository is still at the static viewer/host boundary:

- `igix-host` owns the Bevy window, pointer capture, focus-loss clearing,
  free-fly camera, speed wheel, F1 debug HUD and clean exit. Controls are `W`,
  `A`, `S`, `D`, `Space`, `Left Ctrl`, mouse look, `Shift` boost, wheel speed,
  `F1` HUD, `Esc` release/quit and `Q` quit while released.
- The camera starts at the extracted `HumanPlayer` spawn pose. There is no
  player actor, input action layer, character movement, collision service,
  interaction registry, gameplay camera mode, weapon HUD, health HUD or
  contextual camera in the repository.
- `igix-qvm` currently executes only the mission-bootstrap instruction subset.
  `humanplayer.qvm`, `config.qvm` and gameplay object scripts are not executed
  by the runtime.
- `docs/design/viewer-host.md` explicitly defers gameplay input and gameplay
  behavior beyond the static viewer slice, and `docs/parity/playtest-checklist.md`
  is still S0-S8 for the free-fly viewer only.

The existing free-fly controls and debug HUD should be preserved as a
developer/viewer mode rather than reworked into retail player controls.

## Input layers and retail bindings

### Shipped defaults versus saved remaps

`[corpus]` The shipped default bindings live in the retail `pc/config.qvm`
configuration script. The current installed user profile (`pc/config.qsc` or a
saved profile) can contain different remaps, so the two must be kept separate.
The shipped defaults are:

| Action                                         | Shipped default                 |
| ---------------------------------------------- | ------------------------------- |
| Move left / right / up (forward) / down (back) | Left / Right / Up / Down arrows |
| Fire                                           | Left mouse button               |
| Alternate fire                                 | Backspace                       |
| Reload                                         | Enter                           |
| Activate / interact                            | Right Shift                     |
| Crouch                                         | Right Ctrl                      |
| Jump                                           | Numpad 0                        |
| Peek                                           | Numpad 1                        |
| Next weapon                                    | Right mouse button              |
| Previous weapon                                | O                               |
| Binoculars                                     | Space                           |
| Map computer                                   | C                               |
| Toggle walk/run                                | W                               |
| Zoom in / zoom out                             | Page Up / Page Down             |
| Weapon category 1-9                            | Number keys 1-9                 |

`[pending]` The saved install profile in the test environment is user-remapped
(WASD-style movement and other differences). Playtests of retail defaults must
either reset/use a fresh profile or record which remaps are active; do not
infer shipped defaults from the saved profile.

`[corpus]` The remappable action table has 27 actions: the eight movement
directions/strafe entries above, fire, alternate fire, reload, activate,
crouch, jump, next/previous weapon, peek, binoculars, map computer, toggle
walk/run, zoom in/out and nine weapon categories. There is no action entry for
third person, free camera, fly, sprint or lean beyond `Peek`.

### Input pipeline

`[recon]` Retail input is layered:

1. Device polling produces current/previous key and mouse state, including a
   Win32 fallback path for keyboard focus/message input.
2. The input-port task maps bindings from the active profile into a 32-bit
   action mask plus accumulated analog axes. Movement keys also drive the
   axis ramp, and remaps can invert the Y axis and scale both axes.
3. The `HumanPlayerInput` task captures one 40-float action snapshot per 30 Hz
   tick. It can also record or replay action frames for scripts or cutscenes.
   Its map-computer expression chooses the computer interaction context.
4. The player task copies that snapshot into its input block and advances the
   state machine. Player control is suppressed while an active computer/menu
   task is running or during scripted cutscene control.

`[recon]` Action edges matter as much as held bits:

- Movement is an 8-direction grid from left/right/forward/back.
- `ToggleWalkRun` is edge-detected and flips a gait modifier; the state machine
  then selects between the base eight-direction gait grid and an alternate
  eight-direction grid.
- Crouch changes posture and selects the crouched idle/movement grid.
- Jump starts the jump/airborne path when the jump input is active and the
  jump cooldown is clear.
- Fire, alternate fire, reload and peek feed the separate weapon state machine.
- Activate is queried against the currently tracked interaction object while
  held; it does not open a menu.

`[pending]` The default gait assignment needs retail confirmation: the base
grid is selected by default and the alternate grid after `ToggleWalkRun`, but
which grid is visually "run" versus "walk" is not proven by the state table
alone. The movement tuning script supplies the scale constants.

`[recon]` Debug actions are intentionally hidden from the remap table. The
game tests held or freshly pressed keys with Ctrl and Shift held, and requires
both a debug-hotkeys-enabled flag and a profile active-mission id greater than 13. This combination is processed in the same input block (for example keypad
plus/minus, keypad multiply and other debug controls). In practice this is a
developer path for the last mission slot, not a normal control. The exact
shipped way to set the debug-hotkeys flag is `[pending]`; it is not a shipped
remap action.

`[corpus]` The script-facing player input parameter descriptors include names
such as "Analog X/Y", the movement/fire/activate/crouch/jump inputs, weapon
select, zoom, "Toggle third person" and "Toggle fly". Those two view/fly names
are parameter labels, not shipped remap actions: no stored binding exists for
them in the 27-action table, and the actual third-person debug path is the
Ctrl+Shift keypad-multiply toggle.

## Player movement model

### Per-tick update order

`[recon]` The local player update runs at the 30 Hz game tick:

1. Damage-state/pickup lock and attach/ground delta updates.
2. Ground contact queries and view broadcast to nearby object tasks.
3. Input snapshot update and weapon selection/weapon-cycle update.
4. Timed-state and action/recoil/cooldown timer decay.
5. Jump/gait/crouch/action state transitions and interaction-mode dispatch.
6. Ladder, rope, wire-snap and wire-slide attachment updates.
7. Aim transform and weapon-attachment/footstep updates.
8. Root motion sampling, movement-scale application and orientation transform.
9. Bone rig advance, grounded or attached movement integration, collision
   queries and physics response.
10. Detection position broadcast, camera collision/presentation update, effect
    timers and debug telemetry.

`[recon]` Root motion is the primary source of locomotion: the active animation
clip supplies a delta translation, the global movement scale from
`humanplayer.qvm` scales it when the motion flag is clear, and the delta is
rotated by the player's body orientation. Jump/fall states add explicit
velocity and gravity instead of pure root motion; ladder, rope and wire states
snap to attachment transforms and clear free velocity.

`[corpus]` `humanplayer.qvm` carries the player tuning script with a movement
scale (1.75 in the shipped script values), forward/vertical/side speed scales,
fall scale/tick/sound values and 17 + 17 movement/action tuning slots. Those
tuning slots are consumed by the state callbacks for aim, recoil, traversal and
movement feel; they should be loaded from data, not hardcoded as Rust
constants.

### Action states

`[recon]` The local player has a 49-slot action-state table plus a 13-slot
weapon state table. The main state groups are:

| State group                        | Role                                                                                                              |
| ---------------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| Idle and base 8-direction movement | Standing idle, forward/back, strafing, diagonal combinations                                                      |
| Alternate 8-direction movement     | Same movement grid selected by the gait modifier (`ToggleWalkRun`)                                                |
| Crouch                             | Crouched idle and crouched 8-direction movement; posture shortens the collision capsule                           |
| Airborne / landing                 | Jump/fall launch state and landing/recovery transition                                                            |
| Interaction states                 | Door pick/lock, cabinet search, terminal use, stationary gun, vehicle gun mount, GenericTBA use, object placement |
| Traversal states                   | Ladder climb variants, rope climb, wire snap/slide and fence/stun state                                           |
| Death states                       | Damage/death transition and dead/cleanup                                                                          |
| View nudge state                   | View-model/weapon nudge recovery                                                                                  |

`[recon]` State flags distinguish grounded/airborne, damage/death, movement
keys, fire/alternate/reload/activate/crouch/jump/peek and aim/weapon
conditions. Early states continuously transition among the movement grid and
fall back to landing when the grounded flag drops. Invalid transitions clear
velocity slots rather than blending the previous animation.

`[recon]` The weapon state machine handles idle/control, trigger, fire effect,
switch/raise, ready, reload, ammo check/auto-switch, burst and dry fire. It is
separate from the body action states and calls back into the body state machine
when a weapon animation or timed action completes.

### Capsule and wall collision

`[recon]` Free movement integrates velocity from root motion plus damped
push/slide terms. Collision is a swept, three-sample capsule-like query against
scene models and terrain:

- The sweep builds three height samples relative to the character root: about
  0.1 m, 0.4 m and 1.8 m above the bone origin when standing, and about 0.1 m,
  0.2 m and 1.3 m when crouched.
- The segment is extended along the movement direction by a small fixed skin
  margin and queried as three model/terrain overlap records with the scene's
  collision event slot.
- Grounded movement tests only the upper two samples; airborne movement tests
  all three.
- Hits with wall-like normals (normal Z below 0.1) are selected as blockers. The
  nearest blocker projects the remaining motion along the wall, offsets the
  end point by the skin margin and repeats the sweep.
- If more than ten correction iterations occur, the player is reset to the
  segment start instead of tunnelling or oscillating.
- The query ignores the player itself and returns the blocking task/material
  records for effect/sound/ground material lookup.

`[recon]` Human-vs-human separation is a cheap overlap check against the human
task list: if the end position overlaps another non-locked human, the segment
ends at the start position. This prevents walking through guards and other
characters without a full physics solve.

### Ground, roof and slopes

`[recon]` Ground contact is a separate vertical probe from the predicted end
position:

- The probe casts downward a very long distance from a point a little above
  the predicted feet and upward about 2 m to find a ground surface. An
  AI/graph-backed path can use the navigation graph node height instead of the
  model query.
- A roof probe checks upward geometry and records a roof flag when a roof is
  closer than about 1.8 m above the feet. Crouching reduces the capsule height,
  so low passages opened by crouch follow from the shorter posture capsule.
- When grounded, the end point is snapped to the ground surface if the ground
  is below the predicted feet within the snap allowance: about 0.5 m for
  normal grounded motion and up to about 2 m on steep slopes. Airborne motion
  only snaps up to the surface at the feet.
- The ground slope angle is derived from the vertical change along the solved
  movement and stored with the ground normal and distance. Surface material is
  resolved with a short downward material probe and passed to the ground task.
- Grounded motion stores a ground task reference; that task receives the
  ground/contact event stream for moving platforms, elevators, terrain
  material effects or script reactions. Leaving the ground clears the task and
  bleed-off velocity.

`[recon]` Steep-slope handling uses four angle bands: movement steepness beyond
45°, 50°, 60° and 80° adds increasing horizontal slide/push terms and flags the
character as on a steep slope; beyond the highest band a strong downhill push
is applied. Exact band coefficients are provisional from nonmatching notes and
should be checked by playtest.

`[pending]` There is no separate step-up query recovered, such as two capsule
sweeps at foot and knee height. Small grounded height changes are handled by
ground snapping (up to roughly 0.5 m while grounded), and steeper cases by
slope projection. Ledge/step limits, stair behaviour and the exact maximum
climbable step height need retail playtest before IGIX claims parity.

### Jump, fall and falling damage

`[recon]` Jump enters the airborne state with an initial upward velocity from
the tuning script; airborne states integrate gravity per tick and air-control
input along the body axes. Landing moves into the recovery state, clears
vertical velocity and returns to a grounded movement state.

`[recon]` Fall damage is applied when the downward speed at ground contact
exceeds a threshold around 14 m/s. Damage scales with excess speed and the
fall tuning values; fall sounds are tiered (`player fall 1/2/3`) by impact
energy/health ratio. Debug invulnerability or the debug player flag suppresses
damage while leaving movement and events active. The player's health state is
locked when health reaches the maximum damage threshold, which blocks pickups
and starts the death transition.

`[recon]` Ladder, rope and wire traversal states are separate from the free
sweep:

- Ladder contact snaps to an attachment point on the ladder, faces along the
  ladder, locks free movement, sets the contextual camera mode and runs a
  climb/reach state with ladder footstep/rung events; finishing clears the
  lock and returns to ground movement or death.
- Rope uses an attached offset on the rope side, maps climb movement along the
  attachment frame and clears velocity while attached.
- Wire snap clamps the player onto the nearest point of the wire segment
  between its two endpoints and faces along it; wire slide moves along the wire
  with its own state and sound. Crossing an endpoint or releasing ends the
  traversal and returns to falling/idle or death.
- Fence is a proximity hazard interaction: entering its front volume triggers
  an electric-fence shock (damage, zoom/flash, spark sound) and a timed stun
  state. It does not return an Activate interaction mode in the recovered
  handler, so the fence HUD icon appears to be a warning/context indicator
  rather than a normal timed-use prompt. `[pending]` Confirm whether any retail
  fence is meant to be cut or vaulted rather than shocked.

## Collision and hit query surface

`[recon]` All player and weapon queries go through the scene/task spatial
system rather than a separate physics engine:

- Model/terrain bounds overlap queries take a segment (or multi-segment),
  filter callback/context, object event slot and ignored-task mask, and return
  per-segment overlap records containing the primary task, hit point, normal,
  material/cell info, distance and a hit flag.
- Player movement uses the collision event slot against scene objects with
  their spatial bounds; the scene tests model meshes and terrain and returns
  the nearest surfaces.
- Weapon shots and line-of-sight/aim checks use the same overlap family against
  a longer ray; the ray result supplies the surface material and hit point for
  impacts and effects. The status/debug code also uses a view-axis query to
  report range and model name.
- Camera occlusion uses the same overlap query with the camera target task
  excluded from the filter, sweeping from the camera pivot to the desired
  camera position and also probing corners around the target.
- Human movement filters by task category and can skip self; human-vs-human
  separation uses a direct human list check rather than the scene query.
- Material lookup from a ground hit runs a short secondary probe against the
  primary object's material handler to retrieve the surface material.

For IGIX this suggests one shared collision/query service (segments, multi-point
sweeps, filters, excluded task, material/cell output) used by movement, camera
occlusion, interaction contact and future weapon rays. It should stay below the
host/render layer and use the world's real task/model/terrain data.

## Interaction detection, prompts and contextual actions

### Contact scan and selection

`[recon]` Each tick, when the player is grounded and not attached/mounted, the
player builds a view payload containing:

- the player task and its view-model world position and transform,
- the player's orientation basis,
- a selectable half-angle of 45° for the local player (NPCs use 180° so their
  scripted contact scans are omni-directional),
- a maximum reach represented as 2 m (the raw payload stores the equivalent
  value in engine units), and
- a null tracked-task slot.

The payload is dispatched as a contact event to every task in the shared
object list. Each object type implements the contact test and may write itself
back as the selected task through a shared candidate evaluator. The candidate
evaluator rejects points beyond reach, rejects points behind the view plane,
projects the offset into the orientation basis, and accepts a candidate only if
its vertical and horizontal deviations are both smaller than the current best
inside the cone. The selected task is stored on the player as the interaction
target for that tick.

Per-object contact tests observed in the retail behavior:

- **Doors:** tests the door's local volume with asymmetric front/back and
  lateral bounds, checks the door open/locked state, and tests two points
  around the door (origin/hinge and a second point) so a wider door still
  selects near its handle or edge.
- **Cabinets and terminals:** transform the player's view point into the
  object frame, require a point in front of the object face and lateral offset
  under 0.75 m, then run the shared angular best-candidate check. Terminals
  use a model bone point and can be disabled by their state byte.
- **Switches:** use the same front-face proximity pattern and return a direct
  activation mode.
- **Stationary guns:** use a target point on the gun and the shared candidate
  check, so the gun prompt follows the same cone/reach selection as other
  interactions.
- **Ladders:** require the player to be close to the ladder plane (lateral
  roughly ±0.7 m), aligned with the ladder face within 45° and vertically
  between the ladder's base and top attachment point. Ladder side/rear also
  determines the two climb orientations.
- **Wires:** project the player point onto the wire segment between its two
  endpoints, clamp it to the segment, and run the shared candidate check on
  the clamped world point.
- **Fences:** test a box in front of the fence along its length with a 2 m
  proximity/angle test for the shock trigger; the selection handler records the
  fence for the fence icon.
- **GenericTBA:** script-specified interaction object and script-specified
  action icon, with placement/use modes.

`[pending]` Switch and GenericTBA exact contact volumes were inferred from the
shared pattern rather than every per-object callback; fence semantics need
retail confirmation.

### Activation and interaction states

`[recon]` When Activate is held and a tracked object exists, the player asks
the tracked object for its interaction mode and dispatches one of:

| Object / action              | Icon                            | Result                                                                                                                       |
| ---------------------------- | ------------------------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| Door (unlocked/not pickable) | door                            | Direct toggle; no timed state                                                                                                |
| Door (locked/pickable)       | pick-lock                       | Timed pick/lock state, pick-lock loop sound, contextual third-person camera                                                  |
| Cabinet                      | search cabinet                  | Timed search/use state, cabinet animation sequence and access/open flags, contextual third-person camera                     |
| Terminal / computer          | computer                        | Timed typing/computer state, `typecomp` loop and completion event, contextual third-person camera                            |
| Switch                       | press button                    | Direct activation mode, no timed state                                                                                       |
| Stationary gun               | gun                             | Attach to gun state, player pose/turn lock, view override camera; detach on release/damage                                   |
| Ladder                       | ladder                          | Enter climb state and attach to ladder, contextual third-person camera                                                       |
| Wire                         | wire                            | Enter wire snap or wire slide state (direction/angle chooses), contextual third-person camera                                |
| GenericTBA use               | script icon                     | Timed use state with script-selected animation and duration, contextual third-person camera                                  |
| Object/C4 placement          | script icon (C4 icon available) | Placement/use state with ray probe for placement point and optional rigid-object orientation, contextual third-person camera |
| Fence                        | fence                           | Proximity shock/stun behavior; no Activate mode recovered                                                                    |

`[recon]` Timed interaction states share a common shape:

- Move the player to a fixed offset/facing relative to the object.
- Lock action input and clear aim offsets.
- Count the interaction timer at 30 Hz. The timer reads from a per-object range or
  script real field.
- Show the interaction progress bar while the timer is active.
- On completion, apply the object's completion event (toggle door, open cabinet,
  activate terminal, activate GenericTBA) unless the player was interrupted or
  damaged. Cancel/release behavior differs per object; doors and terminals
  require the use/release condition, cabinets apply open flags during the
  sequence.

`[recon]` Doors, cabinets, terminals, GenericTBA/use and object placement set
the player's motion/camera mode to contextual third-person while active.
Ladder, rope and wire attached states also set that motion mode. Most state
exits restore first-person mode. Stationary gun does not use the contextual
third-person mode; its view comes from the view-override path.

### Prompt display

`[recon]` The status screen requests a status-screen redraw each frame from
the active camera target. The local player forwards the request to its active
weapon (for weapon HUD) and, when not attached/mounted, asks the tracked
interaction task to draw its action icon. If there is no tracked task or the
player is attached, the status-screen fade is reset.

`[recon]` The action icon list is part of the status-screen resource set:
search cabinet, computer, pick-lock, gun, press button, door, fence, ladder,
wire and C4. The interaction icon is centered horizontally near 50% width,
87.5% height, scaled to half-width by 0.875-height proportions. Its alpha is
pulsed: a screen fade counter advances 1/15 per tick and wraps at 2.0; the icon
alpha is `0.3 + 0.7 * (fade if fade < 1 else 2 - fade)`, giving a roughly one
second pulse between dim and opaque. This is a context icon, not a text prompt;
there is no separate "Press E" label in the retail HUD.

## Player state, HUD and status layers

`[recon]` HUD drawing is a status-screen task child of the game screen. It
loads a status resource set with 28 base sprites, four message/equipment
sprites and ten action icons. The base sprites include:

- crosshair;
- health/power-bar base and fill;
- weapon icons for knife, Glock, Colt, Desert Eagle, Uzi, MP5, M16 family,
  AK47, SPAS12, Jackhammer, Dragunov, LAW/RPG, stationary gun, binoculars,
  medipack/health, flashbang, fragmentation grenade, proximity mine and
  rocket;
- ammo presentation sprites for clips, barrels, shells, grenades, M16
  alternative display, rockets and the generic ammo/weapon message icons.

`[recon]` The status layer is driven by three main event paths:

1. **Player status:** draws the health bar at bottom-left using the player's
   current damage fraction. The bar background sits at about 6.25% width and
   89.6% height; the fill sprite is cropped vertically from the bottom up by
   the current health fraction.
2. **Weapon status:** the active weapon task draws ammo in the configured ammo
   display style (normal count, clip progress, barrel/shell bar, secondary
   count) and the weapon label/icon at bottom-right, plus a green separator
   line under the label and the centered crosshair when the weapon's sight
   display type enables it. Weapon labels come from localized weapon strings.
3. **Object/status messages:** the tracked interaction object draws its action
   icon; timed interaction progress draws a red fill bar with translucent green
   backing and green outline near the bottom center (about 31.25% width,
   83.3% height, 37.5% width, 1.875% height). Status messages have a queue of
   slots with optional icon fonts, localized text (or `RM:` fallback), optional
   message sound, three wrapped lines, reveal/scroll animation and a panel
   backing. Active objective timers draw `Time Left: N minutes, N seconds` at
   top-right.

`[recon]` Additional overlays use the same render layer:

- Binocular and sniper-scope overlays use dedicated sprites and projection
  scaling; the binocular path also shows a range readout.
- Damage feedback uses a red directional gradient around screen edges from the
  player's four directional damage timers and a white/alpha flash from recoil,
  flashbang and hearing effects.
- Player damage direction, recoil, hearing effect and flashbang timers feed the
  HUD/overlay alpha, while the actual health/damage balance lives in the player
  task.

`[pending]` The exact status-message slot count, message lifetime, line-wrap
metrics and HUD element positions should be verified visually against retail
before pixel parity is claimed. The values above are layout anchors, not a
complete rendered-HUD specification.

## Camera modes and contextual third-person

### Camera task and modes

`[recon]` A single gameplay camera task tracks the local human (or a selected
human target for spectator/debug). Each frame it asks the target to provide the
current view pose, view transform and camera mode, then runs one of five modes:

| Mode | Purpose                 | Behavior                                                                                                                                                                                                                                                              |
| ---- | ----------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1    | Normal first-person     | Aligned directly to the view-model/aim transform; player control active; no orbit or occlusion sweep of its own                                                                                                                                                       |
| 2    | Developer orbit/zoom    | Free orbit around the target using keypad controls; zoom range 0.25 m to 100 m, reset to 0.25 m; yaw/pitch keypad steps; no mouse look sweep; entered by debug toggle                                                                                                 |
| 3    | Contextual third-person | Smooth orbit camera around the player during interaction/traversal; yaw/pitch damping and ±75° clamp; distance eases from 0.25 m toward 2.5 m by default; keypad 9/3 adjust target distance; occlusion sweep pulls the camera in and backs off from blocking geometry |
| 4    | View override           | Uses the weapon/view-model override transform (for example a mounted/stationary weapon) aligned directly to the target; no orbit                                                                                                                                      |
| 5    | Death/follow            | Orbit/follow camera entered on player death; same distance/orbit limits with collision trace; keeps tracking the target                                                                                                                                               |

`[recon]` The camera target builds the view pose each frame from the active
weapon or view override. The player's motion/interaction mode is normally 1
(first-person). Interaction states set mode 3; attached traversal also sets
mode 3 through the motion-mode setter; death sets mode 5; a view-override flag on
the weapon/view model sets mode 4; a debug toggle bit sets mode 2.

`[recon]` Mode 3 details:

- Reset sets current distance 0.25 m, desired distance 2.5 m, yaw 0, pitch 0.
- Distance eases toward the desired distance by 341.333 raw units per tick
  (about 0.083 m per tick) and keypad 9/3 adjust the desired distance by about
  0.125 m per press, with the same 0.25-100 m clamp family shared with the
  orbit camera.
- Mouse/analog Y integrates into yaw with a smoothing factor and clamps to
  ±75°; mouse/analog X integrates into pitch with the same smoothing factor.
  The profile's mouse-invert setting flips the vertical input.
- The camera pivot is the target view pose; the desired camera point is offset
  along the orbit basis. An occlusion sweep casts from pivot to desired camera
  point, excludes the target task, and walks the segment forward through
  material-bearing hits with a small 0.05 m step until it finds a clear or
  blocking hit. If the blocking hit is solid, the camera distance is shortened
  to the hit distance minus a 0.05 m standoff.
- Eight additional corner probes around the target (four at one height, four
  at a raised height, with 0.175 m lateral offsets) decide whether the view is
  fully blocked. The final camera transform is built from the resolved point
  and pivot.

`[recon]` Mode 4 is important for the stationary gun: the player state attaches
the character to the gun and enters a locked pose, while the view uses the
weapon's own position/transform override. The normal first-person camera is
therefore not used, and the contextual orbit mode is also not used. A mounted
gun should present a first-person-like view from the gun, not a third-person
orbit.

`[recon]` Mode 2 debug controls use keypad 9/3 for zoom, keypad 8/2 for pitch,
keypad 4/6 for yaw, and debug combos to cycle the camera target among humans
(previous/next/restore). All of these combinations pass through the same
Ctrl+Shift + debug-hotkey and active-mission/debug-flag gate described above.
Mode 2 is not reachable through the shipped remap table or normal gameplay.

### What the maintainer can playtest in retail

`[pending]` The following is the retail playtest checklist for this report.
Use shipped defaults (fresh/reset profile) and note any remap differences.

1. **Default movement bindings.** Verify arrow-key movement, `Num 0` jump,
   `Right Ctrl` crouch, `W` walk/run toggle, `Right Shift` activate, `C` map,
   `Space` binoculars, `Enter` reload, `O` / right mouse weapon cycle,
   `Backspace` alternate fire, `Page Up/Down` zoom. Confirm the saved profile
   is not overriding the shipped defaults.
2. **Standing/crouched movement and posture.** Walk, strafe and diagonal move;
   crouch idle and crouch-move; toggle walk/run and note which gait is faster
   and whether the state is preserved across actions. Confirm the effective
   default gait and exact speed differences.
3. **Jump, fall and fall damage.** Jump from flat ground and from height;
   verify jump/landing animation, air control, fall speed threshold, fall
   damage, health loss and fall sounds. Check whether small drops take damage.
4. **Ground and wall collision.** Run into walls at angles, corners and
   diagonal seams; walk down/up slopes and over terrain steps and curbs; stand
   under low ceilings while standing/crouched; walk into guards and other
   humans. Record any stuck spots, wall clip, roof clip or step height that
   works/fails.
5. **Contextual third-person interactions.** Trigger a locked/pickable door
   pick, cabinet search, terminal use, GenericTBA use/placement, ladder climb
   and wire slide/snap. Confirm third-person activates only in those contexts,
   that the view orbits behind/around the player, that mouse/keypad orbit and
   zoom work, and that nearby walls/geometry pull the camera in without
   clipping. Confirm first-person returns after completion and that the normal
   view cannot be toggled to third-person by any shipped binding.
6. **Interaction prompts.** Face doors, cabinets, terminals, switches,
   stationary guns, ladders, wires and fences from within/outside reach at
   different angles and heights. Confirm the action icon appears only for the
   current tracked object, pulses, disappears when out of range/attached, and
   matches the object action. Confirm the timed progress bar appears for
   pick-lock/cabinet/terminal/other timed states and behaves on interruption.
7. **Traversal.** Climb ladders from both sides if available, use ladders that
   start/end at height, ride a wire in both directions, release/end at a wire
   endpoint, and try canceling/interrupting traversal. Record attach/detach
   conditions and whether the contextual camera follows through the whole
   traversal.
8. **Stationary gun.** Mount and leave a stationary gun. Confirm the view is
   the gun's own first-person/view-override view, not the contextual orbit
   camera, and record mouse/aim limits and detach conditions.
9. **Death / follow camera.** Die by damage and by fall. Record the camera mode,
   orbit behavior, collision response and when/if it returns or reloads.
10. **HUD and overlays.** Check bottom-left health, bottom-right weapon label,
    icon, ammo display style, crosshair, interaction icons, timed progress bar,
    objective timer text, status messages (text, icon, sound, scroll/fade),
    binocular/sniper overlays, damage edge gradient and flash. Note language
    and UI scale if they affect visibility.
11. **Fence behavior.** Walk into an active fence from the front and side.
    Confirm whether it shocks/stuns, what icon appears, whether Activate does
    anything, and whether any fence is cuttable/vaultable rather than a hazard.
12. **Debug orbit (only if accessible).** If a build/profile exposes the
    debug-hotkey flag and the last mission slot, test Ctrl+Shift + keypad
    multiply for the developer orbit camera, keypad orbit/zoom and camera target
    cycling. Record the actual way the debug flag is enabled if discovered.

No normal-play third-person or fly toggle is expected to be found; if one is
found, it contradicts the shipped action table and should be recorded as a
mismatch against this report.

## Recommendations for IGIX viewer and gameplay coexistence

1. **Keep free-fly as an independent developer camera.** Preserve the current
   `W/A/S/D/Space/Ctrl`, mouse, Shift, wheel, `F1`, `Esc`, `Q` behavior as a
   viewer/dev mode with its own capture state and debug HUD. Gameplay input
   should not silently steal or repurpose those bindings.

2. **Model gameplay views as explicit modes.** Use an enum with at least:
   `FirstPerson`, `ContextualThirdPerson`, `ViewOverride`, `DeathFollow` and
   `DebugOrbit`. Source the mode from player state (interaction/traversal,
   death, weapon override) and a debug flag; never make contextual third-person
   a default player-selectable binding. Keep the free-fly camera outside the
   gameplay mode enum.

3. **Separate fixed-rate gameplay from render.** Resolve bindings and record
   one 30 Hz action snapshot (`Analog X/Y`, movement directions, fire, alt
   fire, reload, activate, crouch, jump, peek, next/prev weapon, binoculars,
   map computer, walk/run toggle, zoom, weapon categories). Advance player,
   collision, interaction and timers deterministically from that snapshot;
   let Bevy interpolate/render camera transforms from the fixed state.

4. **Load retail tuning and use one shared collision/query service.** Read
   `humanplayer.qvm` movement/fall/tuning values rather than copying them into
   code. Implement reusable segment/multi-point overlap queries with filters,
   excluded task, hit point/normal, material/cell and distance output; use the
   same service for player sweep, ground/roof probe, interaction contact,
   camera occlusion and future weapon rays.

5. **Implement interaction as object-owned contact tests plus a shared
   selector.** A per-tick view payload with 45° cone/2 m reach and object-owned
   contact volumes matches the retail architecture better than a hardcoded
   list of prompt distances. Each object exposes icon, contact test, activation
   mode, timed duration and completion event. The HUD should draw the tracked
   object's icon and progress bar independently of the debug HUD.

6. **Build HUD as event-driven status data.** Keep a status model with
   health fraction, weapon/ammo display style, weapon label/icon, crosshair
   enable, interaction icon/fade, progress bar, status message queue and
   objective timer. Render it in a gameplay HUD layer; keep the existing
   text-only F1 debug overlay as a separate layer that can coexist or be hidden
   independently.

7. **Add synthetic/corpus playtest fixtures for the missing pieces.** The
   current static viewer can already place missions and doors; future runtime
   tests should cover a flat movement room, wall/corner/slope/curb/roof
   geometry, doors/cabinets/terminals/switches, a ladder and wire, a stationary
   gun and a death/follow scenario. Validate mode transitions, prompt selection,
   collision response and HUD output before asking the maintainer for retail
   parity playtests.

8. **Do not bake in assumptions for open items.** Keep the following
   configurable or pending confirmation: walk/run default grid assignment,
   step height, wall skin/push magnitude, steep-slope coefficients, exact
   switch/GenericTBA contact volumes, fence semantics, debug-hotkey enable path,
   status-message timing and HUD pixel positions.

## Open questions and pending verification

- `[pending]` Which locomotion grid is "run" versus "walk", the default gait,
  and exact forward/strafe/diagonal speeds from `humanplayer.qvm`.
- `[pending]` Exact step-up/ledge limit, stair behaviour, wall skin/push
  distance, maximum correction iteration behavior on awkward geometry and
  steep-slope coefficients.
- `[pending]` Exact fall-damage formula, threshold and difficulty/debug
  interaction at very high falls.
- `[pending]` Exact contact volumes for switches and GenericTBA; fence shock
  versus cut/vault semantics; ladder side/rear selection edge cases.
- `[pending]` Whether the debug-hotkeys flag is set by a command-line switch,
  profile field or bonus content in shipped retail, and the exact active-mission
  id base for the `> 13` gate.
- `[pending]` Camera-mode 3/keypad zoom ranges and any differences between
  modes 3 and 5 beyond the target-control check; camera collision standoff and
  corner-probe behavior near thin geometry.
- `[pending]` Complete HUD layout metrics, status-message slot count/lifetime,
  localization fallback and weapon/ammo icon mappings for every weapon variant.
- `[pending]` Retail playtest results for the checklist above; the maintainer is
  the acceptance oracle and any conflict between this report and retail play
  resolves toward retail observation.
