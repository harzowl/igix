# Research 165: IGI AI types, perception, patrols, reactions and combat

Ticket: #165, "Research IGI AI types, perception, patrols, reactions and combat".

## Answer

IGIX should treat IGI AI as a scripted, task-hosted behaviour system rather than a
standalone combat simulation. Every soldier receives a `HumanAI` child that owns one
mission AI script, selects one of nine shared type scripts through
`AIFunction_DefaultHandler`, and reacts to a 24-category event stream with script
actions run by a per-AI action queue. Perception is a double-cone visual query plus
a broadcast event bus; patrols are ordered command streams over an AI navigation
graph; combat is driven by a 29-type by 3-difficulty tuning table and a small set of
combat action families.

The runtime boundary should therefore provide:

- Typed task records for the AI-related task families, including expression fields,
  alarm state, triggers, cameras, patrol paths and reinforcement generators.
- A deterministic 30 Hz per-AI update with the same event filter, event-priority
  slots, script re-entry, action queue and animation/action-channel bridge as the
  retail runtime.
- Scene visibility and AI graph services at the same boundary: line-of-sight
  queries, twin view cones, graph route planning and per-node occupancy reservations.
- Full loading of the AI configuration script and all shipped mission AI scripts;
  do not hardcode a small subset of patrol or combat logic in Rust.
- Script-visible AI functions and event/action semantics in the QVM host, including
  nested execution of `AIFunction_DefaultHandler` sharing the current event and
  action list.

No separate squad coordinator exists in the shipped AI scripts. Coordination comes
from broadcast events, shared alarm state, script variables, and the
`GuardGenerator` conditional spawner. Do not invent a squad object before
playtesting the retail behaviour.

## Evidence and confidence

Findings use four evidence tiers.

- `[repo]`: current IGIX repository code and documentation. Confirmed by direct
  reading and existing tests.
- `[corpus]`: aggregate measurements and structural facts from the read-only retail
  PC mission data, QVM scripts, configuration scripts and direct executable checks.
  Only counts, schemas, script surfaces and paraphrased behaviour are reported here;
  no payloads, script dumps or executable output are copied.
- `[recon]`: secondary behavioural reconstruction from nonmatching recovery notes.
  Core event flow, registration and task schemas are high confidence; several
  combat internals, iterator details and helper layouts remain medium or provisional
  and are called out below.
- `[pending]`: not established by pinned evidence or not exercised by shipped
  scripts. These require confirmation before claiming retail parity.

Some findings use direct checks against the retail executable to resolve conflicts
in the secondary reconstruction. Those findings remain `[corpus]` and are described
only as behaviour, never as addresses, offsets, raw disassembly or reconstructed
identifiers. No variation or adaptation of the game was used as evidence. The
maintainer remains the parity oracle; AI-written tests and this report are
specification evidence only.

## Current IGIX boundary

`[repo]` The repository is still at the bootstrap/static-assembly stage:

- `crates/igix-qvm` covers only literal pushes, unary negation, unconditional
  branch, call, break, pop and no-op. The AI corpus needs comparisons, conditional
  branches, multiplication, logical operators and assignments as described in
  research #164.
- `crates/igix-mission` records every `Task_New` losslessly and validates present
  task declarations against explicit schemas. It projects `PatrolPath`,
  `PatrolPathCommand` (command code and parameter), `HumanAI` (AI type string and
  graph id) and a limited `SCamera` projection. `AlarmControl`, `SCameraControl`,
  `AreaActivate` and `AIStationaryGunHolder` exist only as generic/static model
  records or raw tasks; `GuardGenerator` and full AI expressions/state are not
  typed.
- `crates/igix-world` builds a static scene from raw/typed task data and infers a
  parent/child task tree from nested trailing task arguments. It does not load AI
  scripts, common AI profiles, AI graphs, or run task behaviour.
- The mission loader does not load `common/ai/*.qvm`, the nine shared AI type
  scripts, mission `ai/*.qvm` programs, `common/ai/settings.qvm`, or AI graph data.

The existing extraction is useful as a loader and regression surface. It is not yet
an AI runtime contract.

## Retail corpus inventory

`[corpus]` Measured over all 14 missions with the current loader and a read-only QVM
script survey:

| Measurement                         |  Value |
| ----------------------------------- | -----: |
| Total tasks across 14 missions      | 22,719 |
| `HumanAI` instances                 |    698 |
| `HumanSoldier` instances            |    692 |
| `PatrolPath` tasks                  |    627 |
| `PatrolPathCommand` tasks           |  3,878 |
| `AlarmControl` tasks                |     15 |
| `AreaActivate` tasks                |    171 |
| `SCamera` tasks                     |     48 |
| `GuardGenerator` tasks              |     82 |
| `AIStationaryGunHolder` tasks       |      9 |
| Mission AI scripts (`ai/*.qvm`)     |    856 |
| Common AI files (`common/ai/*.qvm`) |     12 |

Common AI files comprise nine type scripts (`rpg`, `gunner`, `sniper`, `anya`,
`ekk`, `priboi`, `civilian`, `patrol`, `guard`), the `settings.qvm` configuration
script, and two minimal observer scripts (`observer`, `radioguard`). No shipped AI
type dispatch references the two observer scripts; they appear to be unused legacy
or external-script material and are `[pending]`.

All 29 `AITYPE_*` names appear in at least one mission. Level 1 contains 29 AI
instances: 24 `AITYPE_PATROL_AK`, 4 `AITYPE_GUARD_AK` and 1 `AITYPE_SNIPER`.
Level 14 adds Anya, Ekk, Spetznaz, Security patrols and nine
`AIStationaryGunHolder` objects. Across all missions the most frequent types are
`AITYPE_PATROL_AK` (286), `AITYPE_SPETNAZ_PATROL_AK` (94), `AITYPE_GUARD_AK` (74),
`AITYPE_SPETNAZ_GUARD_AK` (71) and `AITYPE_MAFIA_PATROL_AK` (25).

`GuardGenerator` appears in levels 4, 5, 6, 7, 8, 9, 10 and 14, with the largest
count in level 14 (38). `AIStationaryGunHolder` appears only in level 14. The
`settings.qvm` script declares one `HumanAIConfig` container and 87
`HumanAIConfigItem` task rows: 29 AI types multiplied by three difficulty columns
(`GD_1`, `GD_2`, `GD_3`).

## AI task model and script surface

### Task attachment and script selection

`[corpus]` A `HumanSoldier` task carries position, gamma, model, team, bone
hierarchy and stand animation fields. The `HumanAI` task is normally a child of the
soldier and carries two declared mission fields:

- `AI Type` (`String32`), for example `AITYPE_PATROL_AK`.
- `Graph ID` (`Int32`), selecting an `AIGraph` task used for navigation.

Weapons are siblings or children of the soldier in the task tree; the AI reads the
soldier's weapon/action state rather than owning weapons directly. Team identifiers
observed in missions are `0` (good/player side) and `1` (bad/enemy side); script
symbols expose `eTeam` and `isDead`.

`[corpus]` On task initialization the `HumanAI`:

1. Resolves the `AI Type` expression to a numeric type index 0..28. The confirmed
   retail index order starts at `AITYPE_RPG` = 0, `AITYPE_GUNNER` = 1,
   `AITYPE_SNIPER` = 2, `AITYPE_ANYA` = 3, `AITYPE_EKK` = 4,
   `AITYPE_PRIBOI` = 5, `AITYPE_CIVILIAN` = 6, `AITYPE_PATROL_UZI` = 7,
   `AITYPE_PATROL_AK` = 8, and ends at `AITYPE_SPETNAZ_GUARD_SPAS` = 28. The
   default state before script assignment is `AITYPE_PATROL_AK`.
2. Loads the mission AI script `MISSION:AI/<HumanAI level-task-id>.qsc`. Script
   filenames therefore match the `HumanAI` task id, not a mission number.
3. Binds the configured AI graph to the task and finds the closest graph node to
   the soldier. Initialization records the current node and requests a route when
   the closest node differs from the current value.
4. Applies the active `HumanAIConfigItem` row selected by AI type index and player
   profile difficulty.
5. Subscribes the task script to a per-tick script/behaviour host. The first AI
   update installs the animation/action channel binding, runs initial weapon
   selection, marks the AI as initialized, enqueues a transient `CREATE` event and
   executes the script once with event type 0.

