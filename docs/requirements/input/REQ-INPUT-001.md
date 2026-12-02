# REQ-INPUT-001: Unmapped keys are not reported as another key

| Field | Value |
|---|---|
| ID | REQ-INPUT-001 |
| Area | Input |
| Priority | High |
| Status | Proposed |
| Source | Finding #10, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-input` |

## Requirement

A key the engine has no mapping for SHALL NOT be reported as any mapped key.

## Rationale

The key conversion ends with `_ => KeyCode::Escape` (`crates/vibe-input/src/keyboard.rs:255`). Pressing any unmapped key triggers whatever the game bound to Escape.

## Acceptance criteria

1. Converting an unmapped winit key code does not yield `KeyCode::Escape`.
2. Pressing an unmapped key changes the state of no mapped key.
3. The conversion returns `Option<KeyCode>` or a dedicated `Unknown` variant, as documented.

## Verification

Unit test converting a key outside the mapped set and asserting the keyboard state.
