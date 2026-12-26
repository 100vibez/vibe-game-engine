# REQ-EDITOR-276: References follow a file renamed or moved in the Assets pane

| Field | Value |
|---|---|
| ID | REQ-EDITOR-276 |
| Area | Editor |
| Priority | Medium |
| Status | Accepted |
| Source | [Issue #932](https://github.com/100vibez/vibe-game-engine/issues/932), [maintainer acceptance, 20 December 2026](https://github.com/100vibez/vibe-game-engine/issues/932#issuecomment-7880487472) |
| Crates | `vibe-editor`, `vibe-assets`, `vibe-scene`, `vibe-engine` |

ADR-0142 was rewritten on 26 December 2026 ([ADR-0189](../../decisions/ADR-0189-assets-are-named-by-identity.md)). Criteria 3 to 9 describe a design that is not built. This requirement is rewritten with step 3 (#1376).

## Requirement

When asked to rename or move one registered asset file within a project's single content
folder, `EditorSession` SHALL preserve its identity and every supported reference to it.

## Rationale

A GUID preserves registry identity. The runtime still loads assets by path. If an old
path survives in a scene, a recovery copy or an undo step, the game can load a different
picture placed there later.

## Acceptance criteria

1. The file and its `.vmeta` arrive together. Only the new path resolves to the original
   GUID immediately, after restart with the registry cache and after a fresh scan. Type
   and import settings survive. Metadata records the new content-relative path with
   `/` separators even if the previous path was absolute.
2. A moving glTF model takes its exclusive external buffers and images with it. A buffer
   or image used elsewhere stays in place. Adjust model-relative URIs so all models
   still load the original data, including when a shared image itself moves.
   Apply criterion 1 to every moved registered image. An unregistered buffer
   travels only as a companion and gains no GUID. Keep the [listing rules](REQ-EDITOR-130.md).
3. The editor, Play and a new standalone build load the original data through the references
   below, even after another file takes the old path. Preserve the values of unrelated
   fields, including ordinary text equal to the old path. Rewriting a document may change
   formatting or drop comments, except that a hand-written `.vsheet` must retain its
   comments. Refuse the move before writing if a safe rewrite cannot preserve them.
   Files outside the operation stay byte-identical.
4. Saved scenes, unsaved edits in active and inactive tabs and recovery copies each follow
   the move independently. Saving or discarding edits preserves criterion 3. Never save
   unrelated edits as part of the move. A moved scene saves only at its new path. Move and
   rename its `.Name.vscene.autosave` so reusing the old name cannot offer the wrong recovery.
5. On restart, `open_scenes.json` restores tab order and selection using the new path. For
   open and closed scenes, the [2D or 3D mode](REQ-EDITOR-148.md) in `scene_views.json`
   and both views (REQ-EDITOR-282) follow the project-relative path. A new scene at the old path inherits no preference.
   Compare a stale destination mode with the source's effective mode (kept mode,
   then the mode named by the file, then 3D). Refuse different modes before writing
   and explain the conflict. Otherwise discard both stale views and replace them with
   the source's views if any. Differences in the views alone never refuse a move.
   Recent entries and the current asset selection follow the original asset to its new
   path. Reusing the old path must never redirect either to the replacement.
   Resolve relative paths in both `startup.default_scene` and `startup.editor_startup_map`
   from the content folder. Keep both pointing to their original scenes when set.
   If no tabs reopen, the editor opens `startup.default_scene`. The stored
   `startup.editor_startup_map` does not choose which scene opens.
6. Refuse folders, unregistered sources and projects without exactly one content folder.
   Resolve aliases before testing containment. Refuse ambiguous aliases, any source or
   destination outside that folder, destinations in hidden folders omitted from builds,
   invalid names and occupied targets, including sidecars, companions, recovery copies
   and conflicting modes as defined in criterion 5. A move without a name or folder
   change does nothing.
7. Refuse a missing source, missing or damaged metadata, a source or sidecar changed since
   the request began, or a potential referrer that cannot be read or safely updated.
   Refuse if a stale path could return through either Undo or Redo in any tab, the scene
   kept for [Undo Changes Made During Play](REQ-EDITOR-262.md) (`live_edits.kept`), or
   any copied entity or descendant on the editor clipboard. Preserve those records.
8. Refuse while [Save](REQ-EDITOR-191.md), [Open Project](REQ-EDITOR-192.md), Play, import,
   Build or Run Build is in flight, even before a task appears. Background compilation
   alone does not block the operation. For every refusal give the reason and relevant
   paths before writing anything. Leave the session and files unchanged.
9. On write failure report the failing path and restore the previous files, registry and
   tabs. If recovery fails, report each unrestored path and the location of any recoverable
   copy. Never report success or overwrite a conflicting file.

## Supported references

Check open and closed scenes, [nested scenes](../../scenes/scene-format.md#a-scene-inside-a-scene),
instance overrides and [described asset fields](REQ-EDITOR-076.md). Keep model paths
[project-relative with forward slashes](../scene/REQ-SCENE-011.md). Include inline material
textures, sprite and skybox pictures, `AudioSource.sound` and the picture in a `.vsheet`
even when no scene uses the sheet. Refuse an unsupported rewrite and name the referrer.

The registry currently recognizes models, textures, scenes and audio. A sheet can refer
to a movable picture without being movable itself. Sheet paths in `SpriteAnimation` and
`TileLayer`, `TileLayer.map`, `Surface.file` and fonts in `TextOnScreen`, `TextInWorld` and
`Menu` fall under this rule only if their targets become registered. Paths in game code
are outside this contract.

## Names

Reject an empty name, leading dot, trailing dot or space, control characters, `< > : " / \ | ? *`,
a `.vmeta` suffix, an extension change and names the host refuses. Reject device stems
`CON`, `PRN`, `AUX`, `NUL`, `COM1`–`COM9` and `LPT1`–`LPT9` regardless of extension or case.
Treat names equal after Unicode canonical normalization and case folding as collisions,
including a case-only rename. Give the reason and conflicting path where applicable.

## Verification

Planned tests in `crates/vibe-editor/tests/assets/operations.rs` exercise rename and move in
fresh disposable projects. The first four use a windowless `EditorSession`.

- `req_editor_276_identity` (1–3). Prime the cache. Use two models sharing a buffer and
  image, a nested exclusive buffer with an escaped URI and an exclusive image. Move a
  model and, separately, a shared image. Check both models, metadata, URI targets and
  original bytes. Restart with and without the cache. Include a same-basename control.
- `req_editor_276_reopen` (3–5). Edit text on nonreferring entities in two referring tabs.
  Leave a third scene closed. Move the open start scene they reference with its recovery
  copy. Check disk before saving. Save one tab, discard the other and reuse the old path.
  Recover at the new location. Check tab order and active tab. Select the asset before
  moving it and check the selection and recent entries after the move and after reuse.
  Recheck recent entries after restart. Give the two startup fields distinct paths
  relative to the content folder. Move each scene and verify both targets. Check that
  remembered tabs take precedence and that the default scene opens without them.
  Restart after moving open and closed scenes with explicit 2D and 3D modes. Include
  a matching stale destination mode and verify one entry remains at the destination.
  Check both views after a move with a saved mode, a file mode and the default.
  Replace stale views even when the source has none. Verify a replacement at each
  old path inherits neither mode nor views. Repeat with a texture used
  in an autosave.
- `req_editor_276_refuse` (6–8). Try a folder, an unregistered file and a project with two
  content folders. Try a destination inside a hidden folder omitted from builds and
  a hand-written `.vsheet` whose comments cannot be safely preserved. Check the
  explanation for a conflict between the effective source mode and the destination
  mode. Changing only a view must not cause a refusal. Check each name
  and path boundary, autosave collisions, an unreadable scene, an unsupported rewrite
  that names its referrer, changed sources, damaged or replaced sidecars, both history
  stacks in inactive tabs, a kept Play scene and a copied child. Hold Save
  and Open Project pending separately. Check each other busy state and compilation alone.
  Compare bytes, registry, tabs, histories and clipboard, allowing only external changes.
- `req_editor_276_recover` (9). Have a test file writer fail the first reference write after
  the move. Compare tree, bytes, registry and tabs. Fail a restore too in a second run and
  check the paths reported.
- `req_editor_276_load_after_move` (1–5). Use a nested scene with an asset override, a game
  component asset field, inline material textures, a sprite, a skybox, a sheet picture and
  separate `.ogg`, `.wav` and `.vsound` sources. Put different data at the old path. After
  save and discard, compare vertices, pixels, decoded audio samples and spawned entities
  with the originals in the editor and as reported by one fixture game in Play and a
  relocated [build](REQ-EDITOR-275.md) with the source unavailable at standalone launch.
  Also move a picture referenced only by an unused hand-written `.vsheet`. Read it
  back and check the new picture target and the original comments.

Run the last test separately with a GPU and the build prerequisites. It is ignored by default.

```bash
cargo test -p vibe-editor --test editor req_editor_276_load_after_move -- --ignored --nocapture --test-threads=1
```

## Notes

A drag or Inspector edit can leave an old path in history. If blocked, save wanted edits
and retry in a fresh session once the old undo and clipboard state is no longer needed.
The operation never clears history to proceed.

External renames and UI entry points, including cancellation, are outside this session
contract. Issue #932 was split on 25 December 2026. #1376 builds this requirement, and
with it the controls for Rename and Move and their visual checks. New folder is #1377,
Duplicate #1378, Delete #1379, and Undo and Redo of file operations #1380; each has its own
controls and needs a requirement of its own.
[GUID lookup](../assets/REQ-ASSET-014.md) remains proposed.
Review test-only fault injection and any new Unicode case-folding dependency at G3.
