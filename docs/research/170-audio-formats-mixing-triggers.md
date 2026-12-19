# 170: Audio formats, playback, mixing and triggers

## Scope and evidence

This report covers the audio assets, sample and music containers, codecs, sound definitions, playback and mixing rules, music/ambience sequencing, and gameplay triggers used by the retail 2000 PC release of Project I.G.I.

Evidence comes from the retail PC data and recovered engine behavior in the local reference material:

- `common/sounds/sounds.res`, `common/sounds/sounds.qvm`, `menusystem/SOUND/sounds.res`, `screens/intro/*`, and loose `missions/location0/level*/sounds/*.wav` samples.
- Retail mission `objects.qvm` tasks, `common/material/material.qvm`, `weapons/weaponconfig.qvm`, `weapons/*/weapon.qvm`, `physicsobj/*`, `magicobj/magicobj.qvm`, `animtrigger/animtrigger.qvm`, `menusystem/mainmenu.qvm` and `menusystem/ingamemenu.qvm`.
- Recovered audio, task and gameplay behavior from the reference checkouts, treated as behavior evidence rather than source to copy.
- OpenIGI was inspected only as a secondary cross-check; it is an adaptation and is not used for confirmed claims.

No reconstructed source, decompiler identifiers, executable addresses, raw dumps or game assets are reproduced here.

Confidence labels:

- **Confirmed**: measured from retail data, retail script fields, or recovered executable behavior.
- **Inferred**: a consistent reading where a detail is not directly confirmed by retail data or recovered behavior.
- **Pending**: needs playtesting, more data decoding or a still-unrecovered runtime path.

## Summary

- **All shipped audio is ILSF.** Every `.wav` in the retail install is an `ILSF` sample, including archive members, loose mission sounds and the intro/outro movie soundtracks. RIFF/WAVE is not used. A census of 759 samples finds four ILSF storage formats: raw 16-bit PCM (resident or streamed) and 4-bit IMA ADPCM (resident or streamed).
- **Playback is DirectSound plus a game-owned software mixer.** There is no FMOD-style sound bank or middleware. The game creates DirectSound buffers, owns a fixed pool of 32 voices, and performs distance attenuation, panning, frequency/pitch and category scaling itself. DirectSound3D is not used.
- **Sound names are definitions, not file paths.** Retail `sounds.qvm` scripts register groups and three definition kinds: `DefineSound`, `DefineGraph` and `DefineTriggerOnce`. Game code names a logical definition; the definition selects the uppercase bank key plus volume, distances, looping and optional parameter-driven gain/pitch.
- **The mixer is simple and deterministic on paper.** Distance rolloff is linear between minimum and maximum distance in metres; pan is based on the listener-oriented lateral component divided by the sum of both distances; gain and pan both pass through one 10001-entry logarithmic attenuation table; pitch is clamped to 0.5–2.0.
- **There are two active mix buses in recovered audio code: sound effects and music.** Profile speech volume/enable is stored, but no recovered audio path applies it. Windows mixer WaveOut/CD lines are also adjusted for legacy CD-audio handling; actual mission and menu music is ILSF (`game_music`, `menu_music`), not CD audio.
- **Mission and menu music are ordinary ILSF samples.** Each level ships its own `game_music.wav`; the menu archive ships `menu_music.wav`. The game hard-cuts between music states, toggles music with `Game_EnableMusic`/`Game_DisableMusic`, and loops the track.
- **Triggers are mostly data-driven.** `DefineSound`/`DefineGraph`/`DefineTriggerOnce` definitions are selected by weapons, animation triggers, material tables, doors, elevators, vehicles, sirens, cameras, generators and script tasks. Mission data is dominated by `ConditionalSound` cutscene/voice cues, `AmbientArea` beds and `Door` sound fields.

## Audio asset inventory

| Source                              | Entries / size              | Format mix                                               | Sample rates                     | Channels            | Notes                                                          |
| ----------------------------------- | --------------------------- | -------------------------------------------------------- | -------------------------------- | ------------------- | -------------------------------------------------------------- |
| `common/sounds/sounds.res`          | 333 samples, 15,081,765 B   | 333 format 1 (raw PCM)                                   | 22050 ×305, 44100 ×28            | mono 331, stereo 2  | Sound-effect bank; total duration 309.4 s                      |
| `menusystem/SOUND/sounds.res`       | 13 samples, 1,766,902 B     | 8 format 3 (ADPCM), 5 format 1 (PCM)                     | 44100 ×6, 22050 ×7               | mono 12, stereo 1   | UI clicks plus `menu_music`; total duration 39.9 s             |
| Loose mission `level*/sounds/*.wav` | 408 files, 84,770,768 B     | 405 format 2 (streamed ADPCM), 3 format 0 (streamed PCM) | 22050 ×365, 11025 ×12, 44100 ×31 | mono 337, stereo 71 | 362 unique basenames; total duration 5,211 s                   |
| `screens/intro/*.wav`               | 5 sidecar movie soundtracks | 5 format 2 (streamed ADPCM)                              | 44100 ×4, 22050 ×1               | stereo 4, mono 1    | `eidos`, `innerloop`, `intro_eu`, `outro`, `vp`; total 225.2 s |

- **Confirmed**: `common/sounds/sounds.res` stores 333 archived samples in one `IRES` archive, with a directory `NAME`/`PATH` entry pointing at `LOCAL:common/sounds`. `menusystem/SOUND/sounds.res` stores 13 samples under `LOCAL:menusystem/sound`.
- **Confirmed**: the 408 loose mission files contain 362 unique basenames. Fourteen basenames repeat across levels, including `game_music.wav` in all 14 levels (only 10 distinct payloads), `car_01`, `wind_cold_1`, `wind_cold_fx_1/2`, `bird_01..03`, `rain_1/2`, `thunder_1..3` and `machinery_01`.
- **Confirmed**: all 759 samples are 16-bit according to their ILSF headers; there are no 8-bit samples. Listed bits describe decoded output width. ADPCM samples still report 16 bits.
- **Confirmed**: common sound durations range from 0.026 s (`camera_beep_2`) to 10.151 s (`wind_1`); menu sounds range from 0.110 s (`menu_sel`) to 37.974 s (`menu_music`); mission sounds range from 0.390 s to 196.5 s (`game_music.wav` in levels 8 and 13).
- **Confirmed**: `menu_music.wav` is 44.1 kHz stereo ADPCM (format 3), 37.974 s. `game_music.wav` is 22.05 kHz stereo ADPCM (format 2); durations are 48.17–196.51 s depending on level. The longest tracks are levels 8 and 13 at 196.51 s.
- **Confirmed**: `common/sounds/sounds.res` has two anomalous double-extension names: `m2hb_loop.wav.wav` and `m2hb_loop_e.wav.wav`. The base-name rule stops at the first dot, so these still register as `m2hb_loop` and `m2hb_loop_e`.
- **Confirmed**: 20 common bundle samples and 10 loose mission files are not referenced by any `DefineSound` call in the 15 `sounds.qvm` files. All 13 menu samples are also outside those definition scripts.
- **Confirmed**: 18 unique file parameters referenced by common `sounds.qvm` do not resolve to a sample in any retail store: empty string (`alarmsystem_destroyed`), `ALARM_2`, `ALARM_ALL_CLEAR`, `ALARM_PANIC_1`, `BIN_CHANGE_1`, `CAR_02`, `CR_1`–`CR_5`, `EXPLOSION0`, `MAPCOMP_05`, `NATURE_01`, `PLAYER_DEATH_4`, `PLAYER_XPLHIT_2`, `PLAYER_XPLHIT_3` and `WIND_2`. Some of these have logically named definitions, so they are silent unless another path supplies the sample.
- **Confirmed**: 15 common definitions reference sample names that exist only as loose mission files (`BIRD_01..03`, `CAR_01`, `MACHINERY_01`, `RAIN_1/2`, `THUNDER_1..3`, `WIND_COLD_1`, `WIND_COLD_FX_1/2`). They resolve only when the current mission directory supplies those files.

