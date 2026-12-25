# REQ-EDITOR-290: The Inspector lets several surfaces share one project material

| Field | Value |
|---|---|
| ID | REQ-EDITOR-290 |
| Area | Editor |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #671, part of #558 |
| Crates | `vibe-editor`, `vibe-scene`, `vibe-assets` |

## Requirement

The editor SHALL let an author create a project material from an existing entity's material, choose it in the Inspector for an entity or a mesh of a placed model, and edit it once for all its users.

## Rationale

In #671 eight courtyard walls needed 72 field changes for the same plaster. The room uses it again. REQ-EDITOR-076 lets the author choose each picture, but changing the scale still takes one edit per wall.

## Acceptance criteria

1. From an inline material the author can save a new file in a project content folder. Reopening it gives the current values, including unsaved edits, defaults, absent fields and every picture assignment. Creation alone leaves the scene unchanged. Cancellation, a name collision, a destination outside the content folders or a failed write leaves existing files and links intact and no partial material. A refusal says why.
2. The Inspector offers project materials by mouse and keyboard. It shows the current project-relative path with `/` separators or indicates no link. As in REQ-EDITOR-076, eligible files appear sorted across all content folders and subfolders, matching extensions regardless of case, excluding sidecars. Equal filenames have distinct paths. Without a project the list is empty and creation unavailable.
3. Before assignment the author can distinguish the entire entity from one source mesh on this placement, even with repeated or absent mesh names. Choosing a mesh identifies all nodes using it on that placement as affected. After assignment the Inspector identifies the shared file and which values come from it. A conflict with an existing assignment or local values is explained before any loss of data. Cancelling leaves the previous state intact.
4. Choosing or replacing a link is one scene undo step. Undo restores the previous link or exact prior inline or imported state, including local values. Redo restores the choice. Other placements and the file survive both operations. Saving and reopening preserves the chosen target. A broken link stays visible with its target and reason, survives saving unrelated edits and can be replaced through the same chooser. Undo restores the broken link. A same-named file in another folder is never selected automatically.
5. The author can open the shared material from a link. The editor identifies that a change affects all users before saving. One saved scale edit updates every linked preview in the active scene and in other open scenes by the time they are next shown after loading, without saving unrelated scene edits or making clean scenes dirty.
6. Each save of an existing shared material is one step in the project's asset history for the open session, independent of scene histories. Asset Undo from any tab restores the previous file and updates all users. Asset Redo reapplies the save. Scene Undo never writes that file. A failed write, unexpected change to the file or unsafe target on Save, Undo or Redo gives a reason and leaves disk, previews and history as they were immediately before the attempt. Where moves are supported, a move that would leave a stale reference in either direction of asset history is refused under the same safeguards as scene history in REQ-EDITOR-276.
7. During Viewport Play, link choices and scene Undo and Redo reach the game under REQ-EDITOR-261. With Keep Edits Made During Play on, Stop keeps the links and Undo Changes Made During Play restores pre-Play links as one scene step. With it off, Stop restores the pre-Play scene, history, selection and dirty state (REQ-EDITOR-262). In both cases an explicit asset save persists through Stop and scene history changes. The editor warns of this before saving. Asset Undo and Redo remain available and their writes follow REQ-SCENE-051. During Play in a Window the editor refuses link changes, material creation, shared saves and asset Undo and Redo with a warning. That game receives no live changes.

## Verification

Planned `req_editor_290_*` tests with temporary projects in `crates/vibe-editor/tests/shared_materials.rs` using `egui_kittest` unless indicated otherwise:

- For 1–2 compare all fields after creation, including a combined roughness/metallic/occlusion picture used in two slots, then check file contents and scene history on each refusal. Exercise both input routes, mixed-case endings, duplicate names, sidecars and no project.
- For 3–4 use two placements of a model with duplicate and unnamed meshes and two nodes using the same mesh. Check the selected surface, cancellation, save and reopen, broken target, repair and history.
- For 5–6 use the two scenes of REQ-SCENE-051, one clean and one with an unsaved transform. Compare both previews, the reopened file, scene bytes, dirty flags and transform after save, Undo, Redo, a write failure and an intervening external change. Switch tabs between asset steps and verify scene Undo separately. With REQ-EDITOR-276 moves available, check refusal for a picture named only by an asset Undo or Redo record.
- For 7 exercise a link change and a shared save together with both preferences in `crates/vibe-editor/tests/play_game/live_edits.rs`. Check the kept and restored links, file, selection, dirty flags and both histories, including Undo of Undo Changes Made During Play. Test separate-window refusals. In `crates/vibe-editor/tests/play_game/changed_files.rs` record notifications for shared Save, Undo and Redo with a connected game and verify none in a separate window.

## Notes

These are proposed outcomes. The decision record required by #671 must precede implementation. Separate creation and binding make it safe to undo a choice after another scene has used the file. Coordinate asset history with #1380, Undo and Redo of file operations in the Assets pane (first proposed as handoff item 4 of #1135). At G3 settle their ordering with shared saves and safe reversal of creation once references exist. Explicit unlink beyond Undo or replacement is open, including whether local values return or the current look is retained. Decide competing mesh and entity links there too. REQ-EDITOR-076 governs the chooser. Its stored path rule needs reconciliation at acceptance if the link uses another identity. #1033 covers broader asset inspection.
