# ADR-0029: Menus of a game are the engine's own, a component that the renderer draws over the picture

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-13: the pull request that added this record (#581) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-13 |
| Serves | [REQ-UI-001](../requirements/ui/REQ-UI-001.md) to [REQ-UI-007](../requirements/ui/REQ-UI-007.md). Issue #579, item G11 of `devlog/roadmap/demo-game.md` |

## Context

The demo game (#558) needs a main menu (Start, Quit), a pause menu over a level (Resume, Restart level, Main menu, Quit), a HUD and a prompt to use a thing ("E: pick up"). The player uses the mouse and the keyboard. Gamepads are not needed for the demo.

What the engine has on `develop` of 2026-12-13:

- **Text on the screen** ([ADR-0019](ADR-0019-screen-text.md)): `TextOnScreen`, drawn over the finished picture with the fonts and the glyph atlas of `vibe-text`. Nothing is drawn but glyphs, and nothing reacts to input.
- **egui in the editor only** ([ADR-0002](ADR-0002-editor-ui-toolkit.md)). It is a dependency of `crates/vibe-editor/Cargo.toml` (0.38), not of `[workspace.dependencies]`. The editor draws it with a painter of its own ([ADR-0015](ADR-0015-editor-egui-painter.md)). ADR-0002 left the interface of games open: "Games need a retained interface that artists can lay out and that is saved in scenes. egui is not that."
- **Input** as resources that systems of the phase `Input` write from what the window reported (`Keyboard`, `Mouse`, REQ-CORE-013). Nothing can keep a key from a system of the game.

Four things have to be chosen: which toolkit, how it draws through the renderer, how input and focus work, and what a game writes to make a menu.

## How shipped engines do it

Three shipped engines were looked at. One of them has two toolkits, and another has a plugin for menus over its toolkit.

| Question | What was found |
|---|---|
| What a menu is | In all three, a tree that lasts between frames: objects with a rectangle under a canvas in one, nodes of a scene with containers that lay out their children in another, widgets in an asset of the editor in the third. The second toolkit of the first is a tree of elements in a markup file, styled with style sheets and laid out by "a subset of Flexbox" |
| Look | One: pictures and colour tints for each state, or style sheets. One: a theme with colours, constants, fonts, font sizes, icons and boxes, passed from parents to children, with variations for a type. One: styles for each widget |
| Focus | In all three, one control has the focus, and each control has rules for where the focus goes in a direction. One has the choices none, horizontal, vertical, automatic and explicit (a neighbour named for each direction), and a switch to wrap around; an object can be named as the one that is selected first. Its second toolkit has a tab order and events for a move, a submit and a cancel. One has neighbours named for each direction and for next, or else takes the closest control in that direction; its actions are up, down, accept ("confirm a focused button") and cancel. One has the rules escape, explicit, wrap, stop and custom for each direction; in its plugin the widget that is activated names the control that gets the focus, and a back action deactivates it |
| Input and the game | One: the game asks whether the pointer is over the interface before it acts on a click. One: an event is offered in a fixed order, to every node, then to the focused control, then to the shortcuts, then to what handles the events that nothing used; a control can accept an event or stop the mouse, and the game does not get it. One: input modes for the game, for the game and the interface, and for the interface alone; its plugin sends input "to whichever root node is drawn on top" |
| Size on screens | One scales with the size of the screen from a reference resolution. One has a stretch mode that scales the items of the interface. One has a curve of scale over the shortest side of the viewport |
| Cost of a still interface | One rebuilds a canvas when something in it changes. One has retained nodes. One keeps the geometry of the children of a widget until they change, for a part of the interface or for all of it |

What each of them does, with the sources, is kept outside this repository. The pages of the input modes of one engine could not be read by a program; that line is from the engine as it is commonly used.

What all three share, and what this record takes from them:

1. **A menu is data that lasts between frames**: objects, nodes or widgets. Scenes save it and tools edit it. Work is done when it changes.
2. **One control has the focus.** Keys move it to the next one, and two actions press it and go back.
3. **The menu gets the input before the game**, and what it used does not reach the game. Only one of the three leaves the check to the game.
4. **The menu on top takes the input** (a plugin of one of the three).
5. **Sizes follow the screen**, by a scale of the display or of a reference resolution.

## Options considered

### 1. egui inside the game

egui would move to `[workspace.dependencies]` and become a dependency of `vibe-engine`, and so of every game. Its triangles would be drawn by the editor's painter, moved into the engine as a feature after tone mapping.

- Focus with the arrows and Tab exists (`egui::FocusDirection`), and so do text fields, scrolling, sliders and an AccessKit tree.
- It is immediate mode: "an immediate mode GUI does a full layout each frame" (egui README). A menu is code in a system that runs in every frame, not data. A scene cannot hold it, the editor cannot show it as a component, and a menu that does not change costs a layout and new triangles in every frame, against rule 5 of [ADR-0012](ADR-0012-ecs-border.md).
- The look can be themed, not redesigned (ADR-0002). The README says that its styling is "not yet as powerful as say CSS".
- It has its own fonts, text layout and atlas. A game would have two of each, and text in a menu would not look like a `TextOnScreen` in the same font. Its bundled fonts need the licence exception that ADR-0002 made for the editor.
- Its input comes from `egui-winit` or by hand. The engine's input goes through `WindowReport` and the input resources, so a bridge has to be written either way.

### 2. The engine's own menus, on `vibe-text` and the renderer

A component that a game puts on an entity, as `TextOnScreen` is. Systems lay it out, move the focus and draw it.

- It is data in the world: scenes save it, the editor's scene view draws it, and the copy for the renderer follows what changed, as for texts.
- It uses the fonts, the atlas and the render pass of `TextOnScreen`. The renderer needs one new pipeline, for boxes.
- Input stays in the engine's systems and resources, which can keep a key from the game.
- Everything has to be written here: layout, focus, widgets. ADR-0002 replaced a toolkit of the project's own (`vibe-ui`, 17,000 lines) because it was incomplete. The difference is the size of the job: an editor needs docking, text fields, scrolling, an accessibility tree and hundreds of panels; the menus of a game need a column of buttons and labels with a good look. Each widget beyond that comes with its own requirement.

### 3. Another crate

- **iced**: its last release, 0.14.0 of December 2025, is built on wgpu 27; the engine is on wgpu 31, and iced's master branch on 30. It cannot share the engine's device. It also brings its own application model.
- **taffy** (MIT): layout only, with CSS block, flexbox and grid. It draws nothing and has no input or focus. It can go under option 2 when menus need more than a column; a column does not need it.
- **The interface of the engine that the ECS library comes from** belongs to that engine's app, schedule and renderer, which ADR-0012 keeps out of the engine's public API.

## Decision

Option 2, in `vibe-engine` as the module `vibe_engine::ui`, with the boxes in `vibe-renderer`. No new dependency.

- **`Menu`** is a component: a column of items, each a button (`MenuItem::Button { name, label }`) or a label (`MenuItem::Label { text }`), with a look, a place on the screen, an order, `visible`, the button that Escape presses (`back`) and `modal`. A scene names it `Menu`. Its font is an asset, as that of a text is (ADR-0019).
- **Layout.** The items are in one column, each as wide as a button. A button is as high as the look says, a label as high as its lines. A panel is around them with a padding, at one of the nine places of `ScreenPlace` with an offset, as a text is. Lengths are in the units of the window size, multiplied by the scale of the display (`DisplayScale`), and every edge is on a whole pixel. Two of the three engines scale an interface in this way, and it is the same rule as for texts.
- **Look.** `MenuLook` has the `TextLook` of the text (font, size, colour, outline, shadow), the size of labels, of buttons, the gap and the padding, and a `BoxLook` for the panel and for a button that is normal, has the focus or is held down: colour, border, round corners and the colour of the text on it. This is a small theme, in the sense of one of the three engines.
- **Focus.** `MenuState`, a component that the engine adds, holds the button with the focus and the one that the mouse holds down. When a menu starts to take the input, its first button has the focus (two of the three engines have a control that is named to have it first), unless the game gave it to another (`MenuState::focus`). Arrow down and Tab go to the next button, arrow up and Shift+Tab to the one before, and past the end to the other end, which two of the three offer. Labels are left out.
- **Pressing.** Enter or Space presses the button with the focus, and Escape presses the button that `back` names: the two actions of the engines above, to press and to go back. The mouse moving over a button gives it the focus, so one button is lit at a time. A click is a press and a release of the left button over the same button, as is the default of one of the three. The game learns the button from the event **`MenuPressed { menu, button }`**, by its name and not its label, so that a translated label changes nothing.
- **Which menu.** Of the menus that are shown and have a button, the one with the highest order takes the input; the others do not react. A menu with labels only, such as a prompt, takes nothing.
- **Input that a menu takes.** A system of the phase `Input` runs after the systems that write the keyboard and the mouse, in the group `MenuInput`. `Keyboard::take` and `Mouse::take` keep a key or a button from every system after it until the frame ends; `take_all` keeps all of them, and the motion and the wheel. A modal menu, the default, takes everything, as the input mode for the interface alone of one of the three does. A menu that is not modal takes only its keys, and the left button while the cursor is over its panel. Actions (`InputActions`) read the same state, so they follow.
- **Where the cursor is** is found against the layout at the size of the last picture (`ScreenSize`, which the engine writes after it draws). So a click lands on what the player saw.
- **The cursor.** The resource `MenuWantsCursor` is true while a menu takes the input. While it is, the engine suspends the held cursor (`CursorGrab`, REQ-INPUT-011), so it is shown and free, and keeps what the game asked for: when the menu is gone, the cursor is held again, unless the game, the focus or the release key gave it back meanwhile (issue #615). A system of the group `MenuInput` does it after the menu in front is found, so the systems of `Update` and the window see the same in that frame.
- **Drawing.** In the render pass of the texts on the screen, over the finished picture: first the `TextOnScreen` texts, then for each menu from the back its boxes and its texts. Menus are in front of every `TextOnScreen`, and the debug overlay in front of all. A box (`ScreenBoxes`, `BoxDraw`) is one quad with a colour, round corners and a border, smoothed over one pixel. Its object is made with the first menu, so a game without menus makes nothing new.
- **Cost.** A menu that does not change is not copied from the world again, not laid out and not sent to the GPU, as for texts. When the focus moves, no text is laid out and no glyph is drawn into the atlas; the boxes (56 bytes each) and the quads of the glyphs are sent again, as for a text that changes (ADR-0019). The input system computes the rectangles of the menu in front in each frame: a few additions for each item. The counters of `ScreenBoxes` and of the layouts show it in the tests of REQ-UI-005 and REQ-UI-007.
- **HUD and prompt.** A HUD is a `TextOnScreen`. A prompt is a `TextOnScreen`, or a `Menu` with a label when it needs a panel behind it. A game writes them in every frame; the same text costs nothing.
- **Requirements** are in a new area, `UI`.

The public names are for the maintainer to choose: `Menu`, `MenuItem`, `MenuLook`, `BoxLook`, `MenuState`, `MenuPressed`, `MenuWantsCursor`, `MenuInput`, `UiPlugin`, `MenuLayout`, `Rect`, `ScreenArea` and `MenuAssets` in `vibe-engine`, with `ScreenSize` next to `DisplayScale`; `ScreenBoxes`, `BoxDraw`, `BoxBorder` and `BoxCounters` in `vibe-renderer`; `take`, `take_all` and `is_taken` of `Keyboard` and `Mouse`; `set_suspended` and `is_suspended` of `CursorGrab`. None of them has a type of the ECS library in its signature.

## Consequences

- Games get menus, not a toolkit: buttons and labels in a column. An inventory in a grid, a settings page with sliders and toggles, a list that scrolls and a text field each need a widget, a requirement and code here. A layout beyond a column can use taffy under `MenuLayout`.
- The focus moves up and down only. A grid needs neighbours found by place, which two of the three engines offer.
- The look changes at once when the focus moves. A transition, such as a fade of a colour, would be a field of the look.
- No gamepad: the engine has none. A gamepad gives the same four moves and two presses (`Keys` in `crates/vibe-engine/src/ui/react.rs`) when it comes.
- No accessibility tree, which egui would have had.
- A text cannot be in front of a menu. A game that needs that puts the text into the menu as a label.
- A modal menu takes all keys from the systems after `MenuInput`. A system of the phase `Input` that has to see the keys under a menu runs `.before(MenuInput)`.
- One frame after the window changes its size, a click is found against the layout of the picture before, which is the one that the player saw.
- `Keyboard` and `Mouse` have a set of taken keys or buttons that is emptied in each frame.
- The editor's scene view draws the menus of a scene, because `SceneRenderer` draws what is over the picture as a game does. Editing the items in the inspector waits for the editing of components (G7).

## Not decided here

- Menus that artists lay out in the editor, with anchors and rows.
- Gamepad navigation, touch, and text input with an input method.
- Images on buttons, sounds of the focus and of a press.
- Text in several languages: the label is a text, and a table of translations is a decision of its own.
