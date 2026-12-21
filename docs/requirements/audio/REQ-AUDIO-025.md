# REQ-AUDIO-025: A character on the ground takes a step each stride it walks, and a landing sounds both feet

| Field | Value |
|---|---|
| ID | REQ-AUDIO-025 |
| Area | Audio |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #979; [ADR-0124](../../decisions/ADR-0124-sounds-of-the-world-made-by-models.md), step 5 (study #973), [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/979#issuecomment-7897066435) |
| Crates | `vibe-engine`, `vibe-audio` |

## Requirement

A component of footsteps on a character of the character controller SHALL give the character steps from what the controller wrote in each fixed step (`CharacterState`), in 3D and in 2D.
- **Walking.** While the character is grounded, it SHALL take a step each time the distance that it moved along the ground reaches its stride. The force of the step SHALL grow with the speed. The feet SHALL alternate.
- **A landing.** When the character becomes grounded after it fell, it SHALL land on both feet. The force SHALL grow with the downward speed of the fixed step before.
- **In the air.** A character that is not grounded, sliding included, SHALL take no step.
- **Variation.** Each step SHALL vary in time, force, gap from heel to toe and resonances, from a seed of its own.
- **Repeatable.** The steps SHALL depend only on the fixed steps, not on how the fixed steps fall into frames.

## Rationale

ADR-0124 decides that footsteps follow the character controller (its decision, point 5): "a component on the character asks for them; a step every stride walked, its force from the speed; a landing from the vertical speed". Its "What drives each model" proposes a stride of about 0.7 m.

What the controller gives, checked on `develop` (`crates/vibe-physics/src/character/`, and `vibe-physics-2d` from the same source):
- `move_characters` runs in `Phase::FixedStep`.
- It writes `CharacterState { grounded, sliding, ground, velocity, vertical_speed }` for each character in each fixed step:
  - `velocity` is the translation of the step divided by its length;
  - `vertical_speed` is 0 on the ground (`settle` in `movement.rs`), so the speed of a landing is the value of the step before.
- A character that the controller has not moved yet has the default state: not grounded, with a vertical speed of 0.

The choices of this proposal, and why:
- **The distance moved, not what the game asks.** `CharacterMotion::walk` is what the game asks. A character that walks into a wall moves nothing, so it takes no step. The distance is the horizontal part of the translation: x and z in 3D, x in 2D. A walk down a slope or a stair is counted by its horizontal distance.
- **The first step after half a stride.** The distance starts at half a stride when the component is added and at each landing. A stride of 0.7 m at 1.4 m/s is half a second, and a walk would otherwise be silent for that long. A character that stops keeps the distance it walked since its last step, as a foot that is mid-stride.
- **A landing needs a fall.** A character that was placed on the ground starts not grounded with a vertical speed of 0. A landing therefore needs a vertical speed below 0 in the fixed step before, or every character would land when it appears. The vertical speed of a fall is negative (`blocked` in `movement.rs`), so the force of a landing comes from its magnitude, the downward speed.
- **Forces.** The study heard steps of force 1, at 110 steps a minute. This proposal gives force 1 to a walk at 1.4 m/s, and to a landing at 3 m/s (a fall of about 0.46 m). The base force is kept between 0.5 and 2. The second foot and the variation then make the force of a step from 0.3825 to 2.2. REQ-AUDIO-024, criterion 6, keeps the shipped steps below −1 dBFS at 2.2.
- **Variation as in the study.** The study varies each step within 12 ms in time, by 0.85 to 1.1 in force, and by 85 to 125 ms in the gap from heel to toe. The two feet differ: the second is at 0.9 of the first.
  - A step of a game cannot come before the fixed step that causes it, so it is only delayed, by 0 to 12 ms.
  - The study has no landing. Both feet with a short gap between them is new here.
- **A delay inside the voice.** The voice of a step starts in the frame that runs its fixed step, as any sound that a system starts in that frame. Its delay is silence at the start of the voice. Both feet of a landing can therefore start in the frame of the landing, 30 to 60 ms apart, and the limit decides on both in that frame.
- **Steps, not frames.** As for impacts (REQ-AUDIO-014), the controller moves in fixed steps, so counting steps in them makes them repeatable at any rate of the display.

## Acceptance criteria

The character has a capsule of radius 0.3 m and height 1.8 m on a static floor with its top at y = 0, with the default `CharacterController`, gravity 9.81 m/s², fixed steps of 1/60 s, a stride of 0.7 m and the seed 1, unless a criterion says otherwise.
- **Reading the steps.** The tests read the steps that the engine takes: the character, the fixed step, whether it is of a landing, the foot, the base force, the force, the delay, the gap from heel to toe and the seed. How they read them is chosen at G3.
- **The force of a step** is its base force (criteria 4 and 7), times 1 for the first foot and 0.9 for the second, times the factor of criterion 6. It is not kept within a range after that, so it lies from 0.3825 to 2.2.
- **The delay** of a step is in seconds, from the first sample of its voice to the start of its sound (REQ-AUDIO-026, criterion 4).
- **Speed.** The speed of a fixed step is the length of the horizontal part of its translation divided by the length of the step.
- **Thresholds.** Those marked (proposed) are chosen by this proposal.

