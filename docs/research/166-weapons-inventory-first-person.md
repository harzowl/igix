# Research 166: IGI weapons, inventory, first-person use and reloading

Ticket: #166, "How do original weapons, inventory and first-person weapon
presentation work end to end?"

## Answer

IGIX should treat weapons as script-defined data driving a small set of shared
runtime task behaviours, not as per-weapon gameplay code. The retail data has
24 weapon definitions, 14 ammunition definitions, one 50-field weapon override
table (`weaponconfig.qvm`), one player tuning/cycle/category/limit script
(`humanplayer.qvm`) and a 24-material impact table (`material.qvm`). Per-weapon
`weapon.qvm` files seed the weapon registry, and `weaponconfig.qvm` overrides
the seed values at startup. The final `weaponconfig.qvm` values are the
gameplay truth.

The runtime boundary should therefore provide:

- A data loader for weapon, ammo, weapon-config, player-parameter and material
  QVM scripts, including the 50-field `WeaponConfig` payload and named
  `TagItem` extras (zoom FOV, M203, grenade/flashbang explosion, missile model,
  proximity mine, medipack factor, binocular FOV).
- A human actor inventory with a 32-entry ammo table keyed by calibre/ammo id,
  clamps from the player ammo limits, child weapon tasks, `AddAmmo` setup
  tasks, and world `GunPickup`/`AmmoPickup`/`GenericPickup` collection.
- One shared weapon-firing handler for player and AI: trigger input, cadence in
  30 Hz ticks, clip counter, pellet loop, first-four-shots minimum spread then
  maximum spread, random cone direction, hit-scan scene ray queries, damage and
  material impact events, recoil kick, casing spawn and fire/impact sounds.
- A first-person `HumanView` presentation layer separate from the actor: view
  target point with standing/crouched eye heights, aim sway and wall-collision
  pullback, view-model projection, weapon model animation/effect children,
  casings, muzzle/model events, scope and binocular overlays.
- HUD and feedback driven by the configured sight/ammo display types, weapon
  labels and icons, crosshair, reload/weapon progress, sniper scope sprites,
  binocular range overlay, damage vignette and directional indicators.
- Shared weapon definitions between the player and NPCs. Soldiers use the same
  weapon records, gun task classes, ray/damage pipeline, animation event hooks
  and pickup/ammo model; AI scripted combat only chooses when and where to use
  those tasks.

The runtime should load all shipped definitions rather than hardcoding a
sidearm/UZI/MP5/M16/AK/MINIMI/Dragunov/RPG/grenade table. Gameplay constants
such as damage, penetration, spread, recoil, clip size, attachment model,
animation ids and extra device parameters belong to the scripts and should be
kept in one canonical data model.

## Evidence and confidence

Findings use four evidence tiers, following the research #164/#165 convention.

- `[repo]`: current IGIX repository code and documentation. Confirmed by direct
  reading and existing tests.
- `[corpus]`: aggregate measurements and structural facts from the read-only
  retail PC data corpus, QVM scripts, configuration scripts and direct
  executable checks. Only counts, schemas, field values, script surfaces and
  paraphrased behaviour are reported; no payloads, binary dumps or resource
  files are copied.
- `[recon]`: secondary behavioural reconstruction from nonmatching recovery
  notes. Core flow, task registration, script callbacks and data layouts are
  high confidence; some combat internals, special-weapon timings, material
  threshold meanings and helper details are medium or provisional.
- `[pending]`: not established by pinned evidence, not exercised by shipped
  scripts, or contradictory between retail data and reconstruction. These need
  direct verification or maintainer playtest before claiming parity.

Direct checks against the retail executable and scripts resolved conflicts in
the secondary reconstruction. Those findings remain `[corpus]` and are
described only as behaviour, never as addresses, offsets, raw disassembly or
reconstructed identifiers. No variation or adaptation of the game was used as
evidence. OpenIGI was not used for confirmed claims. The maintainer remains the
parity oracle; AI-written tests and this report are specification evidence only.

## Current IGIX boundary

`[repo]` The repository is still at the bootstrap/static-assembly stage:

- `crates/igix-formats-qvm` parses the QVM v8 container, tables and complete
  instruction stream without execution.
- `crates/igix-qvm` runs only the mission-bootstrap subset: literal pushes,
  unary negation, unconditional branch, call, break, pop and no-op. Comparison,
  arithmetic, conditional branch, assignment and script function-call semantics
  needed by `weapon.qvm`, `ammo.qvm`, `weaponconfig.qvm`, `humanplayer.qvm` and
  `material.qvm` are not implemented in the bootstrap interpreter.
- `crates/igix-mission` loads `mission.qvm`, `objects.qvm` and
  `terrain/terrain.qvm` through the recording host, retains raw tasks
  losslessly, and projects `HumanPlayer`, `HumanSoldier`, `HumanSoldierFemale`,
  `HumanSoldierRPG`, `StationaryGun`, `AIStationaryGunHolder`,
  `GenericPickup` and other scene tasks. It does not load weapon, ammo,
  weapon-config, human-player or material scripts, and does not type `Gun`,
  `GunMP5SD`, `GunM16A2`, `GunDRAGUNOV`, `GunSPAS12`, `Binocular`, `AddAmmo`,
  `GunPickup` or `AmmoPickup`.
- `crates/igix-world` assembles static placements, terrain, lighting and scene
  meshes. It has no human actor runtime, inventory, projectile/ray service,
  collision/gameplay events, view-model projection or pickup simulation.
- `crates/igix-render` and `crates/igix-host` render the static scene with
  viewer/camera controls and a debug HUD. They do not render a first-person
  weapon view-model, weapon HUD or scope/binocular overlays, and there is no
  weapon audio or combat feedback path.

The existing loader is a useful regression surface for mission counts and task
schemas, not a weapon runtime contract.

## Retail definition pipeline

### Load order and authority

`[corpus]` + `[recon]` Startup executes data scripts in this order:

1. `LOCAL:weapons` enumeration runs every `weapons/<name>/weapon.qvm`, each
   calling `DefineWeaponType` to register a baseline weapon record. The corpus
   has 24 weapon directories with `weapon.qvm`.
2. `LOCAL:humanplayer/humanplayer.qvm` defines player movement/tuning
   parameters, the 18-entry weapon cycle, nine weapon categories and five ammo
   limits.
3. `LOCAL:material/material.qvm` defines 24 active surface materials through
   `SetActiveMaterial`, `DefineQMaterial` and `DefineGameMaterial`.
4. `LOCAL:weapons/weaponconfig.qvm` creates a `WeaponConfigContainer` and 24
   `WeaponConfig` tasks, with 23 `TagItemReal32`/`TagItemString16` child tasks
   carrying extra parameters. The config-write pass copies each 50-field
   payload over the matching weapon-id record and notifies the configured
   weapon/projectile task types to consume their extra tags.

`[corpus]` The per-weapon baseline is not the final gameplay table. For
example, the seed files differ from `weaponconfig.qvm` in damage, spread,
cadence, model names and special parameters (Glock damage 0.25 seed vs 0.2
final, MP5SD damage 0.15 vs 0.2, SPAS12 spread 20 vs 40, Dragunov damage 0.5
vs 1, M16A2 cadence 550 vs 500). Every table in this report uses the final
`weaponconfig.qvm` values. `[pending]` The baseline seed values still matter
for fault diagnosis and for any script path that reads weapon records before
the config pass, so the loader should preserve both the seed and override
origin in diagnostics.

### Script enumerations

`[corpus]` The data defines these script constants:

- Weapon types: `WEAPONTYPE_GUN` 0, `WEAPONTYPE_PISTOL` 1,
  `WEAPONTYPE_SHOTGUN` 2, `WEAPONTYPE_KNIFE` 3, `WEAPONTYPE_GRENADE` 4,
  `WEAPONTYPE_BINOCULAR` 5, `WEAPONTYPE_MEDIPACK` 6,
  `WEAPONTYPE_PROXIMITYMINE` 7.
- Sight display: `SIGHTDISPLAYTYPE_NONE` 0, `SIGHTDISPLAYTYPE_CROSSHAIR` 1.
- Ammo display: `AMMODISPLAYTYPE_NONE` 0, `AMMODISPLAYTYPE_NORMAL` 1,
  `AMMODISPLAYTYPE_CLIP` 2, `AMMODISPLAYTYPE_BARREL` 3,
  `AMMODISPLAYTYPE_SHELL` 4, `AMMODISPLAYTYPE_GRENADE` 5.
- Script constants also bind every `WEAPON_ID_*` and `AMMO_ID_*` symbol to its
  numeric record id, and register script task type names for the special weapon
  classes (`TASKTYPE_GUN`, `TASKTYPE_GUNMP5SD`, `TASKTYPE_GUNM16A2`,
  `TASKTYPE_GUNDRAGUNOV`, `TASKTYPE_GUNSPAS12`, `TASKTYPE_MEDIPACK`,
  `TASKTYPE_BINOCULAR`, `TASKTYPE_PROXIMITYMINE`, `TASKTYPE_GUNSHOT`,
  `TASKTYPE_GRENADE`, `TASKTYPE_MISSILE`, `TASKTYPE_MINE`,
  `TASKTYPE_KNIFESTAB`, `TASKTYPE_CABARREL`, `TASKTYPE_CACLIP`).

