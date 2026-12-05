# REQ-RND-031: Restructuring the renderer changes neither the picture nor the speed

| Field | Value |
|---|---|
| ID | REQ-RND-031 |
| Area | Rendering |
| Priority | High |
| Status | Proposed |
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
5. The benchmark, as the median of five runs on the same machine in the same hour, is not more than 3% slower in any scene.
6. The pull request of such a change names the commit it was compared with and the result.

## Verification

| Criterion | How |
|---|---|
| 1 to 4 | The tool itself, with a test that a changed picture makes it fail |
| 5 | `vibe-benchmark`, run by hand on an Apple M5 and reported in the pull request |
| 6 | Review |

No test exists yet.

## Notes

Where the values come from, since no study applies: pictures with temporal anti-aliasing are equal from run to run on one machine only if the frames are the same, so the tool draws a fixed number of frames with a fixed step of time. The limit of 1 of 255 allows a shader to add the same numbers in another order, and nothing a person can see. Runs of the benchmark on a warm Apple M5 differ by up to 7% (`devlog/status/rendering.md`), which is why the criterion asks for a median of five and allows 3%.

CI has no GPU that is fast enough to time, so criterion 5 is checked by hand. Criteria 2 and 3 hold on one machine and one driver, not between machines.
