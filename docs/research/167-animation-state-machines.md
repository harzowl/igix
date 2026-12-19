# Research 167: IGI character animation and scripted object state machines

Ticket: #167, "How does IGI store, select and sequence skinned character animations
and scripted object/mechanism animations?"

## Answer

IGI has two distinct animation systems that share the same 30 Hz task clock, but
not the same data or runtime model.

- **Skinned characters** use six EA IFF animation sets (`common/anims/<NNN>.iff`).
  A set owns one skeleton hierarchy plus a sparse map of numeric clip ids. Each
  clip stores a duration, a cyclic flag, one clip-level root translation track,
  per-bone quaternion rotation tracks and optional timestamped events. Clip
  records do not store names. Characters select clips through per-class and
  per-AI-type slot tables and a small set of action/state machines. State changes
  start or blend a slot clip, preserve locomotion phase where needed, apply root
  displacement to the actor, and fire animation events (sounds, weapon effects,
  AI cues). Weapons, view models and attached equipment are separate child tasks
  or per-bone attachments, not additional clips in the body skeleton.
- **Scripted objects and mechanisms** do not play skeletal clips. They are task
  state machines driven by script-expression fields evaluated every 30 Hz tick.
  Visual motion comes from rigid transforms (door swing/slide, elevator travel,
  rotating objects), model swaps (switches and destruction states), procedural
  child-part motion (drawers, wheels, rotors, doors, gun parts and glass) or
  particle/shard effects. Two generic mechanisms bridge data and runtime:
  `AnimTrigger` maps event ids to handlers such as named animation sounds, and
  `AnimTask` streams keyed numeric property changes to a linked target task
  (all 67 shipped `AnimTask` records target vehicles).
- **Mission logic is expression driven.** Task fields carry compiled expressions
  referencing other tasks' live properties (`Switch_*.isLastPressed`,
  `Elevator_*.vFloor`, `CutScene_*.isRun`, `AnimTask_*.nTick`, and so on).
  Cutscene, timer, conditional-container and AI event state provide sequencing;
  there is no separate per-object animation graph asset.

The runtime boundary for IGIX therefore needs a complete animation-set decoder
(root motion and events included), a reusable bone pose/blend/root-motion
evaluator, actor animation state tables and action channels, a runtime
attachment/part system, and one generic 30 Hz task-expression/state runtime for
object mechanisms. Reconstructing or hardcoding the retail state tables as Rust
code would lose the data-driven behaviour.

## Evidence and confidence

Findings use four evidence tiers, following the research #164/#165/#166
convention.

- `[repo]`: current IGIX repository code and documentation. Confirmed by direct
  reading and existing tests.
- `[corpus]`: aggregate measurements and structural facts from the read-only
  retail PC data corpus: animation `.iff` sets, mission `objects.qvm` task trees,
  `animtrigger.qvm`, `magicobj.qvm` and related scripts. Only counts, schemas,
  field values and paraphrased structure are reported; no asset payloads, raw
  dumps or resource files are copied.
- `[recon]`: secondary behavioural reconstruction from nonmatching recovery
  notes. Core task registration, data layouts, clip playback, blending,
  transitions, root motion, event dispatch and mechanism update flow are high to
  medium confidence; some helper details and timing edges are marked pending.
- `[pending]`: not established by pinned evidence, not exercised by shipped
  data, or conflicting between reconstruction and observed data. These need
  direct verification or maintainer playtest before claiming parity.

Direct checks against retail scripts and animation data resolved several
reconstruction ambiguities. Those findings remain `[corpus]` and are described
only as behaviour, never as addresses, offsets, raw disassembly, decompiler
identifiers or asset contents. No variation or adaptation of the game was used
as evidence. OpenIGI was not used for confirmed claims. The maintainer remains
the parity oracle; AI-written tests and this report are specification evidence
only.

## Current IGIX boundary

`[repo]` The repository has a partial animation reader and a simplified dynamic
scene layer:

- `crates/igix-world/src/model/skin/` parses `FORM BOBJ` animation sets,
  `BOBH` skeleton hierarchy (`BOSH`, `PLST`, `TLST`) and `BOAL` clips. It retains
  clip duration, the cyclic header flag and full per-bone rotation keys, then
  evaluates quaternion SLERP poses and format-1 skinning per placement.
- The parser currently treats raw clip durations and key times as milliseconds
  and divides by 1000, but the retail time base is fixed at 4800 units/s (160
  units per 30 Hz tick), so current playback timing is 4.8 times too slow.
- The parser currently ignores the clip-level root translation chunks
  (`BOTH`/`BOTD`), clip event chunks (`BOEH`/`BOED`) and the auxiliary vectors in
  each rotation key. It treats clips as rotation-only, wraps cyclic clips and
  clamps one-shot clips.
- `crates/igix-mission` projects `HumanSoldier`, `HumanSoldierFemale` and
  `HumanSoldierRPG` with `Bone Heirachy` and `Stand Animation` fields into
  `CharacterRig`. `HumanPlayer` has only spawn/model/team fields in the mission
  schema and is currently used for spawn anchoring, not as an animated actor.
- `crates/igix-world/src/dynamics/` resolves each character to one clip: it uses
  the authored stand clip when present, otherwise a moving cyclic fallback, and
  plays it with a deterministic placement phase offset
  (`raw_task_index * 0.173` modulo 12 seconds). It has no state machine,
  transitions, blending, root motion, animation events, AI action channels,
  weapon overlay or runtime attachments.
- Patrol movement, look-aim, vehicles, rotating objects, turrets and trains are
  closed-form or simplified samplers in `dynamics/`. Vehicle and train sampling
  does not consume `AnimTask` streams, and object task expressions, doors,
  switches, elevators, explosions, generators, terminals, detectors and magic
  attachment updates are not simulated.
- MEF `ATTA` attachment expansion in `crates/igix-world/src/model/` places
  initial-pose child models using `magicobj.qvm` definitions. It does not yet
  update attached parts from host state or animation events.

