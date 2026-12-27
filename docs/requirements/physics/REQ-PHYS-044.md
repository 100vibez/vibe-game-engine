# REQ-PHYS-044: The same step on every machine

| Field | Value |
|---|---|
| ID | REQ-PHYS-044 |
| Area | Physics |
| Priority | High |
| Status | Verified |
| Source | Issue #1597; the trackers #1585, #1589 and #1590 |
| Crates | `vibe-physics`, `vibe-physics-2d`, `vibe-engine` |

## Requirement

With the feature `same-on-every-machine` of `vibe-physics` and `vibe-physics-2d`, the same entities with the same components of the physics, made in the same order and given the same inputs in the same steps, SHALL have the same places and turns after every step, bit for bit, on every machine that the engine is tested on. The feature SHALL be on by default in both crates and in `vibe-engine`, and a game SHALL be able to switch it off.

## Rationale

The physics gave the same result twice on one machine ([REQ-PHYS-035](REQ-PHYS-035.md)), and other last digits on another: the heap of criterion 1 differed between a machine with an x86-64 processor and one with an arm64 processor after one second. For a person that is a lap that is driven from recorded inputs and ends in the wall on the other machine, a ghost that leaves the road, and a race that two players do not see alike.

The difference has two sources. The library and the mathematics crate under it use the instructions for several numbers at once of each processor, which do not round alike, and both take the sine and its relatives from the library of the machine. And the code of the engine itself called the cosine and the arc tangent of the machine in two places on the way to a step.

## Acceptance criteria

Each scene runs in steps of 1/60 s for 5 s. One number is made from every bit of the place and the turn of every entity that is named, after every step (FNV-1a over the bits, in the order of the steps and of the entities), and compared with the number that is stored in the test. The numbers were stored on a machine with an x86-64 processor.

1. **A heap.** 96 dynamic boxes, balls, capsules and cylinders, each turned and spinning, fall onto a floor and come to lie on each other. The number of all 96 is the stored one.
2. **A character.** A character walks up a slope of 22.6°, jumps on it, walks back down and slides along the corner of a block. Its number is the stored one.
3. **A vehicle.** The kart of [REQ-PHYS-042](REQ-PHYS-042.md) drives away from rest, slides through a bend to the left and brakes through a bend to the right. Its number is the stored one.
4. **In 2D.** A heap of 60 boxes, circles and capsules, and a character that walks up a slope, jumps and walks back: each has its stored number.
5. Each scene also does what its description says, within limits that do not depend on a last digit: the heap lies between 0.1 m and 2.5 m over the floor (4 m in 2D), the character was more than 1 m up the slope and ends on the floor, the kart went more than 25 m and stands on its wheels.
6. The tests of criteria 1 to 4 pass on a machine with an x86-64 processor and on one with an arm64 processor.
7. Without the feature the crates build and the other tests pass; the tests of criteria 1 to 4 are not built, because the numbers of a machine are then its own.

## Verification

- Criteria 1 to 3 and 5: the tests `req_phys_044_*` in `crates/vibe-physics/tests/same_step.rs`.
- Criterion 4 and 5: the tests `req_phys_044_*` in `crates/vibe-physics-2d/src/tests/same_step.rs`.
- Criterion 6: the checks of a pull request run the tests on x86-64 under Linux. On arm64 they are run by hand on an Apple M5 under macOS, because no check of a pull request runs the tests there. All five passed there on 28 December 2026; the run is recorded in [ADR-0215](../../decisions/ADR-0215-the-same-step-on-every-machine-by-default.md).
- Criterion 7: `cargo test -p vibe-physics --no-default-features`.

## Notes

"The same" needs the same program: the same version of the engine and of its libraries, built by the same version of the compiler. It also needs the same entities made in the same order ([REQ-PHYS-035](REQ-PHYS-035.md)) and the same steps; a game that steps by the time of a frame does not have that.

The scenes set their bodies up with numbers that are written out. A sine of the machine in the code of a game, on the way to an input of the physics, brings the difference back in; `glam` is safe with the feature, the functions of `f32` are not.

Not tested: a phone, and a processor of another family than the two above.
