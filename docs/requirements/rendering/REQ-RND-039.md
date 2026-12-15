# REQ-RND-039: The view of an orthographic camera has a height, and its width follows the picture

| Field | Value |
|---|---|
| ID | REQ-RND-039 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Issue #624; ADR-0014, decision 3; criterion 7 from issue #801 |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-scene` |

## Requirement

An orthographic camera SHALL be described by the height of its view in world units, and the width of the view SHALL follow the shape of the picture that is drawn.

## Rationale

`Projection::Orthographic` had the four borders `left`, `right`, `bottom` and `top`, and `camera_data` in `crates/vibe-engine/src/render/extraction.rs` used them as they were stored. The picture was stretched whenever the window did not have the shape that the four numbers describe. `EntityBuilder::camera_orthographic` made a square view, so a circle was an ellipse in every normal window. `Camera::update_aspect` was meant to correct this, and nothing called it.

A perspective camera has a vertical field of view and takes the width from the picture. A game should be able to say the same of a camera without perspective.

## Acceptance criteria

1. What is `height` world units high fills the picture from the bottom to the top, at every shape of the picture.
2. A square object that faces the camera is a square in wide, tall and square pictures. A wider picture shows more of the world at the sides.
3. The shape is that of the picture that is drawn, and a new size counts from the next frame on, with no change of the camera.
4. A height that is zero, negative, infinite or not a number is drawn as a view 10 world units high, with a warning in the log. The warning is written once, and again only after the height could be used in between.
5. A scene file has the fields `height`, `near` and `far`. A camera without `height` is left out with a warning that names the entity, the component and the field.
6. The Inspector of the editor changes the height like any other number.
7. A perspective camera stores no aspect ratio either: `Projection::Perspective` has `fov`, `near` and `far`, and so has a scene file.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_039_the_height_is_kept_and_the_width_follows_the_picture` in `crates/vibe-renderer/src/camera.rs`, and the picture test of criterion 2 |
| 2, 3 | `req_rnd_039_a_square_object_is_square_in_pictures_of_every_shape` in `crates/vibe-engine/tests/render_features/orthographic.rs`: one renderer draws a cube in pictures of 480×270, 200×400, 300×300 and 800×200 pixels |
| 4 | `req_rnd_039_a_height_that_cannot_be_used_is_drawn_as_the_fallback` in `camera.rs`, `req_rnd_039_a_height_that_cannot_be_used_gives_the_picture_of_the_fallback` in `orthographic.rs`, and `req_rnd_039_the_warning_is_written_once_for_each_time_the_height_is_unusable` in `crates/vibe-engine/src/render/extraction/unusable_view.rs` |
| 5 | `req_rnd_039_a_scene_file_has_the_height_and_no_borders` in `camera.rs`, and the tests named `req_rnd_039_*` in `crates/vibe-scene/tests/format.rs` |
| 6 | `req_rnd_039_the_height_of_an_orthographic_camera_is_a_number_field` in `crates/vibe-editor/tests/inspector_components.rs` |
| 7 | `req_rnd_039_a_perspective_camera_has_no_aspect_ratio` in `crates/vibe-renderer/src/camera.rs` |

## Notes

**Why a fallback for a height that cannot be used.** A game can set the height while it runs, for example to zoom, so the height is checked when the frame is drawn and not only when a scene is read. Without a check, zero gives a matrix with infinite numbers and an empty picture, and a negative height turns the picture upside down. A view of a fixed height shows that the camera is there, and the log says what is wrong.

**The values `near` and `far`** are checked as with a perspective camera (REQ-RND-001, criterion 5).

**No aspect ratio.** `Projection::Perspective` had an `aspect` that nothing read: the renderer always took the shape of the picture. It was removed (issue #801), from the scene files of the repository too. A scene file that still has it is read without it.

**The scene format keeps version 2.** The maintainer decided on 2026-12-13 that old files are not brought up to date (issue #373). A new version would change nothing for a reader: files of version 2 would still be read, and the warning of criterion 5 says more than a number. This is the exception that the Notes of [REQ-SCENE-016](../scene/REQ-SCENE-016.md) leave room for.

**Built scenes.** The stamp of a pack has the names of the fields of `Camera`, which did not change, so it does not see this change (a limit that [REQ-SCENE-029](../scene/REQ-SCENE-029.md) names). The bytes of an old orthographic camera are longer than those of a new one, and a component with bytes left over is refused and left out. They are not read as wrong values.
