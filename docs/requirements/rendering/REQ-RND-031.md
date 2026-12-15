# REQ-RND-031: Restructuring the renderer changes neither the picture nor the speed

| Field | Value |
|---|---|
| ID | REQ-RND-031 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | ADR-0010, "Steps"; issue #217 |
| Crates | `vibe-renderer`, `vibe-engine`, `tools` |

## Requirement

A change that restructures the renderer without the aim to change what is drawn SHALL leave every picture of a fixed set of scenes as it was, and SHALL not make a frame slower.

## Rationale

The steps of ADR-0010 move every pass of the renderer. The picture tests measure single points with a tolerance, so that a small shift of brightness or a lost effect in one corner can pass them. The comparison with the path tracer allows differences of several percent. Neither says "nothing changed".

## Acceptance criteria

1. One command draws a fixed set of scenes with the engine of the working copy and with that of a named commit, on the same machine, and compares the pictures. The set has every version of every slot at least once, and the scenes of the benchmark.
2. For a change that touches no shader: every picture is equal in every byte.
3. For a change that touches a shader: no channel of any pixel differs by more than 1 of 255 in the picture for the display, and the mean difference is at most 0.01%.
4. The command fails when a limit is missed, and writes the two pictures and their difference.
5. The benchmark is not more than 3% slower in any scene. Both versions are measured on the same machine, as follows: one run that does not count comes first, then the two versions are run in turn, five times each and without a pause. The medians are compared. When a scene is within 1% of the limit or misses it, the measurement is repeated once with the other version first, and the mean of the two results counts.
6. The pull request of such a change names the commit it was compared with and the result.

## Verification

| Criterion | How |
|---|---|
| 1 to 4 | `scripts/same_pictures.sh`. The set has a 2D game since issue #628: `game-2d`, the meadow of `examples/sprite-game`, without its title screen, after 40 frames without input (`tools/benchmark/src/game_2d.rs`). It is the one picture with the version `none` of the surface slot. That the set has every version of every slot (criterion 1): `req_rnd_031_the_set_has_every_version_of_every_slot` in `tools/benchmark/src/pictures.rs`, without a GPU. Unit tests of the comparison in `tools/benchmark/src/same.rs`: equal pictures pass, one changed byte fails, the limits for shaders hold on both sides, and `a_changed_picture_makes_the_comparison_fail_and_writes_the_difference` |
| 5 | `vibe-benchmark`, run by hand on an Apple M5 and reported in the pull request |
| 6 | Review |

The comparison was first tried on a change of the engine that alters a picture in pull request #315: `scripts/same_pictures.sh` found 26 of 27 pictures equal in every byte and reported the one that differed, `scale-half`, the only picture at a render size smaller than the display, which that change was meant to alter. Criterion 5 has no command: the runs are started by hand.

## Notes

Where the values come from, since no study applies: pictures with temporal anti-aliasing are equal from run to run on one machine only if the frames are the same, so the tool draws a fixed number of frames with a fixed step of time. The limit of 1 of 255 allows a shader to add the same numbers in another order, and nothing a person can see. Single runs of one build on an Apple M5 differ by several percent (see below), which is why the criterion asks for a median of five and allows 3%.

**Why criterion 5 names the order of the runs.** The first text asked only for a median of five. Measured that way, the version that ran second in each pair came out up to 3% slower, which is as much as the limit. The cause is not the order: a machine that has just worked is slower. One build was run twelve times on 2026-12-07, seven times in a row, then three times after 8 minutes of rest, then twice after 2 minutes of rest:

| Scene | First run after a rest, against runs 4 to 7 |
|---|---|
| `sponza` | 2.1%, 10.5% and 9.1% faster |
| `objects-2500` | 6.4%, 8.2% and 11.7% faster |
| `objects-10000` | 10.5%, 8.3% and 10.0% faster |
| `lights-64` | 6.1%, 5.2% and 5.6% faster |
| `lights-1024` | 11.9% slower, then 3.5% and 6.4% faster |

From the second run on, the times stay level, with single runs up to 13% off, and one 33% off while other programs worked. So the run that does not count takes the fast first run away from both versions, and running in turn spreads what is left evenly.

**How exact the result is.** Measured as criterion 5 says, with the build of `develop` twice in each round, the build differed from itself by -1.5% to +1.1%. A difference below 2% is therefore not a finding. In a round during which a video played on the machine, a change that only removed unused code came out 4.9% slower in one scene. Repeated with the other version first it was 1.2% faster there, and on a quiet machine equal.

**What is not known.** Whether the machine slows down because it is warm or because the system limits its power. The readings that tell the two apart need administrator rights and were not taken. The rule for results close to the limit is a workaround for this: it does not remove the cause, it cancels its effect on the comparison. The measurement above was made while other sessions used the machine, which explains part of the spread.

CI has no GPU that is fast enough to time, so criterion 5 is checked by hand. Criteria 2 and 3 hold on one machine and one driver, not between machines.