The existing parser and dynamics are useful regression surfaces for clip counts,
skeleton layout, skinning and initial pose, not a full animation runtime
contract.

## Retail animation-set format

### Set inventory

`[corpus]` Six animation sets ship in the common corpus. All are `FORM BOBJ`
EA IFF files whose chunk headers and lengths are big-endian and whose internal
tables are little-endian.

| Set | Skeleton | Bones | Clips | Cyclic | Duration range (s) | Clip ids | Event clips / entries |
| --: | -------: | ----: | ----: | -----: | ------------------ | -------- | --------------------- |
| 000 |        0 |    33 |   122 |     58 | 0.13–54.10         | 2–246    | 33 / 73               |
| 001 |        1 |    33 |    95 |     32 | 0.17–16.67         | 2–211    | 26 / 68               |
| 002 |        2 |    33 |    18 |      3 | 0.50–9.97          | 2–19     | 8 / 14                |
| 003 |        3 |    33 |    47 |      6 | 0.37–10.00         | 2–49     | 19 / 33               |
| 005 |        5 |    56 |    78 |     20 | 0.33–4.30          | 2–80     | 21 / 52               |
| 006 |        6 |    33 |    16 |      7 | 0.33–99.47         | 2–17     | 3 / 5                 |

`[corpus]` Across all six sets there are 376 clips and 245 event entries in 110
event-bearing clips. Clip ids are sparse and vary by skeleton. Clip durations and
key timestamps use a fixed 4800 units/s time base: 160 units is one 30 Hz tick,
and keys appear at exact tick multiples (for example 0, 160, 320, …) in dense
tracks. The total number of clips and the absence of clip names confirm that clip
ids are table/index identifiers, not portable animation identifiers.

`[inferred]` Sets 0, 1, 2, 3 and 6 are 33-bone human body sets referenced by
character task rig fields and class-specific state tables. Set 5 has 56 bones,
is not selected by any character task rig in the 14 missions, and carries the
full family of weapon reload/fire event ids; it is most likely the
weapon/view-model or dedicated presentation rig, but its exact consumer is
`[pending]`.

### Chunk layout

`[corpus]` + `[recon]` The structure is:

- `FORM BOBJ` root.
    - `BOBH`: skeleton hierarchy.
        - `BOSH`: skeleton id and bone count.
        - `PLST`: little-endian parent index per bone; parents are topologically
          earlier than children and the root is `-1`.
        - `TLST`: rest translation triples per bone in raw `1/4096` m units.
    - `BOAL`: clip list, optionally with `BALH`, containing `BOAN` groups.
        - `BOAH`: clip duration (float in 4800 units/s time base), 32-bit flags
          (bit 31 marks a cyclic clip) and signed 32-bit clip id.
        - `BOTH` / `BOTD`: clip-level root translation track count and key data.
          Every clip in the shipped sets has one such track. Keys are 40-byte
          records carrying position, time and tangent/auxiliary vectors.
        - Per bone, `BORH` (key count) followed by `BORD` (key data). Each rotation
          key is a 52-byte record: quaternion, timestamp and two additional 16-byte
          vectors. Reconstruction treats the extra data as interpolation/tangent or
          optional secondary/stereo quaternion data; IGIX currently reads only the
          primary quaternion and time.
        - Optional `BOEH` / `BOED`: event count/list. Entries are 24 bytes carrying a
          numeric trigger id, a flag/reserved word, a timestamp and a local xyz
          offset.

`[recon]` The runtime samples bone rotations by shortest-arc quaternion SLERP,
including cyclic wrap-around interpolation between the last and first key and an
optional secondary/stereo quaternion blend. Root translation is sampled with
cubic Hermite interpolation using tangent data when enabled, or linearly as a
fallback. Both use the clip duration and cyclic flag; reverse playback traverses
time backwards. Clip time advances by 160 time units per 30 Hz tick.

### Clip events

`[corpus]` Animation clips embed event ids that are separate from the bone
tracks. The aggregate event distribution has three visible classes:

- **Script-defined animation sounds**: 50 `DefineAnimTrigger` entries live in
  `animtrigger/animtrigger.qvm`, using ids 1000–1054 with a few gaps. Every
  entry has task type `TASKTYPE_ANIMSOUND` and a named sound definition
  (weapon reload stages, fence/body fall, roll, cabinet, syringe, impact and
  similar cues). Clip events reference these ids at specific times and local
  offsets.
- **Built-in/special ids**: the most frequent clip event id is 1010 (117
  entries), which drives character footstep cues: when its clip id matches the
  active root track, the actor chooses one of twelve per-actor walk sound
  variants with randomized volume and broadcasts a footstep action event for AI
  hearing. Low event id 8 drives ladder rung progress and ladder footstep sounds.
  Other occurrences of low ids 0–12, 1036–1039 and other undeclared ids represent
  built-in event categories or handlers not mapped in `animtrigger.qvm`;
  exact mapping is `[pending]`.
- **Local offset payload**: events carry a local xyz offset in the clip event
  record. The reconstruction uses it to position the dispatched event in world
  space after the trigger lookup.

`[recon]` Advancing a bone pose collects due events and dispatches each trigger
id with the owning task and world position. A registered trigger entry looks up
its handler and payload (for example a named sound task); undefined ids simply
do nothing through the sound table, while built-in ids such as footsteps and
ladder rungs are handled directly by the actor update.

## Character skeleton, rig and clip selection

### Class-to-rig binding

`[corpus]` Mission task fields bind soldier classes to a skeleton id and an
optional initial stand clip. Aggregate over the 14 missions:

| Task class           | Count | Bone rig distribution            | Authored stand clip                                                                    |
| -------------------- | ----: | -------------------------------- | -------------------------------------------------------------------------------------- |
| `HumanPlayer`        |    14 | no rig fields in schema          | no stand field; player class defaults apply                                            |
| `HumanSoldier`       |   692 | rig 1: 649, rig 0: 28, rig 6: 15 | `-1`: 590; 102 explicit clips (2, 4–8, 16–19, 41–42, 49, 51, 61–62, 72–92, 240–246, …) |
| `HumanSoldierFemale` |     5 | rig 6: 5                         | `6`: 3, `10`: 1, `-1`: 1                                                               |
| `HumanSoldierRPG`    |     1 | rig 2: 1                         | `2`: 1                                                                                 |

