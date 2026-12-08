# REQ-CORE-011: A system can state that it runs before or after another

| Field | Value |
|---|---|
| ID | REQ-CORE-011 |
| Area | Core runtime |
| Priority | High |
| Status | Verified |
| Source | Issue #252; decision 3 of `docs/decisions/ADR-0012-ecs-border.md` |
| Crates | `vibe-core` |

## Requirement

Inside a phase, a system SHALL be able to state that it runs before or after another system or a named group of systems, and the engine SHALL keep every stated order.

## Rationale

No system of the workspace states an order to another. Physics needs four steps in a row (REQ-PHYS-001), and a game needs "move, then check what was hit". Today the only tool is the order in which the systems were added, which nobody can read from the code and which breaks when a plugin is added earlier.

## Acceptance criteria

1. A system can state that it runs after another system, or before it. Both are in the same phase.
2. Several systems can be added as a row: each runs after the one before it.
3. A part of the engine can name a group of its systems. A system of a game or of another crate can state an order to the group without naming the functions inside it.
4. The order that was stated holds in every frame, and does not depend on the order in which systems or plugins were added.
5. A change that a system asks for through commands is in the world before a system that states that it runs after it.
6. Orders that form a loop are an error at the first update. The error names the systems of the loop. The app does not hang.
7. An order to a system or a group that was never added has no effect and is not an error.
8. The engine can report each pair of systems of one phase that change the same data with no order between them. A test of the engine asserts that the systems of the engine have no such pair.

## Verification

Tests named `req_core_011_*` in `crates/vibe-core/tests/frame.rs`: systems that write to a list, added in the opposite order to the stated one (criteria 1 to 4); a spawn through commands that the later system reads (criterion 5); a loop of two (criterion 6); an order to a group that does not exist (criterion 7). Criterion 8 is a test in `crates/vibe-engine/tests/frame.rs` over an app with every plugin of the engine and the fly camera.

## Notes

The methods are `before`, `after` and `chain` for criteria 1 and 2, the macro `system_group!` with `in_group` for criterion 3, and `App::check_order` with `App::unordered_systems` for criterion 8. A function of the whole world states an order through `world_system(function)`, and other systems state an order to it through a group. The types that carry an order were types of the library until the third part of the border ([REQ-CORE-015](REQ-CORE-015.md)); this requirement fixes what they can do, so that the engine's own types offer the same.

Between two systems with no stated order, the order is not defined, as today. Criterion 8 is how the engine finds the places where that matters.

The report of criterion 8 comes from what each system says it reads and writes. It is off unless `App::check_order(true)` is called. The test of criterion 8 found one pair in the engine, the fly camera and the camera system of the renderer; the fly camera now runs before it.
