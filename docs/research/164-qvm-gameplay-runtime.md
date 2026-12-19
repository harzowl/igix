# Research 164: QVM gameplay runtime, mission flow and task lifecycle

Ticket: #164, "Research QVM gameplay runtime, mission flow and task lifecycle".

## Answer

The smallest complete runtime for scripted missions is a full-surface QVM runtime with
a typed, event-driven task host, not a second mission simulation beside the scripts.
Extend the existing bootstrap interpreter just enough to execute the complete script
subset, restore lazy argument evaluation and script variables, add the task-expression
evaluator, and put the task lifecycle, event dispatch, expression bindings, timers and
mission-flow logic behind a native task runtime. Add only the task families needed for a
playable mission slice first; add render, audio, vehicle and menu fidelity behind that
same boundary.

Recommended boundary:

- Keep `igix-formats-qvm` unchanged. It already decodes the whole instruction set.
- Grow `igix-qvm` into a real QVM v8 VM: all scalar/control operations, script variables
  and symbols, lazy compiled-argument evaluation, persistent script modules and bounded
  execution. Keep the current flat bootstrap mode and tests as a subset compatibility
  contract.
- Add a separate task-expression parser/evaluator. Original task fields are not QVM
  bytecode expressions; they are script strings compiled per task and evaluated against
  task-owned symbols.
- Add a Bevy-free gameplay runtime/task host above `igix-mission` (create the crate when
  the first real code lands). It owns task type schemas, hierarchy, lifecycle/event rows,
  typed task state, per-tick script bindings, timers, objectives and input snapshots.
  Existing raw-task extraction and `igix-world` task-tree data remain the loading input,
  not a parallel gameplay state.
- Do not hardcode mission logic as a direct mission-state simulation. A direct slice is
  viable as a disposable probe, but it duplicates the scripting layer, loses AI/menu
  script behavior and cannot grow to all 14 missions without reintroducing the VM.

The recovered original has no mission-state save/load or checkpoint snapshot path. It
persists profile/options separately, and restart/next-mission transitions recreate the
mission from scratch. If IGIX later adds mid-mission checkpoints, that becomes a new
design over the typed runtime; it cannot be inherited from the recovered original.

## Evidence and confidence

Findings are tagged by evidence tier.

- `[repo]`: current IGIX repository code and docs. Confirmed by direct reading and
  existing synthetic/corpus tests.
- `[corpus]`: aggregate measurements from the read-only retail PC corpus using the
  pinned public QVM reader. Only counts, structural properties and opcode/task
  inventories are reported; no payloads or raw script dumps.
- `[recon]`: secondary behavioural reconstruction from
  `harzowl/projectigi-decomp-old@598e23bd0c79e9e9d5a7e02a8d5e22a4bafed4ff` module notes.
  These are nonmatching semantic reconstructions: high confidence for core registry,
  event and flow mechanics, medium or provisional where noted. No reconstructed source,
  internal function names, addresses or raw decompiler output are copied here.
- `[pending]`: not established by pinned public evidence. Unpublished local mission-slice
  notes are excluded from confirmed claims.
- OpenIGI is a variation/adaptation of the game and not authoritative for original
  retail behavior. It was not used as evidence; any OpenIGI divergence would need
  confirmation against the pinned references, corpus and maintainer playtest.

## Current IGIX boundary

`[repo]` The repository is deliberately at the bootstrap-only stage:

- `crates/igix-qvm` executes literal pushes, unary `MINUS`, `BRA`, `CALL`, `BRK`, `POP`
  and `NOP`. Every callback returns `Value::Unit`; argument blocks are evaluated eagerly
  before a host callback runs; there are no script variables, comparisons, branches or
  persistent programs.
- `crates/igix-mission` records all `Task_New` and `Task_DeclareParameters` calls,
  projects confirmed static records, preserves unknown task types and trailing unit
  arguments raw, and runs only `mission.qvm`, `objects.qvm`, `terrain/terrain.qvm` and
  the optional magic-object config. It does not load `sounds.qvm`, AI scripts, weapon,
  ammo, human-player, menu or config scripts.
- `crates/igix-world` derives a parent/child task tree from nested trailing unit
  placeholders and simulates authoring values (patrol travel, rotating objects, trains,
  character bindings). It is static scene assembly, not scripted task execution.
- `crates/igix-host` is a free-fly viewer: it owns camera and pointer capture, not
  player movement, combat, AI, doors, switches or mission state.

Corpus scale `[corpus]`:

| Measurement                                  |                                                                                Value |
| -------------------------------------------- | -----------------------------------------------------------------------------------: |
| Total QVM files                              |                                                                                  997 |
| Mission AI scripts                           |                                                                                  856 |
| Files per mission bootstrap script           | 14 each for `mission.qvm`, `objects.qvm`, `terrain/terrain.qvm`, `sounds/sounds.qvm` |
| `Task_New` across 14 `objects.qvm`           |                                                                               22,719 |
| Distinct task types across 14 missions       |                                                                                   83 |
| Level1 tasks / declarations / distinct types |                                                                      1,360 / 56 / 59 |
| Level1 AI scripts                            |                                                                                   37 |
| Distinct opcodes used across all 997 scripts |                                                                                   25 |

