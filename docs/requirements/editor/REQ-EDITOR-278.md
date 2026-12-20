# REQ-EDITOR-278: The Play input indicator leaves the game picture clear

| Field | Value |
|---|---|
| ID | REQ-EDITOR-278 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #1096, editor trial #1091 |
| Crates | `vibe-editor` |

## Requirement

While a game plays in the Viewport, the editor SHALL show who has input and how to switch it in a strip above the game picture, without covering the picture or resizing it when input changes hands.

## Rationale

In `crates/vibe-editor/src/shell/viewport/game_view.rs`, the pill used to be drawn over the game. Its position accounted for the editor’s tools, but the game can put text anywhere. In #1096 the pill covered instructions and part of the loss message. Moving the text in the scene also moves it when the game runs on its own.

A strip costs picture height. The tab row already carries the play state and has little room at narrow widths. An icon alone or a hint that disappears leaves users guessing how to release the pointer.

## Acceptance criteria

1. Centre the pill on `bg.panel` below the tabs, inside the play frame and above the picture and tools. Keep the icons, wording, key cap and hover treatment of [REQ-EDITOR-253](REQ-EDITOR-253.md) criteria 1–2 except where space requires criterion 2. Use the same strip height for both owners, sized for the larger layout. Keep the whole button target (at least 24 × 24 points) inside the strip. Draw the two-point `accent` focus ring inside the target. In every state text including the hint meets 4.5:1 contrast, meaningful icons and the ring 3:1 ([REQ-EDITOR-090](REQ-EDITOR-090.md)).
2. Measure strip width between the two-point sides of the frame. Use one theme row (`ROW_HEIGHT`, 24 points) if both states fit. Otherwise move the hint to row two, then give the key cap its own row between owner and hint if needed. At 360 points of usable width with three rows available, show all parts for Shift+F1 and Ctrl+Alt+G. If space runs out, omit the hint, shorten the owner to “Game” or “Editor”, then keep just the owner icon and cap. If these cannot fit side by side or stacked, keep the icon and replace the cap with an ellipsis. At widths from 24 points up to the space needed for icon and ellipsis, show only the icon. Never split the shortcut. Provide the full text on hover and through assistive tools in every compact state.
3. Below the frame’s two-point top edge reserve at least 24 points of picture height before allocating up to three whole rows (72 points) to the strip. If short of rows, apply criterion 2’s reductions in order. With less than 24 points of usable width or less than 50 points of pane height below the tabs, hide the strip and its hit area and use the whole pane for the picture. Release keys still work. If either picture dimension rounds to zero pixels, draw no picture and keep the last valid game size without sending a zero size. Restore the layout when space returns.
4. Embedded Play starts with game input and a status label. With editor input the pill is a Tab-reachable button with a visible focus ring. Its accessible name starts with its visible words in order and includes “Give the input to the game”. Assistive tools read the full owner, shortcut and hint in order for either owner. Releasing input with the shortcut leaves focus in the Viewport, without focusing the button. A click elsewhere or loss of window focus leaves focus with its destination. Regaining window focus keeps input with the editor. A primary click on the button, a fresh Space or Enter press while it has focus, or a fresh release shortcut gives input to the game and clears button focus. Ignore repeats and releases of keys held through handoff until a new press. If Stop or resizing removes a focused button, return focus to the Viewport.
5. Pressing any mouse button in the strip with game input returns input to the editor for the entire gesture, even if released over the new button or picture. With editor input only a primary click started and completed on the button transfers input. Middle and secondary clicks, drags starting in the strip, wheel and pinch gestures there never activate the button, pick, move a gizmo or send pointer actions to the game. Scrolling and pinching preserve ownership. Hovering the strip does not enable Q, W, E or R tool shortcuts. Handoff keys reach neither the game nor other editor commands.
6. Send the positive picture size in pixels (each extent times pixels per point, rounded to nearest, halves up) and scale to the game. Statistics show that size, game and editor frame rates and GPU. Until the resized frame is shown, stretch the last displayed frame over the current picture rectangle. Once resized, show the full frame at its rendered aspect ratio. For each axis subtract the picture origin and multiply by the displayed frame’s pixel extent divided by the current picture extent in points. Use this mapping for pointer coordinates and picking, and its inverse for outlines and gizmos with the displayed frame’s camera and entity positions. Entering the strip leaves the picture.

