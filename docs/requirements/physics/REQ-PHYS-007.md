# REQ-PHYS-007: The 2D backend is built and tested

| Field | Value |
|---|---|
| ID | REQ-PHYS-007 |
| Area | Physics |
| Priority | Low |
| Status | Proposed |
| Source | Finding #15, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-physics` |

## Requirement

CI SHALL compile and test the 2D physics backend on its own.

## Rationale

The `2d` and `3d` features are mutually exclusive in practice: the 2D code is behind `cfg(all(feature = "2d", not(feature = "3d")))`. CI builds with `--all-features`, where 3D wins, so the 2D path has never been compiled.

## Acceptance criteria

1. A CI job runs `cargo test -p vibe-physics --no-default-features --features 2d` and passes.
2. The same job runs clippy with warnings denied for that feature set.
3. Enabling both features at once either works or fails with a clear `compile_error!`.
4. Criteria 1 to 6 and 8 to 10 of [REQ-PHYS-008](REQ-PHYS-008.md) hold with the 2D components: gravity scale, damping, CCD, and `LockedAxes` with `translation_x`, `translation_y` and `rotation`.
5. Criteria 1, 5, 6, 7 and 8 of [REQ-PHYS-012](REQ-PHYS-012.md) hold for `ColliderShape::ConvexPolygon` with no points.

## Verification

The CI job itself, for criteria 1 to 3. Tests named `req_phys_007_*` that the job runs, for criteria 4 and 5.

## Notes

Splitting the backends into two crates would also satisfy this and removes the non-additive features.

On 2026-12-10 the maintainer decided that 2D is designed as a whole first, not from the side of physics (#314, #373, ADR-0014). ADR-0014 was accepted on 2026-12-13 and leaves 2D physics for later (#633). Until then the 2D backend is a placeholder: it compiles with `--no-default-features --features 2d` (checked by hand on 2026-12-13), but no test runs it and CI does not build it. The priority is low for that reason. How the backends are shaped is decision 6 of ADR-0014, which rules out features that exclude each other; criteria 1 to 3 get the command that fits the shape when it is chosen.

Criteria 4 and 5 were criterion 11 of REQ-PHYS-008 and criterion 9 of REQ-PHYS-012. They moved here with the acceptance of ADR-0014, so that everything that waits for 2D is in one place.

Criterion 3 holds today: with both features the 3D backend is used, and `compile_error!` in `crates/vibe-physics/src/lib.rs` stops a build with neither.