The corpus opcode union is: `BRK`, `PUSH`, `PUSHB`, `PUSHW`, `PUSHF`, `PUSHSIB`,
`PUSHSIW`, `PUSHIIB`, `PUSH0`, `PUSH1`, `POP`, `BRA`, `BF`, `CALL`, `ADD`, `MUL`,
`LAND`, `LOR`, `EQ`, `NE`, `LT`, `GT`, `ASSIGN`, `MINUS`, `NOT`. Current `igix-qvm`
already covers the push family, `MINUS`, `BRA`, `CALL`, `BRK`, `POP` and `NOP`. The
corpus needs 11 additional opcodes: `BF`, `ADD`, `MUL`, `LAND`, `LOR`, `EQ`, `NE`, `LT`,
`GT`, `ASSIGN`, `NOT`. The union contains no `BT`, `RET`, `JSR`, `BLK`, `PLUS`, `INV`,
bitwise operators, shifts, division/subtraction or backward branches.

Control flow is concentrated in AI scripts `[corpus]`: 856 mission AI scripts use `BF`
and `EQ` plus occasional comparisons, multiplication, logical operators and `ASSIGN`
(46 assignments in 21 scripts), and common AI type scripts add `ADD`, `LT`, `GT`, `NE`,
`LAND` and `NOT`. Every bootstrap script, menu script, weapon/ammo/config script and
task-definition script is flat. The mission scripts themselves contain no QVM control
flow; their behaviour is in task fields and per-tick expression evaluation.

Task families in level1 and across all 14 missions `[corpus]`:

| Task type                                 |            All 14 |         Level1 | Role in runtime                                              |
| ----------------------------------------- | ----------------: | -------------: | ------------------------------------------------------------ |
| `LevelFlow`                               |                14 |              1 | Mission complete/fail expression evaluator                   |
| `LevelTimer`                              |                62 |              3 | Scripted timer/stopwatch state                               |
| `StatusMessage`                           |               383 |             23 | Conditional HUD/mission messages                             |
| `CutScene`                                |                45 |              5 | Script-gated cutscene state/timeline                         |
| `ConditionalContainer`                    |               204 |              8 | Conditionally enabled child container and start/stop actions |
| `DefineComputerObjective`                 |                16 |              1 | Up to six objective complete/fail flags                      |
| `ComputerHilight`                         |               232 |             17 | Objective/map highlight binding                              |
| `EditVariable`                            |                96 |              4 | Script-visible integer accumulator                           |
| `AreaActivate`                            |               171 |              8 | Spatial trigger/volume state                                 |
| `Door`                                    |               535 |             23 | Door state machine, expression scripts and sounds            |
| `Switch`                                  |               110 |              6 | Switch state/model selector                                  |
| `AlarmControl`                            |                15 |              1 | Alarm/trigger expressions and alarm state                    |
| `AlarmLight` / `Siren`                    |           16 / 34 |          0 / 0 | Alarm-visible/audible indicators                             |
| `Terminal` / `SCamera` / `SCameraControl` |       32 / 48 / 9 |      3 / 5 / 2 | Interaction, security camera and camera control              |
| `HumanPlayer` / `HumanPlayerInput`        |           14 / 14 |          1 / 1 | Player task and input-driver task                            |
| `HumanSoldier` / `HumanAI`                |         692 / 698 |        29 / 29 | Soldier body and AI controller                               |
| `PatrolPath` / `PatrolPathCommand`        |       627 / 3,878 |       37 / 141 | Patrol route data                                            |
| `Gun` / `GunPickup`                       |         684 / 109 |         40 / 7 | Weapons and pickups                                          |
| `Car` / `Heli` / `Plane` / `Train`        | 31 / 29 / 13 / 55 | 1 / 2 / 0 / 23 | Vehicles and rail consists                                   |
| `ExplodeObject`                           |               200 |              6 | Explodable/exploding object                                  |
| `ConditionalSound`                        |               384 |             21 | Expression-gated sound request                               |

## Recovered runtime inventory `[recon]`

### Main loop and script entry points

The original loop is a root `Flow` task driven at a 30 Hz logic rate with a separate
screen/render update event. The root `Flow` task's update path schedules logic ticks
from elapsed milliseconds, advances the 30 Hz session, dispatches row 1 (update) to the
`Flow` task's direct children and a persistent system task, then dispatches the
screen-update event slot. Playback states that force direct updates (movies, screen grab) bypass the
deadline gate but still dispatch logic and screen events. Session flow states handle
startup/restart/menu/game transitions: state 2 starts intro, 3 opens the main menu, 4
creates a `Game` task and resets the 30 Hz session, 5 flushes the previous session,
reloads `objects.qvm` and re-enters state 4, 6 destroys the game and returns to the main
menu, 7/8 run outro/intro screens, and 1 aborts the current Flow frame.

Startup is ordered:

1. `Flow` initialization sets the session to 30 Hz and loads shared definitions:
   language/config scripts, weapon definitions, `humanplayer/humanplayer.qvm`, material
   scripts, magic-object/physics-object definitions, animation triggers, weapon config,
   model LOD settings, common AI settings, screen task, input port task and sound system
   controller.
2. `mission.qvm` files are discovered under `missions/` and executed to populate the
   mission/status-screen table (id, localized keys, next mission id, level/common
   resource paths, picture). `DefineMission` is the only callback needed for that table.
3. Entering `Game` creates the scene/world, loads terrain data and models, mounts level
   and common archives, loads sprites/textures/computer UI/language messages, creates a
   `GameScreen`, creates the `Level` task, loads common and mission sound definitions,
   attaches camera/audio listener/input tasks, and runs the level object script with a
   30 Hz tick rate. `Game`'s update callback then dispatches level child updates and
   watches `LevelFlow` completion.

Script entry points are of three kinds:

- **QVM bytecode programs.** Configuration, mission, objects, terrain, sounds, menu,
  weapon/ammo and human-player scripts are loaded and executed for their side-effect
  callbacks (`Task_New`, `Task_DeclareParameters`, `DefineMission`, `DefineSound`,
  `DefineGroup`, `DefineWeaponType`, `DefineAmmoType`, `CreateTerrainTileMap`,
  `CreateTerrainMaterial`, menu hooks, etc.). AI scripts are different: each `HumanAI`
  keeps a persistent loaded script module selected from the mission's `AI/<id>.qvm`, and
  its action/event path re-executes that program when an event slot needs an action
  decision. Per script execution starts at PC zero and resets the VM stacks; the loaded
  program's cached script-symbol references and globals persist for that task.
- **Task-parameter expressions.** Fields such as door lock/open/close expressions,
  switch `On`, timer `On`/`Reset`, `LevelFlow` complete/fail, `StatusMessage.Send`,
  `ConditionalContainer.Condition`, alarm/trigger expressions, camera detection
  expressions, elevator floors, vehicle door/fire/sound expressions, objective
  complete/fail expressions and AI script variable references are stored as task strings.
  They are compiled to an expression AST per task when the task's script-write/parameter
  event runs, and evaluated per tick or on demand. Numeric task names, `this.<field>`
  and `isExists` are rewritten during compilation; task references are retained so a
  compiled expression invalidates if a referenced task dies.
- **Task intrinsic callbacks.** Script commands call native handlers that read typed
  arguments through the compiled-argument token API. The same token API is used by task
  parameter parsing, so lazy argument evaluation matters for both loading and gameplay.

**Critical `Task_New` semantics `[recon]`.** The level object script's `Task_New` command
reads `(taskId, typeName, scriptName)`, looks up the native task type, creates the task
under the current `Task_New` owner, reads declared parameter fields through the native
parameter callbacks, registers non-negative ids in the 4096-entry task table,
dispatches script-begin and type task events, then binds `Task_New` to the new task while
draining remaining trailing tokens. Nested `Task_New` calls in those trailing arguments
therefore execute with the new task as owner, producing the task tree. QVM `CALL`
arguments are evaluated lazily when the callback reads them; the current Rust bootstrap
interpreter evaluates all argument blocks eagerly. That eager shortcut works for flat
static extraction (and existing tree inference reconstructs the same hierarchy from
unit placeholders) but reverses creation order and owner context for a live task host.
A gameplay runtime must either implement lazy argument evaluation or reproduce the exact
creation/context order explicitly.

**Task-expression language actually used by missions `[corpus]`.** In 2,500 non-empty
condition/expression fields across the 14 missions (105,443 characters, longest 535),
the observed language uses integer/float literals, `TRUE`/`FALSE`, global constants
(`GAME_FREQUENCY` and criteria constants), task references `<task>.<field>`, `this.<field>`,
comparisons, `&&`, `||`, unary `!`, parentheses and multiplication (`*`). There are no
assignments, ternaries, division, subtraction or addition in those condition fields.
The measured field bindings are task state flags/counters such as `isRun`, `isFinished`,
`isSendt`, `isDead`, `isOpen`, `isClosed`, `isLocked`, `isPicked`, `isPickedUp`,
`isHacked`, `isExploded`, `isDetection`, `isOn`, `isTrigger`, `isAlarm`, `isLastPressed`,
`nTick`, `nDoorOpenTicks`, `nTicksSinceFinishedDisplay`, `nValue`, `nActive`, `vFloor`,
`isMoving`, `isSearched`, `eTeam` and `nSpawns`. `ConditionalContainer` start/stop
fields additionally call menu/music/cutscene/message-clear script commands. Expand this
list cautiously: other missions or menus may use more operators and functions, so the
evaluator should implement the full expression grammar and fail explicitly on unsupported
forms rather than freezing to only the observed subset.

### Task lifecycle, hierarchy and parameter schema

`[recon]` The `QTask` framework is an engine-wide type registry and intrusive task tree:

- A type registry stores type name, allocation size, base type id, pool metadata,
  event-mask cache and flags. Registering a derived type copies its base type's callback
  column and flags; callback installation propagates to active derived types.
  `IsTaskTypeDerivedFrom` walks the base chain; owner-chain lookup finds ancestors.
- A task instance has sibling/child links, owner, reference count, type id and
  pool-allocation state. Creation allocates from a type pool or heap, links to the
  owner's child list (append or prepend), and runs the create/init row. Destruction runs
  the pre-destroy row, destroys children in reverse order, runs the post-destroy row,
  clears active-reference entries, detaches from its owner and frees/recycles storage.
  Destruction repairs the global dispatch stack when a task destroys itself inside a
  child dispatch.
