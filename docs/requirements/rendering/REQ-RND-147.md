# REQ-RND-147: A look gives shadows a colour

| Field | Value |
|---|---|
| ID | REQ-RND-147 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1606 |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

A look SHALL be able to colour the side of a surface turned away from the sun (`shade`) and the part that only a cast shadow keeps from the sun (`cast`). The colour SHALL multiply the bounced and ambient light that is there, and SHALL add no light.

## Rationale

A drawn shadow is blue or violet, not a darker version of the lit colour. A colour that is added lights a closed room; a colour that multiplies the light that arrives cannot.

## Acceptance criteria

Pictures of 1920 × 1080, values before the tone curve.

1. Sunlit ground under a white sky, `cast` (0.6, 0.7, 1.2): inside the shadow each channel is the value without the colour × the colour, within 2 %; outside it nothing changes by more than 1 of 255.
2. `shade` on the side of a ball turned away: the same. Where the side turned away also lies in a cast shadow, `shade` holds.
3. A scene without sun and without ambient light: with any colours the mean brightness is at most the mean without × the largest channel of the colours, and a scene whose lamp gives no light is black.
4. The colour ends where the shadow ends: every pixel that changes is darker than the ground in the sun, and every pixel in full shadow changes.
5. A thing with no look beside a banded one with colours: its light with the looks on and off differs by less than 2 %.
6. Lowest level, ambient colour only: the shadow is the base colour × the ambient colour × the colour, within 2 %.

## Verification

Run the `req_rnd_147` cases in the engine's `render_features` tests. Criterion 5 is shown by `req_rnd_144_a_thing_without_a_look_is_lit_as_before`, to the last bit. [ADR-0218](../../decisions/ADR-0218-looks-of-surfaces.md) gives the rule.