1. **The cadence.**
   - Walking straight at 1.4 m/s for 10 s from rest gives 20 steps.
   - At 2.8 m/s it gives 40.
   - The first step comes when the character has moved half a stride since the component was added, within one fixed step. Each later step comes a stride after the one before, within one fixed step.
   - A stride of 1.4 m at 1.4 m/s gives 10 steps in 10 s.
2. **Only what is moved counts.**
   - A character that stands still takes no step.
   - A character that walks into a wall and does not move takes no step.
   - Walking down a slope of 30° counts the horizontal distance moved: the number of steps is that distance less half a stride, divided by the stride, plus one, rounded down.
3. **The feet.**
   - Walking steps alternate between the two feet, the first and the second.
   - A landing puts down first the foot that would have walked next, then the other. The next walking step is again on the foot after the landing's second.
4. **The base force of a walk** is the speed of its fixed step divided by 1.4 m/s, kept between 0.5 and 2 (proposed).
   - At 0.7, 1.4, 2.8 and 4.2 m/s, the base forces are 0.5, 1, 2 and 2.
5. **No walking step in the air.**
   - A jump at 1.4 m/s takes no walking step from the fixed step that leaves the ground to the one that lands. The landing of criterion 7 is the only step in that time.
   - A character that slides down a slope too steep for it takes no step.
   - Walking off a ledge takes no step while it falls.
6. **Variation.** The first 200 walking steps of a walk at 1.4 m/s draw these values from their seeds:
   - a delay from 0 to 12 ms;
   - a factor of the force from 0.85 to 1.1;
   - a gap from heel to toe from 0.085 to 0.125 s;
   - the tuning of the resonances, as REQ-AUDIO-024 draws it.

   Each value stays within its range, and no two of the 200 steps have the same delay, factor and gap.
7. **A landing.**
   - A fall from 0.5 m gives one landing, in the fixed step in which the character becomes grounded. It is two steps in that fixed step, one for each foot.
   - The delay of the first foot is drawn as in criterion 6. The delay of the second is that of the first plus 30 to 60 ms (proposed), drawn from its own seed.
   - The base force of both is the downward speed of the fixed step before (the vertical speed with its sign turned), divided by 3 m/s and kept between 0.5 and 2 (proposed).
   - A landing from 2 m has a base force at least 1.5 times that of a landing from 0.5 m.
   - The walking step after a landing comes half a stride later.
   - A character placed on the floor becomes grounded without a fall, and takes no landing.
8. **Seeds and frames.**
   - The seed of a step is made from the seed of the output, the character, the fixed step and the index of the step in it, and from nothing else.
   - Two runs with the same fixed steps take the same steps, one at frames of 1/30 s and one at frames of 1/60 s: the same fixed steps, feet, forces, delays, gaps and seeds.
9. **In 2D.** A character of `vibe-physics-2d` that walks along x at 1.4 m/s for 10 s gives 20 steps, and a fall of 0.5 m gives one landing.

## Verification

Integration tests in `crates/vibe-engine/tests/footsteps.rs` (`footsteps/walking.rs` for criteria 1–5, `footsteps/landing.rs` for criteria 6–9, with their shared parts in `footsteps/common.rs`), with the 2D case behind the feature `physics-2d`. They drive the fixed step and the frames themselves, without a sound device, and read the steps from the event `Footstep` ([ADR-0162](../../decisions/ADR-0162-footsteps-computed-on-the-game-thread.md)). The gait also has unit tests in `crates/vibe-engine/src/footsteps/gait.rs`, which also bound a stride that is too short or not a number and a long move in one fixed step, and `a_suspended_character_takes_no_step` checks that a suspended character takes no step (REQ-CORE-028). Pull requests do not run them: the workflow "Full tests" does (`cargo nextest run --all-features` in `.github/workflows/full-tests.yml`), and alone `cargo test -p vibe-engine --all-features --test footsteps`.

| Criterion | Test |
|---|---|
| 1 | `req_audio_025_steps_come_at_the_cadence_of_the_speed` |
| 2 | `req_audio_025_only_the_distance_moved_counts` |
| 3 | `req_audio_025_the_feet_alternate` |
| 4 | `req_audio_025_the_force_grows_with_the_speed` |
| 5 | `req_audio_025_no_step_in_the_air` |
| 6 | `req_audio_025_each_step_varies_from_its_seed` |
| 7 | `req_audio_025_a_landing_sounds_both_feet_louder_from_higher` |
| 8 | `req_audio_025_the_steps_do_not_depend_on_the_frames` |
| 9 | `req_audio_025_a_2d_character_walks_and_lands` |

## Notes

- **Left to G3:**
  - the names of the component and of its stride (ADR-0124, "Public names", proposes `Footsteps { stride }`);
  - the name and the place of the system;
  - how tests read the steps.
- **A shorter stride at a run.** ADR-0124 says that a stride is "shorter at a run". This proposal keeps one stride for each component, which the game can change while it plays. A stride that follows the speed is left to a later step.
- **The other requirements.** How a step sounds is REQ-AUDIO-024. Which surface sounds, and how the step is heard, is REQ-AUDIO-026.