## ILSF container and codecs

Every ILSF file has a 20-byte little-endian header followed immediately by payload at offset `0x14`.

| Offset  | Type      | Meaning                                                                     |
| ------- | --------- | --------------------------------------------------------------------------- |
| `+0x00` | `char[4]` | Magic `ILSF`                                                                |
| `+0x04` | `u16`     | Storage format 0–3                                                          |
| `+0x06` | `u16`     | Decoded bits per sample; 16 in all shipped samples                          |
| `+0x08` | `u16`     | Channels; 1 or 2                                                            |
| `+0x0a` | `u16`     | Reserved/unused; 0 in loose files, `0x1002` in archived common/menu samples |
| `+0x0c` | `u32`     | Sample rate in Hz                                                           |
| `+0x10` | `u32`     | Sample frame count per channel                                              |
| `+0x14` | bytes     | Encoded payload                                                             |

Storage formats form a two-bit pair: low bit selects resident vs streamed, high bit selects ADPCM vs raw PCM.

| Format | Storage and codec                   | Decode requirement                                                 | Shipped use                                                           |
| ------ | ----------------------------------- | ------------------------------------------------------------------ | --------------------------------------------------------------------- |
| 0      | Raw 16-bit PCM, streamed from file  | Read 16-bit little-endian interleaved PCM                          | Three loose mission ambience beds                                     |
| 1      | Raw 16-bit PCM, resident in memory  | Use payload directly as PCM                                        | Common sound-effect bundle and menu click samples                     |
| 2      | 4-bit IMA ADPCM, streamed from file | Maintain per-channel predictor/index; decode nibbles to 16-bit PCM | Mission music, voice/cutscene/ambience files, intro/outro soundtracks |
| 3      | 4-bit IMA ADPCM, resident           | Decode whole sample at load to 16-bit PCM and keep resident        | Seven menu key sounds plus `menu_music`                               |

- **Confirmed**: format 0/1 payload length equals `frameCount × channels × 2` exactly. Format 2/3 payload length equals `floor(frameCount / 2) × channels + 1`; ADPCM files can carry one trailing byte beyond the minimum packed nibble count. Decode by declared frame count and ignore any trailing byte.
- **Confirmed**: ADPCM uses the standard IMA step table (89 entries starting `7, 8, 9, ...`) and the 16-entry index adjustment table `-1, -1, -1, -1, 2, 4, 6, 8` repeated. Stereo is interleaved by channel with high nibble first. There is no block header; the predictor and index start from zero at sample start and must reset at loop/restart points.
- **Confirmed**: format 2/3 samples describe decoded width as 16 bits; the ADPCM decoder always produces 16-bit PCM.
- **Pending**: what `0x1002` in the reserved header word means. It is not read by the recovered loader, but its correlation with archived samples is exact. OpenIGI documents the field as zero for all shipped files, which does not match this retail corpus; this is likely a documentation error or a corpus difference and has no decode effect.

## Resource lookup, loading and bank order