`[corpus]` The 29 AI type names fall into these families:

- Special: `AITYPE_RPG`, `AITYPE_GUNNER`, `AITYPE_SNIPER`, `AITYPE_ANYA`,
  `AITYPE_EKK`, `AITYPE_PRIBOI`, `AITYPE_CIVILIAN`.
- Generic patrol: `AITYPE_PATROL_UZI`, `AITYPE_PATROL_AK`,
  `AITYPE_PATROL_SPAS`, `AITYPE_PATROL_PISTOL`.
- Generic guard: `AITYPE_GUARD_UZI`, `AITYPE_GUARD_AK`, `AITYPE_GUARD_SPAS`,
  `AITYPE_GUARD_PISTOL`.
- Security: `AITYPE_SECURITY_PATROL_UZI`, `AITYPE_SECURITY_PATROL_SPAS`.
- Mafia patrol/guard: `AITYPE_MAFIA_PATROL_{UZI,AK,SPAS}` and
  `AITYPE_MAFIA_GUARD_{UZI,AK,SPAS}`.
- Spetznaz patrol/guard: `AITYPE_SPETNAZ_PATROL_{UZI,AK,SPAS}` and
  `AITYPE_SPETNAZ_GUARD_{UZI,AK,SPAS}`.

`AIFunction_DefaultHandler` selects one of nine shared type scripts from the type
index: indices 0..6 select `rpg`, `gunner`, `sniper`, `anya`, `ekk`, `priboi` and
`civilian`; all patrol variants, including security/mafia/spetznaz patrols, select
`patrol`; all guard variants select `guard`. This mapping is confirmed by the
script/type structure and retail dispatch. The secondary reconstruction's separate
29-name table appears reversed relative to the retail data; implement the confirmed
index order above.

### Script execution model and events

`[corpus]` Mission AI scripts are small QVM programs with control flow. They are
not persistent coroutines: each execution starts from program counter zero and
uses the current event as its input. Persistent state lives in task fields and
script-visible task symbols, plus a small per-AI integer/real script-variable table.
Common scripts queue actions through the same script action list when entered
through `AIFunction_DefaultHandler`.

`[corpus]` The 24 event constants are:

|  ID | Name                        | Meaning in practice                                                                           |
| --: | --------------------------- | --------------------------------------------------------------------------------------------- |
|   0 | `AIEVENT_CREATE`            | Initialization; common script subscribes priorities and configures view cones                 |
|   1 | `AIEVENT_DELETE`            | Reserved delete category; no retail AI script branch observed                                 |
|   2 | `AIEVENT_DEAD`              | Owner died                                                                                    |
|   3 | `AIEVENT_ANIMATION`         | Idle animation tick, only when animation entries/interval are configured                      |
|   4 | `AIEVENT_IDLE`              | Emitted when the AI has no pending action; mission scripts usually choose or refresh a patrol |
|   5 | `AIEVENT_ALERT`             | Alert notification handled by common scripts via response and combat                          |
|   6 | `AIEVENT_ALERT_RESPONSE`    | Response event sent by `AIFunction_SendResponse`; no shipped AI script branches on it         |
|   7 | `AIEVENT_COMBAT`            | Enter combat; also sent by `AIAction_SetCombat`                                               |
|   8 | `AIEVENT_ALARMON`           | Linked `AlarmControl` is active                                                               |
|   9 | `AIEVENT_ALARMOFF`          | Linked `AlarmControl` transitioned from active to inactive                                    |
|  10 | `AIEVENT_WALK`              | Footstep/noise cue                                                                            |
|  11 | `AIEVENT_GROUNDIMPACT`      | Ground impact cue                                                                             |
|  12 | `AIEVENT_DOOR`              | Door interaction/noise                                                                        |
|  13 | `AIEVENT_FENCE`             | Fence interaction/noise                                                                       |
|  14 | `AIEVENT_LADDER`            | Ladder interaction/noise                                                                      |
|  15 | `AIEVENT_TAKINGDAMAGE`      | Owner took damage                                                                             |
|  16 | `AIEVENT_GUNSHOT`           | Weapon discharge                                                                              |
|  17 | `AIEVENT_GRENADETHROWN`     | Grenade thrown                                                                                |
|  18 | `AIEVENT_GRENADELAND`       | Grenade bounced/landed near AI                                                                |
|  19 | `AIEVENT_FLASHBANG`         | Flashbang effect nearby                                                                       |
|  20 | `AIEVENT_GUNSHOTMISS`       | Bullet passed near the AI/human                                                               |
|  21 | `AIEVENT_EXPLOSION`         | Explosion cue                                                                                 |
|  22 | `AIEVENT_ENEMYDETECTION`    | AI visually detected a living different-team human                                            |
|  23 | `AIEVENT_FRIENDLYDETECTION` | AI visually detected a dead same-team human/corpse                                            |

Mission AI scripts explicitly compare event types in this distribution across 856
scripts: `IDLE` 843, `CREATE` 831, `ALARMON` 825, `COMBAT` 824,
`GUNSHOTMISS` 14, `GUNSHOT` 8, `FRIENDLYDETECTION` 8, `EXPLOSION` 7,
`ENEMYDETECTION` 6, `TAKINGDAMAGE` 4, `GROUNDIMPACT` 3, `ALARMOFF` 3,
`WALK`/`LADDER`/`GRENADETHROWN`/`DOOR` 1 each. Empty event branches are common:
many scripts list an event comparison with an empty body. Common type scripts
subscribe to most gameplay events through `AIFunction_SetEventPriority` during
`CREATE`; the subscription order also defines processing order.

### Event intake, priority slots and action dispatch

`[corpus]` + `[recon]` The per-AI event and action loop works as follows:

1. Gameplay systems broadcast an event record to all human tasks. The human base
   task forwards it to child tasks, including `HumanAI`. The event record carries
   event type, source/target team or owner key, filter flags, maximum distance,
   position transform pointer and source/target task handles.
2. The AI filters the record before queueing. It rejects events when the AI is
   dead/inactive, has no script, or when the event references the AI owner itself.
   Filter flags are bit masks:
    - `0x01`: test position against the AI's view cone;
    - `0x02`: test distance against the event's maximum distance;
    - `0x04`: require target task derives from the Human base type;
    - `0x0c`: require target alive;
    - `0x14`: require target dead;
    - `0x24`: require same team;
    - `0x44`: require different team (and reject invalid/self targets).
      A zero flag value bypasses all filters. The combined `0x46` mask used by
      gunshot, walk, door/fence/ladder and gunshot-miss events performs distance,
      human-type and different-team checks.
3. Accepted records take a pending entry from a 32-entry per-AI pool and append it
   to one of 24 per-event spot lists. The entry stores the event category, owner
   key, copied transform block and task handles for source/target references.
4. The AI script initially accepts only `CREATE`. When `SetEventPriority(event)`
   runs, that event category is added to an ordered subscription list (maximum 24,
   no duplicates). Events for unsubscribed categories are dropped.
5. Each tick can execute at most one script action slot. Slot candidates are walked
   in subscription order; a slot is runnable when it has queued entries and its
   priority index is within the active action's priority limit. Executing the slot
   sets the active spot list, runs the script from the start, and collects all
   `AIAction_*` calls made by that execution. Entries left in the slot are recycled
   after the slot is processed.
6. Actions produced by one script run are placed on the pending list. A single
   action is moved to the active action stack immediately; a chain of multiple
   actions is linked with delays. Each action has a short delay of roughly
   `(random + 1) * 0.2` seconds converted to ticks, with a 0.5-tick rounding term.
   The action stack runs the first action with an execute callback each tick;
   otherwise it decrements one delay per tick.
7. The active action tick updates logical action channels on the owning soldier.
   The soldier animation/weapon layer consumes those channels; AI actions never
   directly set animation clip frames.

`AIACTIONFLAG_NONE` is 0 and `AIACTIONFLAG_PUSHABLE` is 1. Mission scripts pass the
flag as the last argument to most actions; its precise priority/preemption role is
`[recon]` medium confidence and must be matched against playtest behaviour.

### Script command inventory

`[corpus]` Across 856 mission AI scripts the complete observed action surface is:

