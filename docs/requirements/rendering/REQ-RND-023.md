# REQ-RND-023: The exposure adapts to the brightness of the picture

| Field | Value |
|---|---|
| ID | REQ-RND-023 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Step 7 of the Renderer Design, `docs/rendering/design.md` |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

With `exposure` set to `Exposure::Adapting`, the renderer SHALL choose the exposure so that dark and bright scenes are both shown in a middle brightness, and SHALL reach it gradually when the brightness changes.

## Rationale

With right light, the inside of a building is a hundred times darker than the place outside. One fixed exposure shows either the one or the other.

## Acceptance criteria

1. The same scene in a light that is 200 times stronger looks the same.
2. A small and very bright lamp does not change the rest of the picture.
3. After the light changes, the first frame is too bright or too dark. The rest of the difference shrinks by the same part in each second, and the speed can be set.
4. The exposure stays within limits that a game can set, so that night stays darker than day.
5. Bloom depends on what is bright in the picture, and not on fixed amounts of light.
6. The first frame has the right exposure.

## Verification

Picture tests are in `crates/vibe-engine/tests/render_features/exposure.rs`.

| Criterion | Test |
|---|---|
| 1, 6 | `dark_and_bright_scenes_look_alike_with_automatic_exposure` |
| 2 | `a_small_lamp_does_not_darken_the_picture` |
| 3, 4 | `exposure_follows_the_light_after_a_moment_and_keeps_its_limits` |
| 5 | `what_glows_depends_on_the_exposure` |

## Notes

A white wall and a black wall become the same grey, because the picture does not say which of the two it shows. `output.exposure` corrects that by hand.