`[corpus]` `DefineWeaponType` reads 49 positional fields per weapon and may
append positional parameters for a special weapon/projectile task type.
`weaponconfig.qvm` carries the complete 50-field schema:

1. `Weapon ID` (int), `Script ID`, `Name`, `Manufacturer`, `Description`
   (strings).
2. `Weapon Type`, `Sight Display Type`, `Ammo Display Type` (enums).
3. `Mass of Weapon (grams)`, `Calibre ID`, `Damage Factor`,
   `Penetration Power`, `Reload Time`, `Muzzle Velocity`, `Bullets/Round`,
   `Rounds/Minute`, `Rounds/Clip`, `Maximum Rounds/Burst`,
   `Minimum random spread`, `Maximum random spread`.
4. `Fixed view change around X axis (degrees)`,
   `Fixed view change around Z axis (degrees)`,
   `Random view change around X axis (degrees)`,
   `Random view change around Z axis (degrees)`.
5. `Type of weapon` (flavour token), `Effective Range of Weapon`,
   `Weapon Users` (flavour token), `Weapon Length`, `Barrel Length`,
   `Gun Model`, `Casing Model`.
6. `StandAnim`, `MoveAnim`, `FireAnim1`, `FireAnim2`, `FireAnim3`,
   `ReloadAnim`, `UpperBodyStandAnim`, `UpperBodyWalkAnim`,
   `UpperBodyCrouchAnim`, `UpperBodyCrouchRunAnim`, `UpperBodyRunAnim`,
   `UpperBodyFireAnim`, `UpperBodyReloadAnim` (integer clip ids).
7. `Fire Sound Loop/Single Sample`, `Fire Sound Loop End Sample`,
   `AI Detection Event Range`, `Projectile Task Type`, `Weapon Task Type`,
   `Is weapon selectable when empty`.

`[pending]` The exact gameplay consumer of `Mass of Weapon (grams)`,
`Reload Time`, `Weapon Length`, `Barrel Length` and `Weapon Users` was not
established by the reconstructed gameplay path. They are loaded and preserved
but should not be assumed to affect aim, sway or reload timing until checked.

### Final weapon table: firing and movement parameters

`[corpus]` All values below come from `weaponconfig.qvm`. Spread and recoil are
in degrees; range is metres. `Pellets` is `Bullets/Round`, `Clip` is
`Rounds/Clip` and `Burst` is `Maximum Rounds/Burst`.

|  ID | Script constant           | Name          | Type            | Calibre |  Dmg | Pen | Reload | Muzzle vel | Pellets |  RPM |  Clip | Burst | Spread min/max | Recoil fixed X/Z | Recoil random X/Z | Range |
| --: | ------------------------- | ------------- | --------------- | ------: | ---: | --: | -----: | ---------: | ------: | ---: | ----: | ----: | -------------- | ---------------- | ----------------- | ----: |
|   1 | `WEAPON_ID_GLOCK`         | Glock 17      | `PISTOL`        |     919 |  0.2 |   1 |      2 |        400 |       1 |  400 |    17 |     1 | 5/5            | 1.4/0            | 0.4/0             |    60 |
|  21 | `WEAPON_ID_COLT`          | Colt Anaconda | `PISTOL`        |     357 |  0.5 |   1 |      2 |        360 |       1 |   60 |     6 |     1 | 0/0            | 6/0              | 0.6/0             |   100 |
|   3 | `WEAPON_ID_DESERTEAGLE`   | Desert Eagle  | `PISTOL`        |     357 |  0.5 |   2 |      2 |        400 |       1 |  250 |     9 |     1 | 5/5            | 2.5/0            | 0.6/0             |    80 |
|   7 | `WEAPON_ID_MP5SD`         | Mp5 SD3       | `GUN`           |     919 |  0.2 |   1 |    1.8 |        400 |       1 |  700 |    32 |    32 | 3/10           | 0.7/0            | 0.2/0             |   100 |
|   6 | `WEAPON_ID_UZI`           | Uzi           | `GUN`           |     919 | 0.35 |   1 |      2 |        400 |       1 |  680 |    32 |    32 | 20/25          | 1.5/0            | 0.35/0.2          |    60 |
|  13 | `WEAPON_ID_UZIX2`         | Uzi x 2       | `GUN`           |     919 | 0.25 |   1 |      2 |        400 |       1 | 1200 |    64 |    64 | 30/35          | 1.35/0           | 0.4/0.3           |    60 |
|   4 | `WEAPON_ID_M16A2`         | M16 A2        | `GUN`           |     556 |  0.3 |   2 |      2 |        950 |       1 |  500 |    20 |    20 | 3/10           | 1/0              | 0.2/0.1           |   300 |
|   5 | `WEAPON_ID_AK47`          | AK47          | `GUN`           |     762 |  0.3 |   2 |      2 |        710 |       1 |  650 |    32 |    32 | 5/10           | 1.1/-0.45        | 0.3/-0.25         |   300 |
|  10 | `WEAPON_ID_MINIMI`        | Minimi        | `GUN`           |     556 | 0.45 |   2 |      2 |       1200 |       1 |  800 |   100 |   100 | 10/25          | 1.05/0           | 0.4/0             |   500 |
|   8 | `WEAPON_ID_SPAS12`        | Spas 12       | `SHOTGUN`       |      12 | 0.25 |   1 |      2 |        600 |      30 |   40 |     7 |     1 | 40/40          | 11/0             | 0/0               |    50 |
|   9 | `WEAPON_ID_JACKHAMMER`    | Jackhammer    | `SHOTGUN`       |      12 | 0.35 |   1 |      2 |        280 |      30 |  190 |    12 |    12 | 40/40          | 6/0              | 0/0               |    50 |
|  11 | `WEAPON_ID_DRAGUNOV`      | Dragunov      | `GUN`           |   10004 |    1 |   3 |      2 |       6000 |       1 |   50 |    10 |     1 | 0/0            | 3/0              | 0/0               |  1000 |
|  15 | `WEAPON_ID_FLASHBANG`     | FlashBang     | `GRENADE`       |   10003 | 0.25 |   3 |      2 |         15 |       1 |   50 |     1 |     1 | 0/0            | 0/0              | 0/0               |     1 |
|  14 | `WEAPON_ID_GRENADE`       | Hand Grenade  | `GRENADE`       |   10000 |  0.5 |   3 |      2 |         15 |       1 |   50 |     1 |     1 | 0/0            | 0/0              | 0/0               |     1 |
|  43 | `WEAPON_ID_T80`           | `<T80>`       | `GUN`           |     556 | 0.25 |   3 |      5 |          5 |       1 |   12 | 10000 | 10000 | 1/2            | 0/0              | 0/0               |   300 |
|  44 | `WEAPON_ID_SENTRY`        | SENTRYGUN     | `GUN`           |     127 | 0.05 |   3 |      2 |        930 |       1 | 1000 | 10000 | 10000 | -15/15         | 0.1/0            | 1/1               |   100 |
|  12 | `WEAPON_ID_RPG18`         | LAW 80        | `GUN`           |    1000 | 0.25 |   3 |      2 |          5 |       1 |   40 |     1 |     1 | 0/0            | 10/0             | 0/0               |   600 |
|  16 | `WEAPON_ID_PROXIMITYMINE` | Proximitymine | `PROXIMITYMINE` |   10001 | 0.25 |   3 |      2 |         15 |       1 |   60 |     1 |     1 | 0/0            | 0/0              | 0/0               |   1.5 |
|  41 | `WEAPON_ID_MIL`           | `<MIL>`       | `GUN`           |     127 | 0.25 |   3 |      2 |        930 |       1 |  550 | 10000 | 10000 | 1/2            | 0/0              | 0/0               |   300 |
|  19 | `WEAPON_ID_MEDIPACK`      | Medipack      | `MEDIPACK`      |   10005 | 0.25 |   3 |      2 |          8 |       1 |  220 |     3 |     1 | 0/0            | 0/0              | 0/0               |     1 |
|  20 | `WEAPON_ID_KNIFE`         | Knife         | `KNIFE`         |      -1 |  0.1 |   0 |      2 |         10 |       1 |  150 |    -1 |     1 | 0/0            | 0/0              | 0/0               |     1 |
|  42 | `WEAPON_ID_M2HB`          | M2HB          | `GUN`           |     127 |    1 |   3 |      2 |        930 |       1 |  800 | 10000 | 10000 | 0.4/5          | 0.1/0            | 1/1               |   300 |
|  18 | `WEAPON_ID_BINOCULARS`    | Binoculars    | `BINOCULAR`     |     919 | 0.25 |   3 |      2 |          8 |       1 |   50 |    10 |     1 | 0/0            | 0/0              | 0/0               |     1 |
|  40 | `WEAPON_ID_APC`           | `<APC>`       | `GUN`           |     556 | 0.25 |   3 |      5 |          5 |       1 |   12 | 10000 | 10000 | 1/2            | 0/0              | 0/0               |   300 |

`[corpus]` Special/vehicle rows reuse many fields for placeholder values: for
example T80/APC carry `Rounds/Clip` 10000 and `Burst` 10000, and non-firing
items use clip -1 or small placeholder values. Implementers should read fields
by task type rather than interpreting every numeric field literally for every
weapon.

### Final weapon table: presentation and task wiring

