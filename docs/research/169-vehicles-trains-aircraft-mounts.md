# 169: Vehicles, trains, aircraft and mounted guns

## Scope and evidence

This report covers how Project IGI moves and operates cars, trucks, tanks, APCs, helicopters, planes, trains, mounted guns, AI turrets and rocket pods, and how the player interacts with them.

Evidence comes from the retail 2000 PC data and recovered engine behavior:

- `missions/location0/level1` through `level14` object scripts: task types, placement values, child AnimTasks, CarAI routes, stationary guns and sentry holders.
- `physicsobj/cars`, `physicsobj/helis`, `physicsobj/planes`, `physicsobj/trains` and `physicsobj/missiles`: per-model physics definitions and part definitions.
- `magicobj/magicobj.qvm`: model-part bindings to Wheel, Rotor, RocketPod, AIStationaryGun, Rudder, Gear, Hatch, CockpitShield, CarDoor, HeliDoor and related part tasks.
- `weapons/*/weapon.qvm`: mounted weapon definitions, including M2HB, sentry, APC, T80 and helicopter guns.
- Recovered runtime behavior and reference analysis notes. No reconstructed source, decompiler identifiers, addresses, raw dumps or game assets are copied here.

Confidence labels:

- **Confirmed**: observed in retail scripts/config definitions and matched by recovered runtime behavior.
- **Inferred**: consistent reading where a detail is not yet verified in retail play.
- **Pending**: needs playtesting, more data decoding or a still-unrecovered runtime path.

## Summary

- **The player cannot drive any vehicle.** The input action list has no throttle, steering, braking, flying or vehicle-enter actions. Player action states can mount a standalone `StationaryGun`; a second vehicle-gun-mount state exists, but no retail mission object returns its entry mode and no mission vehicle has the child `StationaryGun` it looks for. **Confirmed** in data and input tables; the unused mount path is **pending**.
- **Vehicles move through three different mechanisms:**
    1. `Car` tasks use rigid-body physics with wheel contact probes, suspension springs, drive/friction forces and terrain/model collision.
    2. `Heli` and `Plane` tasks use rigid-body physics with per-model definitions, AnimTask control channels, aero/rotor/thrust forces and part collision probes.
    3. `Train` tasks ignore rigid-body dynamics and follow a referenced spline path kinematically, placing root and child carriages along the path.
- **Cars are driven either by cutscene AnimTasks or by `CarAI`.** `CarAI` converts graph route commands into throttle, steering and brake/stop outputs delivered to the car's animation slot.
- **Scripted AnimTasks are the normal driver for helicopters, planes, trains and cutscene cars.** Their channels set thrust, control attitudes, doors, turret enable expressions and speed ramps.
- **Player-mounted firepower is the standalone `StationaryGun`**, usually an M2HB. Twenty placements exist across levels 4, 6, 7, 8, 9, 11 and 12. It is the only mounted weapon the player can occupy and aim.
- **AI mounted firepower comes from model-bound magic parts.** APC, T80 and Hind models carry `AIStationaryGun` parts; the Hind also carries a `RocketPod` part; level 14 uses `AIStationaryGunHolder` for sentry guns. These use the parent vehicle or holder detection list, not a player driver.

### Mission usage observed

| Task or part                                                                                                       | Levels with top-level placements                       | Motion or control                                                         |
| ------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------ | ------------------------------------------------------------------------- |
| `Car`                                                                                                              | 1, 2, 3, 6, 7, 8, 10, 13, 14                           | AnimTask cutscene/script control, or `CarAI` in 6, 7, 8, 10, 14           |
| `Heli`                                                                                                             | 1–8, 10–13                                             | AnimTask + flight physics; model-bound rotors, Hind rocket pod and AI gun |
| `Plane`                                                                                                            | 3, 7, 8, 10                                            | AnimTask + flight physics; SU27 and cutscene-missile visual variants      |
| `Train`                                                                                                            | 1, 9, 10                                               | Spline path following; child `Train` carriages                            |
| `CarAI`                                                                                                            | 6, 7, 8, 10, 14                                        | Graph route following and vehicle control output                          |
| `StationaryGun`                                                                                                    | 4, 6, 7, 8, 9, 11, 12                                  | Player or AI gunner; M2HB weapon                                          |
| `AIStationaryGunHolder`                                                                                            | 14                                                     | Sentry holder; AI gun child bound from model parts                        |
| `AIStationaryGun`, `RocketPod`, `Wheel`, `Rotor`, `Rudder`, `Gear`, `Hatch`, `CockpitShield`, `Afterburner`, doors | Defined in `magicobj/magicobj.qvm`; attached to models | Automatic model-part children                                             |

