# REQ-TEXT-005: A game can show text on the screen

| Field | Value |
|---|---|
| ID | REQ-TEXT-005 |
| Area | Text |
| Priority | High |
| Status | Verified |
| Source | `devlog/research/text-rendering-2026-12-03.md` |
| Crates | `vibe-engine`, `vibe-renderer`, `vibe-scene` |

## Requirement

A game SHALL be able to show text at a position on the screen by adding a component to an entity, in code and in a scene file.

## Rationale

The engine has no text for games. The only text is the debug overlay, which has one place, one size and one colour.

## Acceptance criteria

1. The component has the text, the font, the size, the colour, the alignment and an optional width for line breaks.
2. The position is relative to a corner, an edge or the centre of the screen, and stays there when the window changes its size.
3. Size and position follow the scale of the display, as in REQ-TEXT-002.
4. Outline and shadow can be switched on, each with a colour and a width.
5. Text is drawn after tone mapping, at the resolution of the display. Its colour on the screen is the one that was asked for.
6. Text can be changed, hidden and removed while the game runs.
7. The order of texts that overlap can be set.
8. A scene file with the component can be loaded and saved without loss.

## Verification

Tests named `req_text_005_<criterion>_*`. Those of criteria 1 to 7 draw a scene without a window, with and without the text, and compare the pictures.

| Criterion | Tests |
|---|---|
| 1 | `crates/vibe-engine/tests/render_features/text_on_screen.rs`, three tests: text, size and colour; line breaks and alignment; the font, a font that is missing and a file that is no font |
| 2 | The same file: each of the nine places with and without an offset, in pictures of three sizes |
| 3 | The same file: every edge of a text with an outline and a shadow is twice as far from its place at a scale of 2. `crates/vibe-engine/src/render/text/tests.rs`: the scale that a world without one has |
| 4 | The same file, one test for the outline and one for the shadow: colour, width, and that the glyphs stay in front |
| 5 | The same file: the value of the colour on the screen with exposure and ACES tone mapping, and the same solid pixels when the scene is drawn at half the size. `crates/vibe-engine/src/render/text/tests.rs`: the same colour on a target that does not encode it |
| 6 | The same file: changed, hidden, shown again and removed between frames |
| 7 | The same file: the order decides, and a changed order is seen |
| 8 | `crates/vibe-engine/tests/screen_text_scene.rs`: the text form, the fields that are left out, and the bytes of a runtime scene |

The scale that the engine reads from a window in a running game is not tested, as for the debug overlay.

## Notes

Depends on REQ-TEXT-001, REQ-TEXT-003 and REQ-TEXT-004.

**As built (issue #484).** The component is `TextOnScreen` in `crates/vibe-renderer/src/text/component.rs`, and `crates/vibe-engine/src/render/text.rs` draws it. `docs/decisions/ADR-0019-screen-text.md` has the choices. Beyond the criteria: a font is an asset and is loaded, waited for and removed like one, and a text that does not change makes no new GPU object and sends nothing (`req_text_005_text_that_does_not_change_makes_nothing_new`).

Not covered: buttons, menus and everything else that reacts to input. Interfaces inside games need their own decision. The editor support belongs to the issues of the editor.