|  ID | Name          | Sight     | Ammo display | Gun model  | Casing     | Weapon task     | Projectile task | Selectable when empty | AI detection |
| --: | ------------- | --------- | ------------ | ---------- | ---------- | --------------- | --------------- | --------------------- | ------------ |
|   1 | Glock 17      | crosshair | clip         | `117_01_1` | `113_01_1` | `GUN`           | `GUNSHOT`       | true                  | gunshot      |
|  21 | Colt Anaconda | crosshair | barrel       | `101_01_1` | (none)     | `GUN`           | `GUNSHOT`       | true                  | gunshot      |
|   3 | Desert Eagle  | crosshair | clip         | `106_01_1` | `113_01_1` | `GUN`           | `GUNSHOT`       | true                  | gunshot      |
|   7 | Mp5 SD3       | crosshair | clip         | `103_01_1` | `113_01_1` | `GUNMP5SD`      | `GUNSHOT`       | true                  | silenced     |
|   6 | Uzi           | crosshair | clip         | `111_01_1` | `113_01_1` | `GUN`           | `GUNSHOT`       | true                  | gunshot      |
|  13 | Uzi x 2       | crosshair | clip         | `111_04_1` | `113_01_1` | `GUN`           | `GUNSHOT`       | true                  | gunshot      |
|   4 | M16 A2        | crosshair | clip         | `108_01_1` | `113_01_1` | `GUNM16A2`      | `GUNSHOT`       | true                  | gunshot      |
|   5 | AK47          | crosshair | clip         | `100_01_1` | `113_01_1` | `GUN`           | `GUNSHOT`       | true                  | gunshot      |
|  10 | Minimi        | crosshair | clip         | `107_01_1` | `113_01_1` | `GUN`           | `GUNSHOT`       | true                  | gunshot      |
|   8 | Spas 12       | crosshair | shell        | `109_01_1` | `109_03_1` | `GUNSPAS12`     | `GUNSHOT`       | true                  | gunshot      |
|   9 | Jackhammer    | crosshair | clip         | `125_01_1` | (none)     | `GUN`           | `GUNSHOT`       | true                  | gunshot      |
|  11 | Dragunov      | crosshair | clip         | `105_01_1` | `113_01_1` | `GUNDRAGUNOV`   | `GUNSHOT`       | true                  | silenced     |
|  15 | FlashBang     | crosshair | grenade      | `137_01_1` | (none)     | `GUN`           | `GRENADE`       | false                 | silenced     |
|  14 | Hand Grenade  | crosshair | grenade      | `135_01_1` | (none)     | `GUN`           | `GRENADE`       | false                 | silenced     |
|  43 | `<T80>`       | crosshair | clip         | `614_03_1` | (none)     | `GUN`           | `MISSILE`       | true                  | gunshot      |
|  44 | SENTRYGUN     | crosshair | clip         | `456_13_1` | `113_01_1` | `GUN`           | `GUNSHOT`       | true                  | gunshot      |
|  12 | LAW 80        | crosshair | clip         | `110_01_1` | (none)     | `GUN`           | `MISSILE`       | true                  | gunshot      |
|  16 | Proximitymine | crosshair | grenade      | `136_01_1` | (none)     | `PROXIMITYMINE` | `MINE`          | false                 | silenced     |
|  41 | `<MIL>`       | crosshair | clip         | `700_12_1` | `113_01_1` | `GUN`           | `GUNSHOT`       | true                  | gunshot      |
|  19 | Medipack      | none      | normal       | `121_01_1` | (none)     | `MEDIPACK`      | (none)          | true                  | gunshot      |
|  20 | Knife         | none      | none         | `133_01_1` | (none)     | `GUN`           | `KNIFESTAB`     | true                  | silenced     |
|  42 | M2HB          | crosshair | clip         | `123_01_1` | `113_01_1` | `GUN`           | `GUNSHOT`       | true                  | gunshot      |
|  18 | Binoculars    | crosshair | none         | `102_01_1` | `113_01_1` | `BINOCULAR`     | (none)          | true                  | gunshot      |
|  40 | `<APC>`       | crosshair | clip         | `601_05_1` | (none)     | `GUN`           | `MISSILE`       | true                  | gunshot      |

`[corpus]` Every weapon also carries fire sound names (loop/single and loop end)
and 13 animation ids: full-body stand/move/fire1/fire2/fire3/reload and seven
upper-body stand/walk/crouch/crouch-run/run/fire/reload clips. Some weapons
have `-1` animation ids where a clip does not exist. The sound/AI fields map
to `HUMANAI_DETECTIONEVENT_GUNSHOT_RANGE` (30 m) or
`HUMANAI_DETECTIONEVENT_GUNSHOT_SILENCED_RANGE` (1 m), as documented in
research #165.

### Named TagItem extras

`[corpus]` `weaponconfig.qvm` attaches these named extra parameters:

| Weapon        | Tag                                                | Value      |
| ------------- | -------------------------------------------------- | ---------- |
| Mp5 SD3       | `Zoom - Min FOV (degrees)`                         | 60         |
| M16 A2        | `M203 - Muzzle velocity (km/h)`                    | 270        |
| M16 A2        | `M203 - Explosion radius (meters)`                 | 5          |
| M16 A2        | `M203 - Activate radius (meters)`                  | 1          |
| M16 A2        | `M203 - Model`                                     | `108_05_1` |
| Dragunov      | `Zoom - Min FOV (degrees)`                         | 5          |
| FlashBang     | `Grenade - Explosion radius (meters)`              | 10         |
| FlashBang     | `Grenade - Explosion falloff (meters)`             | 15         |
| FlashBang     | `Grenade - Explosion damage factor`                | 1          |
| Hand Grenade  | `Grenade - Explosion radius (meters)`              | 7          |
| Hand Grenade  | `Grenade - Explosion falloff (meters)`             | 4          |
| Hand Grenade  | `Grenade - Explosion damage factor`                | 1.3        |
| T80           | `Missile - Model`                                  | `110_02_1` |
| LAW 80        | `Missile - Model`                                  | `110_02_1` |
| APC           | `Missile - Model`                                  | `110_02_1` |
| Proximitymine | `Proximitymine - Time before arming (seconds)`     | 3          |
| Proximitymine | `Proximitymine - Countdown time (seconds)`         | 0.5        |
| Proximitymine | `Proximitymine - Activate radius (meters)`         | 2.5        |
| Proximitymine | `Proximitymine - Explosion radius (meters)`        | 3.5        |
| Medipack      | `Factor of human max damage to add for each round` | 0.01       |
| Binoculars    | `Binocular - Default FOV (degrees)`                | 70         |
| Binoculars    | `Binocular - Max FOV (degrees)`                    | 90         |
| Binoculars    | `Binocular - Min FOV (degrees)`                    | 5          |

`[pending]` The retail tag string uses a hyphen, `Zoom - Min FOV (degrees)`,
while the secondary reconstruction's parameter lookup searches for a colon,
`Zoom: Min FOV (degrees)`. The retail tags are authoritative; the
reconstructed consumer must be rechecked before relying on its FOV formula or
fallback defaults.

### Ammunition records

`[corpus]` Each `ammo/<name>/ammo.qvm` calls `DefineAmmoType` with 15
arguments: define id, script constant name, display name token, description
token, calibre key, a float, start RGB, end RGB, render flag, pickup model
name, and a final short string token. The calibre key matches the weapon's
`Calibre ID`. The start/end RGB values are 0..255 and are normalized to 0..1
when used to build tracer/projectile segment colours. The render flag enables
the projectile/tracer render entries. The pickup model is used by `AmmoPickup`.

| Folder / define id  | Script constant         | Calibre key | Float | Start RGB | End RGB   | Render flag | Pickup model | Final token |
| ------------------- | ----------------------- | ----------: | ----: | --------- | --------- | ----------: | ------------ | ----------- |
| `1000` / 13         | `AMMO_ID_1000`          |        1000 |   3.5 | 250,200,0 | 255,255,0 |           0 | `115_01_1`   | `Sound0`    |
| `12` / 0            | `AMMO_ID_12`            |          12 |     2 | 255,128,0 | 255,255,0 |           0 | `114_01_1`   | `Sound0`    |
| `127` / 5           | `AMMO_ID_127`           |         127 |     2 | 250,200,0 | 255,255,0 |           1 | (empty)      | `Sound0`    |
| `357` / 1           | `AMMO_ID_357`           |         357 |   9.7 | 250,200,0 | 255,255,0 |           1 | `118_01_1`   | `Sound0`    |
| `44` / 10           | `AMMO_ID_44`            |          44 |   3.5 | 250,200,0 | 255,255,0 |           1 | `120_01_1`   | `Sound0`    |
| `556` / 2           | `AMMO_ID_556`           |         556 |   3.5 | 250,200,0 | 255,255,0 |           1 | `115_01_1`   | `Sound0`    |
| `762` / 3           | `AMMO_ID_762`           |         762 |    12 | 250,200,0 | 255,255,0 |           1 | `119_01_1`   | `Sound0`    |
| `919` / 4           | `AMMO_ID_919`           |         919 |   3.5 | 250,200,0 | 255,255,0 |           1 | `116_01_1`   | `Sound0`    |
| `DRAGUNOV` / 11     | `AMMO_ID_DRAGUNOV`      |       10004 |     2 | 255,128,0 | 255,255,0 |           0 | `137_01_1`   | `Sound0`    |
| `FLASHBANG` / 9     | `AMMO_ID_FLASHBANG`     |       10003 |     2 | 255,128,0 | 255,255,0 |           0 | `137_01_1`   | `Sound0`    |
| `GRENADE` / 6       | `AMMO_ID_GRENADE`       |       10000 |     2 | 255,128,0 | 255,255,0 |           0 | `135_01_1`   | `Sound0`    |
| `M203` / 8          | `AMMO_ID_M203`          |       10002 |     2 | 255,128,0 | 255,255,0 |           0 | `108_05_1`   | `Sound0`    |
| `MEDIPACK` / 12     | `AMMO_ID_MEDIPACK`      |       10005 |     2 | 255,128,0 | 255,255,0 |           0 | `104_01_1`   | `Sound0`    |
| `PROXIMITYMINE` / 7 | `AMMO_ID_PROXIMITYMINE` |       10001 |     2 | 255,128,0 | 255,255,0 |           0 | `136_01_1`   | `Sound0`    |