## Task model and script interface

All vehicle tasks derive from the PhysicsObj/RigidDynCubeObj hierarchy. They carry a task transform, model binding, world position, spatial cell, bounds, child model-part tasks, script expressions and animation event slots. `Car`, `Heli`, `Plane` and `Train` expose script parameters in level object scripts.

Script vector parameters consume multiple values: `ObjectPos` consumes three position values, and `Orientation` consumes three Euler angles that the runtime converts to a nine-value orientation matrix. This explains why the object scripts appear to have fewer fields than the named parameter list.

### Placement parameters

| Task                    | Script parameters                                                                                                                                | Notes                                                                                                 |
| ----------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------- |
| `Car`                   | Position, Orientation, Original Thrust, Speed, Model, Collision detection, Force Z, Open door, Can fire, Play sound, ViewCone Alpha/Gamma/Length | Doors, wheels and any mounted gun come from model parts; `CarAI` is an optional child task.           |
| `Heli`                  | Same fields as `Car`, with view-cone default 60                                                                                                  | Model-bound Rotor, RocketPod, AIStationaryGun, HeliDoor and HeliWheel parts.                          |
| `Plane`                 | Position, Orientation, Original Thrust, Speed, Model, Gear, Canopy, Collision detection, Force Z, Play sound                                     | Rudder, Hatch, Gear, CockpitShield, Afterburner and smoke are model/script children.                  |
| `Train`                 | Position along path, Original thrust, RailroadQTaskID, Model, ThrustStep, MaxSpeed, Flip Direction, Displacement X, Displacement Y, Play Sound   | Additional `Train` tasks are carriages.                                                               |
| `CarAI`                 | Car ID, Graph ID, Route ID                                                                                                                       | References a `Car` task and an AI navigation graph, plus a route/path command list.                   |
| `StationaryGun`         | Position, Orientation, Model, Weapon ID, Max up angle, Max down angle, Max sideways angle, Ammo                                                  | Retail placements use the M2HB weapon, model `123_02_1`, and ammo `-1` except one `10000`.            |
| `AIStationaryGunHolder` | Position, Orientation, Holder model, Viewcone Alpha/Gamma/Length, On expression, Team expression                                                 | Level 14 sentry guns use holder model `456_11_1`; the AI gun child comes from the model's magic part. |

Useful observations from the retail placement data:

- **Confirmed**: every `Car`, `Heli` and `Plane` placement inspected has a zero initial Speed vector. Thrust and AnimTask channels provide the initial motion.
- **Confirmed**: `Collision detection` is true on nearly all cars and helicopters. Scripted flyover planes in levels 7, 8 and 10 often have collision detection false.
- **Confirmed**: `Force Z` is false on every inspected `Car`, `Heli` and `Plane` placement.
- **Confirmed**: `Open door`, `Can fire` and `Play sound` are script expressions. Empty strings use default behavior (no override or disabled detection), `0` explicitly disables sound in several cutscene vehicles, and expressions such as alarm/anim-task conditions enable doors or detection at runtime.
- **Confirmed**: placement parameters alone do not describe doors, wheels, rotors, turrets or control surfaces. Those come from model-bound magic parts.

### Animation channels