`[corpus]` `HumanSoldier` models are numerous (for example 190 use `018_01_1`,
155 use `003_01_1`, and smaller counts cover many other soldier model stems).
Class task-creation defaults are rig 1 / stand `-1` for base soldiers, rig 6 /
`-1` for female, rig 2 / `2` for RPG and rig 3 / `-1` for pistol.
`HumanSoldierPistol` is a registered class with its own rig/state table but has
no placed mission tasks. The player task schema carries only position, gamma,
model and team; the player class runtime supplies its default skeleton and
animation tables.

`[recon]` Initialization builds the bone rig from the task's skeleton id. If the
task's stand animation is `-1`, the runtime uses the class/AI-type animation slot
fallback. If it is a positive clip id, the runtime validates that the clip exists
in that skeleton set and starts it; a missing clip emits a missing-clip
diagnostic and falls back to the slot clip.
Changing the script/task model tears down or reattaches the associated model
and child tasks.

### Clip slot tables

`[recon]` Each actor class owns a table of animation slots. A slot pairs a clip
id with two flags: bit 0 makes playback cyclic and bit 1 selects reverse
playback. Empty slots use clip 0; slots without the cyclic bit play once.

- **Player**: a 49-slot table on skeleton 0 (entries `0..0x30`; some comments
  elsewhere mention 52, but the reconstructed callback table uses 49), plus a
  separate compact 13-slot weapon action table. Body slots cover idle and an
  8-direction movement grid (`0..8`), the alternate/aim stance grid (`9..16`),
  crouch idle (`0x13`) and crouched 8-direction grid (`0x14..0x1b`), air/landing
  (`0x1c`/`0x1d`), interaction/mounted/vehicle states via explicit clip ids
  (pick-lock `0x59`, cabinet `0x54`/`0x55`/`0x53`, terminal `0x5a`, fixed gun
  `0xc6`, vehicle gun `0xbd`, wire/fence states and ladder variants), death and
  root/idle states. Weapon slots cover idle/control, trigger, fire effect,
  switch/raise, ready, fire, grenade, wait/reload/action and dry-fire states.
- **Soldier**: a 38-slot table on the default soldier skeleton (rig 1), selected
  by AI type; alternate slot tables cover RPG, pistol and specialist AI types and
  reference clips in their corresponding skeleton sets. The default table covers
  standing/moving, aiming, weapon event, grenade throw, combat, death overrides,
  interaction and exit states.
- **Female**: 13 state pairs on skeleton 6.
- **RPG**: 15 state pairs on skeleton 2.
- **Pistol**: 38 state pairs on skeleton 3, unused in shipped missions.

`[inferred]` The class tables are static data, not code. Skeleton sets are sparse
(18–122 clips), so the same numeric slot index does not imply the same action
across classes; the selected rig/set and table must always be resolved together.
The exact mapping of every slot to a human-readable animation name is pending
because the `.iff` format stores no names.

### 30 Hz action state machines

`[recon]` Actors advance animation state at 30 Hz. The state machine keeps a
condition bitmask, previous/current state, a trigger sequence index and state
callbacks. Each tick:

1. A pre-update step maps task flags, input/weapon state and AI action channels
   into a current condition bitmask.
2. Ordered trigger entries test required/forbidden bit patterns with timer
   decay. Matching entries advance a sequence; reaching the entry count fires a
   transition callback and resets the sequence. A mismatch decrements the timer
   and resets the partial sequence once it expires.
3. The state callback selects a slot clip and starts it with a transition blend
   (commonly 0.2 s, or immediate 0 s for hard changes).
4. When switching between related locomotion/aim states, the runtime rescales
   the new clip's playback end time/phase ratio so footstep timing does not
   restart from phase zero.
5. Post-update callbacks publish detection/AI events and synchronize child
   animation, weapon and sound state.

`[recon]` The player machine has roughly 49 action states (idle/move/crouch/aim,
fall/land, interaction, ladder/wire, death and exit families) and a parallel
small weapon-action machine. Soldier variants have 13–38 states depending on
class: base/stand, scaled transitions, fire/aim events, grenade throw, combat,
death overrides, interaction and exit. Death states choose preset or random
death clips, directional alternatives or a mission-assigned death animation id,
then derive displacement/falling motion from the chosen clip's root-pose
endpoints.

### AI action channels and scripted animation selection

`[recon]` Each human task exposes ten logical AI action channels (`0..9`). AI
type tables map those channels into named slots of a shared 40-float action
block consumed by the human state machine. Observed channel roles are idle/aim
stance, kneel/alert/roll, prone/combat, general play/roll direction,
interact/stationary-gun operation, panic running, firing, weapon/task parameter,
grenade throw and close combat. Path movement and guard/stationary-gun logic
write those channels each tick; the AI update forwards the block to its owned
human task, which copies it into the animation input vector.

- `AIAction_PlayAnimation(id, flags)` queues an action, waits for the action
  channel to become free, then sets the animation channel to the requested clip
  id (for example a flashbang reaction). The AI action queue uses common action
  classes such as Idle, Combat, Dead, FallFlat, RunPanicking, Activate,
  LookAtEvent and SetCombat.
- `AIEVENT_ANIMATION` looks up weighted animation entries (up to five entries
  with durations/minimum thresholds; random selection when total weight is
  below the threshold) and issues `PlayAnimation`. Shipped scripts call
  `PlayAnimation` widely (124 mission AI scripts plus common templates), while
  no shipped AI script configures weighted entries through `AddAnimationEntry`
  or `SetAnimationInterval`; the weighted path is therefore implemented but
  dormant in shipped data.
- A small number of mission scripts assign a custom death clip through
  `SetDeathAnimation`.

`[pending]` Exact per-channel priority/interrupt rules, flags semantics for
`PlayAnimation`, and the complete action-channel-to-bitmask mapping need
verification against reconstruction and playtest.

