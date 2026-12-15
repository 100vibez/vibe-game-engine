# REQ-EDITOR-203: A new project starts from a template

| Field | Value |
|---|---|
| ID | REQ-EDITOR-203 |
| Area | Editor |
| Priority | Low |
| Status | Implemented |
| Source | Issue #792 |
| Crates | `vibe-editor` |

## Requirement

The page of a new project SHALL offer the templates Empty and Sun and Sky, and the new project SHALL open with a scene made as the chosen template says.

## Rationale

Every new project opened with the scene of File > New Scene. A user who wants to build a scene from nothing had to delete the sun, the sky and the camera first.

## Acceptance criteria

1. The page shows the two templates as cards side by side, each with an icon, its name and what it gives: Empty ("A scene with nothing in it") and Sun and Sky ("A scene with a sun, a sky and a camera"). Sun and Sky is chosen when the page opens; a click, or Space or Enter on a card with the focus, chooses one. The chosen card has an outline of `accent` and a tick.
2. A project created with Empty opens with one new scene without entities, as File > New Empty Scene makes it (REQ-EDITOR-098); with Sun and Sky, with one as File > New Scene makes it (REQ-EDITOR-097).
3. Under the fields the page says which folder Create makes ("Creates <folder>"), cut in its middle when it is too long; Create is the primary button.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/dialogs.rs`, named `req_editor_203_*`, and `req_editor_203_a_project_opens_with_the_scene_of_its_template` in `crates/vibe-editor/tests/session/projects.rs`.

## Notes

The scene of the template is not saved: it is a new untitled scene, as before. A template that writes a scene file and makes it the project's default scene is a later step.