`[pending]` The meaning of the float (stored in the ammo record's extra field)
is not established; it is loaded but no confirmed gameplay consumer was found
in the weapon path. Every ammo record carries the same `Sound0` final token;
its use is also unconfirmed. `AMMO_ID_44` is defined and appears once as a
world pickup in level 14, but no `WeaponConfig` record uses calibre 44.
`AMMO_ID_1000` is the calibre for LAW 80 while the ammo display name token is
`<1000>`, and Dragunov uses the synthetic calibre 10004 with a `<12>` display
token; do not infer display names from calibre numbers.

### Player tuning script

`[corpus]` `humanplayer/humanplayer.qvm` executes four definition calls:

- `DefineHumanPlayerGeneral` receives 43 numbers: movement scale and forward,
  vertical and side speed scales, fall scale/height/tick/sound parameters,
  17 movement tuning values and additional aim/input tuning values. These
  populate movement and weapon-feel calibrations, not weapon-specific combat
  stats.
- `DefineHumanPlayerWeaponCycle` lists 18 weapon ids in cycle order:
  Knife, Glock, Colt, Desert Eagle, Uzi, Uzi x 2, MP5SD, M16A2, AK47, SPAS12,
  Jackhammer, Dragunov, Minimi, Grenade, Flashbang, Proximity Mine, RPG18,
  Medipack. Binoculars are absent from the cycle and are handled by the
  temporary binocular swap path.
- `DefineHumanPlayerWeaponCategory` defines nine categories with counts:
  1 Knife; 3 pistols (Glock, Colt, Desert Eagle); 3 SMGs (Uzi, Uzi x 2,
  MP5SD); 3 rifles (M16A2, AK47, Minimi); 2 shotguns (SPAS12, Jackhammer);
  1 sniper (Dragunov); 3 throwables (Grenade, Flashbang, Proximity Mine);
  1 RPG18; 1 Medipack. These map to nine action-selection input groups.
- `DefineHumanPlayerAmmoLimit` sets limits for five calibres only:
  12 ga 32, .357 32, 5.56 200, 7.62 128 and 9 mm 196. Other calibres are left
  with the default unlimited slot limit (`-1`) unless another path sets one.

## Inventory, pickups and switching

### Actor ammo table and initial loadout

`[recon]` Every human actor carries a 32-slot ammo table at a fixed actor
offset, initialised with `{ammoId=-1, amount=0, limit=-1}` entries. Adding ammo
finds or appends the calibre slot, adds the signed amount and clamps it to 0
and to the slot limit when the limit is not `-1`. Player creation applies the
five limits from `humanplayer.qvm`.

`[corpus]` Mission loadouts are represented as child tasks under
`HumanPlayer`:

- `Gun`, `GunMP5SD`, `GunM16A2`, `GunDRAGUNOV`, `GunSPAS12` carry an `ID`
  weapon enum and a `Slot` integer.
- `Binocular` is a child weapon task in every level.
- `AddAmmo` carries an `ID` ammo enum and an `Ammo` count; its initialisation
  evaluates the ammo item and adds it to the owner's ammo table.
- `[recon]` A newly created gun task starts in the uninitialised-clip sentinel
  state (`-2`), which the first gun update converts to `Rounds/Clip`. Thus a
  mission weapon starts with a full magazine even when no `AddAmmo` is present;
  `AddAmmo` supplies the reserve. `[pending]` The exact semantic of the mission
  `Slot` field is not confirmed by the recovered selection path.

`[corpus]` Per-level player starting loadouts and reserve additions:

| Level | Starting player weapons                               | `AddAmmo` reserve additions                                    |
| ----: | ----------------------------------------------------- | -------------------------------------------------------------- |
|     1 | Binocular, MP5SD, Glock, Knife                        | 919 × 49                                                       |
|     2 | Binocular, Knife, Glock, MP5SD                        | 919 × 49                                                       |
|     3 | Binocular, MP5SD, Glock, Knife                        | 919 × 120                                                      |
|     4 | Binocular, Dragunov, MP5SD, Grenade, Knife            | Dragunov × 30, Grenade × 2, 919 × 60                           |
|     5 | Binocular, Glock, Knife, M16A2                        | 556 × 40, M203 × 3, 919 × 17                                   |
|     6 | Binocular, Knife, Glock, MP5SD                        | 919 × 256                                                      |
|     7 | Binocular, Knife                                      | none                                                           |
|     8 | Binocular, Desert Eagle, Knife, Grenade, Dragunov     | Grenade × 2                                                    |
|     9 | Binocular, M16A2, Medipack, Knife, Flashbang, Grenade | 556 × 180, M203 × 5, Medipack × 50, Flashbang × 2, Grenade × 2 |
|    10 | Binocular, Glock, Knife, M16A2                        | 919 × 200, 556 × 30, M203 × 5                                  |
|    11 | Binocular, Glock, Knife, Grenade, MP5SD               | 919 × 120                                                      |
|    12 | Binocular, Glock, Knife, MP5SD, Dragunov              | 919 × 49                                                       |
|    13 | Binocular, Glock, Knife, M16A2, Dragunov              | 556 × 40, 919 × 17, Dragunov × 10, M203 × 2                    |
|    14 | Glock, MP5SD, Knife, Medipack, Dragunov, Binocular    | 919 × 64, Medipack × 100                                       |

`[corpus]` The player weapon mix is not monotonic across levels: level 7 includes
only Binocular and Knife as starting weapons, while level 14 starts with a
medipack and Dragunov. The special weapon wrappers are used for player MP5SD,
M16A2, Dragunov and Binocular tasks; generic `Gun` wraps the other player
weapons.

### Pickup tasks and collection

`[corpus]` + `[recon]` Four world pickup families exist:

- `GunPickup` has position, orientation, `ID` enum expression and model derived
  from the weapon definition. Collection tests the player against the pickup's
  scaled radius with a minimum radius of 2867.2 engine units (about 0.7 m) and a
  vertical delta limit of 4096 units (1 m). On collection it notifies the
  collector's gun-pickup handler, marks the pickup picked up and posts
  `PICKEDUPWEAPON` followed by the weapon's label token.
- The player handler ignores the request when pickup is locked. If the player
  already owns a weapon with the same weapon id, it adds the pickup amount to
  that weapon's ammo calibre slot; otherwise it attaches/creates the weapon
  task for the player. Both paths play the `weaponpickup_1` notification/sound.
- `AmmoPickup` evaluates an ammo enum expression, loads the ammo record's pickup
  model, and on collection adds the ammo amount to the collector's ammo table
  through the same pickup handler and `weaponpickup_1` sound. The status-screen
  ammo-pickup path uses the same minimum radius/height bounds and shows the
  `PICKEDUPAMMO` status message with `STATUSSCREEN:ammo.spr`.
- `GenericPickup` is a scripted use/interaction pickup and `AddAmmo` is a
  non-world child task that immediately applies ammo to its human owner.
- `Medipack` appears both as a `GunPickup` weapon id and as an `AmmoPickup`
  `AMMO_ID_MEDIPACK` item; the player loadout also carries a `Gun` task for the
  medipack plus a medipack `AddAmmo` task.

`[pending]` One level-1 `GunPickup` has an empty `ID` field in the extracted
data; its intended script expression or fallback should be checked before
implementing strict pickup validation. Pickup task counts below cover static
mission tasks only, not script-spawned pickups from level scripts.

### Weapon selection and switching

`[corpus]` + `[recon]` The player has two complementary selection routes:

1. **Cycle input**: advances or reverses through the 18-entry
   `DefineHumanPlayerWeaponCycle` list, skipping child weapon tasks that are
   absent or not selectable.
2. **Nine category action slots**: each action slot selects a category from
   `DefineHumanPlayerWeaponCategory`; repeated presses advance a per-category
   cursor to the next owned weapon in that category. Selecting a group resets
   the cursor when the group changes.
3. **Binocular temporary swap**: while the binocular/aim control is active and
   the player is not locked, the active weapon slot swaps to the `Binocular`
   child task and restores the previous weapon when the control is released.
4. **Auto-selection**: empty weapons are skipped or auto-switched by the ammo
   check state; `Is weapon selectable when empty` is false for grenades,
   flashbang and proximity mine and true for the other configured weapons.

`[recon]` A weapon switch enters a lower/switch state, drives aim ranges down,
installs the pending weapon task into active weapon slot 0, raises the new
weapon's aim ranges, and returns to control only when the switch completes.
The `Slot` field on mission weapon tasks and the exact mapping of action input
slots to the nine categories remain medium confidence until playtest.

## Firing, cadence, spread, recoil and reloading

### Shared firing handler

`[corpus]` + `[recon]` All gun-like weapon tasks share a core firing path. On a
human attach/update event the weapon task receives the trigger/action state,
weapon aim/transform context and actor flags. The firing path:

- Suppresses firing during cooldown or when the magazine loaded count is zero.
- Computes shot cooldown ticks as `round((60 / Rounds/Minute) * 30)` at 30 Hz.
  For example 400 RPM gives 5 ticks (about 0.167 s), 700 RPM gives 3 ticks,
  50 RPM gives 36 ticks and 1200 RPM gives 2 ticks.
- Uses `Maximum Rounds/Burst`: when below 2, each trigger pulls a single shot
  and randomly chooses one of the two configured fire samples; at 2 or more it
  starts the configured loop sample and stops it/plays the loop-end sample when
  firing stops. The gun task keeps separate timers/levels for the loop and end
  sample.
- Decrements the loaded magazine counter once per trigger pull (not once per
  pellet) and loops `Bullets/Round` times to dispatch pellet rays; shotguns
  therefore emit 30 rays per shell with the same damage factor. `[pending]`
  Confirm whether multiple pellets hitting one human stack additively or are
  capped/deduplicated by the hit event.
- Chooses the spread cone from `Minimum random spread` for the first four shots
  since trigger start and `Maximum random spread` from shot five onward. Each
  bullet gets a random direction inside a circular cone (random radial scale
  and random angle around the weapon aim basis); the shot's counter increments
  after each trigger.
- Spawns the configured casing model at the weapon's model attachment point
  when a casing model exists and the gun is owned by the local player. The
  casing task gets a placement, offset and transform and random Euler
  orientation; its update applies gravity/physics and renders through its
  model resource. `[pending]` Confirm whether AI guns intentionally omit
  casings or whether local-player ownership is simply the relevant branch in
  the recovered path.
- Emits the configured firing sound, the human action/alert event, and the
  AI gunshot event with the weapon's `AI Detection Event Range` (30 m normal,
  1 m silenced). The gunshot event uses the shooter team as owner and the
  weapon detection range.