### Root motion, blending and playback

`[recon]` Character clips are not purely in-place:

- Each clip's root translation track supplies displacement. The player and
  soldier update paths sample the current root delta, scale it by movement
  parameters unless a motion flag suppresses scaling, rotate it by actor
  orientation, add it to actor velocity/position and then resolve collision.
  Death/falling motion similarly samples root displacement. Jump launch/landing
  states set velocity directly, while ladder, rope/wire and attached-interaction
  states use attachment snapping or custom velocity instead of free root motion.
- Bone rotations are hierarchy-composed from rest translations and local
  quaternion tracks. Clip time advances by 160 time units per 30 Hz tick, wraps
  or clamps according to the cyclic flag, supports reverse direction and applies
  a root-only delta correction at loop wrap (and analogously for reverse) to
  avoid a seam jump.
- Transitions build a two-branch blend node (start pose and destination pose)
  when the blend duration is non-zero; otherwise the destination pose chain
  replaces the current tree directly. A 0.2 s blend converts to six 30 Hz ticks,
  weight fades from the previous branch to the incoming branch, and completed
  blends collapse. Locomotion phase scaling is applied alongside blending.

`[pending]` Exact scene-unit conversion and collision timing on root-motion
application, whether individual clips are authored in-place versus full
root-motion-driven, and exact interpretation of tangent/secondary quaternion
data.

### Weapon, attachment and view-model overlays

`[recon]` Characters are parents of separate presentation/attachment tasks:

- The actor owns a weapon slot containing the active gun child task plus a view
  presentation child (`HumanView`) and bone/model attachments (`HumanAttach`).
  Weapon records supply stand/move/fire/reload animation clip ids and separate
  upper-body animation clip ids; exact use of each id for first-person versus
  third-person/upper-body presentation is `[pending]`.
- Aim offsets (pitch/yaw), weapon raise/lower and recoil modify per-bone or
  weapon-track orientation and rates rather than swapping body clips per frame.
  In the reconstruction, active aiming adds procedural yaw/pitch quaternion
  rotations to two selected skeleton bones with a ±55° clamp; overflow spills to
  the second bone. No independent upper/lower-body clip masking layer was found.
- Weapon model parts (`GunClip`, `GunMovingPart`, `GunFlame`, barrels, etc.) are
  child tasks driven by weapon animation events and host transform updates.
  Each tick the human sends the weapon-view task its world position/transform,
  local offsets, aim/trigger flags and receives a recoil/offset pair that is
  smoothed into the view pose. A model-bone query supplies two gun anchor points
  for barrel/effect placement. Reload/fire animation events dispatch `AnimSound`
  triggers from `animtrigger.qvm`, while weapon action state prepares the
  weapon's own animation track.
- Model attachments come from MEF attachment records and
  `magicobj/magicobj.qvm` definitions (see below). Bone attachments inherit
  their parent's matrix and receive model/bone transform events.
- `HumanView` is the first-person presentation boundary: eye/target point,
  aim/sway, wall pullback and view-model projection are separate from the
  skinned body rig. The player body task still owns its skeleton and animation
  state, while first-person presentation uses the view-model layer.

`[pending]` Exact bone masks/weights for upper-body versus full-body clips, the
full weapon-slot animation binding table, and the precise view-model projection
math are covered by research #166 and remain implementation/playtest items.

## Scripted object and mechanism animation

### Shared task/expression runtime

`[corpus]` + `[recon]` Mission `objects.qvm` files are declarative task graphs:
they declare parameter schemas and instantiate tasks rather than running a
per-object imperative animation program. Task fields of type `VarString` keep
script expressions such as:

- `Switch_506.isLastPressed || Switch_505.isLastPressed || Door_409.isOpen`
- `Elevator_698.vFloor == 0`
- `this.nDoorOpenTicks > 10*GAME_FREQUENCY`
- `CutScene_1204.isRun`
- `ConditionalContainer_360.isRun`
- `LevelTimer_1496.nTick < 9*GAME_FREQUENCY`
- `Generator_99.isOn`
- `AlarmControl_98.isAlarm`

`[corpus]` Across the 14 mission task trees the counts of animation- and
mechanism-bearing tasks are:

| Task family         | Count | Task family             | Count |
| ------------------- | ----: | ----------------------- | ----: |
| `Door`              |   535 | `AnimTask`              |    67 |
| `ExplodeObject`     |   200 | `SCamera`               |    48 |
| `Switch`            |   110 | `SCameraControl`        |     9 |
| `Train`             |    55 | `AlarmLight`            |    16 |
| `Terminal`          |    32 | `AlarmControl`          |    15 |
| `Car`               |    31 | `Elevator`              |    16 |
| `Heli`              |    29 | `Generator`             |     7 |
| `Plane`             |    13 | `Cabinet`               |     5 |
| `RotatingObject`    |     3 | `GenericTBA`            |     4 |
| `PlaceExplosiveTBA` |     2 | `CutScene`              |    45 |
| `LevelTimer`        |    62 | `ConditionalContainer`  |   204 |
| `AreaActivate`      |   171 | `Siren`                 |    34 |
| `StationaryGun`     |    20 | `AIStationaryGunHolder` |     9 |

`[corpus]` No `Glass`, `Drawer`, `Computer`, `Wheel`, `Rotor`, `Gear`, `Hatch`,
`CarDoor`, `HeliDoor`, `HeliWheel`, `RadarDish`, `Afterburner`,
`CockpitShield`, `RocketPod` or `Rudder` task is instantiated directly in mission
`objects.qvm`; these are created as magic attachments from named model sections
or by interaction/UI code.

`[recon]` Every task update runs on the 30 Hz game tick. Task types register live
script symbols when their script begins and compile expression fields on script
write; changing a field recompiles the expression, resets relevant state and
rebuilds attached models/parts. Child task transforms inherit host transforms
through hierarchy events, which is the main synchronization path for elevators
and their doors/indicators, vehicles and their wheels/rotors/doors, and
cabinets and their drawers.

