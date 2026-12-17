# Checking the first scene, a collider and Play

Run `python3 -B scripts/check_guides.py` from a trusted checkout with the
[build prerequisites](../../docs/getting-started/quick-start.md#what-you-need).
The command compiles Rust and runs editor tests, including dependency build
scripts. It may download packages. Add `--offline` to require a populated
Cargo cache. Each run replaces the local results in `target/guide-checks/`.
Retain that directory with the candidate before repeating the run.

## What the report establishes

The two examples use separate temporary Cargo packages. Each starts with
the repository lockfile. Cargo may adjust it in the temporary package.
The [3D program](../../docs/getting-started/quick-start.md#a-scene-in-code)
uses just the umbrella dependency. The [mixed scene](../../docs/systems/physics.md#physics-in-2d)
adds the 2D physics crate and creates a dynamic coin with a circular collider.
The checker wraps the latter fragment in a main function.

Check the checkout revision, the dirty flag and all three results in
`report.json`. A dirty checkout can help debug a change. Only retain a clean
run as candidate evidence. Each log has a SHA-256 digest. These are compilation
and test results. The report always leaves gameplay observation false.
Record display checks separately with the revision, operating system, graphics
backend, inputs and observed result.

If the 2D crate cannot be resolved, check the direct dependency and path.
For colliders generated from tile layers, also enable the umbrella
`physics-2d` feature as shown in [the tile guide](../../docs/systems/physics.md#colliders-from-tile-maps).
If an API differs, compare the report revision with the page source link
and the checkout used by the game. Repeat on the same revision.

## Play and Stop

Follow [Play, pause and Stop](../../docs/editor/projects-and-scenes.md#play-pause-and-stop)
in a disposable project. The [task export source](../../tools/docs-site/tasks.json)
uses the task ID `editor.play`. After Stop, check the kept edit, undo it as
one operation and redo it. Repeat with another edit before undoing, then
with retention disabled. Record which command is available at each step.

[Issue #920](https://github.com/100vibez/vibe-game-engine/issues/920) and
[PR #952](https://github.com/100vibez/vibe-game-engine/pull/952) connect
[ADR-0115](../../docs/decisions/ADR-0115-changes-to-a-scene-reach-the-running-game.md)
and [ADR-0120](../../docs/decisions/ADR-0120-the-edit-message-and-what-stop-does-with-edits.md)
to [REQ-EDITOR-262](../../docs/requirements/editor/REQ-EDITOR-262.md).

| Criteria | Automated evidence | Confirm in the editor |
|---|---|---|
| 1–2 | [Retention and undo tests](../../crates/vibe-editor/tests/play_game/live_edits.rs) | Console guidance and undo order |
| 3–4 | [Later edit and opt-out tests](../../crates/vibe-editor/tests/play_game/live_edits.rs) | Availability on the active scene and unsaved state |
| 5 | [Default](../../crates/vibe-editor/src/preferences/play.rs) and [menu](../../crates/vibe-editor/tests/top_bar.rs) | Preference survives a restart |

Keep the requirement at its recorded status until the full evidence is reviewed.
