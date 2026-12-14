# REQ-EDITOR-094: The tab of each pane shows the pane's icon and name

| Field | Value |
|---|---|
| ID | REQ-EDITOR-094 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #663; `docs/editor/design.md`, "Layout" |
| Crates | `vibe-editor` |

## Requirement

The tab of each docked pane SHALL show the pane's icon and its name, on a tab strip of the theme, with the panes separated by gaps of the base colour.

## Rationale

The panes' tabs were egui's default text tabs on a strip of another grey, and the panes ran into each other (tracker #661). An icon tells a pane at a glance; the gaps give the layout its structure.

## Acceptance criteria

1. The tab of Hierarchy, Viewport, Inspector, Assets and Console shows the pane's icon from the generated table, then its name; its accessible name is the name alone.
2. The tab strip is 30 points high and `bg.base`; the active tab is `bg.panel`, with corners of 6 points at its top, its name in `text.primary`; an inactive tab has no fill and its name in `text.secondary`, and `bg.hover` under the pointer.
3. The body of each pane is `bg.panel`; panes are 4 points apart, in `bg.base`, and a line between panes that can be dragged turns `accent` under the pointer.

## Verification

`req_editor_094_*` in `crates/vibe-editor/tests/layout.rs` finds each tab by the pane's name and checks that it is selected when its pane shows. The look of criteria 2 and 3 is in the snapshot `default_layout` (REQ-EDITOR-002) and is judged by eye with screenshots of the real editor.