### `AnimTrigger`: event-id definitions and trigger tables

`[corpus]` + `[recon]` `animtrigger/animtrigger.qvm` contains 50
`DefineAnimTrigger` entries with `TASKTYPE_ANIMSOUND` payloads. The runtime keeps
a global table (up to 64 entries) keyed by trigger id, each with an event type
and payload. Firing an id builds an argument block and calls the registered
handler for that event type; `AnimSound` resolves and positions/starts the named
sound definition. The three event slots support event firing, payload
parsing/initialization and auxiliary trigger information.

`[recon]` The per-actor trigger table is also the generic sequencing mechanism
used by character state machines: entries hold a maximum condition count, a
condition chain with required bit patterns and timers, and a sequence index.
This is an event/condition machine, not a scene task type; mission files contain
no `AnimTrigger` tasks. Directly emitted built-in ids not declared in
`animtrigger.qvm` are handled by actor code (footsteps, ladder rungs) or ignored
by the sound table; any remaining special ids are `[pending]`.

### `AnimTask`: keyed property stream for linked targets

`[corpus]` + `[recon]` `AnimTask` is a generic keyframe stream of numeric
property updates:

- Schema fields: `Position`, `Orientation`, `TargetID` (Int32), `Run`
  (VarString expression), `Initial run` (bool) and `AnimData` (custom
  parameter). The task exposes `isRun` and `nTick` script symbols.
- `AnimData` is a stream of `(parameterCode, value)` pairs preceded by a count.
  Each entry updates one slot of a 32-float parameter block. Code 32 is special:
  it writes the adjacent per-entry delay/timer register and is rounded to an
  integer; other codes 0–31 update numeric property slots. The stream advances
  when `Run` is true; delay entries pause progress, and each step dispatches the
  current block to the linked task through its `AnimTask` event slot 0.
- Other shared event slots report field descriptors (name/min/max), block sizes,
  save/restore snapshot state and control/input values. Script write resets the
  stream to step 0 and recompiles `Run`; destruction releases the script value
  and attached target reference.
- A derived scaled-timer variant exists in reconstruction, but no shipped
  mission task instantiates it.

`[corpus]` All 67 mission `AnimTask` records target a vehicle family task:
`Heli` 29, `Car` 14, `Plane` 13 and `Train` 11. Fifty-nine have
`Initial run` false and eight true. `Run` expressions reference cutscene state,
conditional containers, level timers, edit variables, radio/alarm controls or
area activation (`CutScene_*.isRun`, `ConditionalContainer_*.isRun`,
`LevelTimer_*.nTick`, …). Mission door/other expressions also depend on
`AnimTask_*.nTick` (for example at tick thresholds).

`[recon]` The shared target event slot is not vehicle-only: linked human
player/soldier tasks can interpret the dispatched 32-value block as an input/
action vector for scripted/cutscene control, and event slots 2/3/4 exchange a
fixed-size state snapshot with the linked task. No shipped mission `AnimTask`
exercises a human target, so that path is a runtime compatibility requirement
rather than observed mission data.

`[recon]` Vehicle target handlers map stream slots to named descriptors and
apply them each tick:

- Car: `dGamma`, `Thrust`, `PilotAnim`, `Break`, `Lights`.
- Heli: `dAlpha`, `dBeta`, `dGamma`, `Thrust`, `PilotAnim`.
- Plane: cyclic/pitch/yaw rates, thrust and additional cockpit/gear/break/fire
  values (the exact descriptor order is `[pending]`).
- Train: `Thrust`, `PilotAnim` and speed/brake-style values.

This makes `AnimTask` a small cutscene animation/property sequencer layered over
the task graph rather than a clip player. IGIX should implement the generic
stream + target handlers, not hardcoded cutscene tracks.

### Doors

`[corpus]` `Door` schema has 16 fields: start position, stop X/Y, slider,
orientation, model, max angle, open time, pickable, pick-lock time, locked
expression, open expression, close expression and open/close/move sounds.
Across all missions there are 535 doors: 528 have max angle 0 (sliding/linear
motion), 7 have 90 degrees (swinging); 519 use nonzero stop X/Y; 20 use a nonzero
slider; 21 are pickable; 222 declare a locked expression, 202 an open expression
and 215 a close expression; 443 have at least one sound name. Open time ranges
from 0.1 s to about 10.01 s.

`[recon]` The door task is a two-state numeric animation:

- Open/close expressions establish target open/closed state; locked expression
  drives `isLocked`. Current angle and slide offset move at 30 Hz toward the
  target over the configured `Open time`; the model rotates about local Z up to
  `Max angle` and translates from the start position by stop-X/stop-Y and slider
  interpolation. The resulting transform updates collision and is broadcast to
  child attachments (for example elevator-car doors).
- Exposed script symbols are `isLocked`, `isOpen`, `isClosed`, `isLastOpen`,
  `isLastClosed`, `isPicked` and `nDoorOpenTicks`; closing often uses a
  `this.nDoorOpenTicks > N*GAME_FREQUENCY` expression. Pickable doors play a lock
  picking player interaction/animation and toggle `isPicked` when the pick timer
  completes.
- Open/close/move sound tasks start on state change/motion and stop on settle.
  Collision blocking during opening can reverse the door.

`[pending]` Exact expression precedence/latching, slider semantics, collision
block-reversal behavior and sound start/stop tick boundaries.

### Switches

`[corpus]` `Switch` schema has position, orientation, on expression, initial on,
five model fields (on, on-pressed, off, off-pressed, destroyed) and
destructable. Across missions: 110 switches, 16 initial-on, 94 initial-off; only
3 are destructable; 89 have on expression `1`, 15 empty, and 6 use
`Generator_99.isOn`-style expressions.

`[recon]` Each tick the `On` expression sets logical on/off state; a short
pressed pulse and a destroyed state are tracked separately. A state change
selects one of five models, updates collision/transform and plays the
`"switch"` sound. Exposed symbols are `isOn`, `isLastOn`, `isPressed`,
`isLastPressed`, `isDestroyed` and `isLastDestroyed`. Mission scripts commonly
gate doors, elevators, cameras, alarms and rotating objects on
`Switch_*.isLastPressed` or `isOn`.

