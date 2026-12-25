# ADR-0124: Sounds of the world made by models from what happens in the game, beside recordings

| Field | Value |
|---|---|
| Status | Accepted by the maintainer after listening, on 2026-12-16; recorded on 2026-12-18 (#1099). The verdict on each family is in "The maintainer's verdict", the answers in "Answers of the maintainer" |
| Date | 2026-12-15 |
| Serves | Issue #973 (study), part of #803. Follows [ADR-0118](ADR-0118-sounds-computed-from-a-description.md) (sounds computed from a description, on the device thread), [ADR-0027](ADR-0027-sound.md) (sound) and [ADR-0122](ADR-0122-the-buffer-of-the-sound-device.md) (the buffer of the device) |

## Context

The maintainer asked for sounds of walking, water, a hit, shots and the like made by algorithms instead of all from recordings, where that is needed and possible. ADR-0118 covers voices of tones and noise for effects and music of the 2D examples. This record covers another kind: the sounds of a world, whose models take the game's own values (the force of a contact, the speed of a character, the strength of the rain) and give a different sound each time.

What exists, checked on `develop` at 999e14ab:

- **`vibe-audio`** plays files through rodio. Every playing sound is a `Voice` (`crates/vibe-audio/src/voice.rs`) that wraps any `rodio::Source` and applies gains and a speed that the systems of the frame write into atomics. ADR-0118 proposes computed sources on the device thread through the same `Voice`. Issue #937 builds its parts in `crates/vibe-audio/src/synth/` (not merged when this was written): a portable generator of random numbers, noise of three colours, a state-variable filter, an envelope, and portable `sin` and `exp2`, so that a seed gives the same samples on every machine.
- **The physics** (`crates/vibe-physics/src/`, and `vibe-physics-2d` from the same source) sends `CollisionStarted { entity_a, entity_b, sensor_a, sensor_b }` and `CollisionStopped` (`events.rs`). There is no point, no normal, no impulse and no speed. `sync.rs` turns on only the collision events of the library (`ActiveEvents::COLLISION_EVENTS`), and the handler of contact-force events in `step.rs` does nothing.
- **A `Collider`** has `shape`, `sensor`, `friction`, `restitution` and `density`, and no material.
- **The character controller** (`crates/vibe-physics/src/character/`) writes `CharacterState { grounded, sliding, ground: Option<Entity>, velocity, vertical_speed }` in each fixed step. The ground is an entity, so its collider can carry what it is made of. `vertical_speed` is 0 on the ground, so the speed of a landing is the value of the step before.
- **What the library of the physics gives** (rapier 0.36.1, read in its sources): a collider that has `ActiveEvents::CONTACT_FORCE_EVENTS` reports each step in which the total force of a pair of colliders is above that collider's `contact_force_event_threshold`. The report comes after the solver and includes the `ContactPair`, which gives `total_impulse()`, `total_impulse_magnitude()` and `max_impulse()`, and the contact points. The library's own tests check that the first report comes in the step in which the force first goes above the threshold. The velocities of both bodies are available in the same handler.
- **There is no weather**: no rain, no wind, nothing that a sound could follow.

## The prototype

`tools/sound-study/`: Python, standard library only, run by hand: `python3 tools/sound-study/render.py`. It writes 26 WAV files at 48 kHz, a waveform and a spectrogram of each (ffmpeg), and a page to listen to them, `target/world-sounds/index.html`. It sits under `tools/` beside the other tools that are not part of the engine (`tools/reference/`, `tools/benchmark/`). It is in Python so that each model could be changed and heard again in seconds, without a build. It shares no code with the engine and is not run by CI. A seed gives the same files again (checked: two runs gave the same bytes).

Each file is checked: peak below −1 dBFS (−1.5 dBFS or lower is used), silence at both ends (raised-cosine fades), no DC (a high-pass at 15 Hz, as a microphone has). The pictures were looked at; what they show is in the table. The study could look at the sounds but not listen to them: the judgement of how good they are is the maintainer's, by ear, on the page.

| Family | Files | Model | What the pictures show, and what likely sounds synthetic |
|---|---|---|---|
| Impacts | `impact-{wood,metal,stone,glass}-{soft,medium,hard}` | Modal synthesis: a sum of exponentially damped sinusoids, each a two-pole resonator. The modes are those of a plate (wood, metal), of an irregular solid (stone, random frequencies from 1.1 to 14 kHz) or of a cylindrical shell (glass). The damping of a material is `d = d0 + π f tan φ` per second (van den Doel, Kry and Pai, "FoleyAutomatic", SIGGRAPH 2001; Klatzky, Pai and Krotkov, "Perception of material from contact sounds", Presence 2000). They are excited by half a sine of force as long as the contact, which is shorter at a higher speed (speed^−0.2, from the contact law of Hertz). A mode that the contact hardly excites is not computed. The point struck changes the amplitudes on each hit. Metal and glass have twin modes that beat. Stone has a floor that rings under it and grit after hard hits. | Wood: modes from 105 to 3800 Hz, the high ones dying in tens of ms; a hard hit reaches higher than a soft one. Metal: a long ring (seconds), dense up to about 10 kHz, slow beating; it may sound like a gong or a bell more than a dented panel. Stone: a short bright click (1.3–12 kHz, under 80 ms) over a low thump; the middle (300–1000 Hz) is thin, so it may sound like two sounds. Glass: a clean ring at 1.65 kHz with a few overtones, perhaps too pure. A real hit also has the sound of the thing that struck. |
| Footsteps | `steps-{grass,gravel,wood,snow}` | The force of a foot over time, a heel and then the ball 85–125 ms later (Cook, "Modeling Bill's gait", AES 22nd Conference, 2002), drives the surface. Gravel and snow: grains (short bursts of noise) at a rate that follows the force and its rise, sizes from a power law, through a few band-pass resonances (Cook, "Physically informed sonic modeling (PhISM)", Computer Music Journal 21(3), 1997). Grass: a muffled thud, a swish of blades, a few dry stems. Wood: a modal floor board under a hard heel and the toe, a scuff, sometimes a creak (a stick-slip train of pulses). Eight steps at 110 a minute, each varied in time, force, the gap from heel to toe and the resonances. | Gravel and snow: dense crunches, gravel brighter and longer than snow; likely the most convincing of the family. Grass: low thud and high swish with nothing between; may sound like a soft shoe on a carpet with a broom. Wood: heel and toe visible, modes up to 3 kHz; the board may sound hollow and tonal, more like a stage than a house floor. |
| Water | `water-drips`, `water-stream`, `water-pouring` | Bubbles (van den Doel, "Physically based models for liquid sounds", ACM TAP 2005): a bubble of radius r rings at about 3/r Hz, decays at `0.13 f + 0.0072 f^1.5` per second and rises in pitch. Drips: a splash and one bubble, in a small tiled room (a reverberator of eight delay lines, Jot and Chaigne, AES 1991). Stream: 900 bubbles a second on each side over low noise. Pouring: bubbles and noise through the resonance of the air left in a bottle, rising from 340 Hz to 2.9 kHz. | Drips: clear chirps at 460–1200 Hz with a short room; likely good. Stream: most energy at 300–900 Hz, little above 5 kHz; likely darker than a brook, nearer a large river or a pot that boils. Pouring: the rising resonance is plain to see and is the cue that a listener knows. |
| Rain | `rain-light`, `rain-heavy` | Drops at random times (a Poisson process): a tick on hard ground, a ringing pat on a leaf, or a splash and a bubble in a puddle, at a random side and a level from a power law of distance, over pink noise between 400 Hz and 9 kHz. 70 and 2200 drops a second; the two files share one gain. | Light: single ticks are seen over a quiet bed; heavy: a dense band with the bubbles of puddles at 1.2–2 kHz and a low rumble. Rain is noise-like by nature, so a model can match it well. |
| Wind and fire | `wind-gusty`, `fire` | Wind: a slow curve of speed moves a broad band of noise, a whistling narrow band (an edge tone whose pitch rises with the speed), leaves in strong gusts and a low buffet; the right side hears each gust later. Fire: a low roar that flickers, a lapping middle, a quiet hiss, and crackles that come in clusters, with now and then a lower pop (after Farnell, "Designing Sound", MIT Press 2010). | Wind: two long swells in 12 s, the whistle rising with them; the gusts are slower than the name says. Fire: crackles over the whole band, clustered; the roar below 300 Hz is strong and may sound like a gas burner more than wood. |
| Shots and an explosion | `shot-outdoors`, `shot-room`, `explosion` | A wave of the form of Friedlander, `(1 − t/T) e^(−bt/T)` ("The diffraction of sound pulses", Proc. Royal Society A, 1946), about 1 ms for a pistol and 28 ms for an explosion; noise of the gas, a thump, saturation, the slide, a casing that bounces (impacts of the modal model). Outdoors: five diffuse echoes, each later one darker, and a low tail; in a room: early reflections within 25 ms and a dense reverberation of 0.8 s. Explosion: a body whose low-pass closes from 5 kHz to 150 Hz, a rolling rumble, echoes, and debris that falls back (stone and wood impacts). | Shots: a sharp crack and a decay of about 0.3 s; the place changes them most. The crack of a real gun has a character that this simple wave lacks, so it likely sounds like a toy or a cap gun at close range; the room version should be more convincing than the dry crack. Explosion: broadband start, closing filter, long rumble and debris that can be seen; likely convincing at a distance, thin up close. |

## Measurements

Two models were ported to Rust to measure their cost, in `crates/vibe-audio/tests/world_sounds_study/`: ignored tests, run by hand, no public API. The impact keeps its modes in groups of eight, so that a group can be computed with vector instructions. The rain is one voice that starts and ends its drops itself.

```text
cargo test -p vibe-audio --release --test world_sounds_study -- --ignored --nocapture --test-threads 1
```

On one development machine (Intel Core i7-9700K, 8 cores at 3.6 GHz, Linux), with other sessions building at the same time (load average about 10). Microseconds of the processor for one second of sound of one voice, alone, without rodio's mixer. ADR-0118 measured what the mixer adds to any source, a file too: about 890 µs per voice and second.

Release: the median of three runs. Dev (the workspace's crates at `opt-level = 1`) in brackets, one run of three medians as well.

### An impact

64 impacts of each material at 2 m/s, each struck at another point, computed to their ends. "Modes" are those that the contact excites enough to be computed (out of the material's count, and twice it with twins). "Per second" is averaged over the whole impact; "first 0.1 s" is while all modes sound, the dearest part. "Made" is the time to compute the modes and the coefficients of one impact, when its contact is reported.

| Material | Modes | Length | µs per second of sound | In its first 0.1 s | Made |
|---|---|---|---|---|---|
| Wood | 30 | 0.27 s | 1,060 (1,000) | 1,510 (1,520) | 4.4 µs (6.1) |
| Metal | 192 | 5.58 s | 2,850 (2,950) | 9,610 (9,860) | 13.7 µs (17.1) |
| Stone | 19 | 0.13 s | 990 (940) | 1,060 (1,010) | 2.3 µs (2.7) |
| Glass | 16 | 1.73 s | 920 (890) | 1,080 (1,070) | 2.3 µs (2.8) |

- **A mode costs about 1 ns a sample**, counted in whole groups of eight (wood: 1.5 ms a second for four groups; metal: 9.6 ms for 24). That dev and release cost the same suggests that the compiler did not use vector instructions in either; the machine code was not checked. A hand-written vector loop is a possible gain of the implementation step, not needed for these numbers.
- **One core computes about 100 metal impacts at their start, or about 650 of wood, at once.** A pile of boxes that falls makes tens of hits in a second, most of them short: the limit on voices (#941) matters more than the cost of each.
- **The first version of the port computed every mode until the slowest was 100 dB down.** Its metal impact cost 53,200 µs a second in dev: the fast modes decayed into denormal numbers, on which the processor is many times slower. Sorting the modes by decay and stopping each group of eight at its own end brought it to 2,950 µs. The design keeps this.
- Making an impact costs a few microseconds, so it can be done on the game thread when the contact is reported, and the voice gets only coefficients.

### Rain

One voice, 10 s, with the bed of noise; "at once" is the most drops that sounded together.

| Drops a second | µs per second of sound | Share of a core | Drops at once |
|---|---|---|---|
| 70 (light) | 830 (1,790) | 0.08 % | 4 |
| 300 | 1,150 (2,330) | 0.12 % | 7 |
| 1,000 | 2,280 (2,850) | 0.23 % | 18 |
| 2,200 (heavy) | 4,350 (5,610) | 0.43 % | 26 |
| 5,000 | 9,050 (12,010) | 0.90 % | 44 |
| 10,000 | 17,870 (31,700) | 1.79 % | 77 |

- **A drop costs about 1.7 µs** over its life (a tick of a few ms through a band-pass, or a bubble with one `sin` a sample). Heavy rain is less than half a percent of a core: rain is one of the cheapest families, and a stereo rain (two beds, drops placed in both) is about twice this.
- The prototype's numbers in Python are no measure of cost: the 26 files take about 20 s to render on four processes.

## Options considered

### Which families a model makes, and which stay recordings

Ranked by value for a game against cost (in the engine's code, on the processor, and for whoever makes the content):

| Rank | Family | Value | Cost | Recommendation |
|---|---|---|---|---|
| 1 | Impacts of objects (wood, metal, stone, glass, and more by table) | High: every game with physics has them; a recording cannot follow the force, the size and the point struck, and the same hit repeated is what a listener notices first | A resonator bank and a material table; the physics must report impulses (below) | Model, with recordings allowed for a material |
| 2 | Rain | High for any outdoor game; follows the strength of the rain continuously, which loops of recordings do only by cross-fading | Very cheap; one voice | Model |
| 3 | Wind | High, as rain; gusts that never repeat | Very cheap | Model |
| 4 | Footsteps on granular ground (gravel, snow, sand, dry leaves) | High: heard all the time; the model follows the speed and the weight | Cheap; needs the ground's material | Model |
| 5 | Footsteps on hard and soft floors (wood, stone, grass, carpet) | High | The model is cheap, but a small set of recordings varied in pitch and level is hard to beat for these | Recordings, or the model where the maintainer finds it good enough by ear |
| 6 | Water: drops, splashes of objects into water, pouring | Medium; splashes reuse the impact path with a water material | Cheap | Model |
| 7 | Fire | Medium | Cheap | Model for the crackle; the roar is easy to replace by a recording |
| 8 | Flowing water (streams, rivers) | Medium | Cheap, but the prototype is darker than a real stream | Recordings until a model is judged good enough |
| 9 | Explosions | Medium; debris from the impact model is the part that a recording cannot give | Medium | A recording for the blast, the model for debris; the whole model at a distance |
| 10 | Shots | Low to medium: each weapon is designed and recognised | Medium | Recordings for the shot; the place (echoes, room) computed for every sound, as its own step |

**Stay recordings**, because a model is either far from good or far more work than a file: voices and speech, animals, music (ADR-0118 covers computed music), engines and machines, crowds and cities, sounds of the interface, a designed weapon, and any "hero" sound that a designer shapes by hand. Scraping and rolling (a contact that lasts) can be modelled with the same modes driven by noise that follows the speed of sliding (van den Doel, Kry and Pai, 2001), but they need contacts that persist with their speed of sliding; they are a later step.

### What drives each model

| Model | What it needs | Where it comes from today | What must be added |
|---|---|---|---|
| Impact | The two entities, the point, the impulse along the normal (or the speed along it), the materials and sizes of both | Nothing: `CollisionStarted` has the entities only | An event of the physics for a contact that starts with force: point, normal, impulse, relative speed (from the contact-force reports of the library, which the engine turns off today). A material on the collider's entity. The size from the collider's shape |
| Footsteps | The speed, the ground's material, a landing and its speed | `CharacterState`: `grounded`, `ground`, `velocity`, `vertical_speed` | A material on the ground's entity. The step is placed by distance walked (a stride of about 0.7 m, shorter at a run); a landing is `grounded` from false to true, with the vertical speed of the step before |
| Rain, wind | Strength of the rain, speed and gustiness of the wind | Nothing | A component that the game sets (below); a weather system, when the engine has one, writes the same values |
| Water, fire | Flow; size of the fire | Nothing | A component, as for rain |
| Explosion debris | The same as impacts, from small bodies or computed directly | — | Nothing beyond impacts |

The **impulse** is the better measure: it grows with the mass and the speed, and the contact force reports of the library give it after the solver. A threshold per collider keeps resting contacts silent. Several contacts of one pair in a short time (a box that lands on its edge and then its face) give several hits; a short window per pair (about 30 ms) keeps the loudest.

### Where the samples are computed

| | A: on the device thread, a voice per sound (ADR-0118, option A) | B: computed ahead into buffers, a few versions per material and force class |
|---|---|---|
| Variation | Each hit is new: point, force, size | As many as computed (for example 4 × 3 classes × each material) |
| Follows the game while it plays | Yes: rain, wind, fire and water change through atomics, as the gains do | No: continuous sounds cannot be buffered |
| Cost | On the device thread, per voice (measured above); making an impact's modes on the game thread | Memory (an impact of 0.5 s is 96 KB mono) and time at load |
| Risk | A burst of contacts (a pile that falls) makes many voices; a limit is needed (#941) | Repeats become audible |

Recommended: **A**, for all of them. B is only a fallback for an impact on a very slow machine, and needs nothing of its own: the same model renders into a `Sound`.

### How a game describes them

1. **A material of the world as a file kind of its own** (TOML, like `.vsheet`), named by a component on the collider's entity. It holds what an impact on it sounds like (the modes as a few numbers, or the shape and the damping), what a step on it sounds like (grain model and its numbers, or a list of recordings), and later scraping. Many colliders share one file; the editor can show it, play it at a force, and draw it.
2. **Fields on the `Collider`**: the physics would depend on sound, and two colliders of one object would repeat them.
3. **A table in code only**: the editor could not show it.

For continuous sounds (rain, wind, water, fire): **components with a few numbers** (strength, speed, gustiness, flow, size) that the game changes every frame, as it changes `AudioSource::volume`. They are not files because their values are the state of the game, not a design. A placed one (a fire, a stream) has a place, as `AudioSource` with `spatial` has. A component of continuous sound is played by a `Voice` like any other source, in the group `Effects` or a group of its own.

Shots and explosions, if they are computed later, are descriptions of several layers. Whether a `.vsound` of ADR-0118 has one voice or several is question 2 of that record; this record does not answer it.

### Shared parts with #937

The models need, from `vibe-audio`'s `synth` of #937: the portable random numbers, white, pink and brown noise, the state-variable filter, envelopes, portable `sin` and `exp`. They add: a bank of two-pole resonators in groups of eight, a band-pass of the cookbook form, a scheduler of grains at random times (Poisson, with a rate that a curve thins), a bubble (a sine that decays and rises), and later a reverberator (eight delay lines). All are pure code that can render without a device, as ADR-0118 asks.

## Decision

1. **The engine computes impacts, rain, wind, footsteps (on granular ground, and on wood and grass), water (drops, splashes, a stream, pouring), fire and explosions with models**, on the device thread, one voice per sound, through the same `Voice` as files (option A). Shots, voices, music, machines and designed sounds stay recordings; a world material may name recordings instead of a model for its steps or its hits.
2. **The physics reports a contact that starts with force**: a new event with both entities, the point, the normal, the impulse along the normal and the relative speed along it, from the contact-force reports of the library, for colliders that ask for it, above a threshold. In 3D and 2D from the same source.
3. **A material of the world is a file kind of its own**, TOML, named by a component on a collider's entity. It describes the impact (modes or shape, damping, contact) and the steps (a grain model, or recordings). Its frequencies are for a reference size; the size of the collider scales them.
4. **The impact model**: a bank of damped resonators excited by half a sine of force; the force sets the length of the contact (speed^−0.2) and the level (speed^0.85); the point struck is drawn from a seed for each hit; modes that the contact hardly excites are not computed; the modes are grouped by their decay and a group stops when it is 100 dB down (see "Measurements"). The modes are made on the game thread when the contact is reported and handed to the voice. Contacts of one pair within about 30 ms are one hit. The voices of impacts have a limit, and the quietest is dropped first (#941).
5. **Footsteps follow the character controller**: a component on the character asks for them; a step every stride walked, its force from the speed; a landing from the vertical speed; the ground's material chooses the model.
6. **Rain, wind, flowing water and fire are components with a few numbers** that the game sets; their voices read them through atomics.
7. **The parts are those of #937** plus a resonator bank, a band-pass, a grain scheduler and a bubble, in `vibe-audio`. No new dependency.

## Consequences

- A game with physics gets hits that follow the force without a recording per object, and can still use recordings where they sound better.
- The physics does a little more work for colliders that ask for impacts: the contact-force reports of the library, after the solver.
- Many impacts at once are many voices: the limit on voices (#941) becomes needed before impacts are on by default.
- The materials are content: a designer tunes them by ear. The editor needs a panel for them, with a slider of force and a button to play.
- The prototype stays in `tools/sound-study/` as the place to try a model before it is ported; it is not part of the engine.

## Steps

Each is an issue, part of #803. The order keeps the pull requests independent where possible.

| Step | Issue | What | Depends on |
|---|---|---|---|
| 1 | #975 | The physics reports a contact that starts with force (point, normal, impulse, relative speed), in 3D and 2D | |
| 2 | #976 | The impact model and the world material file, rendered without a device | #937 |
| 3 | #977 | Impacts played from the physics events, merged per pair, with a limit | #975, #976, #938, #941 |
| 4 | #978 | Rain and wind voices with their components | #937 |
| 5 | #979 | Footsteps from the character controller | #976, #977 |
| 6 | #980 | Drops, splashes and fire | #976, #978 |
| 7 | #981 | A reverberator of the place (rooms, outdoor echoes) for every sound: a study first. The study is done and chose none ([ADR-0141](ADR-0141-a-reverberator-of-the-place-is-not-chosen-yet.md)); the work starts again under a new issue | |
| 8 | #982 | The physics demo uses impacts, steps, rain and wind | #977, #978, #979 |
| 9 | #983 | The editor edits and plays world materials and shows the components | #976, #943 |

Steps 1, 2, 4 and 7 can be worked on at the same time: they touch different crates or different files. Steps 2 and 4 both add files to `vibe-audio`'s `synth` of #937, and only one line each to its `mod.rs`.

## Public names

The first four are on develop as named here: `.vsurface` and `Surface` (#1002), `ContactImpact` and `impact_threshold` (#1000). The others are chosen in the pull request of their step; alternatives in brackets.

- The file kind of a material of the world: `.vsurface` (`.vmaterial` is near the render material; `.vfoley`, `.vhit`).
- The component that names it: `Surface` (`SoundMaterial`, `AcousticMaterial`).
- The event of the physics: `ContactImpact` (`CollisionImpact`, `ImpactStarted`), with `entity_a`, `entity_b`, `point`, `normal`, `impulse`, `relative_speed`; on the collider, a threshold `impact_threshold` (`impact_events: Option<f32>`).
- The components of continuous sounds: `RainSound { drops_per_second }`, `WindSound { speed, gustiness }`, `WaterSound { flow }`, `FireSound { size }` (or one `Ambience` with a kind).
- The component of footsteps: `Footsteps { stride }`.
- In a `.vsurface`: `[impact]` with `modes` (a shape: `plate`, `bar`, `shell`, `random`), `fundamental`, `damping`, `internal_friction`, `contact`; `[steps]` with `model` (`grains`, `board`, `samples`) and its numbers, or `files`.

## The maintainer's verdict

The maintainer listened to the 26 sounds of the prototype on 2026-12-16: "They are not bad. The whole approach is promising. Not quite premium quality yet, but sure we can keep them."

| Family | Sounds | Verdict |
|---|---|---|
| Impacts | wood, metal, stone, glass | Models |
| Footsteps | grass, gravel, wood, snow | Models, also on wood and grass, where this record had leaned to recordings |
| Water | drips, stream, pouring | Models, also the stream, where this record had leaned to recordings |
| Rain and wind | light and heavy rain, gusty wind | Models |
| Fire and explosion | fire, explosion | Models, the explosion whole and not only its debris |
| Shots | outdoors, in a room | Recordings |

"Not quite premium" is the measure for the steps: each model is ported as the prototype made it, then tuned by ear against its first version. The stream and pouring belong to step 6 (#980). The explosion has no step of its own yet.

## Answers of the maintainer

1. Which families: as in the verdict above.
2. Impacts from the impulse of the physics: yes. The event of #1000 carries the impulse and the relative speed, and the maintainer merged it.
3. One file per world material: yes, the `.vsurface` of #1002, merged.
4. The models first, recordings for steps and hits later.

## Listening material

The pages that were listened to, with their WAV files, waveforms and spectrograms, are kept frozen in the maintainers' private research repository, `research/engine-studies/sound-2026-12/`, with the commit of the engine that made each: the 26 sounds of this study, the engine's impacts beside the prototype (#976), and `.vsound` files played by the engine (#938). The first two can be made again with `python3 tools/sound-study/render.py` and `python3 tools/sound-study/compare_impacts.py`. A later version of a model is judged against that copy.