An AnimTask attached to a vehicle supplies a small value block and receives the channel schema from the vehicle. The vehicle converts the values into control state, and the AnimTask snapshot callbacks save/restore vehicle state for animation replay.

| Task    | Channel names                                                                                    |
| ------- | ------------------------------------------------------------------------------------------------ |
| `Car`   | `dGamma`, `Thrust`, `PilotAnim`, `Break`, `Lights`                                               |
| `Heli`  | `dAlpha`, `dBeta`, `dGamma`, `Thrust`, `PilotAnim`                                               |
| `Plane` | `dAlpha`, `dBeta`, `dGamma`, `Thrust`, `Fire`, `Cockpit`, `Gear`, `Break`, `Catapult`, `Force Z` |
| `Train` | `Thrust`, `PilotAnim`                                                                            |

The vehicle's animation-slot-0 callback reads the AnimTask channel block. If the AnimTask is active, it applies control targets and advances physics or path placement. If it is inactive or at its start, it resets the vehicle to its authored position/orientation and initial thrust.

There is also a live keyboard-driven channel callback on the animation slots for `Car`, `Heli`, `Plane` and `Train`. It reads raw keyboard scan codes for number keys, arrow keys and modifier state to produce throttle/steering/control values. **Inferred**: this is an editor/debug recording helper rather than normal player control. It bypasses the game's input action remapping, and no mission relies on it. **Pending**: confirm whether any shipping flow reaches it.

## Cars and wheeled/tracked vehicles

### Models and data

Retail physics definitions provide cars for truck, APC, T80, buggy, Limo and a wheel-less cutscene truck. Each definition provides a rigid-body model plus a wheel/contact table:

- A list of wheel entries, each carrying a steering flag, driven flag, maximum steer angle, visual wheel index, suspension range and spring strength.
- A global suspension offset, two handling flags, engine-sound name, explosion bone list and an extra block consumed by wheel parts.
- Separate Wheel physics definitions providing steering/friction/suspension parameters and the wheel model.

Wheel tasks are magic-object children attached to car model parts. Some entries can reference a wheel slot that has no visual Wheel child; those still participate as contact probes.

### Motion and suspension

**Confirmed** behavior from recovered car runtime:

- The car's current throttle and steering track targets through damping factors stored in the physics definition. When target throttle is zero, tiny residual throttle snaps to zero.
- **Wheel contact probes**: for each configured contact entry with a visual wheel, the runtime probes downward from the wheel's world position over the suspension range. A hit produces a normal force proportional to compression depth, spring strength and vehicle mass, with an extra boost for hard penetration. The force is applied at the wheel's local position in the car frame.
- Contact normals and contact flags are stored per wheel entry. Ground height and compression feed the visual Wheel tasks for vertical suspension displacement.
- **Driven wheels** add drive force from throttle, engine force and vehicle mass, divided among driven wheels. The force is rotated by the wheel's steering angle and removed along the current speed direction. Drive is applied only when the wheel is in contact, unless the `Force Z` flag bypasses the contact condition.
- **Braking**: the animation `Break` channel sets a brake state that cuts wheel spin, damps throttle and changes wheel force split.
- **Tire/contact response**: wheel contact applies longitudinal and lateral forces from a steering/damping matrix with per-wheel force scales, using body point velocity and the contact normal.
- The car then integrates through the shared rigid-body physics step with linear/angular damping and collision resolution against the world. `Collision detection` enables the world contact response; `Force Z` suppresses vertical velocity and constrains orientation to a planar/yaw-only mode.
- Visual wheel spin advances from wheel travel and vehicle speed, and steered wheels rotate by the steering value times their configured maximum angle.
- Engine sound is a looping sound task from the model physics definition; the `Play sound` expression can disable it. Door parts follow the `Open door` expression.
- The car is registered in the explode-object list and exposes an `isExploded` script symbol. Explosion starts a short timer, spawns randomized component explosions from the configured bone list, then spawns a final explosion at model radius and marks the car detached.

### CarAI route following

**Confirmed** from the `CarAI` task and retail placements:

- `CarAI` stores task ids for the car entity, navigation graph and initial route/command list. On script write it resolves both tasks and validates the vehicle is a `Car`.
- Drive commands target graph nodes. The AI finds the nearest/linked graph node, resolves the next route-table node toward the destination, and becomes satisfied when the car is within a fixed proximity radius of the target node.
- Turn speed is reduced as the heading error to the target node grows, interpolating down from the commanded speed to a low minimum speed near a half-turn.
- Drive output converts desired speed and current vehicle speed into a normalized throttle in [0, 1], plus a stop/steer mode. Steering is clamped to left/right extremes beyond a roughly 10-degree heading error and scaled by throttle response.
- Commands observed by role: drive-to-node commands, wait/timed halt, halt/stop, and set-requested-speed. Other command types log an unsupported-command warning and advance the queue.
- Obstacles come from a cached entity id and timer, plus the car's detection candidate list when its `Can fire` expression enabled the detection query. The AI steers around or stops for the obstacle, then resumes the route.
- The AI sends a status event into the car's animation slot 0. The car's animation slot handler consumes the same throttle, steering and brake values as AnimTask keyframes. **Confirmed**: `CarAI` does not move the car directly; it drives the car's normal physics controls.
- Level 2's "Car which Jones drives into base" description is misleading: that car has only an AnimTask and an EditCamera, no `CarAI`. It is a cutscene drive, not player control. **Confirmed**.

**Pending**: exact feel/tuning of wheel friction and suspension, whether any car-level collision damage model beyond explosion exists, and why the car `Can fire` expression is also consumed by `CarAI` obstacle checks (likely reused detection node for both mounted gun targeting and obstacle sensing).

## Helicopters

### Models and parts

Retail physics definitions provide Bell and Mil helicopter models. Model-bound magic parts include Rotor blades, AIStationaryGun (Hind), RocketPod (Hind), HeliDoor, HeliWheel, HitZone and optional cutscene child tasks such as passengers or explosion objects.

### Motion

**Confirmed** from recovered flight behavior:

- AnimTask channels set target thrust and three attitude control targets (`dAlpha`, `dBeta`, `dGamma`). `PilotAnim` is a separate animation channel.
- Thrust/current collective ramps toward target with a different rate above 0.8 than below it, then snaps tiny residuals to zero.
- The three control channels blend toward their targets with damping factors from the model physics definition.
- When controls are active and the helicopter is moving or not grounded, three force contributions are applied to the rigid body:
    - Vertical/collective force from the first control channel, scaled by a model lift parameter and mass scale, applied at an offset from center.
    - Lateral force from the second control channel, scaled by a model parameter and mass scale, applied at a second offset.
    - Yaw/torque force from the third control channel, throttle and a model parameter, applied at a third lever arm.
- Distributed force sources from the physics definition are applied every step. The helicopter banks automatically from its forward/up vectors when body speed exceeds a small threshold.
- Part collisions probe HeliDoor child model points; contacts increment a contact flag, spawn explosion effects and dispatch part events.
- The shared physics step runs with fixed linear/damping scales and world collision response. Model transform and child events are dispatched to rotors, doors, turrets and rocket pods.
- `Open door` expression drives HeliDoor state. `Can fire` expression enables the helicopter's detection query and target list, which feeds RocketPod and AIStationaryGun children. `Play sound` expression can disable the helicopter loop sound.
- Explosion uses the configured explosion bone list, spawns randomized part explosions, then destroys the task after its countdown.

**Confirmed**: no player flight controls. Helicopter placements are driven by AnimTasks in cutscenes/mission sequences (insertion, landing, flyby, exfil).

**Pending**: exact mapping of the three force channels to visual rotor/control part animations, collision damage, and rocket pod/turret tuning during play.

## Planes and cutscene aircraft

### Models and parts

Retail plane definitions include JSF, SU27 and a cutscene-missile model that uses the `Plane` task. Model-bound magic parts include Rudder surfaces (aileron, gamma/elevator, tailerons), Hatch, Gear, CockpitShield and Afterburner. Cutscene planes can also carry AnimTask and Smoke children.

