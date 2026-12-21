# ADR-0153: Inspecting files without running a game

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-21: the pull request that added this record (#1211) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-21 |
| Serves | REQ-EDITOR-292, REQ-EDITOR-293, REQ-EDITOR-294, REQ-EDITOR-297, issue #1033 |

## Context

The Inspector can have a selection with no open scene. Files can change at
the same path while a preview is being read. The editor must keep accepting
input, share one thumbnail draw per frame and leave the user's scenes alone.

## Options

1. Use the active world and game audio. Opening the world can run game code,
   a tab may have unsaved changes and there may be no tab at all.
2. Build independent file decoders and a simplified scene viewer in the editor.
   This duplicates the camera rules, model placements and sound decoding.
3. Reuse the engine readers and draw saved scenes in isolation. Give the
   selection its own cancelable read and open sound output only on request.

## Decision

Choose option 3. Replace the Inspector result channel on selection change.
Replace the folder's preview state on refresh, import or project change.
Discard saved scene results on save. Detached reads may finish, but their
receivers belong to the previous selection or folder. Keyboard and pointer
selection share the same action. Folder disclosure paints above the tree
without taking focus or adding another button.

Expose `GltfLoader::inspect_file` and `InspectedModel` in the asset loader.
Count triangles before losing primitive topology and use the loaded scene
to count placements and identify slots. Reuse the studio picture after
checking the model and its buffers and pictures against a cache stamp.
An explicit inspection can read this data even without a GPU.

The window calls `EditorShell::render_asset_thumbnails` once per frame.
Start one queued saved scene draw if possible, otherwise offer the frame
to the existing model queue. A scene worker uses a fresh `SceneRenderer`
on the window device. Its square view uses the saved camera. Key cached
pictures by project, expanded document and dependency contents including
sidecars. Publish a completed picture only after checking dependencies again.

Expose `RecordingOutput` in the audio crate to play a decoded recording
through the existing mixer and test it offline. Selection decodes only.
Play opens output on a worker. Only the current Inspector can start
samples on that output. Stop drops both pending and active output.
Game Play takes precedence. Computed sound editing remains separate (#943).

## Consequences

The editor needs no new dependency or asset format. Inspection costs
another model read when a tile is also loading. Refresh can repeat work,
and replacing a queue cannot reclaim a running decode immediately.
Isolated scene draws allocate renderer resources and a busy scene queue
can delay model pictures. Cache entries from older saved revisions can
remain on disk. A future move operation must invalidate the old selection
and queued results even when its path is reused.
