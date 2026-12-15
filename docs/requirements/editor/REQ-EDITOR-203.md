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

The page of a new project SHALL offer the templates Empty and Sun and Sky, and SHALL create the project with a saved start scene made as the chosen template says, which it opens.

## Rationale

Every new project opened with the untitled scene of File > New Scene. A user who wants to build a scene from nothing had to delete the sun, the sky and the camera first, and the project named no start scene, so a game had nothing to start and a build refused to run until the user had saved a scene and named it in the project file.

## Acceptance criteria

1. The page shows the two templates as cards side by side, each with an icon, its name and what it gives: Empty ("A scene with nothing in it") and Sun and Sky ("A sun, a sky, a camera and a floor"). Sun and Sky is chosen when the page opens; a click, or Space or Enter on a card with the focus, chooses one. The chosen card has an outline of `accent` and a tick.
2. Create writes the scene `Content/Scenes/Main.vscene`: without entities for Empty, as File > New Empty Scene makes a scene (REQ-EDITOR-098); with a sun, a sky, a camera and a floor for Sun and Sky, as File > New Scene makes one (REQ-EDITOR-097).
3. The project file names it as the start scene (`startup.default_scene = "Scenes/Main.vscene"`, REQ-ASSET-020), so that Play and a build find it without the user saving anything.
4. The project opens with that scene as its only open scene, saved and unchanged; reopened later, the project opens it again.
5. Under the fields the page says which folder Create makes ("Creates <folder>"), cut in its middle when it is too long; Create is the primary button.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/project_browser.rs`, named `req_editor_203_*`, and `req_editor_203_a_project_starts_with_the_saved_scene_of_its_template` in `crates/vibe-editor/tests/session/projects.rs`, which creates a project from each template, reopens it, and checks the file, the start scene and the scene that opens.

## Notes

A new project names no program of its game (`[game]`), so Play runs in the editor only and Build says that it needs one; the start scene is what a build needs besides.
