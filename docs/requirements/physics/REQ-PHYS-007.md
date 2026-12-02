# REQ-PHYS-007: The 2D backend is built and tested

| Field | Value |
|---|---|
| ID | REQ-PHYS-007 |
| Area | Physics |
| Priority | High |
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

## Verification

The CI job itself.

## Notes

Splitting the backends into two crates would also satisfy this and removes the non-additive features.