### Motion

**Confirmed** from recovered flight behavior:

- On script write, a plane resolves its model and physics definition, resets its transform and controls, sets throttle to `Original Thrust`, and initializes velocity from the initial Speed vector. If the Speed vector is zero, it derives initial forward velocity from throttle, a physics parameter and a fixed conversion factor.
- AnimTask channels set target throttle and three attitude control targets. Boolean channels latch gear, cockpit/canopy, brake, catapult and force-Z style state used by the flight update and child parts.
- Throttle ramps toward its target with a different rate below 0.8; controls smooth through model damping factors that decrease with speed ratio.
- Control surface changes produce body-axis lift/thrust/control forces and moments using the physics definition's forward/right/up axes and control-surfaces. Brake and force flags change the force mix; catapult adds a large forward/vertical boost; thrust is applied at an offset behind/above the body.
- Collision part probes sample attached CockpitShield/child model points and spawn contact effects. The shared physics step applies damping and world collision response.
- `Play sound` expression controls the plane loop sound. Cutscene planes frequently disable collision detection and play sound for scripted flyovers.
- The plane spawns attached smoke/afterburner effects and linked EditCamera tasks follow the plane in cutscenes.

**Confirmed**: no player-pilot path. Level 3 has a scripted takeoff; level 7 has scripted planes and a cutscene missile; level 10 has twin-flyby jets and missile passes. Verification notes in the reference material also record that cutscene plane flight and linked camera framing were repaired against retail, though full mission completion/outro verification remains open there.

**Pending**: exact one-to-one semantics of all plane boolean channels, collision/damage response, and flight tuning.

## Trains

### Models and data

The `Train` task stores its distance along a railway spline, original thrust, the spline task id, model name, thrust step, max speed, flip-direction flag, lateral/forward displacement and play-sound expression. Additional `Train` tasks are children acting as carriages.

**Confirmed** runtime rules:

- The task disables rigid-body model physics and drives itself kinematically from the spline object referenced by `RailroadQTaskID`.
- On script write it samples the model's two end bones to obtain the carriage length and pivot offset. That spacing is used to lay out the root and child carriages along the path.
- The root and each carriage contribute their own coupling length. Positions are queried from the spline at cumulative distances from the root path position, reversed when `Flip Direction` is set.
- Each segment gives an interpolated position and an orientation basis derived from the segment direction. The basis is permuted into the task's model frame; forward/side displacement fields offset the model from the rail centerline.
- Thrust ramps current throttle toward the AnimTask target using `ThrustStep`, clamped to `MaxSpeed`. Velocity is converted from the max-speed/throttle product with a fixed scale; `Flip Direction` negates the path direction.
- The root's path distance advances by velocity each animation step; carriages are repositioned around the new root sample. Spatial cells and child events are refreshed.
- The train loop sound varies pitch with speed and stops below a small speed threshold. `Play Sound` expression can disable it.
- There is no train wheel/ground physics: no suspension, no gravity, no terrain contact and no rigid-body collision step. Track curvature and carriage orientation come directly from spline samples.

Retail data observations:

- **Confirmed**: level 1 contains several scripted trains sharing one railway spline, with different starting distances and directions and multiple carriages per train. Level 9 has moving trains inside/outside the base; level 10 has cutscene trains with carriages.
- **Confirmed**: some train placements are stationary extras or carriage-only children, and smoke tasks are attached to moving trains.

**Pending**: carriage coupling constraints under tight curves, train hit/damage behavior (train and military objects use HitZone/DeathZone tasks), and how train sounds/explosions integrate with damage events.

## Mounted guns, turrets and rocket pods

### Player-operated StationaryGun

**Confirmed** from weapon/task behavior and mission data:

- Stationary guns are standalone world tasks placed with a gun model (`123_02_1`), the M2HB weapon, up/down/sideways aim limits and an ammo value. Mission values are typically 25° up, -25° down, 60–180° sideways, ammo `-1`; one level 7 gun uses 50° sideways and ammo `10000`.
- On script write the gun creates a child weapon task for the M2HB weapon definition and initializes its transform/detection state.
- The player interaction scan runs while grounded. It broadcasts the player's view position/orientation to shared world objects. The stationary gun checks whether the player is in front of it and participates in nearest/forward-hemisphere candidate selection. A status icon draws at the bottom-center of the screen when a gun is a valid interaction target.
- Pressing Activate while that gun is the selected interaction task invokes the object's interaction mode callback. `StationaryGun` returns the stationary-gun attachment mode; the player transitions into the action state that positions the player at the gun, faces them along it, locks movement, plays the mount animation and attaches the player task to the gun.
- While occupied, the gun stores the operator task and marks itself active. Its update reads the operator's analog X/Y input directly, integrating yaw and pitch at a fixed turn scale, clamps to the placement limits, and reads the operator's Fire action to drive its weapon event. Recoil offsets decay with 0.9 damping.
- Without an operator, the gun eases its yaw back toward its rest angle.
- The gun computes its rendered world transform from the aim yaw/pitch and local transform, dispatches transform events to children, and sends a view offset transform to the operator's human view state. That offset positions the player's camera/view along the gun orientation so aiming, view model and crosshair align with the mounted gun.
- The child weapon task uses the normal `Gun` HUD path: crosshair sight, weapon label/icon and ammo display from the M2HB weapon definition. M2HB uses `WEAPONTYPE_GUN`, crosshair sight, clip ammo display and a 127-calibre heavy-gun definition.
- Exiting is triggered by Activate while the release condition is met, or by player damage/death. The exit path clears the operator link, clears the gun active flag, detaches the player from the gun, releases the action lock and returns the player to the idle state.
- AI guards can also use standalone `StationaryGun` tasks through their combat action channel. AI gunner combat checks the target against the gun's angular envelope, aims the gun and triggers fire through the same gun task.

**Pending**: exact meaning of ammo `-1` (likely infinite but not confirmed from the ammo/HUD path), exact release lock rule, camera/view-model framing and recoil feel versus retail, and whether any vehicle-mounted `StationaryGun` child is used outside the unused player mount state.

### AI turrets and sentry guns

**Confirmed**:

- `magicobj/magicobj.qvm` defines five AI-stationary-gun parts. They bind to model parts on the Hind, APC, T80 and sentry gun models. Each definition supplies the gun/turret model, yaw/pitch limits, range/fire timing parameters, sound name and extra values.
- Each AI gun child creates its own weapon child from the matching heavy-gun weapon definition (the Mil, APC, T80 or sentry gun definition).
- The gun gets targets from its parent task's detection list (vehicle `Can fire` detection node, or `AIStationaryGunHolder` detection node). It computes heading and pitch to the target, slews toward the target using configured per-tick turn rates, clamps to limits, and fires when angular errors are within a small tolerance and other valid-target checks pass.
- It notifies the parent/owner event target with fire state and operator values and applies recoil/aim response through that event.
- `AIStationaryGunHolder` is a level 14 task that represents a fixed sentry emplacement. It owns a holder model, view-cone parameters, two script expressions (on/enable and team filter/priority) and an AI detection query. It creates a model-object child so the model's magic `AIStationaryGun` part is instantiated. Its detection sweep runs only while the on-expression is enabled. A computer-map icon is drawn for the holder.
- Vehicle-carried AI guns receive transform events from the vehicle's model-part chain and rotate with the vehicle model; their aim yaw/pitch is composed over the vehicle orientation.

**Pending**: exact target priority/filtering and fire gating details, damage/health of sentry and turret parts, and playtest feel.

### RocketPod and missiles

**Confirmed**:

- The Hind model carries one `RocketPod` magic part. It has a randomized launch cooldown derived from its configuration value and scans the Hind's detection target list while eligible.
- For each visible target, it checks the target is in the forward hemisphere and within a narrow forward cone, then tests line of sight through the terrain-LOD visibility query. A valid target spawns a `Missile` task at the pod's launch point with the pod orientation, target position and owner speed scale.
- Missile tasks reuse the Vehicle/PhysicsObj model, physics definition, rigid body, trail particles, sound and attached model. Their steering mode comes from the missile physics definition: straight/none, toward stored target, toward an explicit point with lead, toward a ground point, or debug keyboard-steered mode. Steering computes clamped elevation/heading error toward the target point, then applies angular damping and body forces each step.
- Missiles emit smoke trail particles based on speed and configured emission parameters, update sound position, and use collision/impact effects when they hit.

**Pending**: exact launch/target ordering, missile damage/explosion response and how mission cutscene missile Plane tasks differ from RocketPod missiles.

## Player controls, entry/exit, AI drivers, camera and HUD

### Input and player states

**Confirmed**:

- The 27 remappable actions are movement, Fire, Alternate Fire, Reload, Activate, Crouch, Jump, weapon cycling, Peek, Binoculars, Map Computer, Toggle Walk/Run, Zoom in/out, and nine weapon-category slots. There is no drive/fly/steer action.
- The 40-value player input block contains analog axes, movement bits, Fire, Alternate Fire, Reload, Activate, Crouch, Jump, Peek, weapon category bits, map/binocular/zoom/walk-run actions and debug combos.
- The player can leave the on-foot state for interactions including ladders, wires, doors, cabinets, terminals, stationary guns and generic inspect/use actions. Stationary-gun attachment is the mounted-gun path.
- A separate vehicle-gun-mount action state exists: it positions the player on a vehicle part, then on completion looks for a `StationaryGun` child of that vehicle and transitions to stationary-gun attachment. No mission object interaction publishes its mode, and no inspected vehicle has a `StationaryGun` child. **Pending**: treat as unused/residual or a script-only path until a retail trigger is found.

### Drivers and seats

**Confirmed**:

- No seat/driver occupancy model exists for cars, helicopters, planes or trains. They have no player-driver input path and no occupied-seat state. `CarAI` is an external AI task controlling the car; AnimTasks control aircraft, trains and cutscene cars.
- Mission descriptions mentioning Jones driving or a vehicle carrying Jones are cutscene/script narratives: level 1's stolen truck is an AnimTask-driven cutscene prop; level 2's truck has an AnimTask and camera but no `CarAI`; level 1/9/10 trains carry player/soldier actors as child tasks rather than as vehicle operators.
- The only operator linkage is `StationaryGun`'s operator pointer/active flag and the human action channel used by AI guards on stationary guns.
- AI vehicles detect targets through the same AI detection candidate sweep used by other detectors; `Can fire` expressions control whether Car/Heli detection lists are active. `CarAI` also reads the car detection list as obstacle input.

### Camera and HUD

**Confirmed**:

- On-foot camera is a separate HumanCamera-like view with first-person mouse/axis aiming, orbit/zoom modes for other states and collision sweeping.
- Mounted `StationaryGun` does not switch to a separate weapon camera task: it writes a view offset transform into the operator's human view state, using the gun's world position/orientation plus a fixed offset. This keeps the first-person view and weapon overlay aligned with the gun.
- Cutscene vehicles use separate `EditCamera`/animation camera tasks with script time filters; they are not player-driven cameras.
- HUD for mounted guns is the standard `Gun` HUD: status-screen weapon label/icon, ammo widget chosen by weapon definition display type, crosshair sight, and recoil/impact events through the weapon task. The sentry/turret AI does not use the player HUD.

## Reproducible rules versus model work

### Can be reproduced from recovered rules and retail data