| Action                                                            | Scripts | Calls | Purpose                                                         |
| ----------------------------------------------------------------- | ------: | ----: | --------------------------------------------------------------- |
| `AIAction_Patrol(pathId, mode, flag)`                             |     623 |   724 | Start/continue a patrol path                                    |
| `AIAction_PlayAnimation(animId, flag)`                            |     115 |   118 | Play an animation clip on the action channel                    |
| `AIAction_SetCombat(flag)`                                        |      17 |    17 | Re-broadcast combat event with source/target from current event |
| `AIAction_RunToNode(nodeId, flag)`                                |       5 |     5 | Run to a graph node                                             |
| `AIAction_FireAtTask(taskId, secondsA, secondsB, flag, priority)` |       3 |     3 | Aim/fire at a level task for a scripted duration                |
| `AIAction_RunPanicking(distanceMeters, flag)`                     |       3 |    16 | Run to a reachable graph/cover node away from current event     |
| `AIAction_Activate(taskId, on, flag)`                             |       2 |     2 | Move to a target level task's node and signal activation        |

Common type scripts additionally call `AIAction_Dead`, `AIAction_Combat`,
`AIAction_Idle`, `AIAction_FallFlat`, `AIAction_LookAtEvent`, and
`AIAction_PlayAnimation`. The native action table also exposes
`AIAction_WalkToNode`, `AIAction_FireAtNode`, `AIAction_PlaySound`,
`AIAction_MoveToEvent`, `AIAction_Stunned` and `AIAction_KickGrenade`; these are
not called by shipped mission/common AI scripts and are therefore lower-confidence
for parity.

`[corpus]` Observed AI function calls in mission scripts:

| Function                              | Scripts | Calls | Purpose                                                                    |
| ------------------------------------- | ------: | ----: | -------------------------------------------------------------------------- |
| `AIFunction_GetCurrentEventType()`    |     847 | 3,380 | Read the active event category                                             |
| `AIFunction_DefaultHandler()`         |     850 | 2,500 | Run the type's shared template in the current event/action context         |
| `AIFunction_SetAlarmControlID(id)`    |     120 |   120 | Subscribe to an `AlarmControl` task for alarm events/status                |
| `AIFunction_SetViewLength(m)`         |      97 |    97 | Set normal primary view distance                                           |
| `AIFunction_SetEventPriority(event)`  |      37 |    37 | Subscribe/priority an event category                                       |
| `AIFunction_SetAlarmAccess(access)`   |      26 |    26 | Choose `AIALARMACCESS_BEFORECOMBAT` or `AFTERCOMBAT`                       |
| `AIFunction_SetAlarmTriggerID(id)`    |      25 |    25 | Bind an alarm trigger task id                                              |
| `AIFunction_SetGunnerID(id)`          |      16 |    16 | Bind a stationary gun task id                                              |
| `AIFunction_SetInvulnerability(flag)` |      13 |    13 | Set incoming-damage invulnerability flag                                   |
| `AIFunction_SetViewGamma(deg)`        |      10 |    10 | Set primary yaw limit in degrees                                           |
| `AIFunction_SetInstantDeath(flag)`    |       4 |     4 | Set the special damage/death mode flag; exact flag polarity is provisional |
| `AIFunction_SetDeathAnimation(id)`    |       3 |     3 | Override death animation id                                                |
| `AIFunction_GetGunnerStatus()`        |       2 |     2 | Read stationary gun active state                                           |
| `AIFunction_SetViewAlpha(deg)`        |       2 |     2 | Set primary pitch limit in degrees                                         |

The full native function table adds secondary-cone setters, `RemoveAlarmActions`,
`GetAlarmTriggerID`, `GetAlarmControlID`, `GetAlarmAccess`, `GetAlarmControlStatus`,
`GetGunnerID`, script integer/real slot get/set, `GetRandomValue`,
`GetEventDistance`, `GetAlarmTriggerDistance`, `IsEventBehind`,
`GetAnimationToPlay`, `AddAnimationEntry`, `SetAnimationInterval` and
`SendResponse`. Secondary-cone setters and animation-entry setup are not called by
any shipped AI script (`AddAnimationEntry` and `SetAnimationInterval` appear only as
registered bindings). `GetAnimationToPlay` is called by all nine type templates,
but without configured animation entries it warns and returns -1, which templates
treat as "do nothing". The idle-animation mechanism is therefore present in code
but dormant in the shipped corpus, `[pending]` for any hidden usage.

The common templates use these effective action capabilities:

- `AIAction_Dead`: sets aim/death heading only; the human soldier death state owns
  the actual death animation and corpse lifecycle.
- `AIAction_Idle`: resets heading/idle control.
- `AIAction_PlayAnimation`: waits until animation channel 3 is free and posture
  channel 0 is active, sets the clip id, then completes after the clip.
- `AIAction_LookAtEvent(duration, flag)`: steers toward the current event position
  until turn completes and the duration expires.
- `AIAction_FallFlat(duration, flag)`: refuses on stair graph nodes or when the
  current event target is closer than the profile's liedown minimum distance;
  otherwise sets the prone channel for the duration.
- `AIAction_RunPanicking(distanceMeters, flag)`: if the current event is within the
  threshold, finds a reachable graph node beyond the threshold that passes cover
  occupancy testing, sets the panic channel and runs there.
- `AIAction_PlaySound` and `AIAction_Stunned` are low-confidence extras not
  exercised by shipped scripts.
- `AIAction_MoveToEvent`/`WalkToNode`/`RunToNode`: route on the AI graph with
  animator yaw/pitch limits widened to pi while travelling.
- `AIAction_FireAtTask`/`FireAtNode`: aim and fire using the stationary-gun/weapon
  combat update, with duration/interval arguments converted from seconds to ticks;
  exact argument semantics and completion conditions are `[recon]` medium.
- `AIAction_Activate`: resolves a level task id, requires a level-derived target,
  finds the nearest graph node and a bounded reachable node, pins the target tasks
  while moving, then sets action channel 4 to the target task id on arrival. The
  downstream interaction consumer is partially reconstructed, `[pending]`.

## Shared type behaviour templates and default view cones

`[corpus]` `InitializeHumanAiState` defaults are a primary cone with 45 degree
pitch half-angle, 50 degree yaw half-angle and 30 m range; a secondary cone with
45 degree pitch, 80 degree yaw and 10 m range; and a separate alarm length per
cone (also 30 m and 10 m initially). Cones are expressed as half-angles. The
scripts use `SetViewAlpha` for the pitch limit, `SetViewGamma` for the yaw limit
and `SetViewLength`/`SetAlarmViewLength` for the normal/alarm primary distances.
`SetViewLength` also raises the alarm distance if it is smaller than the new normal
distance. The AI uses the alarm lengths when its elevated/alarm-or-target state is
active; exact alternate-cone activation conditions are `[recon]` medium.

Common `CREATE` setup by template:

| Template                  | Normal / alarm view | Alpha / gamma | Extra notes                                                           |
| ------------------------- | ------------------- | ------------- | --------------------------------------------------------------------- |
| `patrol`                  | 40 m / 50 m         | 50 / 45       | Standard patrol template, 20 prioritized events                       |
| `anya`                    | 40 m / 50 m         | 50 / 45       | Same behaviour family as patrol                                       |
| `guard`                   | 40 m / 50 m         | 50 / 45       | Guard template with 10 m alarm-trigger check                          |
| `priboi`                  | 40 m / 50 m         | 50 / 45       | Same behaviour family as guard                                        |
| `sniper`                  | 100 m / 110 m       | 30 / 15       | Long narrow cone, flinch on gunshot miss, no alarm-trigger activation |
| `gunner`                  | 40 m / 50 m         | 50 / 45       | Activates a stationary gun instead of entering free combat            |
| `rpg`                     | 80 m / 80 m         | 90 / 90       | Wide cone, activates alarm triggers, no grenade/flashbang reaction    |
| `ekk`                     | 40 m / 50 m         | 50 / 45       | Panic/fall reactions, minimal animation flinch                        |
| `civilian`                | 40 m / 50 m         | 50 / 45       | Panics on gunfire, explosions, damage and enemy detection             |
| `observer` / `radioguard` | 30 m normal         | 50 / 45       | No actions; no shipped type mapping references them                   |