`[pending]` Exact press trigger source (player/AI contact vs interaction event),
pulse duration/decay ticks and destruction trigger path.

### Elevators

`[corpus]` `Elevator` schema has position, orientation, model, `SplineObj taskid`,
linear flag, force orientation, position, max speed, speed inertia, floor
down/up expressions, can-start expression, wanted-floor expressions 0–9 and
start/stop/move sounds. Sixteen elevators exist across missions; 12 use linear
motion and 4 use spline tracks; max speeds are mostly 5 m/s with a few
1.5/2/7.5 values.

`[recon]` An elevator follows a referenced `SplineObj` track (or linear
interpolation between first/last floor points when `Linear` is set). It stores a
scalar floor position `vFloor`, previous floor `vLastFloor`, target
`nWantedFloor`, flags `isWantedFloor0..9`, `isMoving`, `isStart`, `isStop` and
inactivity state. Wanted-floor expressions choose the target; speed accelerates
toward max speed with inertia and slows proportionally near the target. Every
movement tick updates the transform and broadcasts it to attached doors and the
floor indicator. Mission doors inside elevator cars open on expressions like
`Elevator_N.vFloor == floor`.

`[pending]` Exact spline evaluation/orientation frame, floor waypoint indexing,
inertia ramp and `Can start` behavior; floor-indicator model/sound mappings.

### Rotating objects

`[corpus]` `RotatingObject` has position, orientation, model, rotate sound,
per-axis degrees/second, per-axis acceleration, destructable flag and on
expression. Only three are placed across the missions: one continuous
90 deg/s z-rotation, one radar/generator-like z-rotator with sound and `On=0`,
and one z-rotator gated by `!Switch_260.isPressed`; all have destructable false.

`[recon]` Rotation is procedural Euler integration at 30 Hz: `On` expression and
destruction flags set target angular velocity; per-axis velocity ramps by
acceleration; angles wrap modulo 360 and compose an Euler transform. Rotate
sound pitch/volume follows normalized summed axis speed. This is not a clip
animation and needs no skeleton.

`[pending]` Destructable rotation/stop path and exact acceleration stop/resume
semantics; current values are restored on script write.

### Cabinets and drawers

`[corpus]` Five `Cabinet` tasks exist (all in one mission), with position,
orientation, angle, model and search time. Drawers are magic-object attachment
parts created from model sections.

`[recon]` The cabinet rotates by its authored Z angle and owns a magic-object
container. Interaction plays the player cabinet-search state, uses the search
time timer and exposes `isInUse`, `isLastInUse` and `isSearched`. Its `Drawer`
child slides along a local axis at a fixed per-tick rate to an open extent and
back to zero when closing; reset snaps to zero. The drawer updates its spatial
position/collision each tick.

### Destructibles, generators, terminals, alarms and cameras

`[corpus]` Destructible object families share model-pair and explosion fields:

- `ExplodeObject` (200 tasks): intact model, destroyed model, damage scale,
  explosion radius/falloff/damage scale, explosion delay, fragment/fireball
  counts, explosion expression and sound.
- `Generator` (7): extends the destructible model with on expression, run/sound
  and shutdown sound, optional backup timer and backup duration; exposes `isOn`
  and `nBackupTimer`. Switches and cameras react to generator power state.
- `Terminal` (32): intact/destroyed models, explosion/damage fields, on
  expression and hack time; exposes `isInUse`, `isLastInUse`, `isOn`, `isHacked`
  and `isHackedThisTick`. Interaction plays a terminal hacking player animation
  and timer.
- `AlarmControl` (15): destructible/alarm object with on, hack, trigger and
  alarm expressions; `AlarmLight` (16): on expression, three models and
  on/explode sounds; both are controlled by mission expressions and affect alarm
  state.
- `SCamera` (48) and `SCameraControl` (9): camera holder/camera models, destroyed
  model, sweep ranges/rates and delays, viewcone fields, on expression and
  detection/hack state. Cameras rotate their head model and expose detection
  state to alarm/control tasks.
- `GenericTBA` (4) and `PlaceExplosiveTBA` (2): variants with on/activate fields
  and `Activate Anim` 245 plus activate time; the animation id is consumed by the
  player interaction state, not by the object mesh.

`[recon]` `ExplodeObject` accumulates damage/explosion strength; when its
threshold is reached, its `Explosion expression` becomes true or the delay timer
expires, it triggers once: swaps to the destroyed model, spawns an explosion
burst (fragments/fireballs/smoke/sound), exposes `isExploded` and broadcasts
area damage to nearby destructibles. Generators add on/off sound transitions and
a backup timer that keeps power on for the configured duration when the on
expression drops. Terminals, cameras and alarm controls reuse the same
model-swap/destruction path and expose interaction/timer flags. Once destroyed
or exploded, further damage/expressions are ignored.

`[pending]` Exact damage accumulation/falloff formulas, cross-task explosion
damage propagation, camera sweep/detection cone edge behavior, terminal/alarm
hack timing and model-swap sound points.

### Glass

`[corpus]` `Glass` is a magic-object part defined 64 times in `magicobj.qvm`,
not a directly placed mission task. It has no skeletal or keyframe clip.

`[recon]` Glass accumulates impact/proximity strength until a randomized
threshold (roughly 0.75–1.5) is exceeded. It shatters once: recursively subdivides
triangles around the impact into dynamic shard geometry (up to a fixed shard
cap), spawns shard bodies with velocities/gravity/lifetime, plays one of several
crush sounds and removes the original glass task. Shard count/lifetime and
threshold details are medium confidence.

### Vehicles, trains and magic-object attachments

