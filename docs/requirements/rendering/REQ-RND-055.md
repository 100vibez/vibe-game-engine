# REQ-RND-055: Surfaces are seen through the air of the sky without a picture

| Field | Value |
|---|---|
| ID | REQ-RND-055 |
| Area | Rendering |
| Priority | Medium |
| Status | Verified |
| Source | Issue #756; REQ-RND-054; `docs/decisions/ADR-0072-aerial-perspective.md`; issue #791, `docs/decisions/ADR-0135-orthographic-cameras-see-along-their-view.md` |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

Under a `Skybox` without a picture and with a sun, the light of every lit surface SHALL reach the camera through the air of that sky: dimmed by the part of the light that the air between them lets through, and added to by the light that this air scatters towards the camera, from the same model as the sky.

## Rationale

The sky without a picture shows its ground through the air in front of it (REQ-RND-054): at 7 km from a viewer 10 m above it, half of the ground's light is replaced by haze. The surfaces of a scene kept their full colour and contrast at any distance, so a floor that reached the horizon met it in another way than the ground of the sky beside it, and a large level looked flat and small (issue #756).

The air of a clear day is nearly invisible at the scale of a building: over 30 m it lets through more than 99.7 % of the light. A courtyard must look as it did; only kilometres of air show.

## Acceptance criteria

1. With the sun at 45 degrees, 90 degrees from the view, and a camera 100 m above a matt floor, the floor 1, 2, 5, 10 and 20 km away is seen through the air that the model gives: the part of its light that passes is within 1 % of the model's in red, green and blue, and the light that the air adds is within 2 % of the model's in luminance and within 0.02 in its ratios of red to green and blue to green. The model is that of Hillaire (2020), the same as REQ-RND-054's, marched on the processor without tables.
2. From 1.7 m above the same floor, the floor 30 m away changes by less than 0.5 % of its luminance.
3. Under a sky with a picture, the picture of the floor is the same in every pixel with and without the air.
4. The air is a slot of the configuration, `aerial_perspective`, on by default, and a choice of the render settings of a project that can switch it off.
5. An orthographic camera sees each place through the air between the place and the plane of the camera, along its view (REQ-RND-058): from 1 km above the floor, looking 10 degrees down with a view 600 m high, the floor 4.6 to 7 km away along the view is seen through the air of the model from the point of the plane where its ray starts, 0.8 to 1.2 km high, within the limits of criterion 1 for the part that passes and the luminance that is added.

## Verification

Tests in `crates/vibe-engine/tests/render_features/aerial_perspective.rs`; the model is in `crates/vibe-engine/tests/render_features/air_model.rs`. Criterion 4 in `crates/vibe-renderer/src/render_choices/tests.rs`.

| Criterion | Test |
|---|---|
| 1 | `req_rnd_055_a_far_surface_is_seen_through_the_air_of_the_model` |
| 2 | `req_rnd_055_at_the_scale_of_a_courtyard_the_air_is_nearly_invisible` |
| 3 | `req_rnd_055_with_a_picture_of_the_sky_surfaces_are_seen_as_they_are` |
| 4 | `req_rnd_055_the_air_is_a_choice_that_is_on_by_default` |
| 5 | `req_rnd_055_an_orthographic_view_sees_the_air_from_its_plane` |

## Notes

Measured when the requirement was written: the transmittance within 0.2 % of the model from 1 to 21 km, the added light within 1 % in luminance and 0.01 in its ratios, and the floor 30 m away changed by 0.01 %.

The volume costs about 0.3 ms of a frame of 22 ms on an Apple M5 at 2560 × 1440 with Intel Sponza and every effect on (ADR-0072).

The air of the volume is not shadowed (ADR-0072): inside a building it is lit as if the sun reached it.

Criterion 5 came from issue #791. Before it, the columns of the volume fanned out from the camera's position to the middle of the depth of the view, and every column started at the camera's height. In the test of criterion 5 the rows of the floor 1.2 km and 0.8 km from the plane had a part that passes 5 % too low and 3.5 % too high, and added light 8 % too high and 9 % too low; with parallel columns from the plane of the camera, within 0.1 % and 0.7 %.