### Recoil and view kick

`[recon]` A successful trigger pull requests a view change:

- Fixed X/Z degrees plus a random contribution from the configured random
  X/Z degrees. The random point is sampled uniformly in a unit disk
  (`(rand-0.5)*2` pairs, rejected outside radius 1), then scaled by the
  random X/Z values.
- The human task attach pipeline receives the extra view offsets and smooths
  them into the view aim/recoil fields with a 0.9 decay factor per tick.
- `UpdateHumanTaskAimAndCollision` applies the accumulated aim yaw/pitch plus
  sway/noise and collision offsets to the view-model transform. Recoil and
  aim offsets therefore affect both the visual view-model and the fired ray
  basis; the initial shot uses the current view basis plus spread, and the
  next shot sees the accumulated kick.

The final recoil values are in the weapon table above: for example AK47 has
fixed 1.1°/-0.45° and random 0.3°/-0.25°, Glock 1.4°/0° and 0.4°/0°, Dragunov
3°/0° fixed with no random kick, SPAS12 11° fixed kick, and Colt Anaconda 6°
fixed plus 0.6° random.

### Reload and ammo-state handoff

`[recon]` The gun task owns two distinct counters: the magazine loaded count
(initialised from the seed sentinel to `Rounds/Clip`) and the actor's reserve
amount in the calibre slot. The weapon's flag-event handler implements reload
transfer:

- With flag 0 it computes the difference between magazine capacity and current
  loaded count, transfers the smaller of that difference and the actor's
  reserve into the magazine, and subtracts the transferred amount from reserve.
- With a non-zero flag it fills the magazine directly to capacity. The player
  passes the `UnlimitedAmmo` switch value here; AI soldier animation callbacks
  invoke the flag event with 1 on reload/weapon-animation completion.

`[corpus]` Each weapon config has a `Reload Time` field (mostly 2 s, 1.8 s for
MP5SD, 5 s for T80/APC), but the recovered player/AI paths are driven by
animation clip completion and flag events rather than by reading that field.
`[pending]` Find any direct consumer of `Reload Time`; if none exists, keep it
as data/display metadata and use animation timing for parity.

`[corpus]` The player weapon state machine has 13 action states in the
script/configuration table: idle, control/selection, trigger, effect/script
event, switch/lower, ready/raise, fire, grenade/throwable draw, ammo check,
burst, reload/use, weapon action, and guns-dry. The main body state machine has
49 states covering locomotion, stances, interactions and death; weapon clips
are mapped through per-weapon `StandAnim`, `MoveAnim`,
`FireAnim1..3`, `ReloadAnim` and upper-body clip fields.

`[recon]` Practical state flow:

- Control state checks the active weapon task's state and ammo, handles special
  weapon types by type/flags (grenade draw, medipack use, proximity mine use,
  M16 M203 alternate fire, binocular swap), and dispatches to trigger, effect,
  reload/use, burst, switch or guns-dry.
- Trigger/effect state consumes a trigger request, plays the fire animation
  track, dispatches the firing event, and returns to control when the
  animation/action completes.
- Burst state repeats fire events while trigger/action flags persist, then
  transitions to ammo check when the weapon reports empty output.
- Ammo check either transfers reserve to the magazine through the flag event or
  selects the next weapon when reserve is empty; the HUD and aim state wait for
  the switch.
- Reload/use state plays the configured reload/use bone track and returns to
  control; medipack uses the same generic path with the medipack ammo check
  before entering the use state.
- Guns-dry state handles an empty-weapon trigger attempt and plays the dry
  action before returning to control.
- Switch state lowers the current weapon, swaps the active weapon child into
  slot 0, raises the new weapon, and only then resumes control.

`[pending]` The exact player timing of the flag-event refill relative to the
reload animation and the AI reserve/limit behavior are medium-confidence. The
AI path invokes flag 1, which fills the magazine without subtracting reserve;
confirm whether AI soldiers are intentionally given unlimited reserve or
whether the shield is a reconstruction artefact.

## Projectile/hitscan resolution, impact and damage

### Ray query and projectile types

`[corpus]` + `[recon]` `TASKTYPE_GUNSHOT` is an instant ray/hitscan task with
a bounded inline set of ray entries, tracer/projectile render entries and
projectile render slots. Each shot entry has an origin, direction, remaining
range derived from `Effective Range of Weapon` converted to engine units (4096
units per metre), penetration energy from `Penetration Power`, and a counter
for tracer segments. Each update advances the ray through the scene with a
segment query against scene geometry/objects using the object hit event. The
task can process multiple hits along one ray (penetration) and a single
ricochet bounce.

Separate projectile/special task types handle:

- `TASKTYPE_GRENADE` for thrown grenades and flashbangs (physics, fuse, bounce,
  explosion/flashbang effect).
- `TASKTYPE_MISSILE` for T80/APC/LAW 80 rockets and vehicle missile weapons.
- `TASKTYPE_MINE` for placed proximity mines.
- `TASKTYPE_KNIFESTAB` for the knife stab trace.
- `TASKTYPE_GUNSHOT` for all bullet-firing firearms including shotguns, M203
  rounds? `[pending]` M203 uses its own M203 task created by the GunM16A2
  event, not the generic GunShot ray path.

`[recon]` When a ray hits, the task invokes the hit task's object-impact event
with an impact context containing the query result, impact direction/hit
location, source/weapon metadata and a damage factor. For human targets this
is the damage handler; for world/static/bone targets it triggers material
impact handling. The same impact is also passed to the material event system
to choose impact sound, particle sprites and bullet-hole/dent decals.

### Material table and impact effects

`[corpus]` `material/material.qvm` defines 24 active game materials at indices
0..23: Air, Ground, Water, Wood, Carton, StrongMetal, NormalMetal, SoftMetal,
Flesh, BloodyFlesh, Textiles, Concrete, Runway, Rug, Glass, Plastic, Porcelain,
Rubber, Fence, Gravel, Snow, HumanCollision, MetalLadder and MetalFence. Each
material definition supplies walk/land/rain surface sounds, a list of bullet
impact sounds/sprite names, bullet-hole and dent textures/model names, and
numeric bullet-response fields (penetration/ricochet tuning). The
`DefineQMaterial` companion supplies six render/material values per active
material.

`[recon]` Impact handling selects one of the material's impact sound names
positionally, starts the sound at the hit point, chooses the bullet-hole/dent
texture and impact sprite/model, and creates a short-lived effect task. The
material event also spawns impact particles; concrete-style materials use
small dust/explosion-like sprites, and flesh materials use blood sprite
effects. A global impact-sound cooldown (random 6..11 ticks) throttles repeated
material impact sounds; ricochet playback is separately throttled with a
similar random cooldown and picks one of four `riccochet` samples.

`[recon]` Ricochet and penetration in the ray loop compare the weapon's
penetration energy/`Penetration Power` against a per-material threshold and a
surface-angle-based ricochet chance. A ray can reflect once when the angle and
probability pass; penetration can continue the ray past a surface when energy
exceeds the threshold and the target is passable, otherwise the ray stops.
The final material-impact event receives a pass flag that can suppress a decal
on pass-through/ricochet. `[pending]` The exact pairing of the material numeric
fields to penetration threshold vs ricochet angle, the pass-through rules for
task/object hits versus static surfaces, and the `GUNSHOTMISS` generation
conditions remain medium confidence and need direct verification.

