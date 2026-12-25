# REQ-EDITOR-293: Scene files show the view from their saved camera in Assets

| Field | Value |
|---|---|
| ID | REQ-EDITOR-293 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #1033, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/1033#issuecomment-7897071343) |
| Crates | `vibe-editor`, `vibe-engine`, `vibe-scene` |

## Requirement

The Assets pane SHALL identify a saved scene by a thumbnail drawn from its active scene camera.

## Rationale

In `shell/assets/grid.rs`, only pictures and models supply a preview. A row of scene icons gives no indication of which room each file shows. The editor's last orbit may show a quite different view from the scene's camera.

## Acceptance criteria

1. A visible `.vscene` in Grid and List shows a fitted, undistorted picture of the last saved scene once ready. Use a 160 × 160 pixel picture from the saved camera under REQ-RND-036 criterion 2. The square target determines the horizontal view from the vertical field of view or orthographic height (REQ-RND-039). Centre the whole square in the available picture area above the Grid strip or inside the List icon box, scaling uniformly to the shorter side without cropping. Exclude viewport tools, grid and selection marks. Preserve the kind strip in Grid, the file's accessible name and tooltip, and the same selection and opening gestures. The picture has the accessible name “Thumbnail of” followed by the file name.
2. With one active camera, use that camera including its parent transform and projection. Ignore inactive cameras. With several active cameras follow REQ-RND-033 criterion 4, with one warning for the ambiguity. Without an active camera show the scene icon with a reason. Never substitute the editor view.
3. Before completion show the scene icon. Without a GPU show a current cached picture if available, or the icon with a reason if absent. A malformed scene, failed spawn or unreadable required dependency keeps the icon and exposes a reason on hover and keyboard focus. A failed request never shows the last successful scene in its place or prevents later scenes from appearing.
4. Save of a changed scene invalidates its old picture. Unsaved changes and editor camera motion alone leave it unchanged. Refresh rechecks the saved scene and dependencies, including nested scenes and pictures. After Refresh, import, project switch or a supported move, discard stale results even if a path is reused. A repaired scene can be retried on Refresh.
5. Generating thumbnails starts no game, scripts or sound and changes no scene tab, selection of entities, undo history, source files or dirty flags. Thumbnail reads and decoding run off the UI thread. Start at most one render per UI frame across Inspector previews, model tiles and scene thumbnails together, sharing the model limit of REQ-EDITOR-064 criterion 3. While one is waiting for data the author can change folder or select another asset.

## Verification

The `req_editor_293_*` tests in `crates/vibe-editor/src/shell/assets/scenes/tests.rs` check the saved view against a direct square camera render, inactive and absent cameras, nested scenes, changed dependencies, cache reuse, read failures and a late worker. The Grid and List test in `crates/vibe-editor/tests/assets/inspection.rs` requests a model and scene together and checks the saved picture and selection without an open tab.

Full verification checklist (including follow-up checks):

- For 1–2 render a saved fixture with a parented camera looking at a centred red square facing it, an inactive camera looking at blue and an editor view looking away. Place contrasting markers just inside the left and right edges of the square view and another visible only at 16:9. Compare with a direct 160 × 160 scene-camera render at the same settings and settled frame count. Require both edge markers, exclude the wide-only marker and check that the red region’s width and height differ by at most one pixel. Check the fitted rectangle on 88-point and 160-point cards at 1× and 2× scale, with no clipping or overlap of the strip. Check Grid and List, accessible names, selection and double click. Swap activity and test perspective and orthographic projection. With both cameras active check stable choice from the two views and one warning. Disable both and remove both in separate cases.
- For 3–5 delay one read across navigation and project change. Count renders per frame with Inspector previews, model tiles and scene thumbnails pending together. Exercise invalid data between two successful pictures, absent GPU with and without a cached image, unsaved edits followed by Save, changed nested content, missing texture and repair, import and old-path reuse after a supported move. Check the icon and accessible reasons, unchanged session and file bytes, and zero game launches and audio starts.

## Notes

The render limit includes Inspector previews as well as model tiles and scene thumbnails.

A camera stores no aspect ratio (REQ-RND-039 criterion 7). The square matches the Grid card and 160 pixels matches its maximum logical side at 1×. At 2× a 160-point card spans 320 physical pixels before allowing for the strip. Fitting the 160-pixel scene picture enlarges it and can soften detail. This prioritizes framing at a fixed render size. REQ-EDITOR-064 Notes explain the separate 256-pixel model preview for sharpness on an 88-point card at 2×. That model size stays unchanged.

Companion amendments in the same change:

- In the REQ-EDITOR-019 statement and criterion 3 exempt ready scene and model pictures from the general icon rule. Scenes retain their icon while pending or unavailable.
- In REQ-EDITOR-131 criterion 2 include ready scenes among fitted card pictures. In REQ-EDITOR-132 criterion 3 give a ready scene the same picture in the List image slot.
- In `docs/editor/design.md`, Assets, Tiles, list scenes alongside models and textures as showing a picture when ready. Other file kinds keep their icons.

Preserve REQ-EDITOR-018 and coordinate identity with #1376 (REQ-EDITOR-276). The view here is the saved scene before gameplay. No running game or stored editor view is required. ADR-0153 describes the cache.
