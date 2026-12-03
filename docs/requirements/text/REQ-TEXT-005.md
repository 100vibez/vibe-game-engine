# REQ-TEXT-005: A game can show text on the screen

| Field | Value |
|---|---|
| ID | REQ-TEXT-005 |
| Area | Text |
| Priority | High |
| Status | Proposed |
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

Rendering feature tests for criteria 1 to 7, and a round trip of a scene file for criterion 8.

## Notes

Depends on REQ-TEXT-001, REQ-TEXT-003 and REQ-TEXT-004.

Not covered: buttons, menus and everything else that reacts to input. Interfaces inside games need their own decision. The editor support belongs to the issues of the editor.