All nine type templates subscribe events in this priority order: `DEAD`,
`ALARMOFF`, `FLASHBANG`, `GRENADETHROWN`, `GRENADELAND`, `COMBAT`, `ALERT`,
`ENEMYDETECTION`, `GUNSHOT`, `TAKINGDAMAGE`, `GUNSHOTMISS`, `WALK`,
`GROUNDIMPACT`, `DOOR`, `FENCE`, `ALARMON`, `EXPLOSION`, `ANIMATION`, `IDLE`,
`CREATE`. `civilian` subscribes only `DEAD`, `FLASHBANG`, `TAKINGDAMAGE`,
`EXPLOSION`, `ENEMYDETECTION`, `GUNSHOT`, `GUNSHOTMISS`, `ANIMATION`, `IDLE` and
`CREATE`. Common scripts contain a `LADDER` comparison and reaction branch but do
not subscribe `LADDER`, and no shipped mission script calls
`SetEventPriority(AIEVENT_LADDER)`; treat ladder event delivery as `[pending]`.
Common scripts end with an `Idle(1)` action on `IDLE` and report `DEAD` with
`Dead(0)`.

Representative template behaviours:

- **Patrol / Anya**: on `FLASHBANG` play clip 39; on grenade thrown/land randomly
  panic when the random roll exceeds 0.5 / 0.25; on `COMBAT` conditionally activate
  the alarm trigger based on alarm access, then run the combat action; on `ALERT`
  send response and `SetCombat`; on enemy detection, gunshot, taking damage, walk
  or ground impact enter combat; on gunshot miss use random thresholds for fall-flat
  and combat/flinch; on door/fence (and the unsubscribed ladder branch) activate the
  alarm trigger and play clip 36; on explosion within 15 m fall flat, and activate
  alarm trigger if configured; on `ANIMATION` play the weighted animation if valid.
- **Guard / Priboi / Sniper**: flashbang plays clip 39; grenade panic is random
  (sniper too); gunshot miss checks a random roll and can fall flat, enter combat
  and/or play flinch clip 36; door/fence (and the unsubscribed ladder branch) play clip 37 when the
  event is behind the AI and always `LookAtEvent`; explosion looks at the event and plays
  clip 36; guard/priboi additionally trigger their alarm only when the trigger task
  is within 10 m, while sniper never activates alarm triggers. Guard/priboi/sniper
  use the stand-combat action family.
- **Gunner**: on combat/alarm activation, if a gunner id is set and the stationary
  gun is not active, runs `Activate(gunnerId, TRUE, PUSHABLE)`; otherwise follows
  combat/alert logic. It does not panic on grenades or fall flat on explosions; it
  handles door/fence (and unsubscribed ladder branch) behind-noise clips and
  explosion flinch.
- **RPG**: no flashbang branch action and no grenade panic; gunshot miss enters
  combat only for low rolls; door/fence/ladder and explosion trigger the alarm
  trigger task; uses the RPG stand/kneel combat action.
- **Ekk**: grenade panic with the common random threshold; gunshot miss and noise
  events enter combat without the flinch animation branch; explosion within 15 m
  falls flat and activates the alarm trigger; uses the patrol-style guard behaviour
  handler.
- **Civilian**: no combat; any gunfire, enemy detection, explosion, damage or
  flashbang produces panic or the flashbang clip; `GUNSHOTMISS` also panics.

## Perception, hearing and event generation

### Visual perception

`[corpus]` On every update the AI copies its owner's position, orientation/facing
basis and weapon view transform into an observer record. When alive and not locked,
it builds a view query from the primary/secondary cone limits and sweeps candidate
tasks from a global list of up to 192 AI-detection tasks.

