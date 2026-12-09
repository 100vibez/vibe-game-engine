# REQ-RND-015: Benchmarks can be repeated and compared

| Field | Value |
|---|---|
| ID | REQ-RND-015 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Step 1 of the Renderer Design, `docs/rendering/design.md` |
| Crates | `vibe-benchmark` (`tools/benchmark`) |

## Requirement

The repository SHALL contain benchmarks that draw fixed scenes in a fixed way and write a report that can be compared with an earlier one.

## Rationale

The measurements of the assessment came from a scratch program that is not in the repository. The `stress-test` example opens a window, follows the display's refresh rate and reports nothing. Every later step of the design has to show its effect, and the same scene will be measured in other engines, in a separate repository.

## Acceptance criteria

1. One command runs all benchmarks or one of them by name, without a window and without waiting for a display.
2. There are generated scenes for many objects, for many lights and for many materials, each in several sizes, and the reference scene (REQ-RND-016).
3. The camera moves along a path that depends only on the frame number. Two runs draw the same pictures.
4. Frames before the first measured one are left out, and their number is fixed.
5. The report has the average frames per second (FPS), the FPS of the slowest 1% of the frames ("1% low"), the frame times behind both, the times per pass (REQ-RND-014), the counters (REQ-RND-013) and the time to load the scene.
6. The report names the machine, the GPU, its driver interface, the engine's commit, the size of the picture and the settings. It is a text file that a program can read.
7. A command compares two reports and prints what changed. It warns when they come from different machines or settings.
8. CI runs the smallest size of each generated scene and checks the counters. It does not judge times.

## Verification

Criteria 1, 2 and 5 to 8 by running the commands; the issue records their output. Criterion 3 by a test that draws two runs of a short path and compares the pictures. Criterion 4 by inspection.

State on 2026-12-09: the benchmark is built in `tools/benchmark` (see its README). Still open, in #91: scenes with many materials, the counters of [REQ-RND-013](REQ-RND-013.md) in the report, and a run in CI. The status becomes `Verified` when those are there and every criterion has its recorded run.

## Notes

FPS is calculated from the time that all measured frames took, and not as an average of the FPS of single frames. "1% low" is calculated from the average time of the slowest 1% of the frames. The comparison with other engines has to use the same definitions.

Reports of our own engine can be kept in `devlog/`. Results of other engines are not part of this repository.

GPU memory is not in the report yet. It is added when the renderer has a budget for it (step 6).