`[recon]` Bullet holes are decal tasks attached to the hit surface/model. Their
geometry is built from the model transform and a four-corner probe against the
scene; decals occluded by intervening geometry are rejected or clipped. The
bullet-hole system maintains pools and removes destroyed decals; exact pool
size and lifetime are `[pending]`.

`[recon]` Tracer/projectile rendering draws line/quad segments using the firing
ammo record: start/end RGB values are normalized by 255 into the segment
gradient, and the record's render flag enables the render entries. Tracer
segments are generated by projecting sampled points from the ray's projectile
state to screen space in post-update; this is a visual representation of the
instant ray path, not delayed physical bullet travel.

### Weapon model effects

`[recon]` Weapon models can own child effect tasks:

- `GunFlame`, `GunClip` and `GunMovingPart` are model-effect task types with
  shared script/model/scene event handlers, used for model-attached
  weapon animation effects (muzzle/flame, clip and moving parts). The exact
  per-weapon sprite/model binding is not fully reconstructed `[pending]`.
- `GunCasing` tasks are spawned by the firing path with the weapon's casing
  model, placement, offset and transform; they fall/render as scene objects.
- `GunCABarrel` and `GunCAClip` are model-event tasks used by weapon
  animations. The recovered event handler for the Colt-style model event type
  5 spawns six casings at successive model bone points with an orientation
  offset and swaps the weapon model to `101_02_1`; event type 6 swaps to
  `101_05_1`. Other weapon animation events use the same mechanism for
  per-weapon moving/barrel models.
- The `Gun` task itself maintains a child dispatch list and exposes model
  attach/bone-point callbacks used by firing, casing placement and the HUD.

## First-person view, camera and view-model presentation

`[recon]` Every human task owns a `HumanView` runtime helper object storing the
view target/position block and aim transform. The view logic:

- Builds a target point at the actor's eye height: standing targets add 2826.24
  engine units (about 0.69 m), crouched/locked targets add 1433.6 units (about
  0.35 m), above the actor origin.
- Applies aim yaw/pitch, sway/noise, recoil offsets and a look-down/sway term
  from the current weapon/action state, then builds the view transform.
- Integrates wall/roof collision: it traces the view-model target against the
  scene and pulls the weapon back by a small margin when blocked, and checks a
  roof/ceiling probe for aim shift. This prevents the first-person weapon from
  clipping walls or ceilings while preserving aim.
- Advances the human bone rig, fires animation trigger events at model bone
  positions (which drive reload/model/effect events), and updates the
  view-model model item's position and bounds.
- For the local player render path, renders the human rig and the active weapon
  child when no computer/terminal task is active; the weapon child supplies its
  model, muzzle/flame/clip/moving-part children and firing animation state.

`[recon]` The renderer has a special projection context for rigid model
sections at detail level 0: it derives viewport layer bounds/aspect and a
separate active projection scale before drawing, then restores the prior context.
This is the first-person/view-model projection path that keeps the held weapon
and HUD-aligned view-model geometry out of the normal world clipping/projection
path. Exact depth/z-bias and layer math need verification against playtest
`[pending]`.

`[recon]` The local player uses the same weapon rendering/attachment path as
other humans but with first-person visibility rules: the local actor's body
render is managed by the view path, while the active weapon task/model is
rendered from the HumanView attachment transform. The view-model transform is
also used for aim/collision and as the origin of the firing orientation basis.

## HUD, audio, animation and event integration

### HUD

`[corpus]` + `[recon]` The gun HUD is driven from the active weapon record and
the current gun task phase:

- Weapon label is loaded from localized resource
  `weapons/strings/<weapon record name>`, falling back to the record name when
  the resource is absent. The label is drawn at the lower-right HUD anchor.
- Weapon icons are mapped by numeric weapon id to HUD resource slots; the
  recovered table covers ids 1, 3, 4, 5, 6/13, 7, 8, 9, 10, 11, 12, 14, 15,
  16, 18, 19, 21 and 42 (some heavy/vehicle ids have no icon slot).
- `Ammo Display Type` selects the ammo widget: `NONE` draws no ammo count,
  `NORMAL` draws a plain count, `CLIP` draws count plus clip/progress icon with
  alpha driven by loaded/capacity phase, `BARREL` draws count plus a bar quad,
  `SHELL` uses the secondary/shell ammo layout with icon, and `GRENADE` uses the
  alternate count layout. The M16A2 GunM16A2 task additionally draws the M203
  ammo count on the status screen.
- `Sight Display Type` `CROSSHAIR` draws the centered crosshair sprite; `NONE`
  suppresses it for knife/medipack.
- A horizontal separator line, weapon label and icon share the lower-right
  anchor. The gun task phase (`loaded` vs capacity) also drives the reload /
  weapon progress bar alpha and icon in the HUD.
- The Dragunov scope replaces the normal status overlay with four border quads
  and horizontal/vertical guide sprites (`snipersight.spr`,
  `snipersight_x.spr`, `snipersight_y.spr`).
- The binocular overlay child renders zoom/FOV guide rings, a tick scale,
  target markers for visible human tasks (up to a bounded target list, with
  colour/fade/scale state) and the localized range readout from
  `weapons/strings/Binoculars/range`, switching metric/imperial with the
  national/language setting.
- Player damage feedback includes a red gradient/vignette overlay with four
  directional timers, a recoil/zoom kick, blood particles, and weapon/health
  status messages; the status screen renderer also draws the health/status bar
  when active.
- Pickup and status messages use `PICKEDUPWEAPON`/`PICKEDUPAMMO` logic and the
  `weaponpickup_1` sound; the status-screen ammo path also draws the ammo
  sprite.

`[pending]` Exact icon resource mapping, localization resolution and HUD
layout coordinates are not all recovered; implement the widget contract from the
data-driven display type first and use playtest for exact pixel parity.

### Audio

`[corpus]` + `[recon]` Weapon audio is data/event driven:

- Fire samples come from the weapon config: a single sample chosen randomly for
  low-burst weapons, or a loop sample plus loop-end sample for automatic
  weapons.
- Impact sounds are selected per material and position; a separate ricochet
  sample pool and cooldown layer plays on ricochets.
- Weapon/ammo pickup plays `weaponpickup_1`; weapon drop physics uses
  `weapondrop_01`/`weapondrop_02`.
- Special weapon sounds observed in the recovered path include
  `grenade_tick_1`, `grenade_bnc_1` (grenade bounce), `m203_launch_1`,
  `proxy_arm`, `bin_zoom_1`, `explo_proxy`, `explo_02_m`, `knife_1`,
  `knife_2`, `punched_01`/`punched_02` (melee hit), and player hit/variant
  sounds (`player_hit_*`, `player_xplhit_1`).
- AI detection events use the same fire event producer but a shorter radius for
  silenced weapons; see research #165 for the AI event filters and responses.

`[pending]` Reload-specific sound names and per-weapon animation trigger names
were not exposed as weapon-config fields; they likely come from animation
trigger tables or model effects. `[corpus]` The final ammo token `Sound0` is
also not a confirmed playable sound reference.

### Animation and event model

`[corpus]` Weapon animation ids are per-weapon data fields. The base human state
machine has 49 states and the weapon state machine has 13 states. The recovered
runtime uses event slots for:

- Human attach/update: passes view-model position/transform and input flags to
  the active weapon, receives firing/recoil output.
- Weapon script/event slots: configure from script, place from owner, spawn
  projectiles, fire, reload/flag event, query ammo state, spawn pickups, model
  events.
- Animation triggers: fire model/weapon events at bone/trigger positions during
  clips, including reload refill/use completion and barrel/clip/model swaps.
- Human object event: target takes bullet/explosion/melee damage and produces
  blood/hit feedback; player/NPC damage handlers accumulate directional/health
  state and trigger death.
- Material/impact event: world hit selects sound, particles, decals and optional
  material response; gunshot effect task carries the hit context.
- AI detection/human action events: gunshot, damage and flashbang/grenade events
  inform AI; research #165 documents those filters.
- HUD/status event: draws active weapon label/icon/ammo/crosshair/progress or
  scope/binocular overlay.

`[recon]` The player and AI share this event/task vocabulary. The main
difference is who drives the input: the player state machine reads input action
flags and weapon cycle/category input; AI scripted combat drives action
channels/animation events and invokes the same firing and reload task paths.

## NPC weapon usage

`[corpus]` Four human-soldier task types are registered (`HumanSoldier`,
`HumanSoldierFemale`, `HumanSoldierRPG`, `HumanSoldierPistol`), though shipped
missions contain 692 `HumanSoldier`, 5 `HumanSoldierFemale` and 1
`HumanSoldierRPG`; `HumanSoldierPistol` has no mission instances. All derive
from the shared Human base task and can own child weapon tasks.

`[corpus]` NPC soldiers carry the same weapon child task classes as the player:

- Generic `Gun` is used for most NPC weapons, including AK47, Uzi, Minimi,
  Desert Eagle, Jackhammer, Glock, Colt, grenades and flashbangs.
- Specialized wrappers appear on some NPC children: `GunSPAS12` (44),
  `GunDRAGUNOV` (15), `GunM16A2` (11) and `GunMP5SD` (3).
