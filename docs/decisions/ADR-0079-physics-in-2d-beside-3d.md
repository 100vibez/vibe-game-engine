# ADR-0079: Physics in 2D is a second crate built from the source of the 3D one

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#810) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-PHYS-007. Issue #633, decision 6 of [ADR-0014](ADR-0014-2d-games.md) |

## Context

Checked on `develop` at 88f4228d:

- `crates/vibe-physics` has two features, `3d` (the default, `rapier3d`) and `2d` (`rapier2d`). The 2D code is behind `cfg(all(feature = "2d", not(feature = "3d")))`, in the same files as the 3D code: about 100 places in 13 files.
- CI builds and tests with `--all-features`, where 3D wins, so the 2D code is never compiled. Every test file of the crate starts with `#![cfg(feature = "3d")]`.
- A game cannot have both: example 6 of ADR-0014 needs 2D physics in a plane of a 3D world.
- Decision 6 of ADR-0014 rules out features that exclude each other and leaves two shapes: a crate for 2D beside the crate for 3D (option 2), or one crate with both backends built at once and the choice made by the plugin (option 3). Whatever the shape, the 2D backend has components with 2D values, writes x, y and the angle into `Transform` and keeps z.

What differs between the backends is small: the library (`rapier2d` or `rapier3d`), the types of the components (`Vec2` and an angle, or `Vec3` and a quaternion), the shapes, the locked axes, the conversion of a pose, and that 2D keeps z. Everything else (making and removing bodies and colliders, changes by the game, forces, modifiers, the step, the events, the write-back, the poses between steps, the queries) is the same code, because the two libraries have the same API with other types.

### Cost of building `rapier2d`

Measured on this machine (15 GB, `cargo build -j 4`, profile `dev`, dependencies at `opt-level = 2`, from a clean target), with `--timings`:

| Unit | Time |
|---|---|
| `parry2d` | 12.2 s |
| `rapier2d` | 21.4 s |
| `parry3d` | 33.7 s |
| `rapier3d` | 54.9 s |
| `vibe-physics` for 2D, the crate itself | 6.7 s |
| `vibe-physics` for 3D, the crate itself | 13.5 s |

So 2D adds about 34 s of compile time to a clean build when built alone, about 40% of what 3D costs; `nalgebra`, `simba` and the rest are shared. In a build of the workspace they compile while the renderer does, so the wall time grows by less. CI builds every crate of the workspace in each job (`--workspace --all-features`), so it pays this in every shape that builds 2D at all, and the cache of the dependencies holds it after the first run.

## Options considered

### 1. The shape

1. **A crate for 2D with its own source** (option 2 of ADR-0014, written twice). The 3D crate loses its `cfg`s. The 2D crate copies most of the 2,200 lines that the two share today (everything but the components, the characters and the shapes from models): every change to the systems is made twice, as #304, #308 and #313 already had to do inside the `cfg` blocks.
2. **A crate for 2D built from the source of the 3D crate** (option 2, one source). `vibe-physics-2d` has its own manifest and build script and no source of its own: `[lib] path = "../vibe-physics/src/lib.rs"`. The build script of each crate sets `cfg(dim2)` or `cfg(dim3)`, which take the place of the two features. Each crate has one dimension and no feature, so `--all-features` builds both, and the tests of both run in the jobs that exist. A 3D game builds what it builds today. The same approach is how `rapier2d` and `rapier3d` are made from one source.
3. **One crate with both backends** (option 3). Every user of `vibe-physics`, which means every game through `vibe-engine`, builds `rapier2d` too: about 34 s more for a clean build of a 3D game, unless an additive feature turns 2D on. A `cfg` is the same for the whole crate, so the shared code can no longer choose its library with one: it has to become generic over the dimension (traits over two libraries whose types have nothing in common) or be written twice in two modules, as in 1. The components need other names or other modules in the one crate (`Collider2d`, or `vibe_physics::flat::Collider`).

### 2. The names

1. **The same names in both crates**, told apart by the crate: `vibe_physics_2d::Collider`, `vibe_physics_2d::PhysicsPlugin`, `vibe_physics_2d::PhysicsWorld`. A 2D game reads as a 3D game does; a game with both writes the crate for one of them. It follows from 1.2 without code.
2. **Names with `2d`**: `Collider2d`, `Velocity2d`, `PhysicsPlugin2d`, and so on. Clear in a game with both, longer in a game with one. With 1.2 the 2D crate would export aliases, and the docs and error messages would still show the names of the source.

The crate: `vibe-physics-2d` (as `vibe-physics`, with the number of dimensions after a hyphen), or `vibe-physics2d` (as `rapier2d`).

### 3. Shared resources

`StepPoses` of `vibe-core` holds the poses before and after a step for the picture between two steps. The physics systems emptied it in each step before they recorded, so a second simulation in the app would empty what the first recorded.

1. **Each simulation forgets only what it recorded in the step before** (`StepPoses::forget(entity)` in place of `clear`).
2. One `StepPoses` for each simulation: the renderer would read several resources.

### 4. How a game gets it

1. **A game that wants 2D depends on `vibe-physics-2d`** and adds its plugin. `vibe-engine` does not re-export it, so a 3D game does not build `rapier2d`.
2. `vibe-engine` re-exports it as `vibe_engine::physics_2d`, always: every game builds it.
3. `vibe-engine` re-exports it behind an additive feature.

## Decision

**Recommendation: 1.2, 2.1 with the crate `vibe-physics-2d`, 3.1, 4.1.** Implemented in the same branch:

- `crates/vibe-physics` has no features; its build script sets `cfg(dim3)`. `crates/vibe-physics-2d` builds the same source with `cfg(dim2)` and `rapier2d`. `lib.rs` names the library once (`use rapier2d as rapier` or `use rapier3d as rapier`) and the other files use `crate::rapier`.
- The tests of the 2D crate are tests of its library (`crates/vibe-physics-2d/src/tests/`, included from `lib.rs` under `cfg(all(test, dim2))`), so the test job of every pull request (`cargo nextest run --all-features --lib`) runs them. The tests of the 3D crate are where they were, without their first line.
- `record_step_poses` forgets what its world recorded in the step before, and `StepPoses::clear` became `StepPoses::forget`.
- A `ConvexPolygon` of fewer than three points makes no collider. The library panics on fewer than two (`parry2d`, `convex_hull2.rs`), which the first test of the 2D crate found.

The workspace manifest gets the new member. `Cargo.lock` gets the new package, and `vibe-physics` loses its dependency on `rapier2d`. No workflow changes: the jobs that build and test the workspace build and test the 2D crate.

## Consequences

- Every CI run compiles the 2D code and runs its tests. A change of the shared code that breaks 2D fails clippy or a test.
- The source of `vibe-physics-2d` is in the folder of `vibe-physics`. A file of `crates/vibe-physics/src` serves both crates; its `cfg(dim2)` and `cfg(dim3)` blocks are the only differences. `scripts/code_standards.py` reads the file names that the 2D build reports (`crates/vibe-physics-2d/../vibe-physics/src/...`) as the files they are.
- The code samples of the docs are for 3D, so the 2D crate does not run doctests (`doctest = false`).
- `cargo package` could not package `vibe-physics-2d` as it is, because its source is outside its folder. No crate of the workspace is published.
- Not part of this record: 2D components in the scene registry and the editor (decision 7 of ADR-0014), colliders from tiles, characters in 2D.

## Acceptance

Proposed. The pull request lists the names as choices.
