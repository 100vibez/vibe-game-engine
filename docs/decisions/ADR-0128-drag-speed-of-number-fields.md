# ADR-0128: A dragged number changes by a hundredth of its size per point, with Shift slower and Ctrl faster

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-16: the pull request that added this record (#1001) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-16 |
| Serves | REQ-EDITOR-272. Issue #996, found in #970 (pull request #994) |

## Context

Checked on `develop` at a6021090:

- **Every number field of the Inspector is an egui `DragValue`** (`shell/inspector/numbers.rs`) with a fixed change per point of drag, set where the field is made: 0.1 for any number of a component (`components.rs`, `kinds.rs`), 0.25 for a whole number, 0.05 m for a position, 0.5° for a rotation, 0.01 for a scale, a size of a mesh or a collider, a friction, a restitution and a part of a colour, 0.1 for a density. The strip with the letter of an axis and the name of a row drag the number by the same amount (`Fields::drag_by`). egui makes a drag ten times slower while Shift alone is held; `drag_by` does the same.
- **The values span many orders of magnitude** since the light is in physical units (ADR-0040): a sun of 100 000 lux, a lamp of 100 cd, a fog density of 0.01 per metre, an exposure of 13 EV100. At 0.1 per point a fog density of 0.01 is 1.01 after a drag of 10 points, and 100 000 lux takes 10 000 points to halve.
- **What the component types say** (ADR-0028, `vibe-scene` `described.rs`): the unit of some fields (lux, cd, cd/m², EV100, m, rad, °, ×; and /m for the fog of pull request #994) and the default of every field, through the default of the type. They declare no ranges. The Inspector's own sections know some ranges: a part of a colour and a restitution are from 0 to 1.
- **Project Settings** (`shell/project_settings/`) has choices and switches only, no number field.

## Research

How shipped editors set the speed of a dragged number (their code where it is published; the rest from their documentation):

- **A share of the value, with a floor.** One editor changes an unbounded number by `max(|value|, 1)` across the width of the field (at least 100 points) for each move, taking the value at each move, so a drag grows and shrinks the number by about one percent per point and slows down near zero. Its floor of 1 is in its unit of length, a centimetre. Another uses `0.03 · max(1, √|value|)` per point, taken at the start of the drag: 0.03 per point at 0.01 and 9.5 at 100 000, so neither end of our range drags well.
- **By a declared step or range.** The same editors drag a number with a declared range across the range (a hundredth of it per point in one of them), and a third editor drags by the step that the property declares, five points per step, with a default step for properties that declare none. These need a range or step per field, which the component types do not have.
- **Modifiers.** Shift makes a drag slower in two of the three (a tenth of the speed), and faster in the third (four times, with Alt four times slower). One makes it ten times faster with Shift and ten times slower with Ctrl; another rounds the value to whole numbers with Ctrl (⌘ on macOS). On macOS Ctrl with a click is the secondary click, so editors that use Ctrl on other systems use ⌘ there.

## Options considered

1. **A fixed speed per unit** (a table: 1 lux, 0.0001 per metre, ...): the speed of a sun suits a sun of 100 000 lux or a dim one of 10 lux, not both, and a field without a unit gets nothing. Rejected.
2. **The square root of the value, taken at the start of a drag**: too fast for small values (0.03 per point at 0.01) and too slow for large ones; a drag down from 100 000 passes zero at the speed it started with. Rejected.
3. **A share of the value, taken at each move, with a floor** (chosen): suits every size, is the same rule for every unit, and slows down near zero instead of passing it. Its weakness is the floor: a number at zero has no size. The floor comes from what is known of the field: the size at the start of the drag, the default of its type, or one of its unit.
4. **A declared range for every field** (a new `range` in `ComponentType`): the best speed where a range exists, but a change of the public interface of `vibe-scene` and of every description, and many values (lux, metres) have no natural end. Left for later; the rule uses a range where the Inspector knows one.

## Decision

- **A real number changes by a hundredth of its size per point** (`drag.rs`, `SHARE`), its size taken at each move, so that 100 points change it by a factor of about 2.7 up or 0.37 down. Below a least size it drags as at that size. The least size is the size at the start of the drag; for a drag that starts at zero, the size of the default of its type; for a default of zero or no type, one of its unit; and never more than one. So a fog density of 0.01 drags by 0.0001 per point, a sun of 100 000 lux by 1000 lux, a position at the origin by 1 cm, and a number that passes zero keeps the speed with which the drag started.
- **A whole number** changes by a hundredth of its size per point and a quarter at least, as egui's default for whole numbers.
- **A fixed amount per point** where a share has no meaning: an angle in degrees 0.5° (a rotation, a field in °) and in radians as much, an exposure value 0.05 EV (one stop in 20 points), and a number with a range the Inspector knows a hundredth of the range (a part of a colour, a restitution: 0.01).
- **The fields of a vector or a list drag by the size of their largest number**, so that the three numbers of a position at (100, 0, 0) move alike: as REQ-EDITOR-216 gives one count of decimals per row.
- **Modifiers.** Shift alone makes a drag ten times slower, as egui and the design page had it. Ctrl (⌘ on macOS: egui's command key) makes it ten times faster. With both they cancel. The design page's "Ctrl in steps" was never built; values are already put on round numbers by egui's aim of a drag.
- Typing a number, the arrow keys in a typed field and the decimals shown (REQ-EDITOR-216) do not change.
- The rule is one module, `shell/inspector/drag.rs`, with the rate of a field (`Rate`) in its `NumberSpec`; every number field of the Inspector and the Environment pane of #994, which draws its rows with the Inspector's fields, takes it.

## Consequences

- The numbers of light, fog and exposure can be dragged to a useful value in one stroke; a change of an order of magnitude is 230 points, or 23 with Ctrl.
- A position far from the origin drags coarsely: 1 m per point at 100 m, as in the shipped editor that scales by the value. Shift gives 10 cm.
- A number of a type whose default is zero and whose values are small (say a damping of 0.02 with a default of 0) drags finely only after its first drag has left zero; from zero it starts at a hundredth of its unit per point.
- The Environment pane of pull request #994 sets its own fixed speed for the angles of the sun (0.25°); when both are merged it takes `Rate::DEGREES`.