The candidate sweep runs on a rotating phase (only when the frame clock matches the
AI's phase modulo 4). Each candidate provides:

- A session/team value and alive/active flags.
- A target point: standing humans add 2826.24 world units in height, crouched
  humans add 1433.6 units (the retail unit scale is 4096 units per metre, so
  roughly 0.69 m and 0.35 m above the human's base point).
- A visibility mask that separates same-team/other-team and alive/dead cases.

A candidate must be in front of the observer, within the selected cone's range and
angular limits, and pass a scene visibility/line-of-sight query (with an opacity
margin fallback). The runtime keeps two candidate lists: different-team candidates
and same-team candidates. After line-of-sight collection:

- A living different-team detected human raises `AIEVENT_ENEMYDETECTION` (22) for
  the AI, carrying the target task and transform.
- A dead same-team detected human raises `AIEVENT_FRIENDLYDETECTION` (23).

This explains mission scripts such as level 4/6/14 that panic or update variables on
friendly detection: it means the AI visually found a same-team corpse, not a living
ally. Living same-team humans and dead different-team bodies do not generate those
two detection events.

`[recon]` Active target monitoring additionally keeps detection nodes/target records
separate from the two event lists. An AI with a current combat target finds its
tracking node by target id; if the node disappears, the target record is released.
This is the bridge between detection and combat target selection; exact record reuse
and slot limits are medium confidence.

### Event bus and non-visual cues

`[corpus]` The human-task event bus broadcasts an event record with a shared shape
to every human task; the AI filters it using the bit masks above. Confirmed event
producers and filters:

| Event                                            | Producer and filter behaviour                                                                                                                                                                                                                                |
| ------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `GUNSHOT` (16)                                   | Weapon fire effect carrying the shooter team as the owner key, flags `0x46`, and max distance from the weapon's detection-event range parameter. Script constants define 122,880 units (30 m) for normal gunfire and 4,096 units (1 m) for silenced gunfire. |
| `GUNSHOTMISS` (20)                               | Bullet passing near a non-local human; flags `0x46`, flags distance 81,920 units (2 m), hit position, shooter/source and near-human target.                                                                                                                  |
| `WALK` (10)                                      | Footstep/hearing cue with team, flags `0x46`, distance derived from the sound/task and source/target transform.                                                                                                                                              |
| `DOOR` (12)                                      | Player state broadcast with team, flags `0x46` and 204,800 units (5 m).                                                                                                                                                                                      |
| `LADDER` (14)                                    | Player ladder state broadcast with team, flags `0x46` and 204,800 units (5 m). Shared templates compare it but do not subscribe it; see the priority note above.                                                                                             |
| `FENCE` (13)                                     | Supported by templates and event filters; exact emitter path is `[pending]`.                                                                                                                                                                                 |
| `GROUNDIMPACT` (11)                              | Supported by templates and filters; exact emitter/range is `[pending]`.                                                                                                                                                                                      |
| `TAKINGDAMAGE` (15)                              | Human damage handler sends the event to its own AI with source/vector and no filter (`flags=0`) so it always reaches the AI.                                                                                                                                 |
| `GRENADETHROWN` (17)                             | Grenade creation queue; visibility-only filter (flag `0x01`), source grenade task/position.                                                                                                                                                                  |
| `GRENADELAND` (18)                               | Grenade bounce/landing; distance-only filter (flag `0x02`) with 5 m range (204,800 units).                                                                                                                                                                   |
| `FLASHBANG` (19)                                 | Flashbang effect; flags `0x03` (distance + visibility) with 10 m range (409,600 units), source effect task and position.                                                                                                                                     |
| `EXPLOSION` (21)                                 | Explosion cue consumed by `GetEventDistance` thresholds in templates; exact filter/range emitter is `[pending]`.                                                                                                                                             |
| `ALARMON` (8) / `ALARMOFF` (9)                   | Generated per AI from the linked `AlarmControl` active and previous-active flags; active alarm is sent while active, off is sent on the falling edge.                                                                                                        |
| `ENEMYDETECTION` (22) / `FRIENDLYDETECTION` (23) | Generated by the AI's own visual candidate sweep.                                                                                                                                                                                                            |

`[corpus]` An AI idles in script sense when its active action stack has no pending
action; the update then queues an `IDLE` event, allowing mission scripts to refresh
their patrol action. Mission scripts frequently use the event id as their only
branch, and rely on `AIFunction_DefaultHandler` for the rest of the shared template.

### Script variables and animation events

`[recon]` Each AI exposes script-visible integer and real slots (used with index 0 in
the shipped templates) plus task-symbol bindings for `isDetection` on the HumanAI
task. The shared templates use slot 0 as scratch for random rolls, selected
animation ids and alarm combat checks. `AIFunction_SetCurrentEventType` is not a
function; scripts call `GetCurrentEventType` repeatedly, and `GetRandomValue(max)`
returns a uniform real in `[0, max)`.

The animation subsystem can maintain up to five weighted animation entries and an
interval in seconds. When configured, an interval timer emits `ANIMATION`; the
custom script or common template queries the weighted animation id and plays it.
Since shipped scripts never configure entries, the default behavior is no
`ANIMATION` event and `GetAnimationToPlay` returning `-1`.

## Patrol paths and movement

### Mission structure and task linkage

`[corpus]` `PatrolPath` has no declared fields. `PatrolPathCommand` has two fields:
`Command` (`Int32`) and `Command Parameter` (`Int32`). Commands appear as a linked
command chain attached to a path. A `HumanAI` references a path by its level task
id: mission AI scripts call `AIAction_Patrol(pathId, mode, flag)` and the engine
looks up the path whose task id matches `pathId`. Paths are separate tasks from
soldiers and can be shared or reused by several AI scripts.

`[corpus]` Command codes present over 3,878 commands across all missions:

| Code | Script constant                | Count | Parameter meaning observed in task data                                                 |
| ---: | ------------------------------ | ----: | --------------------------------------------------------------------------------------- |
|    0 | `PATROLPATHCOMMAND_ANIMATION`  |    70 | Animation clip id (examples 10, 41, 49, 240, 243)                                       |
|    1 | `PATROLPATHCOMMAND_DELAY`      |   443 | Wait in logic ticks (examples 30, 60, 90, 300, 450, 1700)                               |
|    2 | `PATROLPATHCOMMAND_WALKTO`     | 1,371 | Destination graph node id                                                               |
|    3 | `PATROLPATHCOMMAND_RUNTO`      |   978 | Destination graph node id                                                               |
|    4 | `PATROLPATHCOMMAND_CROUCH`     |    10 | Crouch toggle; observed values mostly 0/1/-1/5, parameter not used by the tick          |
|    5 | `PATROLPATHCOMMAND_LOOKATNODE` |   399 | Graph node id to face                                                                   |
|    6 | `PATROLPATHCOMMAND_END`        |   206 | End/block marker; shipped task names describe it as "only runs commands after this one" |
|    7 | `PATROLPATHCOMMAND_QUIT`       |   287 | Quit/stop the patrol action                                                             |
|    8 | `PATROLPATHCOMMAND_SETSPEED`   |   114 | Speed in km/h: 0, 3, 5, 10, 15, 20, 25, 30, 40, 50, 80                                  |

The shipped descriptions embedded in `PatrolPathCommand` task names confirm codes
0, 1, 2, 5, 6, 7 and 8 directly; codes 3 and 4 are identified by the registered
command enum and template action behavior. There is a reconstruction gap for code 8:
the secondary reconstruction does not describe a `SETSPEED` branch in the patrol
action tick, even though the corpus contains 114 such commands. Implement speed
handling from retail playtest or direct verification before claiming parity; the
current knowledge is `[recon]`/`[pending]`.

### Patrol action tick and movement

`[recon]` The patrol action creates/reuses an iterator in a per-AI iterator pool,
looks up the path by id and enters the command stream. On each tick it selects the
current command and advances only when the command finishes:

- **Animation**: first sets action channel 3 to the clip id and waits until the
  posture/animation channel becomes active before advancing.
- **Delay**: records the session tick plus the parameter and waits until the tick
  passes.
- **Walk to node / Run to node**: sets standing/walking or aiming/running posture
  channels, widens steering limits to pi, requests route planning to the graph node
  with recomputation, and advances when the route movement completes.
- **Crouch**: sets the iterator's crouch flag, selecting crouched channel behavior.
- **Look at node**: looks up the node position, sets narrow yaw/pitch deltas
  (about 0.026 rad) and steers toward it with a ~0.052 rad arrival tolerance.
- **End**: treats the command as a block marker/section boundary rather than a
  normal action. End markers are used to represent phases of a script; the exact
  wrapping/lookahead interaction is `[recon]` medium confidence.
- **Quit**: finishes the patrol action.
- **Set speed**: present in data but omitted in the reconstruction branch, as noted
  above.

The `mode` argument of `AIAction_Patrol` is passed into path iteration as a command
lookahead/entry limit; 721 of 724 shipped calls pass 0, two pass 1 and one passes 2.
Treat the argument as an engine iterator parameter and preserve it, but do not
assume a gameplay mode enum until playtest confirms it.

`[corpus]` + `[recon]` Movement uses the configured `AIGraph`. The engine finds the
closest node to the actor, plans routes through graph links, and reserves a grid
position per node. Node occupancy records use a 20x20 cell grid, with occupied
people represented by a weighted 5x5 footprint (100 at center, 50 adjacent, 25 at
the edge). Cells at or above 25 are treated as unavailable for cover/navigation
selection. Path segments and node positions carry the target position; the AI
widens steering while moving and restores narrower aim when stationary or looking
at a node.

Mission scripts frequently switch paths by condition:

- Level 1 patrols normally choose `AIAction_Patrol(<path>,0,NONE)` on `IDLE`, and
  some subscribe to `AlarmControl` id 98 and choose a second alarm-path patrol on
  `ALARMON`.
- Level 6 scripts branch on `EditVariable` values to choose different paths; some
  scripts react to friendly detection, enemy detection, explosions, gunshots,
  gunshot misses and taking damage by running `RunPanicking` with thresholds 5, 10
  or 20 m.
- Level 10 script 503 reads dead flags of three named soldiers and script variables
  to choose among several patrol paths, and writes back a variable value while
  running.
- Generated guards read a `GuardGenerator`'s `nSpawns` count in `IDLE` to select
  different patrol paths after the first spawn.

## Alarms, detectors, triggers and reinforcements

### AlarmControl

`[corpus]` `AlarmControl` task fields are:

- Position, orientation, model, destroyed model.
- Damage scale, explosion radius/falloff/damage scale/delay/fragments/fireballs,
  explosion expression and explosion sound (shared alarmable/explodable base).
- `On Expression`, `Hack Time (s)`, `Trigger Expression`, `Alarm Expression`.

`[corpus]` The runtime evaluates the expression fields each tick while the task is
enabled and not destroyed:

- `Trigger Expression` produces the script-visible `AlarmControl_<id>.isTrigger`
  flag and records the last trigger tick as `nTriggerLastTick`.
- `Alarm Expression` produces `AlarmControl_<id>.isAlarm`, with a previous-alarm
  flag retained for one tick to detect falling edges.
- A disabled/destroyed alarm clears both flags.

`[corpus]` AI common scripts interact with alarm tasks through script helpers:

- `SetAlarmControlID(id)` subscribes the AI to alarm state. Each tick the AI reads
  the alarm's current active flag and previous-active flag; active sends `ALARMON`,
  and a previous-active falling edge sends `ALARMOFF`.
- `SetAlarmTriggerID(id)` names a level task (often an `AlarmSwitch`) used by
  `AIAction_Activate(id, ...)` and by alarm-trigger distance checks.
- `SetAlarmAccess(AIALARMACCESS_BEFORECOMBAT)` or `AFTERCOMBAT` determines whether
  common scripts activate the alarm trigger before or after entering combat.
  `GetAlarmControlStatus()` reads the current active flag.
- `RemoveAlarmActions()` cancels queued actions associated with alarm state; the
  reconstructed filtering condition is medium confidence.

Level 1's alarm control (id 98) uses the expressions: trigger when not already in
alarm and a camera control or alarm switch is pressed; alarm when a script variable
equals 1. Its AI scripts subscribe to id 98 and switch to alarm patrol paths on
`ALARMON`. Mission scripts in other levels also use `SetAlarmTriggerID` to bind
alarm switches/triggers; `AIAction_Activate` makes the AI walk/run to the trigger
task and signal activation with its task id.

### AreaActivate

`[corpus]` `AreaActivate` has position, orientation, dimensions and a criteria
expression. The task tests its oriented box against human/vehicle criteria
predicates; the criteria expression is a bitmask built from registered criteria
constants. The runtime stores the number of matching objects in `nActive` rather
than a boolean. `CRITERIA_HUMAN` counts any human inside the box; `CRITERIA_HUMAN0`
through `CRITERIA_HUMAN7` count humans inside the box whose team/resource mask
matches the selected criterion slot. The count is reevaluated each tick and is
visible to mission expressions; `ConditionalContainer`, `GuardGenerator` and mission
scripts use `AreaActivate_<id>.nActive` in conditions. Vehicle criteria add
additional slots.

### Security cameras

`[corpus]` `SCamera` has holder position/gamma/model, camera alpha/gamma/model,
destroyed model, left/right gamma limits, rotation speed, gamma delay, viewcone
alpha/gamma/length and `On Expression`. Its script symbols include `isDetection`,
`isLastDetection`, `nDetectionTime` and `isExploded`.

A camera owns a lens child with a viewcone that scans/patrols within the configured
gamma limits, tracks detected targets, turns toward them, and interacts with the
same AI detection candidate sweep used by humans. The camera control task aggregates
one or more camera/switches/other detection expressions into `isDetection`; level 1
uses camera control 90/91 and switches 92/94/99 inside the alarm trigger expression.
Camera lens/control behavior is partially reconstructed: viewcone rendering,
detection flags and expression evaluation are confirmed structurally; exact
detection timing and target acquisition details remain `[recon]`.

### GuardGenerator

`[corpus]` `GuardGenerator` has two fields: `Generate guards` (a script expression)
and `Max spawns` (`Int32`). Its task tree is a template: level 4 examples contain a
`HumanSoldier` child with `Gun` and `HumanAI` children. The generator exposes the
script symbols `isOn`, `isSpawned` and `nSpawns`.

`[corpus]` + `[recon]` Each tick the generator evaluates `Generate guards` into
`isOn`. While on and `nSpawns < Max spawns`:

- When no generated child exists, it instantiates a full copy of the template tree
  under the generator, sets `isSpawned`, and increments `nSpawns`.
- If an existing generated soldier becomes inactive/dead, it destroys that child
  and instantiates the next copy, allowing a scripted conditional stream of
  reinforcements.
- Child update events and certain shared gameplay events are forwarded to the
  generator's children; generated soldiers inherit the template task ids and
  scripts through the task clone path.

This is the principal reinforcement/squad-like mechanism in the corpus. It is a
spawner, not a squad AI: spawned guards do not share a target or formation state
except through events, alarms and script variables.

### AIStationaryGunHolder and gunner AI

`[corpus]` `AIStationaryGunHolder` fields are position, orientation, holder model,
viewcone alpha, viewcone gamma, viewcone length, `On expression` and
`Team expression`. It is a static sensor/gun-holder task with an oriented viewcone
and a detection query; its update evaluates the on/team expressions, sweeps
candidates for the selected team, and drives an attached object/gun child. Nine
instances appear in level 14, often conditioned on `ConditionalContainer` or
`AreaActivate` expressions. Exact firing and rotation behavior is `[recon]` medium
confidence.

Separately, `AITYPE_GUNNER` uses `SetGunnerID(id)` to bind a `StationaryGun` task
(sample level 4 gun id 775). On combat/alarm, the shared gunner template runs
`AIAction_Activate(gunnerId, TRUE, PUSHABLE)` if the gun id is set and
`GetGunnerStatus()` is false; the gunner combat action class aims the stationary gun
within its yaw/pitch firing envelope and otherwise falls back to stand combat.

## Combat model, target tracking and guard behaviour

### Profile table and scaling

`[corpus]` `common/ai/settings.qvm` declares a `HumanAIConfig` container and 87
`HumanAIConfigItem` rows. Each row has 34 fields in this order:

1. `AI Type`, `Difficulty`.
2. `Damage scale`, `Recoil threshold`.
3. `Combat initial movement delay (in seconds)`,
   `Combat movement delay (in seconds)`,
   `Combat targeting timeout (in seconds)`,
   `Combat tracking distance (in meters)`,
   `Combat liedown mim distance (in meters)`.
4. `Combat evasive action probability`,
   `Combat evasive stand roll / liedown probability`,
   `Combat evasive kneel roll / liedown probability`,
   `Combat evasive stand roll side probability`,
   `Combat evasive kneel roll side probability`.
5. `Combat firing hit probability at minimum range`,
   `Combat firing hit probability at maximum range`,
   `Combat Firing Max Number Of Rounds per sequence`,
   `Combat firing Aim precision`,
   `Combat firing minimum clip percentage`,
   `Combat firing random clip percentage`,
   `Combat firing minimum delay (in seconds)`,
   `Combat firing random delay (in seconds)`,
   `Combat firing minimum shot delay (in seconds)`,
   `Combat firing random shot delay (in seconds)`.
6. `Combat grenade throw probability`,
   `Combat grenade throw when reload probability`,
   `Combat grenade minimum distance (in meters)`,
   `Combat grenade maximum distance (in meters)`,
   `Combat grenade minimum fly time (in seconds)`,
   `Combat grenade random fly time (in seconds)`,
   `Combat grenade minimum explode time (in seconds)`,
   `Combat grenade random explode time (in seconds)`.
7. `Close Combat hit probability`, `Close Combat damage`.

Rows are selected by `(aiTypeIndex * 3) + playerDifficulty`, where the difficulty
column is `GD_1`, `GD_2` or `GD_3`. `ApplyHumanAIConfig` converts all time fields
from seconds to 30 Hz ticks and all distances from metres to 4096-unit engine units,
copies evasive/firing/aim/clip values into the AI runtime, stores liedown minimum,
tracking distance and aim precision, writes the damage scale to the owner human's
damage threshold field, and writes recoil threshold only for the player task type.
The profile values are mostly per-type constants with difficulty scaling:

| Field group                              | Observed corpus range/values                                         |
| ---------------------------------------- | -------------------------------------------------------------------- |
| Damage scale                             | 0.3 to 10 (Ekk 5/7/10, Priboi 4/3/2, Anya 3.5/1.5/1)                 |
| Recoil threshold                         | 0 to 2.5                                                             |
| Initial/movement delay                   | 0 to 0.8 s / 0 to 1 s                                                |
| Targeting timeout                        | 5 to 40 s                                                            |
| Tracking distance                        | 5 to 70 m                                                            |
| Liedown minimum distance                 | 10 or 15 m                                                           |
| Evasive probabilities                    | 0 to 1                                                               |
| Firing max rounds/sequence               | 9 to 50                                                              |
| Aim precision                            | 0.2 to 0.9                                                           |
| Firing min/random clip                   | 0.1 to 0.8 / 0.1 to 0.5                                              |
| Firing min/random delay                  | 0.5 to 2 s / 0 to 2 s                                                |
| Firing min/random shot delay             | 0.1 to 0.5 s / 0 s                                                   |
| Grenade throw / reload throw probability | 0.33 / 0.1 in all rows                                               |
| Grenade min/max distance                 | 10 / 60 m in all rows                                                |
| Grenade fly/explode timings              | 0.5 to 0.7 s min, 0 to 0.5 random; 0.3 to 1 s min, 0.2 to 0.8 random |
| Close-combat hit/damage                  | 0 to 0.9 / 0 to 1                                                    |

Examples: Patrol AK GD_1 has damage 0.3, tracking 20 m, timeout 10 s, hit
probability 0.6/0.1, 30 rounds, aim precision 0.5; Patrol AK GD_3 has damage 0.8,
timeout 20 s, hit probability 1/0.5, 30 rounds, aim precision 0.8. Sniper GD_1 has
tracking 70 m, timeout 30 s, 10 rounds, aim precision 0.4, hit probability 0.3 at
max range; Sniper GD_3 raises max-range hit probability to 0.8 and aim precision to
0.8. Spetznaz Guard SPAS GD_1 has damage 0.7, close-combat hit 0.9/damage 0.8,
evasive stand/kneel roll probability 0.

### Type-class combat dispatch

`[corpus]` `AIAction_Combat(flag)` captures the current event/list, then selects one
of five combat action classes by AI type. This dispatch table is confirmed from the
retail executable and explains the otherwise confusing behavior names:

| AI types                                                                                            | Combat action family                                     |
| --------------------------------------------------------------------------------------------------- | -------------------------------------------------------- |
| 0 `AITYPE_RPG`                                                                                      | RPG stand/kneel combat action                            |
| 1 `AITYPE_GUNNER`                                                                                   | Stationary-gun combat action                             |
| 2 Sniper; 5 Priboi; 11-14 Guard variants; 20-22 Mafia Guard variants; 26-28 Spetznaz Guard variants | Guard stand combat action                                |
| 7-10 Patrol variants; 15-19 Security/Mafia Patrol variants; 23-25 Spetznaz Patrol variants          | Guard behaviour-state handler (idle/alert/combat states) |
| 3 Anya; 4 Ekk                                                                                       | Patrol-style guard behaviour-state handler               |
| 6 Civilian                                                                                          | No combat action queued                                  |

The action payload carries a flag byte and an event-list pointer. Each combat action
binds its target record from the current event list before ticking. `SetCombat`
instead broadcasts a fresh event type 7 carrying the source/target task handles from
the current event and finishes immediately.

### Target selection and stand combat

`[corpus]` + `[recon]` A combat action reads the AI's current target detection node
and its target task. The target record tracks target task, visibility flag,
detection age/distance and a per-owner attack counter. If no target exists, combat
finishes. The target record is obtained from the shared monitor cache for the
target task and owner; target id changes are tracked and can signal a new target.

Guard stand combat (`UpdateGuardCombatStand` flow) does:

1. Detect/refresh the target; clear and carry an attack/melee counter.
2. Set state/debug label (stand combat).
3. Check current weapon/action state; if the target is not ready/visible or the
   weapon is not ready, turn toward the target or enter the fire/wait completion
   path. The aim turn tolerance is about 0.035 rad.
4. If the target is close/inside the close-combat condition and the attack
   counter permits it, start a close-combat combo if the profile/weapon permits;
   otherwise choose an attack direction (stand/kneel movement/roll/fire) using
   evasive probabilities and current action channels.
5. Compute aim delay as profile base/scale random ticks, aim the weapon (aim pose
   clamps head/weapon yaw/pitch to ±55°, distributing excess to the spine/upper
   body), and invoke the weapon controller attack sequence. The weapon itself
   handles rounds, clip and reload timing; the guard chooses when to start a
   sequence and when to turn/roll/move.

Aim-pose and weapon-aim helpers consume the weapon record's ammo/mode and
`aim precision` scalar from the profile. Animation/action channels select stand,
kneel, roll, fire, grenade-throw and close-combat states, with channel validity
depending on the soldier's animation set.

### Guard behaviour state machine

`[recon]` Patrol-family guards and Anya/Ekk use a behaviour state machine separate
from the simple stand-combat path. It installs one of these tick handlers:

- **Idle**: while in stand posture, checks detection and may choose to enter
  combat or start a stand roll left/right. It waits for standby channel activation.
- **Alert**: while action-locked, checks detection and may enter combat or start a
  kneel roll left/right.
- **Combat**: sets kneel channel 2 and evaluates the attack sequence; can enter
  combat/search or wait for the current action.
- **Patrol**: variant selected for Anya/Ekk and mission patrol overrides; evaluates
  patrol/combat action without forcing stand/kneel attack posture.

The attack evaluator checks that the actor is on its graph node, checks weapon line
of sight, checks target visibility and aim-ready flag, checks minimum attack range
and tracking distance, tests grenade throw windows and random throw/reload
probability, searches for a navigation/cover node when the target is beyond
tracking distance (bounded BFS over graph links, selecting an unoccupied 20x20-grid
cell with line of sight, clamped to node radius), and decides whether to keep
fighting or time out after the profile targeting timeout. The exact action result
codes and some range field defaults are `[recon]` medium confidence.

`[recon]` Guard roll direction chooses left/right using the evasive action and roll
probability fields from the AI profile. The profile's evasive action probability
gates whether to roll/move at all; stand/kneel roll/lie probabilities choose between
roll and prone; side probabilities choose left versus right. The state machine
maintains the chosen direction until the roll action completes. Confirm exact
roll/move/fire selection with playtest.

### RPG, sniper and stationary-gun combat

- **RPG**: `AIAction_Combat` selects a stand/kneel RPG combat state. It can switch
  between stand and kneel based on a random chance (about 40% in the reconstruction)
  and target/action state, tracks target visibility and attack count, steers toward
  the target when not aimed, and when aim is ready enters the fire tick. The
  kneeling state toggles posture and completion behavior; the RPG combat state
  uses the shared guard target detection and attack-count/timeout logic. Exact
  stand-vs-kneel transition timing is `[recon]` medium.
- **Sniper**: uses the guard stand-combat action with the long narrow view cone
  (100 m/110 m; 30°/15°) and profile tracking distance 70 m, 10-round sequences and
  low noise/grenade reaction branch in the shared template. Sniper has no alarm
  trigger activation and no roll/cover state machine class.
- **Gunner / stationary gun**: stationary gun combat resolves the gun by gunner id,
  validates active/owner state, transforms target position into the gun frame,
  checks the gun's yaw/pitch firing envelope, and either activates/occupies the gun
  channel or waits with a timer while rotating/aiming. Inside the envelope it
  fires via the shared weapon/stationary-gun controller; outside it can fall back
  to guard stand combat. The gun's yaw/pitch angles and range come from the
  `StationaryGun` task and weapon configuration. Exact envelope tolerance and
  timer values are `[recon]` medium.

### Damage, invulnerability and death

`[corpus]` Human damage is stored as an accumulated directional damage value on the
Human base task. Incoming damage is multiplied by a per-direction scale, added to
the accumulator, and compared against the damage threshold supplied by the AI
profile's `Damage scale`; crossing the threshold sets the dead/locked state and a
death flag. The human's child AI receives `TAKINGDAMAGE` with the source and hit
vector so the script enters combat or panics. `SetInvulnerability(TRUE)` prevents
damage accumulation. `SetInstantDeath(flag)` writes a separate flag consumed by
damage direction handling; the secondary reconstruction's polarity and naming are
provisional, so verify exact semantics before implementing.

`[recon]` When the owner is marked dead, the AI:

1. Clears pending active actions and queues a `DEAD` event if it is subscribed.
2. Runs the mission script's `DEAD` branch (usually `AIAction_Dead(0)` or common
   template dead handling).
3. Clears movement/occupancy and tracked task handles; retains corpse state for a
   cleanup countdown (initialized to 300 logic ticks, about 10 seconds at 30 Hz)
   before detaching the scene binding, except where a `GuardGenerator` parent or
   recent owner state suppresses immediate removal.
4. Uses the default animation-set death clip or an explicit
   `SetDeathAnimation(id)` override; fixed death variants 24/25/29/30 exist for
   special weapon/state transitions.

The dead corpse remains a visual/physical human task and can be detected by
same-team AI via `FRIENDLYDETECTION`, which mission scripts use for panic and
branching. Dead AI does not generate visual enemy detection.

## Scripted mission reactions observed in the corpus

`[corpus]` Beyond the shared templates, mission AI scripts add scripted state
changes through:

- **Alarm subscriptions**: `SetAlarmControlID` is the most common mission AI call
  (120 scripts). On `ALARMON`, scripts select alternate patrol paths (level 1
  examples 2200 and 2205-2216). They may also adjust view length, view alpha/gamma,
  gunner id, invulnerability or alarm access in `CREATE`.
- **Conditional path selection**: level 6/10/14 scripts branch on `EditVariable`
  values, dead flags of named humans, and `GuardGenerator.nSpawns` to select among
  patrol paths or animations. Level 10 script 503 reads three soldier dead flags
  and several variables, then writes back an edit variable while selecting park/
  patrol paths.
- **Combat scripting**: `SetCombat` calls (17 scripts, all in level 14) are used by
  custom patrol scripts to request combat without waiting for the default template.
  `FireAtTask` (3 calls) and `RunToNode` (5 calls) appear in level 6/10/14 custom
  scripts; `RunPanicking` (16 calls in 3 scripts) appears in level 6 customs with 5,
  10 and 20 m thresholds; `Activate` appears in level 6 with switch ids 200 and 201.
- **Misc reaction scripting**: `FRIENDLYDETECTION` branches appear in level 4/6/14
  scripts; some scripts panic on friendly detection, while others run
  `RunPanicking` with 10 m or set script variables. `GUNSHOTMISS`, `GUNSHOT`,
  `EXPLOSION`, `TAKINGDAMAGE`, `GROUNDIMPACT`, `WALK`, `DOOR` and
  `GRENADETHROWN` have rare custom branches that play reactions, panic or trigger
  alarm switches; `LADDER` appears in one script as an empty comparison.
- **Templates with empty branches**: level 14 script 750 sets view length 0.1 m,
  invulnerability 1, subscribes `IDLE` priority and has empty bodies for most
  event categories; level 4 script 513 similarly lists friendly detection,
  gunshot miss, alarm, combat, etc. with mostly template fallback. Do not assume
  every listed event branch has custom action content.

The level 6/14 mission examples show the intended composition model: shared
templates provide default survival/combat/alarm behavior, while mission scripts
override selected events with path selection, custom scripted combat, scripted
animations, panic reactions or trigger activation.

## Implementation consequences for IGIX

`[repo]` + `[corpus]` The next IGIX work should expand the data boundary before
claiming an AI slice:

1. **Mission extraction**: add typed records for `HumanSoldier` team/weapon-child
   context, full `HumanAI` type/graph/script association, full `AlarmControl`
   expressions and state schema, `AreaActivate` criteria/box, `GuardGenerator`
   template tree and expressions, comprehensive `SCamera`/`SCameraControl` fields,
   `AIStationaryGunHolder`, and weapon detection ranges needed for gunshot event
   radius. Preserve raw expression strings for the task-expression compiler.
2. **Configuration loading**: load `common/ai/settings.qvm` and all common type
   scripts plus mission `ai/*.qvm` modules. The runtime needs a 29x3 profile table
   and units conversion (seconds to 30 Hz ticks, metres to 4096 engine units).
3. **Task/script host integration**: extend the task runtime from research #164 with
   persistent per-AI script modules, script slots, task-id handles, lazy script
   argument reads, and nested common-template execution sharing the event/action
   context. Run one slot/script decision per tick at most and preserve action queue
   delays and priority ordering.
4. **Event system**: implement the 24 event categories, broadcast to human tasks,
   exact filter masks, event data layout (event type, team/owner key, flags, maximum
   distance, transform pointer, source/target task handles), accepted entries and
   per-event spot lists. Add deterministic event ordering and fail-closed handling
   for missing tasks/scripts.
5. **Perception service**: implement twin cones, normal/alarm lengths, phase-4
   candidate sweep against human/special detection tasks, height offsets for
   standing/crouched targets, scene line-of-sight visibility with opacity margin,
   team/team-status filtering, and `ENEMYDETECTION`/`FRIENDLYDETECTION` emission.
6. **Navigation service**: load AI graph nodes/links and implement closest-node
   lookup, route planning, movement queue, node arrival tolerance, occupancy grids
   and cover occupancy reservations. Patrol command execution should be a
   state-machine iterator, not a blocking loop.
7. **Action/channel bridge**: implement the action queue callbacks and the logical
   human action channels consumed by the soldier animation/weapon layer. Until the
   animation/weapon controller exists, model channel writes and completion conditions
   as explicit state so tests can verify patrol/combat transitions without rendering.
8. **Combat/profile service**: implement profile lookup and all combat action
   classes, target monitor records, stand combat, guard behaviour states, RPG
   stand/kneel, stationary-gun combat and close combat, using profile values for
   timings, probabilities, accuracy and damage rather than hardcoded constants.
9. **Device/service integration**: implement `AlarmControl` expression evaluation and
   event transitions, `AreaActivate` criteria/volume counting, camera detection
   flags, `GuardGenerator` template cloning/spawn limits, `SCameraControl`
   aggregation, and script-visible symbols for all of them.
10. **Tests and verification**: add synthetic fixtures for event filters, cone
    boundaries, phase sweep, hit/friendly detection, patrol command transitions,
    path blocking/end markers, profile selection/scaling, alarm state edges and
    generator spawn/recycle. Add failure diagnostics for unsupported AI script
    instructions, missing AI scripts/graphs, unknown task ids and invalid actions.
    Use playtest to resolve the provisional items below.

## Pending unknowns and open questions

- **Type enum order**: the secondary reconstruction contained a reversed type-name
  table. Retail data and script resolution confirm `AITYPE_RPG` = 0 through
  `AITYPE_SPETNAZ_GUARD_SPAS` = 28; verify every script constant when adding
  bindings rather than copying the reconstruction table.
- **Patrol iterator details**: the mode/lookahead argument of `AIAction_Patrol`,
  exact `END` block wrapping, mission path selection edge cases and command 8
  `SETSPEED` semantics are medium/pending. The reconstruction omitted a speed
  branch despite 114 shipped commands; resolve before implementing patrol parity.
- **Combat internals**: guard cover/navigation candidate selection, state-machine
  roll/move/fire probabilities, action result codes, grenade throw windows,
  close-combat combo conditions and RPG stand/kneel transition are medium
  confidence from reconstruction. `ChooseGuardCombatAttackDirection` and several
  behavioural helper names/labels are provisional.
- **Event emitters**: event filter bits and major emitters (gunshot, gunshot miss,
  flashbang, walk, door, ladder, grenade, alarm, visual detection) are confirmed by
  data/executable checks; exact emitters/ranges for `GROUNDIMPACT`, `FENCE`,
  `EXPLOSION`, `ALERT` and `ALERT_RESPONSE` need direct verification. No shipped AI
  script branches on `ALERT_RESPONSE`; `SendResponse` target and effect remain
  pending.
- **Action details**: `SetInstantDeath` polarity/naming, `AIAction_Activate` final
  interaction consumer, `AIAction_FireAtTask` argument/timing interpretation,
  `AIAction_RunPanicking` cover selection, `AIAction_LookAtEvent` duration handling,
  `RemoveAlarmActions` filtering and animation-entry setup are provisional or not
  exercised by shipped scripts. Native actions `PlaySound`, `Stunned`,
  `KickGrenade`, `MoveToEvent`, `WalkToNode`, `FireAtNode` have no shipped callers;
  keep them lower confidence behind tests.
- **Animation entries**: no shipped AI script calls `AddAnimationEntry` or
  `SetAnimationInterval`; `GetAnimationToPlay` therefore has no configured entries
  by default. Confirm whether any editor or unused mission data expects this path,
  or implement it as a dormant compatibility feature.
- **GuardGenerator and stationary gun holder**: generated-child identity/pinning,
  spawn timing and corpse cleanup interaction are medium confidence;
  `AIStationaryGunHolder` firing/rotation and its relationship to standard
  `StationaryGun`/Gunner AI need direct verification.
- **Squad behaviour**: no dedicated squad task or shared target list was found.
  Shared response/alarm behavior and script variables explain apparent squad
  coordination; negative evidence cannot prove there is no hidden behavior, so
  confirm with playtest.
- **Unreferenced scripts**: `observer` and `radioguard` exist in common AI data with
  minimal vision setup but no shipped type mapping references them. Treat them as
  unreferenced until a caller is found.
- **Alternate view cone condition**: the observer selects normal versus alarm cone
  lengths from an AI state flag that appears to combine alarm-active and active
  target tracking. Confirm the exact state trigger against playtest.
- **Reconstruction reliability**: secondary reconstruction is nonmatching and
  contains observed inconsistencies in type-name ordering, event block field
  ordering and some guard/action labels. Every finding in this report is tagged by
  tier; implementation must verify medium/pending items against retail behavior and
  maintainer playtest rather than treating reconstruction defaults as truth.

## Sources

- IGIX repository at the current main baseline: `docs/adr/0001-mission-bootstrap-boundary.md`,
  `docs/design/mission-loading.md`, `docs/design/world-assembly.md`,
  `docs/design/viewer-host.md`, `docs/formats/qvm.md`, `crates/igix-mission/`,
  `crates/igix-world/`, `crates/igix-qvm/`, and research #164.
- Retail PC mission/common data corpus read only: all 14 `location0/level*`
  missions, `common/ai/*.qvm`, mission `ai/*.qvm` scripts, AI graph data, task
  declarations and `common/ai/settings.qvm`. Only aggregate counts, schemas and
  paraphrased structure are reported.
- Direct read-only checks of the retail executable for event payload layout, action
  dispatch class mapping, type defaults, profile application and selected
  perception/combat constants. No executable code, addresses, offsets or raw output
  are retained.
- Secondary behavioural reconstruction notes for task callbacks, action helpers,
  guard combat, alarm/area/camera tasks and guard generators; treated as
  nonmatching semantic reconstruction with medium-confidence items marked above.
- No variation or adaptation of the game was used as evidence. No game assets,
  source excerpts, decompiler identifiers, raw dumps or local environment paths are
  included.
