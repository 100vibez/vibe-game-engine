# REQ-EDITOR-283: A colour can be entered in hex, bytes or linear values

| Field | Value |
|---|---|
| ID | REQ-EDITOR-283 |
| Area | Editor |
| Priority | Medium |
| Status | Accepted |
| Source | Issue #1034, third editor review, `docs/editor/design.md` (Inspector), [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/1034#issuecomment-7897070424) |
| Crates | `vibe-editor` |

## Requirement

The colour picker on an Inspector or Environment swatch SHALL let the user read and edit the same colour as hexadecimal sRGB, decimal bytes or linear parts.

## Rationale

A colour copied from a design often comes as hex. The existing swatch in `crates/vibe-editor/src/shell/inspector/axes.rs` opens a picker. Its numeric controls already offer linear values and bytes. The design mentions hex, but REQ-EDITOR-074 and REQ-EDITOR-121 do not specify hex entry or how the formats agree.

## Acceptance criteria

1. Clicking a swatch opens a picker with labelled, editable hex, sRGB (0–255) and linear (0–1) values, available without closing it. Keep the visual picker and the single row with R, G, B and optional A fields. This covers fields described as three- or four-part colours, including game components. A plain vector named Color remains a vector.
2. Show uppercase `#RRGGBB` for RGB and `#RRGGBBAA` for RGBA. Accept either case with or without the leading `#`. Six digits leave any alpha unchanged. Eight digits set alpha and are invalid for RGB. Decimal bytes are integers from 0 to 255. In the picker reject incomplete or invalid submissions, including out-of-range and non-finite numbers, with a visible reason. Keep the last valid colour until corrected. Escape discards pending text.
3. RGB bytes use the standard sRGB transfer function on straight linear RGB. Alpha is straight linear opacity, even at zero. Encode by rounding to the nearest byte, half up. Decode RGB by the inverse transfer and alpha by division by 255. For example, `#80808080` gives RGB parts of 0.215861 and alpha 0.501961 within 0.000001. Linear 0.5 gives RGB byte 188 and alpha byte 128. Exposure and tone mapping do not change these numbers.
4. A valid edit updates all views of the colour. Opening the picker, switching formats, re-entering the unchanged displayed value or closing without editing never quantizes the stored colour or adds an undo step. Only parts explicitly edited change. A six-digit hex or visual RGB choice sets all three RGB parts. An alpha-only change keeps RGB, including hidden RGB at zero alpha.
5. For a stored RGB part outside 0–1, such as a bright sprite tint, show its actual linear value and mark the colour as outside the byte range. Do not present clipped hex or bytes as its value. Leave those representations unavailable until the colour is in range. Allow explicit replacement through the linear fields in 0–1. Every untouched channel must retain its exact stored value through edits, closing and reopening the picker, including values above one. Setting alpha to zero, reopening and setting only alpha to one must restore opaque red from transparent red, even after a scene save and reopen. No new range for HDR input is required.
6. For several selected entities retain mixed indicators (REQ-EDITOR-124). Show “—” for hex while any part differs, even after a six-digit edit leaves different alphas. A single-channel edit preserves every other part of each entity. All changes in one picker opening form one undo step across the selection. Undo restores the original values and redo restores the result. Environment edits reach Play as in REQ-EDITOR-270.

## Verification

Planned tests in `crates/vibe-editor` with the prefix `req_editor_283_`:

- Criteria 1–3. In `tests/game_components/kinds.rs` open the swatches of the test game's RGB and RGBA fields. Enter each format and check both stored and displayed values, invalid input and cancellation. In `src/shell/inspector/axes.rs` check black, white, both sides of the sRGB breakpoint, the examples above and all 256 byte round trips per channel.
- Criteria 4–6. In `tests/inspector/grid.rs`, `tests/inspector/several.rs` and `tests/environment/colour_picker.rs`, use a red tint at alpha 1 → 0 → 1 across save and reopen, a sprite with red above one, two different alphas and a sun. Compare untouched channels exactly after changing only green in byte mode and only alpha in linear mode. Check unchanged precision, mixed edits, repeated changes in one opening, undo depth, undo, redo, save and reopen, and unchanged values on invalid entry. In `tests/play_game/live_settings.rs` check a fog colour change in Play.

## Notes

The maintainer accepted the sRGB convention for game-defined colours and the out-of-range policy as written. Keep the RGB values when alpha is zero.

Keep REQ-EDITOR-074 criterion 3 and REQ-EDITOR-121 criterion 4. Before implementation, correct the picker inspection path in REQ-EDITOR-074 from `crates/vibe-editor/src/shell/inspector/kinds.rs` to `crates/vibe-editor/src/shell/inspector/axes.rs`. Its test path `crates/vibe-editor/tests/game_components/kinds.rs` remains valid. Existing inline channel fields still clamp input as tested by `req_editor_074_a_colour_has_a_picker_and_parts_from_0_to_1`. No scene format or renderer change is proposed.

The current swatch converts to premultiplied RGBA and back in `axes.rs` (lines 221 and 251 at `7e714a48`). At zero alpha the product alone cannot recover the original RGB. The design stage must address this risk and avoid rounding untouched channels.
