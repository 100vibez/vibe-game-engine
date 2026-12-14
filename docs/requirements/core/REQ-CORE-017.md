# REQ-CORE-017: The border to the ECS library is a crate, and only the core uses it

| Field | Value |
|---|---|
| ID | REQ-CORE-017 |
| Area | Core |
| Priority | High |
| Status | Verified |
| Source | Issue #738; the addition of issue #738 to `docs/decisions/ADR-0012-ecs-border.md`, decisions 14 to 18 |
| Crates | `vibe-ecs`, `vibe-core` |

## Requirement

The ECS of the engine and everything that names the ECS library SHALL be in one crate, `vibe-ecs`, whose manifest is the only one that lists the library. Only `vibe-core` SHALL depend on that crate. `vibe-core` SHALL show the ECS names of a game as `vibe_core::ecs`, and SHALL keep for itself what the crate has to run a world.

## Rationale

The border of [REQ-CORE-006](REQ-CORE-006.md) was a module of `vibe-core`, kept by a count of lines. `vibe-core` listed the library, so the compiler let each of its files name it, and the rest of the crate went through entry points that only the crate could see: the library's list of events, the library's world, and a function that gave the library's form of a system. An upgrade of the library would have changed those files too.

With a crate, the compiler keeps the border: a crate cannot name what its manifest does not list. What the core needs is then an interface with a name, in types of the engine, and the upgrade of the library (issue #400) is a change of one crate.

## Acceptance criteria

1. No `.rs` or `.toml` file of the repository outside `crates/vibe-ecs/` names the library. `Cargo.lock`, which is generated, is not counted.
2. No file outside `crates/vibe-ecs/`, `crates/vibe-core/` and the root manifest names the crate `vibe-ecs`.
3. A check that CI runs fails when a line breaks criterion 1 or 2, and when the number of items of the library that `vibe-ecs` shows as they are changes. That number was 22 when the crate was made, 20 after the upgrade of the library to 0.17, and is 18 since the upgrade to 0.19; the baseline of the check holds it.
4. `vibe_core::ecs` shows the names that it showed before the move. No file of another crate, of an example or of a tool changes.
5. `vibe_core::ecs` does not show the module `vibe_ecs::engine`, nor the items of the library that the macros use.
6. Code outside `vibe-ecs` cannot get the library's form of a system, not even code that is generic over `IntoSystem`.
7. `vibe-ecs` knows no component of `vibe-core`. A world that is made with nothing but `vibe-ecs` runs systems in their order, keeps events for two rounds and keeps the records of removals.
8. An entity that gets a `Transform` gets a `GlobalTransform` with it, as before ([REQ-CORE-016](REQ-CORE-016.md), criterion 1), in every world, also one that no `App` made.
9. No behaviour of the engine changes: every test that passed before passes.

## Verification

Criteria 1 to 3 are the rules `ecs_library`, `ecs_crate` and `ecs_library_shown` of `scripts/code_standards.py`, which the CI job for code limits runs. Each rule was seen to fail once: with a line that names the library in `vibe-core`, with a line that names `vibe-ecs` in `vibe-input`, and with one more `pub use` of the library in `vibe-ecs`.

Criterion 4: the pull request changes no file under `crates/` outside `vibe-core` and `vibe-ecs`, and none under `examples/` and `tools/`, and the workspace builds.

Criteria 5 and 6 are three examples in the documentation of `vibe_core::ecs` that must not compile. The third was first seen to compile, when the function was only in a trait that no other crate can name; it now asks for a value that only `vibe-ecs` can make.

Criterion 7: tests named `req_core_017_*` in `crates/vibe-ecs/tests/engine.rs`, which use `vibe-ecs` alone. One of them declares a component that brings another, which is how criterion 8 is built.

Criterion 8: the tests of REQ-CORE-016, and `crates/vibe-core/src/events/tests.rs`, which makes its entities in a world of an app and reads the `GlobalTransform`.

Criterion 9: the test suite of the workspace.

## Notes

- **The names** are for the maintainer to choose: the crate `vibe-ecs`; its module `engine` with `Systems`, the trait `EngineWorld` and `children_by_hand`; the hidden macro `component_with!`.
- **Criterion 2 of REQ-CORE-006** named a module of `vibe-core`, the folder `src/ecs/`, and the manifest of `vibe-core` as the two places of the library. It now names the crate. **Criterion 7 of REQ-CORE-007** named the file of the entity in that module; it now names the same file in the crate. Both changes are in the pull request of this requirement.
- **Not in this requirement**: items of the library that are still shown as they are (decision 18 of the addition, and its option C), and the upgrade of the library.
- `vibe-ecs` depends on `vibe-core` for its tests, so that the examples in its documentation read as a game writes them. Cargo allows this for tests only.
- The nightly Miri job names `vibe-core`. The examples and the two unit tests that moved are not run by it until the job names `vibe-ecs` too, which is a change of `.github/` with its own issue.