- Across all missions, NPC-carried weapon children total 725 submissions:
  AK47 447, SPAS12 75, grenade 48 plus 3 with a trailing-space ID,
  M16A2 48, Uzi 36, flashbang 23, Dragunov 15, MP5SD 13, Minimi 6,
  Desert Eagle 4, Jackhammer 2, Glock 2, Binoculars 1, RPG18 1 and Colt 1.
  Some soldiers carry a primary plus a grenade/flashbang secondary.
- NPC soldiers use the same `HumanView` attach pipeline, same aiming/weapon
  animation events and same firing/ray/damage pipeline. AI combat chooses when
  to fire and when to invoke reload/weapon animations; `GunSPAS12` has a
  dedicated four-stage shell-reload event that queries weapon attachment bone
  points, checks target alert state, moves one shell from reserve to the loaded
  round per stage, and finishes with a completion flag.
- `HumanSoldier` animation state callbacks invoke the weapon flag event on
  reload/weapon-completion transitions; `HumanSoldierPistol` and
  `HumanSoldierRPG` have their own animation tables and similarly call the flag
  event on reload/completion states.
- AI soldiers use the same detection events and damage handlers as the player;
  their death animation/corpse state is owned by the soldier animation state
  machine. A soldier's active weapon task is bound into the shared actor
  weapon slot so the gun/AI/event code does not need separate per-weapon code.
- Stationary guns are a separate task type (`StationaryGun`) with a weapon id
  (`WEAPON_ID_M2HB` in shipped missions), holder model, yaw/pitch limits and
  ammo count. Level 14 also has 9 `AIStationaryGunHolder` tasks; research #165
  covers the AI gunner activation/status path.

`[pending]` NPC reserve accounting, AI ammo limits and the intended reload
timing need direct verification; the recovered AI flag-event path fills the
magazine directly rather than consuming an AI reserve slot, and no explicit AI
ammo-limit setup was found in the mission tasks.

## Special weapon behaviour summary

| Weapon/system                               | Behaviour and data-driven parameters                                                                                                                                                                                                                                                                                                                                                                                                 |
| ------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Glock / Colt / Desert Eagle                 | Generic `GUN` task and `GUNSHOT` ray. Glock 17-round clip/400 RPM; Colt 6-round barrel display/60 RPM/6° fixed kick/no casing; Desert Eagle 9-round clip/250 RPM/penetration 2. All use pistol body/upper-body animations and `crosshair` sight.                                                                                                                                                                                     |
| MP5SD                                       | `GUNMP5SD` task, silenced detection range (1 m), 32 clip/700 RPM, small spread, extra zoom min FOV 60°. Aim event transitions player aim FOV and plays zoom sound; recovered source uses a `Zoom: Min FOV` lookup that needs correction to the retail tag `Zoom - Min FOV`.                                                                                                                                                          |
| Uzi / Uzi x 2                               | Generic `GUN`; Uzi 32 clip at 680 RPM, Uzi x 2 64 clip at 1200 RPM, wider spread, a distinct gun model; both use 9 mm ammo and generic shot effects.                                                                                                                                                                                                                                                                                 |
| M16A2 + M203                                | `GUNM16A2` task, 20 clip at 500 RPM, 5.56 ammo, penetration 2, spread 3/10, range 300 m. Alternate action consumes one `AMMO_ID_M203` (or unlimited-ammo bypass), launches an M203 projectile with 270 km/h muzzle velocity, 5 m explosion radius, 1 m activate radius, model `108_05_1` and `m203_launch_1` sound; M203 updates with velocity damping/gravity, smoke trail and overlap explosion; status screen displays M203 ammo. |
| AK47                                        | Generic `GUN`, 7.62 ammo, 32 clip at 650 RPM, damage 0.3, penetration 2, asymmetric fixed/random recoil. The most common NPC weapon.                                                                                                                                                                                                                                                                                                 |
| Minimi                                      | Generic `GUN`, 5.56 ammo, 100 clip at 800 RPM, damage 0.45, range 500 m, higher spread.                                                                                                                                                                                                                                                                                                                                              |
| SPAS12                                      | `GUNSPAS12`, shotgun type, shell display, 7-round clip at 40 RPM, 30 pellets per shot, 0.25 damage per pellet, spread 40°, 11° recoil kick. Dedicated model-event task performs four-stage shell-by-shell reload/attachment animation and reserve transfer.                                                                                                                                                                          |
| Jackhammer                                  | Generic `GUN`, shotgun type, 30 pellets, 0.35 damage, 12 clip at 190 RPM, clip display, no casing model.                                                                                                                                                                                                                                                                                                                             |
| Dragunov                                    | `GUNDRAGUNOV`, rifle type, damage 1, penetration 3, 10 clip at 50 RPM, zero spread, range 1000 m, synthetic calibre 10004, silenced detection range. Aim event adjusts FOV and draws `snipersight*` overlay; extra zoom min FOV 5°.                                                                                                                                                                                                  |
| Knife                                       | `WEAPONTYPE_KNIFE`, no sight/ammo display, damage 0.1, clip -1, `GUN` task with `KNIFESTAB` projectile task. Stab event performs up to three angled scene traces (-15°, -5°, +5°) over a 2 m segment and dispatches target object impact; no gunshot AI detection event (`silenced` range).                                                                                                                                          |
| Hand grenade                                | `WEAPONTYPE_GRENADE`, not selectable when empty, `GUN` task with `GRENADE` projectile task. Player draw/throw state uses `grenade_tick_1`; thrown `Grenade` task models physics, bounce sound/event and fuse; on fuse expiry it selects normal explosion or flashbang from the physics/model mode. Explosion extras: radius 7 m, falloff 4 m, damage factor 1.3.                                                                     |
| Flashbang                                   | Same grenade task family with extras radius 10 m, falloff 15 m, damage factor 1.0. Creates a flashbang effect task, broadcasts the flash event to human tasks, sets player white-out/feedback timer and near-effect hearing ring, and emits the scripted AI flashbang event.                                                                                                                                                         |
| Proximity mine                              | `WEAPONTYPE_PROXIMITYMINE`, not selectable when empty, `PROXIMITYMINE` task with `MINE` projectile task. Item use checks placement overlap against humans/doors/glass/vehicles, spawns a `Mine` task when clear, uses extras arming 3 s, countdown 0.5 s, activation radius 2.5 m, explosion radius 3.5 m and `proxy_arm` sound; mine update arms/detonates and exposes a computer-map marker.                                       |
| Medipack                                    | `WEAPONTYPE_MEDIPACK`, sight none/normal ammo display, clip 3, RPM 220, extra “factor of human max damage to add for each round” 0.01. Player control checks the medipack ammo slot and current health before entering the use path; exact heal timing/amount application is pending.                                                                                                                                                |
| Binoculars                                  | `WEAPONTYPE_BINOCULAR`, sight crosshair/ammo none, extra default FOV 70°, max 90°, min 5°. Child overlay tracks visible human targets, draws markers/ticks/range text and uses `bin_zoom_1`; player swap path temporarily replaces the active weapon task while the binocular control is active.                                                                                                                                     |
| LAW 80 / T80 / APC / MIL / M2HB / SENTRYGUN | Heavy/vehicle/emplacement records. LAW 80/T80/APC use `TASKTYPE_MISSILE` with `Missile - Model` extra `110_02_1`; M2HB/SENTRY/MIL use `GUNSHOT`; `StationaryGun` in missions references `WEAPON_ID_M2HB`, and AIStationaryGunHolder in level 14 links gunner AI to the shared stationary gun path. Exact vehicle/missile launch paths and sentry/vehicle weapon consumers are `[pending]`.                                           |

## Retail corpus inventory

`[corpus]` Counts are for all 14 missions (`location0/level1` through
`location0/level14`) using the mission task tree:

| Measurement                          |                     Count |
| ------------------------------------ | ------------------------: |
| Missions                             |                        14 |
| `HumanPlayer`                        |                        14 |
| `HumanSoldier`                       |                       692 |
| `HumanSoldierFemale`                 |                         5 |
| `HumanSoldierRPG`                    |                         1 |
| Total human/non-player soldier tasks | 698 soldiers + 14 players |
| `Gun`                                |                       684 |
| `GunSPAS12`                          |                        44 |
| `GunDRAGUNOV`                        |                        20 |
| `GunM16A2`                           |                        15 |
| `GunMP5SD`                           |                        11 |
| `Binocular`                          |                        14 |
| `GunPickup`                          |                       109 |
| `AmmoPickup`                         |                        71 |
| `AddAmmo`                            |                        27 |
| `GenericPickup`                      |                         9 |
| `StationaryGun`                      |                        20 |
| `AIStationaryGunHolder`              |                         9 |
| Weapon definition scripts            |                        24 |
| Ammo definition scripts              |                        14 |
| `WeaponConfig` records               |                        24 |
| Material definitions                 |                        24 |

`[corpus]` World pickup counts across the 14 missions:

- `GunPickup` ids: grenade 40, proximity mine 16, medipack 14, flashbang 10,
  RPG18 8, Uzi x 2 5, Minimi 3, M16A2 3, Uzi 2, Dragunov 2, Jackhammer 2,
  Desert Eagle 1, SPAS12 1, Colt 1, plus one level-1 empty-ID pickup. Level 4
  contains no `GunPickup` or `AmmoPickup`; level 9 has no `GunPickup`.