- **Confirmed**: loading is directory-driven. A sound directory enumerator walks entries; `.WAV` entries go to the ILSF loader, `.RES` entries are opened as `IRES` archives and each `BODY` member is loaded as a sample. Other extensions are ignored.
- **Confirmed**: a sample key is the basename between the last `/`, `\` or `:` and the first `.` in the logical path, uppercased into a 32-byte buffer. The key is not the full path and carries no extension.
- **Confirmed**: loaded samples live in a 101-bucket hash table keyed by two hashes of the uppercase basename. One hash is a weighted sum with a 16-bit wrapping weight that advances by 317 per character and signed-byte character values; the bucket hash advances by 318 and reduces modulo 101. The difference between 317 and 318 is easy to miss.
- **Confirmed**: duplicate keys are rejected, not replaced: loading a second sample with the same basename reports that the file is already loaded and unloads the new copy. Therefore first mount wins.
- **Confirmed**: mission load mounts `LOCAL:common/sounds` first, then `MISSION:sounds`; menu load mounts `LOCAL:menusystem/sound/sounds.res` separately; intro screen load mounts `LOCAL:screens/intro`. Common samples therefore cannot be overridden by a mission sample of the same basename, and a new level's `game_music` is resolved only after the previous mission's bank is unloaded.
- **Confirmed**: mission teardown unloads mission sounds and common sounds and stops all active sound requests. Menu teardown unloads the menu bundle. Re-entering a mission rebuilds the sound table.
- **Confirmed**: definition scripts are separate from sample loading. Definition script loading reads `LOCAL:common/sounds/sounds.qvm` and then `MISSION:sounds/sounds.qvm`; lookup walks the definition tree in declaration order and stops at the first case-sensitive match, so the common definition wins when a name is declared twice. Sample keys are case-insensitive because they are uppercased, but definition names are not.
- **Confirmed**: the five `screens/intro` ILSF samples are named after the AVI movies and are loaded by the intro screen. Recovered AVI playback derives the sidecar `.wav` from the AVI base name and starts that sample through the same DirectSound voice system; it is not Bink or a separate movie-audio codec.

## Sound definition language

All definitions are loaded from QVM scripts whose entire body consists of calls to four registered functions. Definitions form a tree; `DefineGroup` is a named container and lookup recurses into its children. A group has no sample of its own and is rejected by direct named playback, but engine code can instantiate a group as a sound set (vehicles do this).

### `DefineSound`

Retail common `sounds.qvm` has 361 `DefineSound` calls; mission scripts add another 361. The 13 arguments are:

`name, sampleKey, offsetX, offsetY, offsetZ, volume, minDistance, maxDistance, volumeParam, pitchParam, keyParam, parameter124, loop`

- `name` is the logical definition name used by code/scripts.
- `sampleKey` is the uppercase bank key understood by the sample table.
- `offsetX/Y/Z` is a position offset in the emitter's frame. **Confirmed**: 29 common definitions have nonzero offsets (environment/temp ambience, radar dish, door slide, wind and radar groups); most definitions use zero. The emitter transform rotates the offset and adds the emitter position when attached to a task.
- `volume` is a base gain clamped to `[0, 1]`; `minDistance` and `maxDistance` are in metres.
- `volumeParam`, `pitchParam` and `keyParam` are indices into the owning task's animation/parameter table, or `-1`. Only five common definitions use a volume parameter, two use a pitch parameter and none use a dynamic key parameter; graphs and vehicle sounds use these more.
- `parameter124` is stored in the definition task but its semantics are **pending**; every common definition uses `-1`.
- `loop` is the final boolean. A looping definition stays alive until stopped; a non-looping definition destroys itself when its sample duration has elapsed and the voice is no longer playing.
- **Confirmed**: 50 of 361 common `DefineSound` calls loop; 311 are one-shots. Volume is usually 1.0; other values range from 0.1 to 0.9. Most minimum distances are 0, with nonzero minima up to 10000 for special ambience. Maximum distances cluster at 12, 20, 25, 30, 50, 65, 100 and 200 metres.
- **Confirmed**: definitions frequently alias a logical name to a different bank key, for example `knife_2`→`KNIFE_1`, `switch`→`BUTTON_01`, `turbine`/`radardome`/`gasarea`→`GENERATOR_RUN`, `electricity`→`ELFENCE_LOOP`, `alarmsystem_working`→`ALARM_1`, `alarm_panic`→`ALARM_PANIC_1`, `alarmsystem_faulty`→`ALARM_2`, `door_move_1`→`DOOR_SLIDE_1`, `gunshotmiss`→`RICCOCHET_1` and `machinery_02`→`MACHINERY_01`.
- **Confirmed**: `alarmsystem_destroyed` maps to an empty sample string and therefore has no sample; several other definitions name missing samples (see inventory). `mil_loop` and `mil_loop_e` exist as common resource files but have no `DefineSound` entry in any `sounds.qvm`; how the MIL weapon handles that is **pending** and OpenIGI adds an explicit raw-bank fallback.

### `DefineGraph`

There are 10 graph definitions, all in common `sounds.qvm`. Arguments are:

`name, sampleKey, offsetX, offsetY, offsetZ, volume, minDistance, maxDistance, gainParam, pitchParam, keyParam, pitchAddParam, gainCurve[11], pitchCurve[11]`

- **Confirmed**: graphs are always looping. Each update evaluates an 11-point envelope at `x = parameterValue`; values at or below 0 use the first point, at or above 1 use the last point, and intermediate values interpolate linearly between points.
- **Confirmed**: `gainParam` drives the gain envelope (a negative parameter value forces gain zero); `pitchParam` drives the pitch envelope; `pitchAddParam` adds to the pitch multiplier; `keyParam` can switch the sample key dynamically from a string-valued parameter.
- **Confirmed**: the retail graphs are vehicle engine/belt/noise sets: `helicopter_1`, `plane_01`, `apc_engine`, `apc_belt`, `truck_idle`, `truck_engine`, `truck_gravel`, `m60_engine`, `m60_noise` and `m60_belt`. The 11-point curves map throttle/engine-state/speed parameters into gain and pitch.
- **Pending**: exact behaviour of malformed or out-of-range parameter values, and the edge case where minimum and maximum distances are equal.

### `DefineTriggerOnce`

There are 7 trigger definitions in common `sounds.qvm`: `APC_START`, `APC_END`, `TRUCK_START`, `TRUCK_STOP`, `m60_start`, `m60_stop` and `alarm_1`. Arguments are:

`name, sampleKey, offsetX, offsetY, offsetZ, volume, minDistance, maxDistance, duration, triggerParam, gainParam, pitchParam, keyParam, loop, invert`

- **Confirmed**: the trigger evaluates `triggerParam` from the owner's parameter table each update. When `invert` is false it fires on a non-zero value; when true it fires on zero. The start definitions use normal trigger polarity; the APC/TRUCK/m60 stop definitions use inverted polarity.
- **Confirmed**: `duration` is a play duration in seconds; a negative value falls back to the sample's own length. All seven retail triggers author `-1`.
- **Confirmed**: after firing, a trigger re-arms once its trigger condition returns to false and its active playback has ended. Its output is a looping or one-shot sound request at the emitter position, with optional gain/pitch parameter overrides.
- **Inferred**: the trigger state machine uses the same request submission path as plain SoundDef tasks, so its audio is governed by the same 32-voice pool and distance cutoff; the exact ordering between edge detection and task destruction is **pending** playtest validation.

## Definition tasks and other audio tasks

- **Plain sound task**: holds the definition fields and its playback request. On each update it queries the owner's transform and parameter table, applies offset, gain, pitch and dynamic key, then submits/refreshes the request. A one-shot removes itself once its duration passes and the voice stops; a loop is stopped by its owner or script.
- **Group task**: named container and lookups; forwards transform, gain/pitch parameter and stop events to its children. Groups are used to instantiate related sets such as vehicle engine groups. A group with no children in one-shot mode can destroy itself.
- **Graph task**: continuously evaluates envelopes and drives a looping sound; it is submitted from the same per-tick microphone/update path as plain sounds.
- **Trigger-once task**: evaluates its trigger condition and duration as above; `alarm_1` is a one-shot alarm cue in the elevator group, while vehicle start/stop triggers are mounted with the vehicle's sound set.
- **`ConditionalSound` task**: has a condition expression, sound definition name, position and flags for simple/streaming, one-shot and relative-to-microphone modes. It starts a named SoundDef when the condition becomes true and releases it when false; in streaming mode it submits a hashed request directly. Retail scripts expose `isRun`, `isLastRun`, `isPlaying` and `nPlayTick`.
- **`SoundManager` task**: registered task type that binds a named sound definition from a script string, stops/replaces the old sound and follows its owner's transform. **Confirmed**: the registered task exists; no direct retail placement was found in the mission object survey, so its practical use is **pending**.
- **`Radio` task**: four `Radio sound N` definition names plus a shutdown sound and an on/off expression. When on, it chooses one of the four random names, starts it at the task position, and waits a random timer (`150 + rand(0..149)` ticks) before selecting again; turning off stops the current sound and optionally plays the shutdown sound. Retail has only 2 Radio placements, both with blank sound fields, so the radio task is effectively unused in this release's mission data.
- **`EnvironmentSound` task**: four flags and a String16 sound name defaulting to `rain_2`. It drives the ambient rain bed, fades its volume by `0.02` per update based on listener visibility, and updates the listener's echo/occlusion buckets and particle-field emitter sounds. The exact roles of the four boolean fields are partly **inferred** from the update branches.
- **`AnimSound` task**: a four-byte task attached to animation trigger definitions. It reads an animation trigger's sound name and immediate flag.
    - If immediate is clear, it looks up the SoundDef under the default owner and sets its position from the trigger payload; otherwise it resolves the definition in the payload owner's context.
    - Retail `animtrigger/animtrigger.qvm` binds 50 animation triggers to sound definitions (reloads, fence steps, bodyfall, guard roll, syringe, cabinet, gun punch and AI groin hit).
- **`AmbientArea` task**: level object task with a space/comma/semicolon-separated list of sound names, an expression and min/max delay. It runs a proximity/volume fade (0.05 per update), randomizes a delay, picks a random name from the list, places the sound at the listener and scales it with the area fade; one-shot beds are removed when their sample ends.
- **Diagnostic hooks**: a trace flag, playback-suppression flag, paused flag, stop-all request helper and an `isPlaying` query exist in the recovered sound system. Their script/gameplay use is limited; playback suppression is used by debug/initialization paths and is **pending** for parity.

## Sound requests, voices and streaming

- **Confirmed**: the sound system owns a fixed pool of 32 voices/request slots. A request takes a free voice; with no free voice the request is dropped rather than stealing an active voice. Voice handles are 0x78-byte-like request records carrying request id, name hashes, flags, playback parameters and the active voice pointer; voices carry buffer handles, stream cursor/loop state and inline ADPCM decoder state.
- **Confirmed**: request flags select behaviour observed in the voice update:
    - bit 0: persistent request lifecycle; without it a request must be resubmitted each update to stay alive.
    - bit 1: spatialised (enabled by definition tasks); without it pan/gain are not distance-derived.
    - bit 2: suppress panning altogether (used for flat/2D or stereo-style playback).
    - bit 4: loop playback; passed to DirectSound and also used by streaming refill to rewind at end.
    - bit 5: music category; selects the product of the two music mixer scales rather than the sound-effect scale.
- **Inferred**: bit names are descriptive labels for observed branch behavior; the exact original flag-name conventions are not public. Direct named one-shots force the persistent bit on; menu and game music requests use flags `0x30` and rely on per-frame resubmission with the same request id.
- **Confirmed**: a request with a name hash and id reuses an existing handle; resubmitting updates parameters and restarts/refreshes its voice. A request with volume zero stops and recycles the voice. Finished one-shots retire themselves; persistent handles refresh spatial parameters each update and recycle when the voice dies or volume reaches zero.
- **Confirmed**: per-tick submission is driven by a microphone/listener task attached to the camera. It publishes listener transform/position to the mixer and dispatches a microphone/update event to active sound definitions, which in turn submit or refresh their requests. This is how definition-attached sounds follow moving owners and how triggers can fire repeatedly.
- **Confirmed**: resident formats (1/3) duplicate a prebuilt DirectSound buffer per voice; raw PCM is uploaded directly and resident ADPCM is decoded once at load. Streamed formats (0/2) open a file stream at `0x14`, create a 4-second DirectSound streaming buffer, prefill 90% of it, and refill from the stream based on play cursor and audio update rate. Streaming always uses a software loop/drain state even though DirectSound playback is started looping; ADPCM decoder state resets on rewind.
- **Confirmed**: the primary DirectSound buffer is configured at 22050 Hz, 16-bit when device capabilities support it and stereo when the device reports stereo support, and is started looping. Secondary buffers use volume/pan/frequency/position controls, not DirectSound3D buffers. Per-voice playback runs at the sample's own rate, resampled by the device into the 22050 Hz primary.
- **Confirmed**: the audio update rate is 30 Hz during normal mission simulation (the game frequency constant is 30), and AVI/movie setup switches the audio stream update rate to 60 Hz. Stream prefills and task duration timers depend on this rate.
- **Pending**: exact handling when the device cannot create a 16-bit/stereo primary buffer, and whether voice allocation failure drops a one-shot silently vs retries on the next frame (the recovered update drops it; OpenIGI adds priority stealing as a deliberate divergence).

## Spatial attenuation, panning and mixing

- **Confirmed**: the listener is the active camera/microphone transform. Sound positions are double-precision world coordinates; the game metre-to-engine-unit factor is 4096. Definition minimum and maximum distances are authored in metres and multiplied by 4096 for distance checks.
- **Confirmed**: the recovered spatial update computes:
    1. Distance is Euclidean distance between source position and listener position.
    2. Distance attenuation is linear: at distance `d <= min` gain is unchanged; for `min < d <= max`, gain is multiplied by `1 - (d - min) / (max - min)`; for `d > max`, gain is zero. A zero span degenerates to silence.
    3. Pan is computed only for spatial voices without the no-pan flag: transform the relative position by the listener orientation and use the lateral component `localX / (min + max)`, clamped to `[-1, 1]`; at zero distance pan is 0.
    4. Gain and pan are clamped and then converted to DirectSound units through a 10001-entry table: entry `i` is `round(ln(i / 10000) × 1442.695040888849)`, clamped to `[-10000, 0]`, and entry 0 is `-10000`. The constant is `1000 / ln(2)`, so one halving is 1000 DirectSound hundredths-of-a-decibel units. This is about 1.66× steeper than a true amplitude dB curve.
    5. Pan magnitude uses the same table at `1 - |pan|`, with the sign of pan; a global stereo-invert flag is enabled by default in recovered state and negates the value. The exact user-facing stereo-invert control is **pending**.
    6. Playback frequency is `sampleRate × pitch`, with pitch clamped to `[0.5, 2.0]`.
- **Confirmed**: category scaling is applied before the attenuation table. Sound effects use the single sound-effect volume scale. Voices with the music flag use the product of two music mixer scales. `Game_UpdateVolume` loads profile music and FX volumes; `Game_SetMusicVolume` sets both music scales; `Game_SetSFXVolume` sets the FX scale.
- **Confirmed**: profile/config stores enable and volume for speech, music and FX (`GOSoundSpeech`, `GOSoundMusic`, `GOSoundFX` and matching `Config_SoundOptions*` calls). The recovered audio path reads only music and FX settings; speech volume/enable is stored but no recovered code applies it to a sound bus. How retail speech/radio/voice volume actually scales is **pending**.
- **Confirmed**: definition paths add further gain layers: plain/graph/trigger definitions multiply base volume by parameter-table values and by an owner-set secondary gain; graph envelopes replace volume/pitch with curve samples; trigger definitions can add/subtract pitch parameter values; ambient areas and rain apply their fade through the secondary gain. These are multiplicative linear gains before the same attenuation table.
- **Confirmed**: Windows mixer enumeration finds destination lines with WaveOut and CD Audio volume controls and keeps cached left/right values. Music-volume updates scale CD Audio mixer values; shutdown restores cached Wave/CD volumes and closes mixer handles. This mixer path is legacy/auxiliary relative to the ILSF music tracks; its audible role in a normal mission is **pending**.
- **Confirmed**: DirectSound buffer flags include static/global-focus style flags for resident buffers and streaming flags for format 0/2 buffers; voices support stop/restore/restart of lost looping buffers. There is no per-voice distance filter, obstruction low-pass or EAX reverb in the recovered mixer. `EnvironmentSound` computes left/right echo occlusion buckets and writes debug traces, but an audible reverb/occlusion effect in the final mix is **pending**.
- **Confirmed**: there are no explicit voice groups or priority categories in the original 32-voice pool; all definitions, UI sounds and music compete for the same pool, and a full pool drops new requests. OpenIGI adds priorities and voice stealing as an adaptation.

## Music, movies and ambience sequencing

- **Mission music**: every level ships `sounds/game_music.wav`; the Game task initializes a `game_music` sound request with flags `0x30` (loop + music category), default parameters and per-frame resubmission while mission music is enabled. Music plays through the ordinary ILSF streaming path, not CD audio.
- **Menu music**: the menu system mounts `LOCAL:menusystem/sound/sounds.res` and maintains a `menu_music` sound request (also flags `0x30`), resubmitted each menu update while menus are active. It hard-cuts when the menu closes; the mission's `game_music` starts separately.
- **Music toggling**: mission cutscene containers call `Game_DisableMusic()` on start and `Game_EnableMusic()` on stop, often alongside menu disable and `Game_CutsceneDelete()`. Disabling stops requests; re-enabling restarts the current track from the beginning. There is no crossfade or playlist fade in recovered behavior.
- **Track reuse**: there are 14 `game_music.wav` files but 10 distinct payloads; levels 1/7, 3/10, 4/14 and 8/13 share tracks. The menu track is separate and 44.1 kHz stereo.
- **CD audio**: the recovered audio core opens MCI `cdaudio`, enumerates mixer controls and contains CD-stream ring-buffer/non-loop release state, but no script command or recovered path selects/plays CD tracks. All retail music data is ILSF. The CD path appears to be legacy/hardware volume support; whether any shipping flow reaches CD playback is **pending**.
- **Intro/outro movies**: `screens/intro` has AVI clips plus same-named ILSF soundtracks (`eidos`, `innerloop`, `vp`, `intro_eu`, `outro`).
    - Recovered movie playback opens the AVI video stream, loads the sidecar soundtrack sample through the sound system, advances the soundtrack alongside the movie clock and stops/releases it when playback ends.
    - The AVI clock setup sets the audio update rate to 60 Hz. `intro_eu.qvm` and `outro.qvm` only handle fonts/subtitles in the data; they do not select sounds.
- **Ambience beds**: `AmbientArea` tasks choose random sound definitions from their authored list, fade with proximity/expression, place the active bed at the listener (flat wash) and use random delay counters. `EnvironmentSound` owns the rain bed (`rain_2` default) and the environmental echo/occlusion and particle-field emitter mix.
- **Cutscene/voice cues**: mission `sounds.qvm` files add mostly cutscene voiceover, cutscene SFX and in-game speech/SFX definitions. `ConditionalSound` placements (384 across the 14 levels) drive them from `CutScene_*.nTick`/`isRun` expressions; 21 are driven by `AlarmControl.isAlarm` and play `alarmsystem_working`; 92 distinct `_cut`/`_out` voice definitions are referenced in total. All levels also contain cutscene containers that disable and re-enable mission music.
- **Radio/elevator/camera**: Radio has only two level placements with blank sound fields. Elevators use `elv_start_1`, `elv_stop_1` and `elv_move_1`; elevator doors use Door task fields `elvdoor_open/close/move`. Security-camera tasks use `camera_move`, `camera_beep_s`, `camera_beep_l` and `camera_beep_al` from common definitions; these names are not authored in camera placements but selected by camera state.
- **Pending**: exact audible echo/reverb/occlusion behavior, any CD-audio use in menus/installer flow, and the source of several unreferenced definitions (`alarm_panic`, `alarmsystem_faulty`, `alarm_all_clear`, `camera_beep*`, `detected_*`, `ai_groin_01`, etc.). They are likely selected by engine callbacks whose runtime paths are not all reconstructed.

## Trigger and event-hook inventory

### Weapons

- **Confirmed**: each `WeaponConfig` / `DefineWeaponType` record carries two sound fields: `Fire Sound Loop/Single Sample` and `Fire Sound Loop End Sample`. The maximum rounds per burst chooses the behaviour. Single-shot weapons (Glock, Colt, Desert Eagle, SPAS, Dragunov, etc.) play the first sample per shot; automatic/looping weapons (AK47, MP5SD, Uzi, Uzix2, M16, Minimi, Jackhammer, M2HB, sentry gun) start a looping fire sample and stop it with the loop-end sample.
- **Confirmed**: retail data has 24 weapon definitions. Representative mappings include `glock_shot_1`/`glock_shot_2`, `m16_loop`/`m16_loop_e`, `ak47_loop`/`ak47_loop_e`, `spas12_shot_1`/`spas12_shot_1`, `svddrag_shot_1`/`svddrag_shot_1`, `rpg_launch_1` for launchers and `m2hb_loop`/`m2hb_loop_e` for heavy/mounted guns.
    - Knife uses `knife_1`/`knife_2`; binoculars use `bin_zoom_1`; grenades/flashbang/mine use `grenade_shot_1`; the medipack reuses `glock_shot_1`/`glock_shot_2` in the data even though it is not a firearm.
- **Confirmed**: MIL weapon names `mil_loop`/`mil_loop_e`; sample files exist but no matching `DefineSound` entry exists in common or mission `sounds.qvm`. A port must not assume every weapon-record name resolves; exact retail fallback is **pending**.
- **Confirmed**: animation triggers bind reload/load sequences to `AnimSound` definitions in `animtrigger/animtrigger.qvm` (40 reload/load entries across Glock, M16, M16 grenade, MP5, Colt, SPAS, Jackhammer, AK47, Dragunov, Minimi, Uzi, Uzi x2, plus fence steps and player/body cues). The AnimSound task resolves the named definition and positions it at the animation payload.
- **Confirmed**: other player weapon/action hooks include `m203_launch_1` for the M16 underbarrel launcher, `grenade_tick_1` while charging a throw, `stab_01` for melee, dry-fire `guns_dry_1`, pickup `pickup`/`weaponpickup_1`, dropped-gun `weapondrop_01`/`weapondrop_02`, and timed lock/computer loops `picklock_loop`/`pickloop_end` and `typecomp_loop`/`typecomp_end`.
- **Confirmed**: AI weapon fire uses the same weapon-record sound names and gunshot events for AI detection; the AI action system also has a named sound action, and AI death/hit vocalisations select numbered definitions from `ai_death_1..4`, `ai_hit_1..3`, `ai_xplhit_1..3`, `ai_groin_01`, `bodyfall_1..9`, `player_death_1..4`, `player_hit_1..4`, `player_fall_1..3` and `player_xplhit_*`.

### Impacts, ricochets, glass and surfaces

- **Confirmed**: `material/material.qvm` defines 24 game materials. Each carries six footstep slots, a landing sound, a rain-on-material sound, six bullet-impact slots and placeholder hit/effect values.
    - Examples: Ground → `walk_ground_1..6`, `land_ground_1`, `rain_2`; Wood → `walk_wood_1..6`, `land_ground_5`, `rain_2`, `bul_wood_1..6`; metals → `walk_metal_1..6`, `land_ground_2`, `rain_1`, `bul_metal_*`; Gravel → `walk_gravel_1..6`, `land_ground_4`, `rain_1`, `bul_gravel_*`; Snow → `walk_snow_1..4`.
- **Confirmed**: bullet impact selects one of the struck material's six bullet sounds at random (`rand % 6`) and places it at the contact point. A separate global impact cooldown of `6 + rand(0..5)` ticks prevents impact samples stacking; the cooldown applies even when the chosen material slot is empty. Flesh hits resolve to the Flesh material row. Some rows use undefined placeholder tokens (`bul_dirt_1/2`, `Walk0`, `Hit0`), which are silent.
- **Confirmed**: a second, independent impact layer plays one of four ricochet sounds (`riccochet_1`–`riccochet_4`) at the same contact point, with its own `6 + rand(0..5)` tick cooldown. The bank also defines `riccochet_5`, but the fixed four-entry table never selects it. `gunshotmiss` aliases to `RICCOCHET_1` for a separate miss cue.
- **Confirmed**: glass shatter selects one of `glass_crush_1`, `glass_crush_2` or `glass_crush_3` at random at the shatter position. Explosion tasks play their authored `Explosion sound` definition at the blast position (`explo_01_s`, `explo_02_m`, `explo_03_l`, `explo_04_xl`, `explo_monitor`, `explo_camera`, `explo_flash`, `explo_proxy`, `explo_radio`, `explo_remote`, `explosion0` and `explo_flash` for certain effects).
- **Pending**: mapping of undefined material/explosion names (`bul_dirt_*`, `explo_sm_0`, `explo`, `explosion_1`, `explo_m_02`) and whether they are fallbacks, typos or engine-only resources.

### Footsteps and bodies

- **Confirmed**: player/AI footsteps read the material under the feet and walk a deterministic 12-step table `0, 1, 2, 3, 4, 5, 3, 1, 4, 2, 3, 5`, selecting `walk_<material>_<slot+1>`. Each step sets a random pitch multiplier of `0.8`–`1.3` through the definition field setter; the field is the pitch scale, not a volume scale. Crouched steps use volume scale `0.66` and suppress the AI hearing event.
- **Confirmed**: walking in rain also plays the material's rain layer (`walk_rain_1..6` by the same step slot) at the same position and pitch, in addition to the material's own step sound. Landings use the material's single landing sound (`land_ground_1`, `land_ground_5`, etc.).
- **Confirmed**: human hit/death vocalisations use numbered SoundDefs chosen by bounded random selection or timed step patterns; player hit/fall/death sounds are played at the listener rather than world-panned. The helper paths format a prefix plus a random variant index, throttle repeat replays and choose from a numbered range.
- **Pending**: exact `ai_hit`, `player_hit` and `player_xplhit` variant counts in every damage path and whether timed gating is based on session ticks or audio update rate; several missing samples make some variants silent in this corpus.

### Doors, elevators, switches, generators and alarms

- **Confirmed**: all 14 levels have `Door` placements (535 total; 443 with sound names, 92 blank). Door fields are `Open sound`, `Close sound` and `Move sound`; common profiles are `door_open_1`/`door_close_1`/`door_slide_1`, `door_open_1`/`door_close_1`/`door_move_1`, gate `gate_loop_e`/`gate_loop_e`/`gate_loop`, sliding `doorsl_*`, and elevator-door `elvdoor_*`.
- **Confirmed**: the door runtime starts the opening/closing one-shot on state transitions, starts/positions the move loop while the door is moving, and stops the move loop when motion ends. It follows the door's task transform and destination of the authored fields; blank fields are silent.
    - Four level-14 doors use names not defined in `sounds.qvm` (`elvdoor_op_1`/`_cl_1`/`_mve_1`), and some mission door names (`bgate_loop`, `open_door_1`, `close_open_1`) are similarly unresolved; **pending** whether these are typos or engine fallbacks.
- **Confirmed**: `Elevator` placements (16 across 7 levels) configure `Start sound`=`elv_start_1`, `Stop sound`=`elv_stop_1`, `Move sound`=`elv_move_1` in 13 placements; the other 3 are blank. The elevator task triggers start/stop cues on transition and loops the move sound while traveling.
- **Confirmed**: switches use the `switch` definition (mapped to `BUTTON_01`) on activation; generators use `generator_run` while running and `generator_stop` when shutting down (5 of 7 placements configure them); rotating radar-like objects use `generator_run`; radar dish tasks use group `radardishsounds`; magic objects can name `explosion0`, `explo_02_m`, `woodcrash_01` and `tank_turret`.
- **Confirmed**: `AlarmControl` has 15 placements in 9 levels; its audible loop is authored via `ConditionalSound` with condition `AlarmControl_*.isAlarm` and definition `alarmsystem_working`.
    - `Siren` has 34 placements in 5 levels; every placement names `alarmsystem_working` as Working Sound, and 25 also name `alarmsystem_working` as Faulty Sound (no actual faulty variation is selected by retail data; burned-out sirens still use the working definition).
    - Sirens also carry `Explosion sound`=`explosion_1`, which is not a defined logical sound name.
- **Confirmed**: common alarm definitions include `alarmsystem_working`→`ALARM_1`, `alarm_panic`→`ALARM_PANIC_1`, `alarmsystem_faulty`→`ALARM_2`, `alarmsystem_destroyed`→empty and `alarm_all_clear`→`ALARM_ALL_CLEAR`. Only `alarmsystem_working` is directly named in mission scripts; the others are likely gameplay-state cues but have no direct script references and several lack sample files. `alarm_1` also appears as a `DefineTriggerOnce` in the ELEVATOR group.
- **Confirmed**: security cameras use `camera_move` while moving, `camera_beep_s` for lens alert, and `camera_beep_l`/`camera_beep_al` for long/alert beeps; camera explosion uses `explo_camera`. These names are chosen by camera runtime state, not by placement string fields. Cameras also reference alarm controls through expressions.
- **Confirmed**: `AlarmSystem`/`AlarmControl` task fields include alarm state and debug symbols; alarm expressions tie camera detection, switches and alarm state into AI alarm events (`AIEVENT_ALARMON`, `AIEVENT_ALARMOFF`). Siren and alarm-light tasks expose on/off expressions and sound fields; `AlarmLight` placements have blank On sound fields in this corpus and four carry `explo_01_s` as explode sound.
- **Pending**: exact engine mapping for `alarm_panic`, `alarmsystem_faulty`, `alarm_all_clear`, `alarmsystem_destroyed`, `alarm_1` trigger usage, and missing `explosion_1`/typo door names.

### Vehicles, missiles, trains and mounted guns

- **Confirmed**: vehicle physics records name a sound group string. APC → `apc_sounds`; truck, limo and cutscene truck → `truck_sounds`; T-80 → `t80_sounds` (not defined in any `sounds.qvm`); buggy → `buggy_engine_1` (not defined). Level 8 defines a local `radardishsounds` group; common defines uppercase `RADARDISHSOUNDS`; magic-object radar dishes reference `radardishsounds`.
- **Confirmed**: common vehicle definitions form five nested vehicle groups inside `VEHICLES`: `helicopter_1`, `su27`, `apc_sounds`, `truck_sounds` and `m60 sounds`. They contain engine/belt/noise graphs and start/stop triggers:
    - `apc_sounds`: `APC_START`/`APC_END` triggers plus `apc_engine` and `apc_belt` graphs.
    - `truck_sounds`: `TRUCK_START`/`TRUCK_STOP` triggers plus `truck_idle`, `truck_engine`, `truck_gravel`.
    - `m60 sounds`: `m60_start`/`m60_stop` triggers plus `m60_engine`, `m60_noise`, `m60_belt`.
    - `helicopter_1` and `su27`: graph-driven engine/rotor/plane sets.
- **Confirmed**: vehicle task fields `Play sound`/`Play Sound` are expression fields; in retail placements they are blank or literal `0` (3 Cars and 13 Helis have `0`; the rest are blank), so vehicle audio is normally selected by the vehicle runtime and physics definition, not a literal sound name in the placement. The runtime can disable or enable the vehicle sound set from that expression.
- **Confirmed**: the vehicle runtime supplies the engine set with throttle, engine-running flag and speed; graphs read gain/pitch curves from those parameters and triggers fire on state changes. Cars use the physics-record group; helicopters use `helicopter_1`; planes use `su27`; trains use `train_loop_1`/`train_loop_2`; the T-80's `t80_sounds` is undefined so its hull sound set is silent in data.
- **Confirmed**: mounted/turret guns use `tank_turret` while rotating. Missile physics records carry `radarwind_1` and smoke sprite tokens; `radarwind_1` is not a logical SoundDef name, while `RADARWIND_1`/`RADARENGINE_1` appear as unlabeled `DefineSound` resources in radar-dish groups. Missile tasks position their sound at the missile transform; exact fallback for `radarwind_1` is **pending**.
- **Confirmed**: train sound tasks use speed-dependent pitch and stop below a small speed threshold; `Play sound` can disable them. Vehicle explosion paths play `explosion0`/`explo_*` definitions and component destruction effects.
- **Pending**: `t80_sounds`, `buggy_engine_1`, missile `radarwind_1` fallback, exact helicopter/plane transition gating between triggers and graphs, and whether the vehicle `Play sound` expression ever selects a named definition in any cutscene.

### Menus, UI, computer and status messages

- **Confirmed**: the menu sound archive has 13 ILSF resources: `menu_music`, `menu_ok`, `menu_cancel`, `menu_high`, `menu_sel`, `menu_sel2` and `menu_k01`–`menu_k07`.
    - The menu scripts explicitly set `Click Sound Resource` to `menu_ok` on confirmation entries (20 main-menu and 7 in-game) and `menu_cancel` on cancel entries (12 main-menu and 7 in-game).
    - Other UI code plays `menu_high` on focus movement, `menu_sel`/`menu_sel2` on selection changes, `menu_k01` or a random `menu_k01`–`menu_k07` for keystrokes, and `menu_cancel` for cancellation.
- **Confirmed**: both main menu and in-game menu expose Music Volume and FX Volume controls wired to `Config_SoundOptionsGet/SetMusicVolume`, `Config_SoundOptionsGet/SetSoundsEffectsVolume`, `Game_SetMusicVolume`, `Game_SetSFXVolume` and `Game_UpdateVolume`. They do not expose a speech control in the examined menu script, though config files store `GOSoundSpeech`.
- **Confirmed**: status messages carry an optional `Sound` field; retail uses `message` (181 placements), `fail` (18), blanks and typo strings `message ` (8) / `messages` (4). The status-message runtime plays the authored sound through the definition lookup and continues showing the message with its own timer.
- **Confirmed**: tactical/map-computer UI sounds use definitions such as `mapcomp_01`–`mapcomp_05`, `bin_change_1`, `bin_zoom_1` and `mapcomp_01`/`mapcomp_04` on map actions; several are missing samples (`BIN_CHANGE_1`, `MAPCOMP_05`). The in-mission computer interaction uses mission status tasks rather than a separate computer sound archive.
- **Confirmed**: menu music starts when the menu manager is active and sounds are loaded; it is stopped when menus close, and the mission's `game_music` takes over. Intro/outro movies play their sidecar soundtracks and their QVM scripts register subtitle fonts only.
- **Pending**: exact default click sound for entries without an authored `Click Sound Resource`, and whether `menu_ok`/`menu_cancel` override widget sounds in every menu screen.

### Other script/data hooks

- **Confirmed**: `ConditionalSound` placements are the largest mission audio mechanism: 384 placements across all 14 levels, with 358 driven by cutscene timers/runs, 21 by AlarmControl expressions, 5 literal/other; 336 target current-level definitions, 41 common definitions, 2 cross-level definitions and 5 unresolved names. Most use `Simple=FALSE`, `OneShot=FALSE`, `Relative to microphone=TRUE`, placing cutscene voice/SFX at the listener.
- **Confirmed**: unresolved `ConditionalSound` names include `detected_hear`, `anya_test_01`, `m10o_heliblfd`, `helicopter_cut`, level-8 references to level-12 `gondola_fx_*`; ambient-area typos include `dogs_01..03`, `hammer_1`, `car_1`, `wind_fx_1/2`; status-message typos `message ` and `messages`. These are silent or misresolved until proven otherwise.
- **Confirmed**: no generic `PlaySound`/`SetSound` script call was found in mission scripts; playback is selected by task fields, material/weapon/animation data, engine-side state and definition lookups. AI scripts consume gunshot/alarm/door events rather than naming sounds.
- **Confirmed**: the `Game` task registers `Game_UpdateVolume`, `Game_SetMusicVolume`, `Game_SetSFXVolume`, `Game_EnableMusic`, `Game_DisableMusic` and `Game_CutsceneDelete` commands; mission cutscene containers use music disable/enable and cutscene delete. `Game`/menu/level scripts do not contain a `Game_PlayMusic` call.

## OpenIGI secondary cross-check

OpenIGI's IGI 1 audio code was inspected as a secondary adaptation. It agrees with the primary evidence on the core shape: ILSF header fields, format 0–3 meanings, base-name key extraction, first-mount-wins sample table, 32-voice vanilla pool, 22050 Hz vanilla output, linear distance rolloff, pan formula and log attenuation curve, pitch clamp, no DirectSound3D, and the fact that mission/menu music is ILSF rather than CD audio.

Differences and cautions:

- **Backends and profiles**: OpenIGI replaces DirectSound with OpenAL/Web Audio and adds an enhanced profile with configurable voice count/rate, separate ambience/interface/speech buses, priority-based voice stealing and music crossfades. The recovered retail mixer has none of those additions: 32 voices, no theft, two effective buses (SFX/music) and hard music cuts. Use OpenIGI only as a secondary check for vanilla math, not as evidence for retail extras.
- **ILSF reserved header word**: OpenIGI documents the word at `+0x0a` as zero for every shipped file. This retail corpus has `0x1002` in all 346 archived common/menu samples and `0` in all 413 loose/intro samples. The field is ignored by the loader, but the published statement is inaccurate for this corpus.
- **Non-zero definition offsets**: OpenIGI comments that all read definition offsets are zero and does not rotate offsets. Retail common `sounds.qvm` has 29 nonzero offset definitions (environment/temp ambience, radar dish, door slide, wind, etc.); offset and owner-rotation behavior must be preserved for those placements.
- **MIL weapon fallback**: OpenIGI's weapon code claims `mil_loop` is defined and adds a raw-bank fallback. In this retail corpus `mil_loop.wav` exists as a resource but no `DefineSound` entry defines `mil_loop`/`mil_loop_e`; the correct retail behavior remains **pending**.
- **Hash nuance**: recovered retail hashing casts characters to signed bytes for the full weighted hash and bucket hash; OpenIGI documents the bucket character as unsigned. All retail basenames are ASCII, so there is no observable difference on retail data; non-ASCII keys would diverge.
- **Coverage gaps**: OpenIGI is a broad reimplementation and its comments sometimes infer behavior from gameplay/engine paths that are incomplete in the recovered reference. Where it disagrees with retail data or recovered reference behavior, this report follows the retail data and marks the behavior pending.

## Reproducible rules

The following rules can be implemented directly from data and recovered behavior without guessing:

- Parse `IRES` archives and enumerate `BODY` ILSF samples; parse ILSF headers with format, bits, channels, rate and frame count; decode raw PCM and IMA ADPCM with frame-count bounds and the 89/16-entry tables; preserve trailing bytes.
- Key samples by uppercase basename before the first dot; implement both weighted hashes with 16-bit weight wrapping and signed-byte characters; reject duplicate keys on load; implement mount/unload ordering and first-mount-wins.
- Parse the four `Define*` scripts in declaration order with first-match name lookup; instantiate groups, plain sounds, graphs and trigger-once tasks; evaluate 11-point linear envelopes; track emitter transforms, parameter tables, offsets, gain/pitch/key overrides and loop flags.
- Implement the fixed 32-voice request pool with per-voice resident duplication or streaming ring buffer, 90% prefill, ADPCM reset on loop, software drain when non-looping streams end, and request recycling on finish/zero volume.
- Implement the listener-camera spatial update exactly: metre-to-engine-unit 4096 factor, linear distance rolloff, oriented lateral pan divided by `min + max`, log-table attenuation for volume and pan, stereo-invert flag behavior, pitch clamp `[0.5, 2]`, frequency `sampleRate × pitch`, and SFX/music category scaling through the same table.
- Implement the data-driven task hooks: weapon single/loop/end selection, animation-trigger `AnimSound`, material bullet/footstep/landing selection with global cooldowns, random ricochet/glass selection, door/elevator/generator/camera/siren/vehicle sound fields, `ConditionalSound`/`AmbientArea`/`EnvironmentSound` task behaviour, and menu/status sound lookups.
- Load and sequence `game_music`, `menu_music` and intro/outro sidecar ILSF tracks; support `Game_EnableMusic`/`Game_DisableMusic`; keep speech volume storage separate until its audio path is proven.

## Pending questions

- Meaning and any consumer of the ILSF reserved header word (`0`, `0x1002`).
- Exact role of `parameter124` in `DefineSound`; it is `-1` in all inspected retail definitions.
- Audible role of `EnvironmentSound` echo/occlusion buckets; whether they affect mixing or are debug-only.
- Actual retail behavior for missing definitions/samples, especially MIL weapon sounds, `t80_sounds`, `buggy_engine_1`, missile `radarwind_1`, door typos, `explosion_1`, `explo_sm_0` and `explo`.
- Speech/radio/voice volume and enable application; profile fields exist but no recovered audio path uses them.
- Whether the legacy MCI CD-audio/mixer path ever plays or only manages hardware volume outside the ILSF music path.
- Exact semantics of some task booleans in `ConditionalSound`, `EnvironmentSound` and `AmbientArea`, and the trigger-once state machine at edge/duration boundaries.
- Playtest confirmation of pan direction/stereo inversion, attenuation loudness curve, music hard-cut timing and the final mix balance between simultaneous effects and music.

The maintainer remains the parity oracle; the equations and data above are the initial implementation contract, while audible balance, pan direction and edge-case triggers need retail playtesting.