`[corpus]` `magicobj/magicobj.qvm` contains 374 `DefineMagicObj` records mapping
a model section/part name to a model stem, a task type and optional parameters:
211 generic `MAGICOBJ`, 64 `GLASS`, 12 `LADDER`, 11 `GUNCLIP`, 9
`GUNMOVINGPART`, 6 `ROTOR`, 6 `DEATHZONE`, 6 `RUDDER`, 6 `HITZONE`, 5
`GUNFLAME`, 5 `WHEEL`, 5 `AISTATIONARYGUN`, 5 `RADARDISH`, 4
`EXPLODEMAGICOBJ`, 3 `GEAR`, 3 `HELIWHEEL`, 2 `CARDOOR`, and single-definition
parts including `DRAWER`, `COCKPITSHIELD`, `HATCH`, `AFTERBURNER`, `ROCKETPOD`,
`HELIDOOR`, `CABARREL`, `CACLIP`, `GUNX2`, `ALARMLIGHTREFLECTOR` and
`SCAMERALENSVIEWCONE`.

`[recon]` A magic-object container inspects its model's mesh sections, resolves
each section name in the global table and creates a child task of the configured
type at the section's local transform. Each host tick broadcasts the owner
position/basis to the container and children, which recompute local/world
transforms and bounds. Specialized child tasks implement:

- wheels/heliparts: spin/suspension/linear suspension transforms from vehicle
  speed/state;
- rotor: blade spin and cyclic tilt from throttle/speed;
- car/heli doors, hatches, gear, cockpit shield: smoothed angular/linear parts
  driven by owner open/close/state flags;
- radar dish/rudder/afterburner/rocket pod: rotation, launch/cooldown and owner
  state effects;
- gun clip/flame/moving part/x2, barrel: weapon animation/event-driven local
  motion or flame visibility;
- drawer, ladder, glass, explode-magic-object, death zone, hit zone and camera
  lens viewcone: interaction/animation/visibility helpers as described above.

`[corpus]` Vehicle/aircraft/train tasks (Car 31, Heli 29, Plane 13, Train 55)
combine rigid-body or spline motion with their magic child parts. Trains follow
a `SplineObj` railroad with `MVTX` coupler anchors and per-car displacements;
cars/helis/planes integrate thrust/velocity and expose open-door, fire, detection
and sound expressions. All 67 `AnimTask` streams attach to these families.

`[pending]` Exact update math for every magic child type (especially rotor
physics, wheel suspension, rocket pod/missile flight, door smoothing thresholds
and gun-part event bindings), and whether any non-vehicle `AnimTask` targets are
created dynamically by scripts.

### Synchronization with script, sounds, collision and reset

`[recon]` Mechanism ticks are ordered with expression evaluation before
transform/state update, followed by collision/spatial update, child transform
broadcast, sound updates and script-visible flag publication for the same tick.
Doors, switches and elevators update collision centers/bounds from their model
transform; vehicles/trains update physics and child parts. Open/close/move,
start/stop, generator and rotating sounds are attached to task transforms and
toggled at state transitions. Script-write resets compile expressions and
reinitialize transforms/streams; destruction tears down child parts and stops
sounds. Mid-mission save/load persistence of animation state is not established
and remains `[pending]`.

## Implementation consequences for IGIX

1. **Complete animation-set format model**: extend the `common/anims/<NNN>.iff`
   parser and data contract to include the clip-level root translation track
   (`BOTH`/`BOTD`), optional event lists (`BOEH`/`BOED`), all six shipped sets and
   key tangent/auxiliary data needed for cubic root sampling. Correct the clip
   time base to 4800 units/s instead of treating raw values as milliseconds. Keep
   clip ids numeric and resolve semantic names from class/AI/weapon tables or
   tooling metadata rather than guessing from heuristics. Add a format document
   only after the parser contract is validated.
2. **Reusable bone pose and clip playback layer**: separate clip sampling from
   actor/game logic. Support forward/reverse playback, cyclic wrap/clamp,
   30 Hz (`160`-unit) clip time, quaternion SLERP with shortest arc and wrap
   compensation, Hermite/linear root translation, two-branch pose blending,
   blend completion, phase/end-time rescaling and event emission with local
   offsets converted to world space.
3. **Character class/rig and animation tables**: model skeleton sets, class
   defaults, AI-type slot tables and state pairs for player, soldier variants,
   female, RPG and pistol. Resolve task `Bone Heirachy`/`Stand Animation`
   override with validation and fallback. Implement the action state machine
   and parallel weapon action machine with 30 Hz condition-bitmask trigger
   entries, transition blends and phase preservation rather than a single-loop
   clip player.
4. **Root motion and actor movement integration**: expose root delta from the
   sampler, apply movement scaling/orientation/collision in the actor update and
   derive death/fall motion from root endpoints. Keep presentation sampling
   deterministic and independent of Bevy.
5. **AI action-channel and animation-event bridge**: implement the ten logical
   action channels, action queue completion conditions, `PlayAnimation` clip
   override, `AIEVENT_ANIMATION` weighted selection (including dormant
   `AddAnimationEntry`/`SetAnimationInterval` support) and death-animation
   overrides. Connect animation events to sound dispatch, weapon effects and AI
   event categories.
6. **Trigger and sound definitions**: load `animtrigger/*.qvm`, resolve
   `DefineAnimTrigger` handlers and named sound payloads, preserve the 50 retail
   entries and built-in trigger-id classification, and dispatch clip event ids
   plus world positions through the shared event bus. Handle built-in footstep
   and ladder rung events in actor movement/interaction logic rather than
   hardcoding reload/footstep sounds there.
7. **Runtime attachments, weapon parts and view model**: extend static `ATTA`
   expansion with runtime magic-object child tasks that receive host/bone
   transforms and implement part-specific motion (wheel, rotor, doors, drawer,
   radar, gear, hatch, gun parts, glass, ladder, helper visibility). Keep
   weapon child tasks, `HumanView`, procedural two-bone aim offsets and
   view-model recoil on explicit presentation layers; implement per-tick
   weapon-view event dispatch and reload/fire event routing to weapon model parts
   and audio.