- `AmmoPickup` ids: medipack 17, M203 15, 919 11, 556 8, proximity mine 8,
  12 ga 7, grenade 3, .357 1, .44 1.
- `StationaryGun` is present in levels 4 (1), 6 (2), 7 (3), 8 (6), 9 (2),
  11 (4) and 12 (2); its `Weapon ID` is `WEAPON_ID_M2HB`. Level 14 is the only
  mission with `AIStationaryGunHolder` (9).
- `GenericPickup` tasks are 9 in total; `AddAmmo` is 27 and appears in every
  level except level 7 (and level 9 has five).
- Every level has one `HumanPlayer` with one `Binocular` child; level 1 has
  the player plus 29 soldiers, while level 14 has 99 soldiers and the most
  pickups (29 `GunPickup`, 18 `AmmoPickup`).

`[corpus]` The NPC carried weapon distribution is dominated by AK47 (447),
SPAS12 (75), grenade (48 plus 3 with a trailing-space ID), M16A2 (48), Uzi
(36) and flashbang (23); specialized wrappers are used for 44
`GunSPAS12`, 15 `GunDRAGUNOV`, 11 `GunM16A2` and 3 `GunMP5SD` NPC children.
This confirms that a mission AI runtime must load weapon definitions and gun
behavior for all soldier weapons, not only the player's starting weapons.

## Implementation consequences for IGIX

1. **Typed configuration loading**: add parsers/data models for
   `weapons/*/weapon.qvm`, `weapons/weaponconfig.qvm`, `ammo/*/ammo.qvm`,
   `humanplayer/humanplayer.qvm` and `material/material.qvm`. Load weapon seeds
   first, then apply the final `WeaponConfig` payload and named `TagItem`
   extras to the matching weapon record, notifying the configured special
   task/projectile types. Keep all values in one canonical weapon/ammo/material
   table and preserve origin/override diagnostics.
2. **Mission weapon and pickup schemas**: project `Gun`, `GunMP5SD`,
   `GunM16A2`, `GunDRAGUNOV`, `GunSPAS12`, `Binocular`, `AddAmmo`,
   `GunPickup`, `AmmoPickup` and `GenericPickup` tasks (including enum
   expressions and preserved raw values) alongside the existing `HumanPlayer`,
   `HumanSoldier*`, `StationaryGun` and `AIStationaryGunHolder` projections.
   Add explicit failure diagnostics for missing scripts, unknown weapon/ammo
   ids and malformed declarations.
3. **Actor inventory and weapon task model**: implement the 32-slot actor ammo
   table with limits, mission child weapon/`AddAmmo` setup, full-magazine
   initialisation, pickup collection/attachment, and the 18-entry cycle, nine
   category groups and temporary binocular swap. Keep the mission `Slot` field
   lossless until its consumer is confirmed.
4. **Shared weapon runtime**: implement one deterministic 30 Hz firing task for
   all firearms plus special task behaviours for MP5SD zoom, Dragunov scope,
   M16 M203, SPAS12 shell reload, knife stab, grenades/flashbangs, proximity
   mines, medipack, binoculars and stationary/vehicle weapon tasks. Drive
   cadence, clip, burst, spread, recoil, penetration and casing from the loaded
   values; do not duplicate a Rust weapon table by hand.
5. **Projectile/scene service**: provide scene ray/segment queries against
   terrain, static objects, bone/model bounds and human tasks; dispatch damage
   and material impact events; implement material sound/sprite/decal lookup,
   ricochet/penetration rules, bullet-hole occlusion decals and tracer render
   data using ammo colours/flag.
6. **First-person view and presentation**: implement the `HumanView` target
   point, eye heights, aim/recoil/sway, wall/ceiling collision pullback, per-human
   animation/event integration and view-model projection. Render the active
   weapon child, model effects, casings and first-person HUD/scope/binocular
   overlays through the render boundary; keep gameplay free of Bevy.
7. **HUD/audio/feedback**: drive weapon label/icon/ammo mode/crosshair/reload
   progress from weapon and task state, special scope/binocular/M203 overlays,
   pickup messages, directional damage vignette, hit/blood effects and weapon/
   impact/ricochet sounds through the event boundary. Use centralized event
   dispatch so player and AI consume the same notifications.
8. **AI integration**: let AI soldiers use the same weapon task classes,
   definitions, firing/ray/damage code and animation event hooks; bind the
   selected weapon child to the shared actor slot, allow stationary gun holders
   to drive `StationaryGun` tasks and relay gunshot/damage/flashbang/grenade
   detection events into the AI event bus from research #165.
9. **Tests and parity evidence**: add synthetic QVM fixtures for the weapon/ammo/
   material schemas, override precedence, TagItem extras, player limits/cycle/
   categories, inventories, pickup radii, cadence/spread/recoil, reload flag
   events, ray hits/penetration/ricochet, material selection and damage
   accumulation. Add opt-in corpus aggregate tests for the counts above. Use
   maintainer playtest for the medium/pending items and never commit retail
   assets, captures or decompiler data.

## Pending unknowns and open questions

- **Zoom tag spelling and FOV consumer**: retail uses
  `Zoom - Min FOV (degrees)`; reconstructed lookup uses
  `Zoom: Min FOV (degrees)` and fallback 50. The MP5SD/Dragunov zoom formulas
  and exact ease rates are medium confidence.
- **Reload semantics and timing**: `Reload Time` has no confirmed consumer;
  reload/use appears animation/flag-event driven. Player reload-completion
  timing, the internal clip/phase state relative to the HUD, and the AI
  flag-event-1 behavior (fill without reserve decrement) need direct checks.
- **Metadata field consumers**: `Mass of Weapon (grams)`, `Weapon Length`,
  `Barrel Length`, `Weapon Users`, ammo record float, and ammo `Sound0` were
  not tied to gameplay behavior. `AMMO_ID_44` is defined/pickup-spawned but has
  no weapon using calibre 44.
- **Shotgun pellet damage**: each pellet is a separate ray carrying the same
  damage factor; whether multiple pellet hits on one target stack additively or
  are deduplicated/capped is unconfirmed.
- **Material tuning**: exact mapping of material numeric fields to penetration
  threshold and ricochet probability, pass-through rules, material event pass
  flag behavior and `GUNSHOTMISS` emission for misses are provisional.
- **Damage model**: directional/hit-class multiplier values and whether body
  parts/head shots map to separate multipliers were not fully recovered.
  Confirm player/NPC damage accumulation slots, death flags, pickup lock and
  soldier death animation transitions.
- **Grenades/flashbangs**: throw charge/strength formula, player versus NPC
  grenade creation path, explosion radius/falloff/damage formula, fuse duration
  and flashbang whiteout/hearing/AI effect details beyond the event broadcast
  need confirmation.
- **Special devices**: medipack per-round heal application and animation/use
  timing; proximity mine placement collision/cone rules, timer tick units and
  detonation damage; M203 activate radius semantics and projectile collision
  shape; exact `GunFlame`/`GunClip`/`GunMovingPart` per-weapon bindings.
- **View-model presentation**: first-person zero-depth/overlay projection exact
  math, local body visibility, casing lifetime/collision, reload/model animation
  event ordering and HUD layout/localization/sprite mappings need playtest.
- **Heavy/vehicle weapons**: T80, APC, LAW 80, MIL, SENTRYGUN and M2HB
  configuration consumers outside `StationaryGun`/`AIStationaryGunHolder` were
  not traced through vehicle/missile runtime; verify before implementing
  vehicle combat.
- **Mission data quirks**: one `GunPickup` has an empty ID expression; three
  NPC grenade IDs contain a trailing space; `HumanSoldierPistol` is registered
  but unused in missions; the mission `Slot` integer semantic remains
  unconfirmed.
- **Pickup scope**: static mission task counts do not include pickup or weapon
  tasks spawned dynamically by mission scripts; check script-spawned paths when
  implementing mission loading and tests.

## Sources

- IGIX repository at the current main baseline: `docs/adr/`,
  `docs/design/mission-loading.md`, `docs/design/world-assembly.md`,
  `docs/design/viewer-host.md`, `docs/formats/qvm.md`, `crates/igix-mission/`,
  `crates/igix-world/`, `crates/igix-qvm/`, `crates/igix-render/`,
  `crates/igix-host/`, and research #164/#165 reports.
- Retail PC data corpus read only: all 14 `location0/level*` mission task trees,
  `weapons/*/weapon.qvm`, `weapons/weaponconfig.qvm`, `ammo/*/ammo.qvm`,
  `humanplayer/humanplayer.qvm` and `material/material.qvm`. Only aggregate
  counts, schemas, field values and paraphrased behaviour are reported.
- Direct read-only checks of the retail executable and QVM scripts for startup
  order, weapon/ammo/config record layout, weapon field application, firing
  cadence, recoil, pickup rules, HUD dispatch and special task wiring. No
  executable code, addresses, offsets, raw output or asset files are retained.
- Secondary behavioural reconstruction notes for weapon tasks, gun firing/ray
  effects, human selection/view/aim, pickups, special weapons, HUD and damage
  handlers; treated as nonmatching semantic reconstruction with medium and
  pending items marked above.
- No variation or adaptation of the game was used as evidence. No game assets,
  source excerpts, decompiler identifiers, raw dumps or local environment paths
  are included. The maintainer remains the parity oracle.
