# REQ-INPUT-001: Unmapped keys are not reported as another key

| Field | Value |
|---|---|
| ID | REQ-INPUT-001 |
| Area | Input |
| Priority | High |
| Status | Verified |
| Source | Finding #10, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-core`, `vibe-input` |

## Requirement

A key the engine has no mapping for SHALL NOT be reported as any mapped key.

## Rationale

Before #480, the key conversion fell back to `KeyCode::Escape` for every key it had no mapping for (`crates/vibe-core/src/window_report.rs`). Pressing any unmapped key triggered whatever the game bound to Escape.

## Acceptance criteria

1. Converting an unmapped winit key code does not yield `KeyCode::Escape`.
2. Pressing an unmapped key changes the state of no mapped key.
3. The conversion returns `Option<KeyCode>` or a dedicated `Unknown` variant, as documented.

## Verification

Unit tests in `vibe-core`:

| Criterion | Test |
|---|---|
| 1 | `req_input_001_a_key_without_a_mapping_converts_to_nothing` in `crates/vibe-core/src/window_report.rs` converts every key code of the window library that the engine has no mapping for, and gets none |
| 2 | `req_input_001_a_key_without_a_mapping_is_not_reported` in `crates/vibe-core/src/window_loop.rs`: the press and the release of an unmapped key give no `WindowReport`. The state of the keyboard changes only by these reports (REQ-CORE-013) |
| 3 | The conversion returns `Option<KeyCode>`; its documentation and the page [Input](../../systems/input.md) say that a key without a mapping is not reported |

## Notes

**As built.** The conversion is `KeyCode::from_window`, private to `vibe-core`. It replaced the public `From<winit::keyboard::KeyCode>`, which had to give a key for every key code.
