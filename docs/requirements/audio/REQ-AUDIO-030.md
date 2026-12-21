# REQ-AUDIO-030: In the physics demo the player hears what falls, what the character walks on and how the weather changes

| Field | Value |
|---|---|
| ID | REQ-AUDIO-030 |
| Area | Audio |
| Priority | Low |
| Status | Accepted |
| Source | Issue #982, step 8 of [ADR-0124](../../decisions/ADR-0124-sounds-of-the-world-made-by-models.md), [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/982#issuecomment-7897067765) |
| Crates | `physics-demo` |

## Requirement

The physics demo SHALL let a player compare computed sounds by dropping objects on stone, walking from gravel to wood and back, and changing rain and wind independently with the keyboard.

## Rationale

In `examples/physics-demo/src/main.rs`, five cubes fall on a static platform. Space adds a cube and S adds a sphere. The colliders do not ask for impacts and the demo sets no surface or listener. R skips the first body in query order and removes the rest. With more than one piece of ground, that could remove part of the walk.

The [listening verdict](../../decisions/ADR-0124-sounds-of-the-world-made-by-models.md#the-maintainers-verdict) favours models for all four sounds. The example can show what controls them without a recording or a separate asset download. Wood has both a hit and a step in the proposal for footsteps. Using the same material for a cube and a board lets the player hear the difference.

## Acceptance criteria

Unless testing an unavailable surface, compare sounds with the surfaces loaded, the initial gravity, available voices and an output that can play sound. The player can clear the falling objects to listen to footsteps or weather alone.

1. **Start.** From the repository root, `cargo run --release -p physics-demo` uses the shipped surface files. One stationary listener hears the platform and the walk. The five initial cubes, extra drops and walking never wait for a surface file. Log a missing or invalid file by name. For a loading or failed surface apply REQ-AUDIO-014 and REQ-AUDIO-026 at the event, with no later replay. Rain and wind start at zero and the character stands still.
2. **Drops.** Every initial and added cube uses wood, every sphere uses metal and the platform uses stone. Cubes and spheres ask for impacts above 0.5 N·s. On an isolated first landing of a dropped cube or sphere on the platform, the player hears the object and the stone through REQ-AUDIO-014. A collision of a cube and sphere above the threshold on their own sounds wood and metal. Pressing a drop key alone makes no sound.
3. **Walk.** A visible character starts on gravel. Holding Right walks along a level path onto wood. Holding Left walks back. Each half has a distinct appearance and at least 3.5 m of travel from the join to the stopping point. Release the key, hold both or reach the end and the character stops. The path lies outside the stone platform, beyond its z = 10 m edge. The character stays on the path. Clear the drops with R for the walking comparison. At 1.4 m/s with a stride of 0.7 m, a full crossing gives at least four walking steps on each material. The ground under the character selects the sound through REQ-AUDIO-024, REQ-AUDIO-025 and REQ-AUDIO-026. Standing still starts no steps.
4. **Weather.** X raises rain and Z lowers it through 0, 70, 300 and 2,200 drops per second. V raises wind and C lowers it through 0, 5, 10 and 20 m/s at a fixed gustiness of zero. Each press moves one position. Holding a key gives no repeats. At an end, pressing farther has no effect. Opposite presses together on one control cancel. Changing one leaves the other playing at its setting. Both can sound together. The same voices follow the settings through REQ-AUDIO-021, REQ-AUDIO-022 and REQ-AUDIO-023.
5. **Existing controls.** Space and S still drop one object per press. Up and Down still change vertical gravity by +1 and −1 m/s² respectively and G restores −9.81 m/s². R clears all dropped objects including the initial cubes, leaving the platform, path, character, listener, gravity and weather settings intact. The window title counts every entity with `RigidBodyType`, including static ground, shows vertical gravity and shows the selected rain rate and wind speed with units.
6. **Guide.** `examples/physics-demo/README.md` gives the command, keys, initial settings and an order in which to hear each sound alone and the two weather sounds together. It names the materials, explains how contact impulse, mass and size affect a hit, how distance walked, speed and ground affect steps, and what the weather numbers and fixed gustiness mean. It distinguishes a quiet scene from unavailable sound output.

## Verification

Planned tests in the `physics-demo` binary target, run with `cargo test -p physics-demo --bin physics-demo req_audio_030`. The Full tests workflow runs this binary target with `cargo nextest run --all-features`. The pull request workflow selects libraries and the editor test target. Exercise the demo's own setup, input handling, physics and audio without a window, GPU or sound device. Use fixed random choices for drops, a fixed output seed, one 1/60 s physics step per frame and 800 stereo frames from the 48 kHz offline mixer per frame. Use fresh runs for isolated sounds. Check that samples are finite throughout. Use the event and voice observations of the cited requirements alongside the samples.

| Criteria | Planned check |
|---|---|
| 1–2 | `req_audio_030_drops` checks the five bodies, listener and first contacts. Hold back wood through a cube landing and a walk onto wood. Check that the initial cubes fall, an extra cube drops, stone sounds and the stride advances without wood voices. Load wood and check that only new hits and steps can sound it. Repeat with a missing file and a malformed file, checking silence on wood and the logged name in each case. In separate trials drop one cube and one sphere onto stone, then collide them in mid-air. For each trial check silence before contact, the pair and both surface voices at the first qualifying hit, and nonzero output from that hit. Disable impact requests on both bodies as a silent control. |
| 3 | `req_audio_030_walk` clears the drops, checks both ground bounds against the platform edge, walks the path in each direction and checks ground IDs, steps per side and the corresponding step samples as in REQ-AUDIO-026. Check both ends, both keys and release midway. After the last step finishes, another second standing still gives silence. |
| 4 | `req_audio_030_weather` drives both controls up and down, including holds, opposite presses and both limits. Check the values received by each voice. For each sound alone compare the root mean square over 10 s at each setting after settling, as in criterion 9 of REQ-AUDIO-021 and REQ-AUDIO-022. It rises with each positive setting. From a quiet start zero gives silence. With both on, check both voices contribute samples and changing one restarts neither. |
| 5 | `req_audio_030_controls` adds both shapes, changes gravity and weather, clears twice and checks the surviving entities and title values, comparing the count before and after each clear with the number of entities carrying `RigidBodyType`. Restore gravity, walk and drop again. |
| 1–6 | By hand, follow the README from a fresh start with a display and stereo output. Check visible landings against the sounds, clear with R, cross both ways and listen for the change at the join. Stop, try each weather control alone and then together, return both to zero and check the title and README against the controls. Record the revision, machine, output and observations. |

## Notes

REQ-AUDIO-014 (#977), REQ-AUDIO-021 through REQ-AUDIO-023 (#978) and REQ-AUDIO-024 through REQ-AUDIO-026 (#979) are Accepted. Implementation depends on delivery of those requirements. They own the models, timing and voice limits. The keys, materials, path and settings here are proposed choices for this example. Steady wind makes it easier to compare speeds. The manual check covers the picture and actual playback. Offline samples alone cannot establish either.