- A non-negative LevelQTaskID table maps script ids to tasks and holds references
  preventing dangling handles. Script-visible names are formatted as
  `<TaskType>_<id>` (or the task's registered name callback); duplicate numeric ids are
  fatal at load in the reconstruction, while negative ids create anonymous tasks that are
  still parented and updated.
- Task types own a reflected parameter list of field name/type/offset/kind/default
  descriptors. `Task_DeclareParameters` in script data is metadata; the script handler
  itself returns an empty result. Native task registration is authoritative for field
  order and flattening widths. Composite types expand to multiple script values
  (`ObjectPos`, `Real32x3`, `RGB`, `Real32x9`, `Real64x3` consume three values; most
  others consume one).
- Script event rows are lifecycle hooks: row 0 create/initialize, row 1 update/tick, row
  2 release/post-destroy, row 3 pre-destroy. Shared dynamic slots include script read
  (return task parameter list), script write (validate/recompile task expressions and
  propagate script changes), script begin (bind task state symbols), script end (unbind),
  plus global task families such as scene, object, animation, game, AI detection,
  transform propagation, computer-map and interaction events.

`[repo]` Levels use `Container`, `Static`, `Dynamic`, `Idle` and `Level` container tasks
to group children and propagate update/scene events. The existing `igix-world` task-tree
builder is a useful extraction artifact but only infers nesting from unit placeholders;
the runtime should preserve creation order, owner links, type ids and event dispatch
ordering so script-visible state matches the original.

### Task messages, events and shared slots

`[recon]` The recovered event model has 254 event-slot rows by 384 task-type columns:

- Slots 0-3 are built-in/root lifecycle slots; dynamic slots start above the reserved
  range and are persistent or transient. A 16-bit mask-bit map caches which task types
  have callbacks for fast tests.
- Dispatch helpers send one event to a task and recursively to descendants, to direct
  children only, or to matching task types only. Many task updates manually walk direct
  children with a dispatch continuation stack so a destroyed child cannot leave a stale
  iterator.
- The engine allocates shared event slots for each subsystem (15 shared game slots,
  object slots A-E, scene slots A/B, animation trigger/slots, AI detection, explosion
  transform, sound transform, computer-object/interaction/status and shared script
  object lists). Tasks subscribe to those slots in their type registration; for example
  doors listen for transform and interaction/query/nearest events, AI tasks listen for
  detection/action events, vehicles listen for physics/animation/sound/camera-map events,
  and container tasks relay selected events from the same slot row to children.
- Script commands/intrinsics are a separate message surface bounded by the symbol table:
  task creation/declaration, `DefineMission`, sound/weapon/ammo/material/magic-object
  definitions, terrain table callbacks, menu/config `GO*` commands, AI function/action
  commands, mission/level-flow helpers, game audio/input/cutscene commands and status
  message commands. Known symbols are executed; unknown symbols are script errors in the
  original, while bootstrap IGIX deliberately fails closed only for its closed callback
  set.

### Timers and scheduling

`[recon]` Time is tick-driven:

- `Flow` runs the gameplay session at 30 Hz (`GAME_FREQUENCY`), decoupling render/screen
  updates from logic ticks. Gameplay tasks should not use Bevy frame delta directly;
  they consume fixed logic ticks and expose interpolation state only to render.
- `LevelFlow` increments the global gameplay tick counter (`nTick`, aliased as the
  global game-state tick) once per update. Status message expiry, switch press debounce
  and several generic task timers read that counter. The `Level` container separately
  advances its own tick/elapsed fields while propagating row 1 to direct children.
- `LevelTimer` has `On` and `Reset` expressions, an initial-run flag, a run flag and a
  tick counter; each tick it can evaluate `On` into `isRun`, reset `nTick` on `Reset`, and
  increment `nTick` while running. Script bindings expose `isRun` and `nTick`.
- `CutScene` evaluates `Run`/`Reset` expressions, tracks an internal tick counter/time
  delta, start/stop expressions, start time and time scale, and propagates update to
  children. Its `isFinished` state is a common mission completion gate.
- `StatusMessage` uses the global tick for send/suppress timing and duration, exposes
  `isSendt`, `nTickSendt`, `isFinishedDisplay`, `nFinishedDisplay` and
  `nTicksSinceFinishedDisplay`, and registers itself with the status-message screen.
- AI action entries carry frame delays and derive timed look/fall actions from the
  session tick counter. Door/switch/gate animation and opening timers use the 30 Hz tick.

### Mission objectives and win/lose triggers

`[recon]` Mission flow is expression-driven, not a special scripted state machine:

- `DefineMission` populates mission metadata and the next-mission id chain. Starting a
  mission creates the game/level and runs `objects.qvm`; completion advances the status
  screen mission chain, requests outro if the next id is the undefined sentinel, or
  loads the next mission/config; restart destroys/recreates the game and reloads the
  mission script.
- `LevelFlow` has two compiled expression fields (`Complete` and `Failed`), an initial
  start time, an interface-timer flag and max-play-time field. On every update it
  dispatches row 1 to its children, evaluates `Complete` into `isComplete` and `Failed`
  into `isFailed`, forces `isComplete` false when failed, increments `nTick`, and copies
  ten raw keyboard-state bits into `Key0.isPressed`..`Key9.isPressed`. It binds
  `<name>.isComplete`, `.isFailed`, `.nTick`, `.eDifficulty` and the ten key globals.
- `Game`'s update watches `isComplete`; it creates a loading screen, advances the mission
  chain, loads config and switches session flow to the next mission or outro, then
  destroys the game task. The recovered game-update path does not itself auto-transition
  on `isFailed`; failure is represented by the failed flag, failure status messages,
  `LevelFlow_LevelFailed` queries and the pause/game-over menu restart flow.
- `DefineComputerObjective` owns six objective entries. When `Objectives Valid` is true
  it becomes the active computer objective task and evaluates each objective's complete
  and failed expressions into per-slot flags for the computer/objectives UI. Objective
  text resources and highlight links connect to `ComputerHilight`/`ComputerObject`.
- `ConditionalContainer` evaluates its condition each tick; on off→on it runs its
  start expression and on on→off runs its stop expression, and it propagates update and
  scene/computer events to children only while enabled. Mission scripts use it to
  sequence cutscenes, music, menu lockouts, messages and toggling subtrees.
- `CutScene` is commonly the final objective completion gate (a level's `LevelFlow`
  complete expression references a final cutscene `isFinished`), while the failure
  expression typically references a failure `StatusMessage.isSendt`. Level1 exemplifies
  this: completion waits on the final cutscene's finished state; failure waits on a
  failure status message whose send condition incorporates player death, an exploding
  car and a protected soldier's death.
- `StatusMessage` is the visible failure/objective channel. Its `Send` expression gates
  display; text/sound/duration/cutscene flags define presentation; `isSendt` is the
  script-visible latch used by `LevelFlow` and other conditions.
- `EditVariable` evaluates add/subtract expressions into an integer `nValue`;
  `AreaActivate` exposes activity counts/conditions; tasks like `Door`, `Switch`,
  `Terminal`, `AlarmControl`, `Generator`, `ExplodeObject` and AI expose the state fields
  consumed by those expressions.

All 14 missions contain exactly one `LevelFlow`; objectives, status messages and
cutscenes are data-driven across the corpus. This is why a mission runtime needs generic
task-expression evaluation and state bindings, not per-level hardcoded win/lose rules.

### HumanPlayer input and state ownership

`[recon]` Input and player ownership are layered:

1. **Raw device layer.** Keyboard (DirectInput plus Win32 fallback), mouse and joystick
   polling write current, previous and suppressed key-state buffers. Menus and
   `LevelFlow`'s `Key0..Key9` bindings read these raw states.
2. **Input port layer.** An `InputPort` task owns configured input bindings from the
   active player profile and builds normalized action state and analog axes per tick.
   `config.qvm` defines action bindings through `GOInRemap`; `humanplayer.qvm` defines
   weapon cycle/category/ammo rules. The profile is persistent config, not mission
   state.
3. **HumanPlayerInput task.** A `HumanPlayerInput` task records or replays action-state
   frames, evaluates its `Mapcomputer on expression`, publishes the current interaction
   task/computer context, and feeds the animation/action event path. Scripts can use it
   for scripted input/cinematic playback.
4. **HumanPlayer task.** The player task owns world position/orientation, movement
   input axes, velocity, action state machine and state callbacks, fall damage/death,
   attachments (ladder/rope/wire/ground), collision/detection/ground rays, hearing and
   action/recoil/cooldown timers, weapon selection/ammo/pickup state, and its sound/attach
   handles. The shared human base owns `isDead` and `eTeam` script bindings and
   visibility/animation/damage event handlers. `HumanView` owns camera/view-model state;
   `HumanAttach` and view tasks own attached presentation.
5. **Host/input ownership boundary.** `Game_DisablePlayerInput`/`Game_EnablePlayerInput`
   and cutscene/menu modes gate player control; pause/menu reads raw Escape and focus
   state. For IGIX, the gameplay runtime should own one deterministic input snapshot per
   logic tick (bindings resolved from settings/profile), `HumanPlayer`/AI/weapons should
   own all gameplay state, and the host should only translate window/device events into
   that snapshot and render derived transforms. Bevy frame timing must not leak into
   gameplay state.

### Task-family callbacks needed for gameplay

The exact native field offsets are not part of the IGIX contract; the required callback
surface and state ownership are.

**Doors.** Door parameters include transform, model, stop/slider motion values, max
angle/open time, pickable/lock time, three expression fields (locked, open-door,
close-door), and open/close/move sound names. The task update evaluates the three
expressions, advances door angle/slide interpolation at 30 Hz, updates collision and
world transform, broadcasts transform events to children, and exposes `isLocked`,
`isOpen`, `isClosed`, `isLastOpen`, `isLastClosed`, `isPicked` and `nDoorOpenTicks`.
Script-begin/end bind and unbind those symbols. Interaction/query events report
availability/use state, distance queries pick the nearest door, computer-map events
provide icons, and open/close/move states drive sound requests. Scene transform events
from a parent move the door and collision. Minimal gameplay needs the state machine,
expressions, collision/interaction flags, transform broadcast and sound request; exact
model/visual polish can wait.

**Switches.** Fields include transform, `On` expression, initial-on flag, five model
variants (on/on-pressed/off/off-pressed/destroyed), and destructible flag. Update
evaluates `On`, debounces pressed/released transitions over ticks, selects the model by
state, updates collision/transform, and raises sounds. Script bindings expose `isOn`,
`isLastOn`, `isPressed`, `isLastPressed`, `isDestroyed` and `isLastDestroyed`. It also
participates in transform, interaction, level-event and computer-map events. The
expression-to-state-to-model transition is the core; model variants can be mapped onto
world visuals.

**Alarms and alarmable objects.** `AlarmControl` derives from the terminal/alarmable
object family. It evaluates `On`, `Trigger` and `Alarm` expressions each tick under
powered/hacked/destroyed gating, exposes `isTrigger`, `isAlarm` and `nTriggerLastTick`,
integrates hack time/explosion parameters, and answers AI alarm-status queries by task
id. `Terminal` exposes hacked/finished flags and hack-time handling; `SCameraControl`
and `SCamera` evaluate `On`/`Detection` expressions and detection cones; `AlarmLight`
and `Siren` evaluate their `On` expressions and drive models/sounds; `Generator` and
`Fence` expose additional expression-driven state. `ExplodeObject` and alarmable bases
provide explosion configuration, damage-scale/radius/delay/sound/expression fields and
an `isExploded` binding. There is no single hardcoded global alarm broadcast to recreate:
alarm state lives on these tasks, is read by mission expressions and AI queries, and is
acted on by AI scripts through alarm events/actions.

**AI.** `HumanSoldier` (and female/RPG/pistol variants) owns the human body, weapon
tasks, animation/damage/detection and `isDead`/`eTeam`. A child `HumanAI` task owns the
mission AI script handle, AI type, graph id, action stack, pending target/spot lists,
detection state, occupancy and script-visible `isDetection` plus script integer/real
storage. `HumanAI` loads the job's mission script from `MISSION:AI/<id>.qvm` when its
script-write/initialization path runs. Mission AI scripts are event dispatch programs:
they query the current event type, compare against `AIEVENT_*` constants, and call
`AIAction_*`/`AIFunction_*` intrinsics. Event constants cover create/delete/dead,
animation/idle/alert/combat, alarm on/off, walk, ground impact, door/fence/ladder,
taking damage, gunshot/grenade/flashbang/explosion, enemy/friendly detection. Actions
include patrol, combat, dead, fall-flat, activate, move/run to node, fire at node/task,
play animation/sound, move/look at event, stunned, kick grenade, run panicking, idle and
set combat; functions cover view cone/range/alpha/gamma, alarm trigger/control/access
IDs, gunner ID/status, script integer/real values, current event type, event direction
and distance, random values, animation selection and response dispatch. Nine common AI
type scripts are loaded at startup and invoked recursively through the default-handler
function to supply type-specific default behavior. AI also depends on patrol paths,
AIGraph route planning, detection masks/visibility, stationary gun/gunner helpers and
CarAI path following. For a minimal mission slice the required AI path is: load/execute
mission and common AI scripts, implement the used `AIFunction_*`/`AIAction_*` intrinsics,
action stack execution, patrol/graph movement, detection/combat/death, alarm and door/
area event generation, and script state read/write. Full animation and perception
tuning can follow.

**Vehicles.** `Car`, `Heli`, `Plane` and `Train` derive from a vehicle base with
physics/thrust/speed/collision state, model and animation sub-tasks, sound/transform
events, camera-map and AI-detection events, and script fields including
`Open door`/`Can fire`/`Play sound` (Car/Heli), gear/canopy/play-sound (Plane), and
thrust/railroad/model/speed/play-sound (Train). Vehicle physics callbacks integrate
thrust, steering, rotors, wheels, afterburners, gear, hatches, rudders, missiles and hit
zones; `Train` follows a spline/railroad task with coupler anchors; `CarAI` follows
graph nodes/commands. Mission logic often only needs vehicle expression state, door/fire
gating, transform and explosion/objective hooks; full drivable vehicle physics can wait
until after core mission gameplay. Vehicles that move in cutscenes or are animation
drivers still need basic transform motion or a scripted animation path.

**Weapons and combat.** `weapon.qvm` per weapon defines weapon types, and
`weaponconfig.qvm`, `humanplayer.qvm` and `ammo/*/ammo.qvm` populate weapon/ammo/slot
rules at startup. `Gun` tasks attach weapons to humans and pickups; `GunPickup`,
`AmmoPickup`, `AddAmmo`, `GenericPickup` and `Gunx2` handle collection/drop; firing uses
human action/animation channels, magazine/ammo state, fire cooldown, reload, recoil,
hitscan/projectile paths, damage/detection, explosions and gun/impact effects. Mission
failure and objectives depend on damage/death/explosion state, so a minimal combat path
(hitscan or simple projectile, health/death/damage events, weapon slot/ammo and pickup
state) is required even if full weapon catalog, view-model animation and effect fidelity
wait.

**Audio.** `sounds/sounds.qvm` per mission and common sound scripts call `DefineSound`
and `DefineGroup`; trigger definitions may be generated as `DefineTriggerOnce`. The
sound system owns definitions/groups, ILSF/ADPCM sample loading, shared DirectSound
voices, spatial attenuation/pan/frequency, CD/music and mixer volume, streaming, and
sound task callbacks. Task families include `SoundDefSound`/group/trigger-once,
`ConditionalSound` (expression-driven), `EnvironmentSound`/ambient rain,
`Radio`, `AnimSound` (animation-trigger playback), `SoundManager`, and task-attached
sounds used by doors, switches, alarms, weapons, explosions and messages. A minimal
runtime needs the definition/group parser, sound request/play/stop/position API,
conditional/trigger/attached sound state and listener transform; full mixing, CD audio,
streaming fidelity and exact 3D attenuation can wait. Audio absence must not block
mission state; audio tasks should be optional consumers of gameplay events.

## Comparison: staged interpreter extension vs direct mission-state simulation

| Dimension                | Staged interpreter extension + typed task host                                                                                 | Direct mission-state simulation                                                                                 |
| ------------------------ | ------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------- |
| Short-term size          | Small VM extension (+11 opcodes used by corpus, lazy args, symbols, persistent programs), expression engine, typed host        | Small static extraction plus hand-built mission actors and a reduced condition evaluator                        |
| Faithfulness to original | Preserves task creation order, event dispatch, script state, AI scripts, menu/config script behavior and fail-closed semantics | Hardcodes mission outcomes and approximates AI/event behavior; easy to drift or silently drop scripts           |
| Coverage across corpus   | Same runtime executes all 14 missions, 856 AI scripts, menus and configuration once task types exist                           | Needs per-mission or per-task translation; 83 task types and 856 AI scripts make manual translation impractical |
| AI behavior              | Executes real mission and common AI scripts, with genuine event priorities and alarm/door/gunshot reactions                    | Requires either a second mini-VM/translator for AI scripts or simplified state machines that diverge            |
| Failure behavior         | Explicit script/PC/callback/field errors and bounded execution; unsupported opcode fails closed                                | Null/missing values or unimplemented behaviours can be mistaken for successful simulation unless guarded        |
| Growth seam              | Later menus, UI, settings, weapons, vehicles and audio reuse the same VM/host                                                  | Second scripting layer must eventually be replaced or kept in parallel with the VM                              |
| Risk                     | Host surface can grow too large if all 384 native task types are ported; mitigate with typed schemas and staged task families  | Low immediate code volume but high correctness/parity debt and duplicated semantics                             |
| Use as a probe           | Fine for bootstrap and diagnostics                                                                                             | Acceptable only as a clearly disposable vertical-slice spike, not the architecture                              |

The interpreter delta is genuinely small at the corpus level: 11 missing opcodes, a
value/type model, symbol bindings, LIFO call-argument evaluation order and bounded loops
if future scripts need them. The large work is the native task host and gameplay systems
either way; direct simulation does not remove that work, it only removes script
generality. Therefore keep the VM extension and make it the single scripting path.

### Recommended runtime boundary and staged delivery

1. **VM execution (`igix-qvm`).** Implement the full scalar value semantics and control
   flow, including the 11 corpus-needed opcodes plus the rest of the decoded opcode table
   (or explicit unsupported errors for genuinely unobserved ones). Add `CALL` argument
   tokens that callbacks read lazily, script symbol descriptors with read/write pointer
   bindings, persistent loaded programs, and bounded instruction/recursion budgets.
   Preserve the existing bootstrap recording API/tests as a restricted host mode rather
   than a separate interpreter.
2. **Task-expression engine.** Parse task expression strings into an AST supporting
   literals, task-field references, `this`, constants, operators, grouping, function
   calls and task-reference validation/invalidations. Compile per task on script-write/
   parameter-ready and evaluate per update or queried state. Keep expression evaluation
   distinct from QVM bytecode; it is a small stack/recursive evaluator over the symbol
   table.
3. **Typed task host (new Bevy-free crate when real code lands).** Own a task registry,
   type inheritance, parameter schemas, task ids/handles, owner/child links, lifecycle
   rows, event slots/dispatch, dirty/removal safety, script-begin/end bindings and fixed
   30 Hz timers. Migrate static task records from `igix-mission` into typed runtime
   components; retain unknown task types/arguments raw and fail closed when a mission
   needs an unsupported task type. The existing `igix-world` task tree can seed static
   assembly but should not be a second owner of runtime hierarchy once live tasks exist.
4. **Minimum playable mission slice.** Start a selected mission directly (no menu),
   execute `objects.qvm` and needed config/weapon/ammo/human-player/sound scripts, run
   the gameplay tick, and implement the task families needed for level1: containers,
   `Dynamic`/`Static`, `LevelFlow`, `LevelTimer`, `ConditionalContainer`, `CutScene`
   state/timeline/completion hooks, `StatusMessage`, `DefineComputerObjective`/
   `ComputerHilight`/`ComputerObject`, `EditVariable`, `AreaActivate`, `HumanPlayer`/
   `HumanPlayerInput`, `HumanSoldier`/`HumanAI` with mission AI script execution,
   patrol/AI graph, doors, switches, terminals, alarm control/light/siren, cameras,
   generators/fences/explodables, weapons/combat/pickups and minimal sound requests.
   Wire player movement/collision/health/weapons/input, AI detection/combat/death, door/
   switch interaction and objective/win/lose/restart transitions.
5. **Expand.** Add remaining task types, all 14 missions, vehicle motion/physics,
   animations/cutscene cameras, effects, full weapon behavior, menus/settings/profile
   pages, full audio mixing/streaming, then save/checkpoint design if wanted.

What can wait behind the boundary:

- Main menu, configuration, profile, settings UI and menu scripts. A debug direct
  mission start is enough for the first gameplay milestone.
- Full intro/outro movies, cutscene camera blending, animation timelines and subtitles.
  Keep a script-visible cutscene controller with `Run`/`Reset`/`isFinished` so mission
  flow still works; replace stubbed playback later.
- Full drivable vehicle dynamics, missile/train/rotor/wheel visual fidelity and
  CarAI tuning; only vehicle script state/transform/objective hooks are needed early.
- Complete weapon catalog, view-model/animation/recoil polish, particle/glass/rain
  effects and full combat visual feedback.
- Exact audio mixing, CD audio, streaming, 3D attenuation and music state; implement
  event-to-sound requests and basic playback first.
- All non-level1 missions, computer map UI, full menu/computer-screen presentation,
  QVM source `.qsc` compilation (retail `.qvm` files already exist), and editor features.
- Save/load/checkpoint snapshots until the task-state ownership model is stable.

## Failure implications

- **Fail closed at every boundary.** Unknown opcode, malformed operand/table, invalid
  call target, stack/depth/instruction overflow, duplicate task id, unknown task type
  needed by a mission, missing callback for a required script symbol, schema/field
  mismatch and expression compile/evaluation errors must produce structured diagnostics
  naming script/task/field/PC and abort mission start or the tick rather than silently
  using zero/unit. The bootstrap host already does this for its subset; extend the same
  error contract.
- **Do not ignore unsupported task types silently.** The original `Task_New` resolves a
  type by name and treats an unknown type as fatal; the static viewer preserves unknown
  types because it does not run them. A gameplay runtime can keep unknown records raw at
  load, but once a mission script or expression references them it must fail explicitly
  or declare a stub contract.
- **Keep lazy argument order.** Eager argument evaluation changes callback/task order,
  parent ownership, duplicate-id behavior and any argument expression with side effects.
  Either make host callbacks read compiled argument entries lazily with VM stack/PC save
  and restore, or delete the eager path for live tasks and test the difference.
- **Bound script execution.** Mission AI scripts can recursively re-enter the common AI
  type script through `AIFunction_DefaultHandler`; cap per-execution instructions,
  recursion/event re-entry and total per-tick script work across all tasks. Do not share
  the bootstrap's 5,000,000-instruction single-run budget blindly as the only guard.
- **Handle destroyed tasks and stale references.** Task ids, script variables, event
  subscriptions and compiled expression references must invalidate together. The
  secondary verification ledger records past mission-restart failures caused by stale
  task-list membership and script symbols; IGIX should rebuild/clear symbol tables per
  mission and test restart in isolation.
- **Deterministic ordering.** Task update order, child iteration, event dispatch,
  expression evaluation and random/AI choice must be deterministic for tests and any
  future replay/checkpoint model. Avoid unordered-map iteration in gameplay updates.
- **No partial mission state.** Load all required scripts/config/mission data before
  declaring the mission ready; if a script fails during bootstrap, expose the failed
  stage and do not start a half-populated world.

## Save/load and checkpoint implications

`[recon]` + `[corpus]` No mission-state save/load or checkpoint snapshot system was found
in the recovered runtime, menuing or corpus scripts:

- Persistent state is player profile/configuration (`config.qvm`), including input
  bindings, display/audio settings, active profile and active mission. Configuration is
  written by the config serializer; it does not contain mission world/task state.
- Menu scripts expose start/select mission, restart current mission, resume, quit to main
  menu and quit; there is no save-game command in the recovered script bindings. The
  localized `Load Game` menu string exists in menu resources, but no mission snapshot
  loader or serializer is recovered and its runtime use is pending; treat it as UI text
  until original behavior confirms otherwise.
- "Checkpoint" strings appear only as computer objective/highlight text resources; they
  are briefing/objective labels, not runtime checkpoints.
- Restart and next-mission transitions destroy the game/level task tree, stop sounds,
  flush menu/scene state, reload `objects.qvm`, and rebuild the world. They are full
  reloads, not checkpoint restore.

If IGIX adds mid-mission save/load/checkpoint later, the runtime boundary determines the
cost:

- Save **stable task identity and typed state**, not pointers or native offsets: task
  graph/owner links, task ids, type names, state machines, timers, expression source and
  compiled AST state if needed, script-visible variable values, AI action stacks/pending
  events/route state, physics/player/weapon/ammo/inventory, objectives/messages/cutscene
  state, random states, audio request/voice state and global tick counters.
- Rebuild derived bindings and event subscriptions on load. Expression fields compile
  against task symbols; task references must be re-resolved through the level id table and
  invalidated if a referenced task is absent. Script modules and task types are
  currently loaded at Flow/Game scope; loading must not duplicate script symbols or
  task-type registrations.
- Prefer a canonical gameplay state store with stable integer/entity ids and deterministic
  ordered collections so a save is a typed value snapshot. Do not try to serialize raw
  script host pointers or treat the VM stack as the save format.
- Simplest first checkpoint is "restart mission from mission data" (no mid-mission
  snapshot). Deterministic fixed-tick replay from a serialized initial seed/task state is
  another option, but only if input, AI and random ordering are deterministic and script
  side effects are bounded. True mid-mission save needs the full typed-state inventory
  above.
- If parity with retail is the target, do not invent visible save/load UI before
  confirming the retail behavior; the recovered original only gives restart/next-mission
  flow and profile persistence.

## Pending unknowns and open questions

- The secondary reconstruction is nonmatching; `Task_New` lazy-argument/context and
  task-expression semantics are high-confidence reconstruction but still need
  maintainer/oracle verification on gameplay behavior.
- Exact runtime semantics of unused opcodes (`BT`, `RET`, `JSR`, `BLK`, bitwise/shift/
  divide/subtract, address pushes) are not exercised by the retail corpus and are not
  claimed here beyond explicit fail-closed/spec implementation.
- Unpublished local mission-slice notes report a simplified one-mission playable loop
  using real mission data. Per provenance rules they are not pinned public evidence and
  are not promoted here; if they are published or reproduced, compare their simplified
  AI/combat/state rules against the task/script runtime described above.
- Some native task callback details (especially complex AI actions, vehicle physics,
  weapon variants, menu/computer widgets and effects) remain partial or pending in the
  secondary reconstruction. Implement the state contract first and add fidelity behind
  tests and maintainer playtest.
- OpenIGI is a variation/adaptation and not authoritative. Any discrepancy between
  OpenIGI behavior and the recovered runtime must be resolved against pinned primary
  evidence, corpus measurements and the maintainer oracle.
- Audio absent/mixed state, exact instruction/recursion budgets for 856 AI scripts and
  performance of a 30 Hz task runtime on all 14 missions are unmeasured until a
  prototype exists.
- No mission-state save/load path was found, but negative evidence cannot prove a hidden
  retail feature; confirm before promising save/checkpoint parity.

## Sources

- IGIX repository at current main baseline:
  `docs/adr/0001-mission-bootstrap-boundary.md`, `docs/design/mission-loading.md`,
  `docs/design/world-assembly.md`, `docs/design/viewer-host.md`, `docs/formats/qvm.md`,
  `parity/ledger.toml`, `crates/igix-qvm/`, `crates/igix-mission/`,
  `crates/igix-world/src/task_tree.rs`, and `crates/igix-host/`.
- Primary clean-room reference:
  `harzowl/project_igi-decomp@c5782c93e8ac126290165953975b6fd37f98ca9f`
  (`docs/recovery/analysis-notes.md`; read-only Python QVM/QSC/ILFF readers used for
  corpus aggregate measurements).
- Secondary behavioural reconstruction:
  `harzowl/projectigi-decomp-old@598e23bd0c79e9e9d5a7e02a8d5e22a4bafed4ff`
  module notes: `docs/modules/qvm.md`, `docs/modules/qtask.md`,
  `docs/modules/gameplay.md`, `docs/modules/ai.md`, `docs/modules/audio.md`,
  `docs/modules/physics.md`, `docs/modules/config_input.md`,
  `docs/modules/menus_ui.md`, `docs/modules/system.md`. These are paraphrased,
  nonmatching reconstructions and are treated as behavioural leads unless reproduced.
- Retail corpus: read-only PC data tree measured with the pinned primary reader; only
  aggregate counts, opcode/type inventories and structural properties are reported.
  No game assets, script payloads, local paths or host details are included.