- Parse per-model vehicle physics definitions from QVM config scripts: rigid-body dimensions/mass/damping, wheel contact tables, suspension/steer/drive parameters, explosion bones, sound names, heli/plane control-surface and force parameters, and missile steering parameters.
- Parse `magicobj` definitions into model-part bindings so vehicle models automatically create Wheel, Rotor, Rudder, Gear, Hatch, CockpitShield, Afterburner, CarDoor, HeliDoor, HitZone, RocketPod and AIStationaryGun children.
- Parse level object scripts into typed task records, including flattened ObjectPos/Orientation arguments, child AnimTasks, CarAI routes, StationaryGun placements and AIStationaryGunHolder placements.
- Implement Train motion exactly as kinematic spline placement: coupling lengths from model end bones, throttle ramp, speed conversion, flip direction, cumulative spline sampling, tangent orientation basis, displacement offsets, carriage placement and sound pitch factor.
- Implement StationaryGun interaction and mounted state: forward-hemisphere candidate selection, Activate entry, operator link, analog aim integration and limits, fire input, recoil damping, rest easing, view offset transform, exit/detach and HUD/weapon integration.
- Implement CarAI route interpretation, node proximity, turn-speed/steering/throttle formulas, obstacle timer and status delivery into the car animation channel.
- Implement AnimTask channel schemas and control mappings for Car/Heli/Plane/Train, including save/restore state callbacks and script expression fields (door, detection, sound).
- Implement AIStationaryGun/RocketPod targeting loops conceptually: parent detection target list, forward/cone/LOS checks, slew limits, fire notification and cooldown.

### Needs a small physical or gameplay model

- A shared rigid-body simulation for vehicles and projectiles: force accumulation, mass/inertia, linear/angular damping, impulse/torque from off-center forces, orientation integration and contact response with world geometry. The recovered car/heli/plane updates call a common physics-object step whose detailed contact/impulse solver is only partly captured in reference notes; implement a clean rigid-body model and tune against retail.
- Car wheel/suspension/tire behavior: vertical spring/damper contact, longitudinal/lateral friction, steering geometry, driven-wheel force split, brake behavior and terrain normals. Recovered formulas give the structure, but exact feel and edge cases (airborne, slopes, curb/wall collisions, track skid) need a small vehicle model and playtest.
- Helicopter and plane flight feel: per-model aero/rotor/thrust parameters, banking, control-surface authority, stall/overspeed behavior, brake/catapult flags, and landing/ground contact. Recovered force terms are a starting point; exact constants and tuning require playtest.
- Vehicle/aircraft part collision and damage/explosion lifecycle, including component health, HitZone collisions, explosion trigger conditions and mission failure/objective hooks.
- Mounted-gun feel: aim response curve, sensitivity/invert handling, recoil spread and screen shake, camera anchoring/FOV, view-model framing and HUD ammo display. Recovered geometry and limits define the skeleton; camera/HUD parity needs playtest.
- AI turret/sentry and rocket-pod combat tuning: target filtering/priority, line-of-sight cadence, turn speed, fire tolerance, burst timing and damage; guard-operated stationary gun combat also needs validation.

### Deferred and pending details

- Whether the `StationaryGun` child found by the vehicle-gun-mount player state is reachable in any mission or is legacy; no mission data triggers it.
- Exact semantics and intended use of the `Can fire` expression on `Car` (it enables the car detection query, which feeds both AI-mounted guns and `CarAI` obstacle detection).
- Exact handling of StationaryGun `Ammo = -1` and HUD reserve display; verify against retail.
- Full mapping of lesser-used Plane boolean channels (`Fire`, `Cockpit`, `Gear`, `Break`, `Catapult`, `Force Z`) to child part/effect callbacks.
- Car/heli/plane collision damage, crew/passenger death and explosion timing beyond the basic explosion timer/bone list behavior.
- Train carriage bending/coupling constraints on curves, train hit zones and DeathZone interactions.
- The live raw-keyboard vehicle channel callbacks: confirm editor/debug-only usage and exclude from normal player controls unless a shipping trigger is found.
- Full mission-outro vehicle verification (level 14 tank/heli/APC and level 1/10 train/plane shots) and all cockpit/sentry encounters remain pending in the reference verification notes.
