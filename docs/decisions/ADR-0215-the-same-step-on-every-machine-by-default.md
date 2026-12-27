# ADR-0215: The same step on every machine, by default

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-27 |
| Serves | [REQ-PHYS-044](../requirements/physics/REQ-PHYS-044.md), issue #1597 |
| Rests on | [ADR-0079](ADR-0079-physics-in-2d-beside-3d.md), [ADR-0214](ADR-0214-a-vehicle-on-wheels-that-are-not-bodies.md) |

## Context

The physics gave the same result twice on one machine and another result on another machine. The same heap of 640 bodies, with the same inputs, differed between a desktop with an x86-64 processor under Linux and an Apple M5 already after one second.

Two games that are built on the engine need more: a lap that is driven from recorded inputs has to be the same lap everywhere (#1590, #1589), and the levels by hardware (#1585) put a phone and a desktop into the same race.

Rapier calls its default "locally deterministic" and has a feature, `enhanced-determinism`, for equal results across machines. The feature reaches further than the library: it turns on `libm` and `scalar-math` of `glam`, and cargo gives one `glam` to the whole build. With it every sine and square root of `glam` in the engine comes from a library written in Rust, `glam` uses no instructions for several numbers at once (SSE2, NEON) anywhere in the engine, and its types of four numbers are aligned to 4 bytes and not to 16.

## Options considered

1. **The feature on for everybody**, as a default feature that a game can switch off.
2. **The feature off, and a game turns it on.** The engine stays as fast as it was for a game that does not care. But the fault that the feature prevents is silent: a game finds it when a recorded lap fails on another machine, long after the choice. And the tests of the engine would run in the form that fewer games use.
3. **Nothing.** A game that needs equal results steps the physics on one machine and sends the poses to the others. That is a network model, not a property of the engine, and it does not give a ghost lap from a file.
4. **Our own arithmetic in fixed point.** Equal everywhere by construction, and a physics library of our own: far outside what the two games need.

## Decision

Option 1. `vibe-physics` and `vibe-physics-2d` each have a feature `same-on-every-machine` that turns on `enhanced-determinism` of their library, and it is in their default features. `vibe-engine` has a feature of the same name in its default features and passes it on to both crates, which it uses without their defaults: a game that depends on `vibe-engine` with `default-features = false` and names the features it wants builds without it.

The code of the engine on the way to a step uses no function of the machine's library. It had two: the cosine of the steepest slope a character walks on, and an arc tangent for the turn of a shape in a 2D cast. The first uses the sine and cosine that the vehicle already had ([ADR-0214](ADR-0214-a-vehicle-on-wheels-that-are-not-bodies.md)), now in a module of the crate (`exact.rs`); the second is computed from the half angle with a square root. Sums, products, divisions and square roots round alike on every processor.

A test for each of a heap, a character and a vehicle, and for a heap and a character in 2D, compares one number made from every bit of every pose with a stored number ([REQ-PHYS-044](../requirements/physics/REQ-PHYS-044.md)).

The maintainer decided for option 1 on 27 December 2026: it should be the same everywhere, and the choice is looked at again later.

## What was measured

On a desktop with an x86-64 processor and an RTX 2080 SUPER under Linux, and on an Apple M5, both in release builds.

| | Without | With |
|---|---|---|
| A heap of 640 bodies after 1 s, x86-64 against arm64 | differs | equal |
| The same after 10 s | differs | equal, every bit of 640 poses |
| A step of the physics of that heap, x86-64 (three runs) | 2.52, 2.52, 2.48 ms | 2.45, 2.51, 2.48 ms |
| The same, Apple M5 | 0.888 ms | 0.863 ms |
| A frame of the benchmark scene with 10,000 objects, 1920x1080, every effect, x86-64 (five runs each, in turn) | 9.71 to 9.80 ms | 9.92 to 10.08 ms |

The step of the physics costs nothing that can be measured. The frame of the renderer with 10,000 objects is 0.18 ms longer (1.8%, 100 against 102 frames a second): the CPU side of the frame multiplies its matrices one number at a time.

The pictures of the benchmark, compared byte for byte: 6 of 31 are equal between a build with and one without the feature, and 25 differ by at most 4 of 255 in single pixels, 0.0006% of a picture on average. A person does not see it.

The tests of the whole workspace, as the checks of a pull request run them, with the feature on the desktop: of 5,714 tests 5,703 passed. One test of the editor's window failed and ten tests that draw with the GPU ran into their limit of 30 s, while the machine ran every test at once. The eleven were run again two at a time, in both builds: with the feature 8 pass and 3 run into the limit, without it 7 pass and 4 run into the limit, and each test takes the same time in both builds to within a second (23.1 against 23.4 s, 29.0 against 29.6 s, 24.7 against 24.3 s). They are at the limit on that machine either way; the feature does not slow them.

**The stored table on both machines.** The five tests of [REQ-PHYS-044](../requirements/physics/REQ-PHYS-044.md) compare each of 300 steps of five scenes with numbers that were stored on the desktop with the x86-64 processor: a heap of 96 bodies, a character on a slope and against a block, and a kart of 190 kg through two bends, in 3D; a heap of 60 bodies and a character in the plane. On 28 December 2026 the same five tests were run on the Apple M5 under macOS, from the same commit, and all five passed: every place and every turn of every body, after every step, has the same bits on both machines.

## Consequences

- The same program gives the same physics on every machine it was tested on. "The same program" includes the version of the compiler and of every library.
- `glam` has no SIMD in the whole engine while the feature is on, for the renderer too. The cost above is for a desktop. It was not measured on a phone, where the CPU is the smaller part of the machine; that is an open point, and a reason to look at the choice again.
- The renderer was not measured on the Mac.
- A picture that is compared byte for byte ([REQ-RND-031](../requirements/rendering/REQ-RND-031.md)) holds between two builds of the same kind only. A stored picture from a build without the feature differs in last digits.
- `Vec4`, `Quat` and `Mat4` are aligned to 4 bytes. Code that assumes 16, in a buffer for the GPU or in `unsafe` code, would break; the engine builds, passes its tests and draws with the feature.
- A game that switches the feature off gets its SIMD back and the old promise: the same result twice on one machine.
- The stored numbers of the tests change whenever the library, `glam` or the code of a step changes what it computes. That is the purpose: such a change is then seen and the numbers are stored again, on purpose, in the same pull request.
- No check of a pull request runs the tests on arm64. The run on the Mac is by hand until there is such a job.
- `Cargo.lock` gains the entries of `libm` and `indexmap` for the crates that the feature reaches.
