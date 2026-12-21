# REQ-EDITOR-281: Numbers line up and large values are easy to read

| Field | Value |
|---|---|
| ID | REQ-EDITOR-281 |
| Area | Editor |
| Priority | Medium |
| Status | Accepted |
| Source | Issue #1034, third editor review, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/1034#issuecomment-7897070424) |
| Crates | `vibe-editor` |

## Requirement

The Inspector and Environment panes SHALL present numbers in aligned fields with a unit column and a short display for large values, preserving the precision of the edit.

## Rationale

The snapshot `crates/vibe-editor/tests/snapshots/environment_courtyard_fog.png` shows “14000.00” beside lux and different right edges for ×, lux and °. Each suffix takes its own width in `crates/vibe-editor/src/shell/inspector/values.rs` (`with_unit`). Scanning from degrees to lux means following a moving field edge. The two panes share the Inspector's controls (REQ-EDITOR-270).

## Acceptance criteria

1. In each pane, single number fields across sections end at the same horizontal position, within one logical point. A row of several numbers with a unit ends its last field there too. Unit labels share one left edge within the same tolerance in a fixed column to the right, with room for the built-in units including N·s, ×, °, lux and cd/m². A single number without a unit leaves the column blank, as does a number whose name already gives the unit (EV100). Keep the units and conversions of REQ-EDITOR-088 and REQ-EDITOR-270.
2. At a given pane width and label divider position, filtering, folding a section or scrolling the widest unit out of sight does not move this edge. Resizing or dragging the divider keeps the alignment. Retain the shared label column, left padding, one-row groups and containment of REQ-EDITOR-121 and REQ-EDITOR-216. The 90-point minimum for the value area includes the gap and unit column. Unitless vectors, lists and colours keep the full value area. Their right edges and those of menus and asset controls are outside the numeric alignment rule. A custom unit too long for the column is shortened with an ellipsis and shown in full on hover.
3. For each unfocused real number, compare its absolute value in the displayed unit with 1000 **before** rounding. At or above 1000 show zero decimal places. All smaller real numbers in the same row share one precision. Start at two places and increase together to the fewest places that keep every nonzero part from rounding to zero, up to six. Always round from the original value to nearest, ties away from zero. With room, the scalars 999.996, 1000, −1000.5 and 14000.25 read “1000.00”, “1000”, “-1001” and “14000”. Integer fields remain integers. Mixed parts show “—” and do not determine precision.
4. If a number in the shared group does not fit, reduce the whole group's precision one place at a time until all fit or none of the decimal places remain. Show “…” in place of any nonzero value that rounds to zero at the resulting precision or any number that still does not fit. Never clip a sign or leading digit. A large part outside the group cannot reduce the others' precision. At the default 320-point width “-16.25” still fits a three-axis position and “14000” fits beside lux. The following examples give the space per field in equal-width characters.

   | Row | With room | Six characters | Five characters |
   |---|---|---|---|
   | Gate position (0, 1.5, -16.25) | `0.00`, `1.50`, `-16.25` | `0.00`, `1.50`, `-16.25` | `0.0`, `1.5`, `-16.3` |
   | (0.001, -16.25, -14000) | `0.001`, `-16.250`, `-14000` | `…`, `-16.25`, `-14000` | `…`, `-16.3`, `…` |

5. Hover reveals the stored value, using scientific notation if necessary. Keyboard entry shows up to six fractional digits as in REQ-EDITOR-216. Typing can scroll within the field. Merely viewing, resizing, entering and leaving unchanged or cancelling creates no edit or undo step, even for values with more precision. Committing 14000.25 retains the fraction through undo, redo and scene reopen. Drag from the stored value at the rates of REQ-EDITOR-272.

## Verification

Planned tests in `crates/vibe-editor` with the prefix `req_editor_281_`:

- Criteria 1–2 and 4. In `tests/inspector/field_layout.rs` and `tests/environment/field_layout.rs`, measure field and unit rectangles at 250, 320 and 480 points before and after the layout changes above. Include a collider threshold, a unitless scalar, a long custom unit, the Courtyard sky, sun and exposure, then add ambient light. Check for overlap and clipping and inspect both panes at 320 points.
- Criteria 3–4. In `src/shell/inspector/numbers.rs`, check both signs, zero, either side of 1000, ties, tiny values, both example rows with fixed character budgets and progressively smaller widths including overflow.
- Criterion 5. In `tests/inspector/transform.rs` and `tests/environment/field_layout.rs`, compare stored values and undo depth before and after focus, cancel, typing, drag and reopen. Include an unchanged high-precision value.

## Notes

Values below 1,000 share precision within a row. Larger values and 1,000 itself round independently. Before implementation, amend REQ-EDITOR-216's statement and criteria 1 and 3 and reconcile REQ-EDITOR-272 criterion 8. The current formatter in `numbers.rs` chooses a shared precision for a row, adds places for small numbers and keeps at least one decimal for reals. Preserve the Gate alignment in REQ-EDITOR-216’s rationale and update its tests for the magnitude exception and shared reduction to zero places. Record the inclusive 90-point minimum and reserved column of criterion 2 in REQ-EDITOR-121 criteria 1 and 6.