8. **Generic 30 Hz task/expression runtime**: execute mission task expressions
   over compiled script values, expose task live symbols/properties and ordered
   event slots, and drive deterministic updates in raw task order. Use this to
   implement `Door`, `Switch`, `Elevator`, `RotatingObject`, `ExplodeObject` and
   its Generator/Terminal/AlarmControl/AlarmLight/SCamera/SCameraControl/
   GenericTBA/PlaceExplosiveTBA variants, `Cabinet`/drawer and `Glass` with
   transforms, model swaps, sounds, collision/spatial updates and script states.
   Preserve reset/recompile behavior.
9. **Generic `AnimTask` stream and target handlers**: parse `AnimData`
   `(code, value)` streams, implement count/delay semantics, 32-value dispatch,
   target event slots (apply, descriptors, size, save/restore, input sampling) and
   vehicle handlers for Car/Heli/Plane/Train. Add scaled-timer support only as a
   compatibility feature if needed. Let mission expressions read `AnimTask`
   `isRun`/`nTick`; do not bake shipped cutscene tracks into Rust.
10. **Tests and parity evidence**: add synthetic IFF fixtures with root tracks,
    events, cyclic/reverse clips and blends; test slot/table lookup, fallback
    diagnostics, phase-preserving transitions, root motion, event dispatch and
    weapon/attachment routing. Add synthetic task-graph tests for expression
    evaluation, each mechanism's state transitions and sound/model swaps,
    `AnimTask` delay/stream behavior and magic child transforms. Add opt-in
    corpus aggregate tests for the set/clip/event counts, mission task counts and
    door/switch/elevator distributions in this report. Use maintainer playtest
    for all medium/pending behavior and never commit retail assets, captures or
    decompiler data.

## Pending unknowns and open questions

- **Clip names and semantic mapping**: `.iff` clips store numeric ids only. The
  human-readable mapping of every slot/state to a clip and the reason for sparse
  ids/durations (including a 99.47 s set 6 clip) are not confirmed. Skeleton set
  5's role (weapon/view-model/other) is inferred, not proven.
- **Root and rotation key details**: exact scene-unit conversion for root
  translation, the two extra 16-byte rotation-key vectors and optional
  secondary/stereo quaternion blend, Hermite enable condition on `BOTH`/`BOTD`,
  in-place versus root-motion-driven authoring and collision timing during root
  motion. Clip event payload flag word and local-offset interpretation also need
  direct verification.
- **Event ids**: the 50 `animtrigger.qvm` sound definitions, footstep id 1010
  and ladder rung id 8 are identified; remaining undeclared ids in 0–12,
  1036–1039 and other special handlers are not mapped. Confirm event dispatch
  order when multiple events share a timestamp.
- **Player and weapon overlays**: complete player action-state names/transitions,
  the 49-versus-52 state-table discrepancy, weapon action machine details,
  weapon-record animation field semantics, approximate two-bone aim offsets and
  `HumanView` versus body presentation remain medium confidence; see research
  #166 for the weapon/view-model boundary.
- **AI animation selection**: weighted animation entries are dormant in shipped
  scripts; exact `PlayAnimation` flag semantics, action-channel priority and
  death-animation override behavior need playtest.
- **AnimTrigger matching details**: exact timer units, max sequence semantics
  and which actor state sources feed each condition bitmask.
- **AnimTask details**: exact delay/rounding edge semantics, Plane field
  descriptor order, human target input-vector semantics (unexercised by shipped
  missions), and save/load persistence.
- **Mechanism edge cases**: door expression latching/precedence, slider semantics
  and collision reversal; switch press/destruction trigger source and pulse
  length; elevator spline/floor indexing, inertia/latch and indicator mapping;
  rotating-object destructable behavior; camera sweep/detection and alarm
  propagation; terminal/generator hack and backup interactions; explosion damage
  propagation and fragment/fireball details.
- **Magic attachments**: exact behavior/update equations for all 374 definitions,
  especially wheels/rotors/doors/hatches/rocket pods/gun parts and hidden helper
  tasks; interaction between magic-object containers and bone attachments.
- **Glass**: shard subdivision cap/lifetime formula and randomized threshold exact
  bounds.
- **Save/load**: whether mid-mission runtime animation state (clip time, door
  angle, switch model, stream cursor) is persisted or reconstructed on load.
- **Reconstruction reliability**: secondary reconstruction is nonmatching and
  contains approximate labels and helper timing; all medium/pending items above
  should be verified before claiming parity. AI-written tests and this report
  are specification evidence only.

## Sources

- IGIX repository at the current main baseline: `docs/formats/`,
  `docs/design/world-assembly.md`, `docs/design/mission-loading.md`,
  `docs/design/viewer-host.md`, `crates/igix-world/src/model/skin/`,
  `crates/igix-world/src/model/{load,attachments,mesh,placement}.rs`,
  `crates/igix-world/src/dynamics/`, `crates/igix-mission/src/`,
  `crates/igix-qvm/`, and research #164/#165/#166 reports.
- Retail PC data corpus read only: all six `common/anims/*.iff` animation sets,
  all 14 `location0/level*` mission task trees and expression strings,
  `animtrigger/animtrigger.qvm`, `magicobj/magicobj.qvm`,
  `physicsobj/physicsobj.qvm`, `sounds/` definitions and AI scripts referenced
  for animation actions. Only aggregate counts, schemas, field values and
  paraphrased behaviour are reported.
- Direct read-only checks of retail QVM scripts for task schemas, slot/clip
  references, event ids, expression usage and magic-object definitions. No
  executable code, addresses, offsets, raw output or asset files are retained.
- Secondary behavioural reconstruction notes for skeleton/bone playback,
  blending, root motion, animation events/trigger tables, `AnimTask` streams,
  human state callbacks, AI animation actions, door/switch/elevator/cabinet/
  terminal/generator/glass/explosion/vehicle/train/magic-object task callbacks
  and script synchronization; treated as nonmatching semantic reconstruction
  with medium and pending items marked above.
- No variation or adaptation of the game was used as evidence. No game assets,
  source excerpts, decompiler identifiers, raw dumps or local environment paths
  are included. The maintainer remains the parity oracle.
