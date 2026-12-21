# ADR-0135: An orthographic camera sees along its view from its plane: its air, fog, highlights and the centre of its shadow maps follow from that

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#816) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-RND-058, REQ-RND-055 (criterion 5), REQ-EDITOR-144 (criteria 4 and 6). Issues #791 and #706; the first point of #801 |

## Context

Checked on `develop` at 88f4228d:

- The editor's orthographic views stand `ORTHOGRAPHIC_SETBACK` (20 m) behind their distance from the focus (`crates/vibe-editor/src/viewport.rs`). The review of issue #791 saw the Top view of the demo's courtyard pale.
- The cascades of the sun's shadows are balls around `PassResources::camera_position` (`ShadowPass`).
- Lit surfaces take the direction to the viewer and the start of the fog from the camera's position (`deferred.wgsl`, `forward.wgsl`, `text.wgsl`, `shared.wgsl`).
- The volume of the air (ADR-0072) has columns from the camera's position to the middle of the depth of the view, all marched from the camera's height; surfaces read it at their distance from the camera's position.

## Measurements

In the editor, drawn offscreen with the demo's courtyard (`ViewportTarget`, 640 × 360), the luminance of the frame in linear light, with the camera of the review's Top view (focus at z = −9, distance 45, so 65 m above the floor):

- Switching off each effect in turn (shadows of the sun, ambient occlusion, reflections, contact shadows, the air, bloom, the probes) changed the mean of the Top view by at most 0.002, the shadows of the sun included: the walls threw no shadow. The darkest tenth of the picture was below 0.019 from 20 m, where the floor has the shadows of the walls, and above 0.065 from 45 m and from 100 m.
- The courtyard's sky is a picture, so it has no air (ADR-0072, option 7.1): the air cannot be what made it pale.
- A floor in the sun seen from above: 0.143 in perspective from 20 m, 0.147 in the Top view from 20 m.

What an orthographic view of the air should show follows from the model (Hillaire 2020; ADR-0072): a pixel's light reaches the camera along the pixel's ray, and the rays of a parallel projection are parallel to the view and start on the plane of the camera. The air in front of a place is that of the segment from the place to that plane, along the view, starting at the height of the plane's point. Against a copy of the model on the processor (`air_model.rs`), the volume as it was had rows of a floor seen from 0.8 and 1.2 km high off by 3.5 % and 5 % in the part that passes and by 9 % and 8 % in the light added (REQ-RND-055, Notes).

## Options considered

### 1. The air of an orthographic view

1. **The model: the air between the place and the plane of the camera, along the view.** The columns of the volume are parallel and start on the plane, each at its own height; surfaces read it at their depth from the plane (`eye_of`).
2. **No air in orthographic views.** Simple, but a game's orthographic camera high above a landscape would show it without haze, as no eye does.
3. **No air in the editor's orthographic views only.** The renderer would need to know who draws; the editor's picture would no longer be the game's (REQ-EDITOR-068).

### 2. Where the shadow maps of an orthographic camera are centred

Decided by #706 (pull request #814, REQ-RND-006 criterion 5), which was merged while this record was proposed: on the view axis, at the depth of the nearest middle of an object the view shows. The options this record weighed are kept for the record.

1. **On its axis, in the middle of the depths that the bounds of the objects in its view span, or at its near plane without such objects.** The bounds are counted whole, so the centre does not depend on how far back the camera stands. It costs one pass over the bounds of the objects, only for orthographic cameras.
2. **At a fixed depth in front of the camera.** Wrong whenever the camera stands further back than that.
3. **Shadow maps fitted to the box of the view.** Exact coverage, but the maps would change with every change of the view's size, and the cascades would need another layout for parallel views.

### 3. The editor's setback

1. **Keep 20 m.** With the shadows following the view (REQ-RND-006 criterion 5), the remaining reason for it is the air of option 1.1: a camera far back sees through more air than a perspective view from the same distance.
2. **Grow it**, as issue #706 allows once the shadows follow the view. Objects higher above the focus would no longer be cut off, but the views would get hazier the further back the camera stands.

## Decision

Option 1.1 and option 3.1. The centre of the shadow maps is REQ-RND-006 criterion 5 (`cascade_center` in `crates/vibe-renderer/src/csm/cascade.rs`).
- `toward_viewer` and `eye_of` (`shaders/surface/shared.wgsl`) give the direction to the viewer and the start of the ray of a place: the camera's position in perspective, the plane of an orthographic camera otherwise. Highlights, reflections of the sky, the fog of the scene and the air use them.
- The pass of the air builds each column from the near and far points of its pixel and starts it on the camera's plane (`column_of` in `shaders/air_volume.wgsl`); in perspective that is the camera's position, as before.

## Consequences

- An orthographic camera 200 m back draws the picture of one 10 m back, shadows and highlights included (REQ-RND-058). The editor's Top view of the courtyard has the shadows of its walls.
- Pictures of perspective cameras do not change: the editor's perspective picture of the courtyard is the same in every pixel.
- An orthographic camera sees the air in front of its plane. The editor's Top view from 150 m above a floor in a new scene is about 7 % brighter in the shade and 1 % darker in the sun than from 15 m, which is the model's air of 170 m; REQ-EDITOR-144, criterion 6, compares the views from equal distances, and from any distance without the air.
- The reflections of the screen-space pass and the fog of sprites follow the same model since issue #801 (REQ-RND-058, criteria 6 and 7).