## Verification

The connected game tests under `crates/vibe-editor/tests/play_game/` use the 1280 × 720 harness default and the 1280 × 752 layout from #1096. Parameterise the harness by pane bounds and scale (1, 1.5 and 2 pixels per point).

- Criteria 1–3 and 6, `req_editor_278_layout_*` in `viewport/strip.rs` and `crates/vibe-editor/src/shell/viewport/input_strip/tests.rs`. Set the pane to 364 points for 360 usable. Compare both owners’ bounds, target, focus ring, contrast and clipping. Test both sides of each width threshold, pane heights 49/50, 73/74 and 97/98 points, zero area and restoration. Record `ToGame::Size` including scale in the fixture. Compare messages, frames and statistics with picture bounds including half-pixel rounding. Switching owners alone sends no resize.
- Criteria 2–6, `req_editor_278_handoff_*` in `viewport/strip.rs`. Check AccessKit roles, names, order and focus from Play to Stop, Tab, Space, Enter, Shift+F1 and configured Ctrl+Alt+G. Hold Space across Shift+F1, Tab to the button, repeat and release Space. Require editor input until a fresh press. Repeat with Enter. Exercise full clicks across the boundary, wheel, pinch, drag and window focus loss and return. Release a game drag and a gizmo drag over the strip. Check one release, no stuck input and no button activation. Check focus when resizing or Stop removes the button. With game input, press Shift one frame before F1 and check one Shift release before focus loss. Check the game log for focus, pointer entry, movement and exit and absence of stray keys, buttons and wheel reports.
- Criteria 5–6, `req_editor_278_tools_*` in `game_tools.rs`. Delay the new frame across a shrink and an enlargement. At fractional scale check that drawing and hit testing share the same picture edges. Before the new frame arrives, while it waits and after it is shown, check coordinates, pick a known mesh and drag its handle. Check outline, handle and transform, then unchanged tool and selection after strip gestures and Q, W, E and R over the strip. Retain the REQ-EDITOR-250, 251, 252 and 273 controls.

The original offscreen Mac probe used an injected game texture and substitute loss text. It shows the overlap before the fix. The native check remains open. For criteria 1, 2 and 6 inspect native macOS captures at the issue layout and a narrower width. Record display scale and compare a direct run with embedded Play at matching game dimensions. Use Text On Screen at Top Left, Offset (0, 0), Size 20 with `SPARK JUMP   /   Reach green. Avoid red.` on the first line. Check both instructions and the loss on landing on red with game input and statistics off. With either owner the pill covers no game pixels. The editor’s tools can still cover the top left while editing.

## Notes

The [record of the maintainer’s decision](https://github.com/100vibez/vibe-game-engine/issues/1096#issuecomment-7880789625) confirms approval of the strip at Medium priority on 20 December 2026 at 0219bbbe (#1134). The strip sits inside the unchanged pane frame and below the tab of [REQ-EDITOR-102](REQ-EDITOR-102.md). [250](REQ-EDITOR-250.md) covers picture size, [251](REQ-EDITOR-251.md) pointer mapping, [252](REQ-EDITOR-252.md) input handoff, [253](REQ-EDITOR-253.md) the full labels and [273](REQ-EDITOR-273.md) the tools. See [ADR-0130](../../decisions/ADR-0130-the-editors-tools-over-the-game-in-the-viewport.md) for the displayed frame.

The [first project](../../getting-started/first-project.md) uses zero offset for its message. The play frame, optional statistics and editing overlays remain over the picture.
