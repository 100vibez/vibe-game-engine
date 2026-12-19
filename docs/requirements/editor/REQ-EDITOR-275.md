# REQ-EDITOR-275: A new project can play and build immediately

| Field | Value |
|---|---|
| ID | REQ-EDITOR-275 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #825, editor trial #1091 |
| Crates | `vibe-editor` |

## Requirement

A project created from either template in New Project SHALL run its scene through Play and produce a runnable standalone build without the user writing code, editing files or connecting a program.

## Rationale

Before this change, New Project saved a start scene without naming a game program. In the editor trial, Play locked the scene and displayed Playing without starting a game. Build stayed disabled. The user had to create a package and edit the project descriptor by hand.

## Acceptance criteria

1. With the documented development prerequisites installed, create each template in a fresh directory, including a project named `My Project`. Play immediately after creation starts a game process that loads the open scene. Empty loads zero scene entities without a scene error. Sun and Sky loads the sun, sky, camera and floor. A toolbar state alone does not count as a start.
2. Stop, close the project, reopen it and play again without setup. An unsaved change to the open scene reaches Play. Stopping and discarding the change leaves the saved start scene intact.
3. For each template, Build works before the first Play as well as after Stop. Run Build starts the saved scene. A copy of the complete build launched from a different working directory without arguments loads that scene from the packs with the source project unavailable.
4. An existing file or link in the way of the generated program is preserved. Creation reports the conflicting path, leaves no new project descriptor and keeps the previous project open. Correcting the conflict allows a retry.
5. Opening an existing project never adds or replaces its game program. A new project whose launcher the user edits keeps those edits across reopen, Play and Build.

## Verification

The following tests are in `crates/vibe-editor/tests/new_project_game.rs`.

| Criteria | Test |
|---|---|
| 1, 2 | `req_editor_275_first_and_repeat_play` checks the viewport texture, reopens each project and checks that the game reports the position of an unsaved cube. |
| 1–3, 5 | `req_editor_275_build_and_run_both_templates` builds before Play and after Stop, checks the source and packaged scene entities headlessly, starts Run Build and checks a no-argument launch from outside the relocated release after removing the source. |
| 4 | `req_editor_275_conflicts_preserve_files_and_the_open_project` checks conflicts and retry. On Unix, `req_editor_275_refuses_a_dangling_source_link` covers a broken link. |
| 5 | `req_editor_275_both_templates_connect_the_program_and_keep_edits` verifies the generated package and keeps user edits. The conflict test also opens an older project with no program. |

The two tests that compile games require a GPU and the packaging test opens windows. Run them separately from the repository root with the usual development prerequisites. Leave `CARGO_TARGET_DIR` unset for fresh timing runs.

```bash
cargo test -p vibe-editor --test editor req_editor_275_ -- --ignored --nocapture --test-threads=1
```

## Notes

[New Project](REQ-EDITOR-032.md) and [the two templates](REQ-EDITOR-203.md) define creation and scene contents. [Play](REQ-EDITOR-078.md), [Build](REQ-EDITOR-082.md) and [Run Build](REQ-EDITOR-083.md) define how an attached game runs. The template supplies no gameplay rules.
