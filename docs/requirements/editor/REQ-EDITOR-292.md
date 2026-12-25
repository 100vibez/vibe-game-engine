# REQ-EDITOR-292: The Inspector identifies a selected model, picture or recorded sound

| Field | Value |
|---|---|
| ID | REQ-EDITOR-292 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #1033, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/1033#issuecomment-7897071343) |
| Crates | `vibe-editor`, `vibe-assets`, `vibe-audio` |

## Requirement

The Inspector SHALL let the author recognize a selected project asset by showing read-only details of the file and its import, including a visual preview for models and textures.

## Rationale

The selected asset currently gets its name and path in `shell/inspector/empty.rs`. Two similarly named models can look different or have very different triangle counts. A sound cannot be identified by its icon.

## Acceptance criteria

1. A click or keyboard selection in Grid or List shows the file name, kind and path under REQ-EDITOR-011 criterion 6, even without an open scene. Tab reaches the file choices with visible focus. Enter or Space on a focused file in either view has the selection effect of a single click, clearing entity selection without opening the file or starting audio. The Inspector has no entity fields or import setters. Inspection leaves scene contents, dirty state, history, source files and import settings unchanged.
2. A selected glTF or GLB shows a fitted studio preview under REQ-EDITOR-064 and REQ-EDITOR-222. Inspector previews, model tiles and scene thumbnails share a limit of one render per UI frame (REQ-EDITOR-064 criterion 3 and REQ-EDITOR-293 criterion 5). Count triangles for every placement in that preview, including repeated nodes. For triangle lists count index triples, or vertex triples without indices. If topology cannot be counted reliably, report the count unavailable. List distinct referenced material slots by file index and name where present, identifying the default separately. Show import scale as 1× with no additional import scaling. Node transforms remain in the preview. Without a GPU, show a current cached picture if available. Otherwise explain the missing preview and keep metadata readable.
3. For PNG and JPEG, show the whole picture with its aspect ratio, source width and height in pixels and the recorded colour space setting. Distinguish `srgb` true (sRGB), false (linear) and absent (unspecified). Identify it as metadata because the effective colour interpretation depends on use. A malformed sidecar gives a warning naming it, never a fabricated setting.
4. For a decodable WAV or Ogg Vorbis recording display the decoded duration in seconds to two decimal places. Round the number of sample frames divided by sample rate to the nearest 0.01 s. This precision distinguishes short cues without suggesting sample accuracy. An unsupported recording or failed decode shows a reason instead of an invented length. Reading duration needs no output device.
5. While work is pending the Inspector identifies the current selection and loading state, and another file can be selected. A newly imported file gets its own details even when its name differs only by an import suffix (REQ-EDITOR-133). On Refresh after an external replacement, reload the source, external model dependencies and sidecar where applicable. Clear outdated details immediately. A result for an older revision, selection or project cannot replace current data. A failed read names the file and reason. Refresh after repair recovers. Where REQ-EDITOR-276 moves are available, follow the selected asset through a move even after its old path is reused.

## Verification

The `req_editor_292_*` tests in `crates/vibe-editor/tests/assets/inspection.rs` check keyboard selection in both views without a scene, unchanged saved state and history, sidecar settings and errors, repeated model placements, default and named slots, unavailable GPU and refresh after external buffer damage. The recording tests in `crates/vibe-editor/src/shell/recording/tests.rs` check decoded duration and failures offline.

Full verification checklist (including follow-up checks):

- For 1–3 use `egui_kittest` and inspect accessible names, focus, file bytes and scene history. With a project open and no scene, select a file by click and by keyboard in both views. Check its details instead of the empty state, then clear selection and verify the empty state returns. Repeat with a scene and a selected entity. Use two nodes placing the same two-triangle mesh, one indexed triangle and one unindexed triangle per node. Expect four triangles. Use an unnamed slot and the default on those two triangles, plus an unused named slot on an unplaced mesh. Expect only the unnamed slot and default once each. Repeat with a named slot and a scaled node. Compare framing and lighting with the model thumbnail controls. Count model draws with Inspector and tiles waiting together. Exercise cached and uncached cases without a GPU. Use a non-square picture with distinct corners, all three sidecar states, malformed metadata and an HDR sky file that keeps its existing presentation.
- For 4 decode mono WAV and stereo Ogg fixtures without output. Compare the display with the decoded frame count at the source rate, including durations just above and below a rounding boundary. Try corrupt and unsupported bytes.
- For 5 delay an old result through selection, import, Refresh and project switches with matching names. Import a second file with the same name and different dimensions. Replace an external buffer, picture and sidecar separately. Check deletion, repair and, once supported, move and old-name reuse.

## Notes

An asset selection shows its Inspector even without an open scene. Previews and thumbnails share the single render allowed per frame.

This change amends REQ-EDITOR-011 criterion 4 and REQ-EDITOR-125 criterion 4 together. Show the “Nothing selected” state only when neither a valid entity nor an asset is selected. An asset selection takes precedence even without an open scene. Preserve REQ-EDITOR-011 criterion 6. Update its Notes and the Inspector paragraph in `docs/editor/user-interface.md` to describe the name, kind, path and read-only details in this case.

Extend REQ-EDITOR-018 criterion 1 to keyboard selection of files in Grid and List (REQ-EDITOR-132 criterion 5). Preserve double-click opening and folder behavior. This adds no keyboard command to open a scene. Distinguish explicit model inspection from background tile reads in REQ-EDITOR-064 criterion 6. The importer currently has no model scale setting. No new import behavior is proposed.

Picture here means Texture under REQ-EDITOR-131. Sky (HDR and EXR) remains separate. REQ-EDITOR-297 covers listening. Coordinate identity with #1376 (REQ-EDITOR-276, accepted in #1135). Shared materials belong to #671.
