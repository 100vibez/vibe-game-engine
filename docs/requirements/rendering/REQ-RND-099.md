# REQ-RND-099: A camera has a lens with a focus and an aperture

| Field | Value |
|---|---|
| ID | REQ-RND-099 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issues #1343, #1346 |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-scene`, `vibe-editor` |

## Requirement

A camera with perspective SHALL take a lens that keeps things at the distance of its focus sharp and blurs what is nearer or farther, by the size that a real lens gives. The focus SHALL be a distance or an entity that it follows. Bright lamps out of focus SHALL become discs with the light of the lamp. Without a lens nothing SHALL change.

## Rationale

Everything in a picture was equally sharp. In a close-up or a cut scene the background then competes with the thing that the player should look at. Distant lamps stayed points, where a camera shows discs.

## Acceptance criteria

1. Without `CameraLens` there is no pass, and the picture has the same bytes as before. The same holds for a camera without perspective.
2. The disc of a small lamp has the diameter A · f · \|z − s\| / (z · (s − f)), within 5 % or 1 pixel, up to the limit. A is the width of the aperture, f the focal length, z the distance and s the focus. Things at the focus keep their light within 0.01.
3. The diameter is the same part of the height of the picture at 1080 and at 1440 lines, within 4 %.
4. The disc has the light of its lamp within 5 %. Where two discs overlap, their light adds up. On a near thing beside a lamp, the lamp adds no light beyond its own disc.
5. More bright pixels than there is room for discs give a sound picture: no light is lost beyond 10 %, and nothing jumps while their number grows past it.
6. `focus_on` keeps an entity sharp. When it changes, the focus gets there in `pull_seconds`. When the entity is gone or behind the camera, the focus stays where it was.
7. A text in the world is as sharp as a solid thing at its distance, and one in front of everything is always sharp. A debug view is not blurred.
8. Any number, also 0, a negative one, a huge one or none, gives a picture. Lamps near the brightest light that the picture holds stay numbers, and a disc is at most 5 % brighter than its lamp.
9. A scene file keeps the lens and the entity it is focused on. The editor adds it, shows its units, and undoes it.
10. A thing near the camera cuts the disc of a lamp behind it where it hides the lamp from that point of the lens, on one side or across the middle. The light that is left is within 3 % of the cut disc. A near thing away from a disc does not change it.

## Verification

| Criterion | How |
|---|---|
| 1 to 8, 10 | The `req_rnd_099_*` cases in `crates/vibe-engine/tests/render_features/camera_lens/`, on the GPU |
| 2, 8 | Also the unit tests in `crates/vibe-renderer/src/lens.rs` |
| 6, 8 | Also the unit tests in `crates/vibe-engine/src/render/state/focus/tests.rs` |
| 9 | `req_rnd_099_*` in `crates/vibe-engine/src/camera_lens.rs` and in `crates/vibe-editor/tests/inspector_components.rs` |

## Notes

[ADR-0179](../../decisions/ADR-0179-the-lens-of-the-camera.md) has the method, the measured costs and the limits.
