# ADR-0029: Menus of a game are the engine's own, a component that the renderer draws over the picture

| Field | Value |
|---|---|
| Status | Proposed. Merging the pull request that adds this record is the maintainer's acceptance |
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

| | Unity | Godot 4 | Unreal 5 |
|---|---|---|---|
| What a menu is | uGUI: objects with a `RectTransform` under a `Canvas`. UI Toolkit: a tree of elements in UXML, styled with USS, laid out by Yoga, "a subset of Flexbox" | A tree of `Control` nodes in a scene: `Button`, `Label`, containers that lay out their children | UMG widgets in a widget blueprint, built on Slate |
| Look | Sprites and colour tints per state; USS | A `Theme` resource with colours, constants, fonts, font sizes, icons and `StyleBox`es, passed from parents to children; type variations | Styles per widget |
| Focus | One selected object (`EventSystem.currentSelectedGameObject`, `firstSelectedGameObject`). Navigation per `Selectable`: None, Horizontal, Vertical, Automatic, Explicit (`selectOnUp`, ...), `wrapAround`. UI Toolkit: `focusable`, `tabIndex`, `NavigationMoveEvent`, `NavigationSubmitEvent`, `NavigationCancelEvent` | `focus_mode`, `grab_focus()`; `focus_neighbor_*` and `focus_next`, or "the closest Control" in that direction. The actions `ui_up`, `ui_down`, `ui_accept` ("confirm a focused button"), `ui_cancel` | Navigation rules per direction: Escape, Explicit, Wrap, Stop, Custom. CommonUI: the activated widget names its `desired focus target`; a back action deactivates it |
| Input and the game | The game asks `EventSystem.IsPointerOverGameObject` before it acts on a click | `_input`, then `_gui_input` of the focused control, then `_shortcut_input`, `_unhandled_key_input`, `_unhandled_input`. `accept_event()` and `MOUSE_FILTER_STOP` keep an event from the game | Input modes Game, Game and UI, UI only. CommonUI sends input "to whichever root node is drawn on top" |
| Size on screens | Canvas Scaler: "Scale With Screen Size" from a reference resolution | Stretch mode `canvas_items` | A DPI curve over the shortest side of the viewport |
| Cost of a still interface | uGUI rebuilds a canvas when something in it changes | Retained nodes | Invalidation: an Invalidation Box keeps the geometry of its children; Global Invalidation does it for the whole interface |

Sources, read on 2026-12-13: Unity [Selectable navigation](https://docs.unity3d.com/Packages/com.unity.ugui@2.0/manual/script-SelectableNavigation.html), [Navigation](https://docs.unity3d.com/Packages/com.unity.ugui@2.0/api/UnityEngine.UI.Navigation.html), [EventSystem](https://docs.unity3d.com/Packages/com.unity.ugui@2.0/api/UnityEngine.EventSystems.EventSystem.html), [Canvas Scaler](https://docs.unity3d.com/Packages/com.unity.ugui@2.0/manual/script-CanvasScaler.html), [UI Toolkit](https://docs.unity.com/en-us/engine/current/manual/uitoolkits/uielements), [its layout engine](https://docs.unity.com/en-us/engine/current/manual/uitoolkits/uielements/uie-uss/properties/uie-layout-engine), [focus order](https://docs.unity.com/en-us/engine/current/manual/uitoolkits/uielements/uie-events/uie-focus-order), [navigation events](https://docs.unity.com/en-us/engine/current/manual/uitoolkits/uielements/uie-events/reference/uie-navigation-events); Godot [keyboard and controller navigation](https://docs.godotengine.org/en/stable/tutorials/ui/gui_navigation.html), [Control](https://docs.godotengine.org/en/stable/classes/class_control.html), [the input actions of the project](https://docs.godotengine.org/en/stable/classes/class_projectsettings.html), [the order of input](https://docs.godotengine.org/en/stable/tutorials/inputs/inputevent.html), [themes](https://docs.godotengine.org/en/stable/tutorials/ui/gui_skinning.html), [multiple resolutions](https://docs.godotengine.org/en/stable/tutorials/rendering/multiple_resolutions.html); Unreal [invalidation in Slate and UMG](https://dev.epicgames.com/documentation/en-us/unreal-engine/invalidation-in-slate-and-umg-for-unreal-engine), [navigation rules](https://dev.epicgames.com/documentation/en-us/unreal-engine/python-api/class/UINavigationRule), [DPI scaling](https://dev.epicgames.com/documentation/en-us/unreal-engine/dpi-scaling-in-unreal-engine), [CommonActivatableWidget](https://dev.epicgames.com/documentation/en-us/unreal-engine/python-api/class/CommonActivatableWidget), [CommonUI quick start](https://dev.epicgames.com/documentation/en-us/unreal-engine/common-ui-quickstart-guide-for-unreal-engine). The pages of the input modes of Unreal could not be read by a program; that line is from the engine as it is commonly used.

What all three share, and what this record takes from them:

1. **A menu is data that lasts between frames**: objects, nodes or widgets. Scenes save it and tools edit it. Work is done when it changes.
2. **One control has the focus.** Keys move it to the next one, and two actions press it and go back.
3. **The menu gets the input before the game**, and what it used does not reach the game. Only Unity leaves the check to the game.
4. **The menu on top takes the input** (CommonUI).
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
- **The interface of Bevy** belongs to Bevy's app, schedule and renderer, which ADR-0012 keeps out of the engine's public API.

## Decision

Option 2, in `vibe-engine` as the module `vibe_engine::ui`, with the boxes in `vibe-renderer`. No new dependency.

- **`Menu`** is a component: a column of items, each a button (`MenuItem::Button { name, label }`) or a label (`MenuItem::Label { text }`), with a look, a place on the screen, an order, `visible`, the button that Escape presses (`back`) and `modal`. A scene names it `Menu`. Its font is an asset, as that of a text is (ADR-0019).
- **Layout.** The items are in one column, each as wide as a button. A button is as high as the look says, a label as high as its lines. A panel is around them with a padding, at one of the nine places of `ScreenPlace` with an offset, as a text is. Lengths are in the units of the window size, multiplied by the scale of the display (`DisplayScale`), and every edge is on a whole pixel. This is Godot's `canvas_items` and Unreal's DPI scale, and the same rule as for texts.
- **Look.** `MenuLook` has the `TextLook` of the text (font, size, colour, outline, shadow), the size of labels, of buttons, the gap and the padding, and a `BoxLook` for the panel and for a button that is normal, has the focus or is held down: colour, border, round corners and the colour of the text on it. This is a small theme in Godot's sense.
- **Focus.** `MenuState`, a component that the engine adds, holds the button with the focus and the one that the mouse holds down. When a menu starts to take the input, its first button has the focus (Unity's first selected object, CommonUI's desired focus target), unless the game gave it to another (`MenuState::focus`). Arrow down and Tab go to the next button, arrow up and Shift+Tab to the one before, and past the end to the other end (Unity's `wrapAround`, Unreal's Wrap). Labels are left out.
- **Pressing.** Enter or Space presses the button with the focus (`ui_accept`, `NavigationSubmitEvent`). Escape presses the button that `back` names (`ui_cancel`, CommonUI's back). The mouse moving over a button gives it the focus, so one button is lit at a time. A click is a press and a release of the left button over the same button, as Godot's default. The game learns the button from the event **`MenuPressed { menu, button }`**, by its name and not its label, so that a translated label changes nothing.
- **Which menu.** Of the menus that are shown and have a button, the one with the highest order takes the input; the others do not react. A menu with labels only, such as a prompt, takes nothing.
- **Input that a menu takes.** A system of the phase `Input` runs after the systems that write the keyboard and the mouse, in the group `MenuInput`. `Keyboard::take` and `Mouse::take` keep a key or a button from every system after it until the frame ends; `take_all` keeps all of them, and the motion and the wheel. A modal menu, the default, takes everything, as Unreal's input mode UI only does. A menu that is not modal takes only its keys, and the left button while the cursor is over its panel. Actions (`InputActions`) read the same state, so they follow.
- **Where the cursor is** is found against the layout at the size of the last picture (`ScreenSize`, which the engine writes after it draws). So a click lands on what the player saw.
- **The cursor.** The resource `MenuWantsCursor` is true while a menu takes the input. While it is, the engine suspends the held cursor (`CursorGrab`, REQ-INPUT-011), so it is shown and free, and keeps what the game asked for: when the menu is gone, the cursor is held again, unless the game, the focus or the release key gave it back meanwhile (issue #615). A system of the group `MenuInput` does it after the menu in front is found, so the systems of `Update` and the window see the same in that frame.
- **Drawing.** In the render pass of the texts on the screen, over the finished picture: first the `TextOnScreen` texts, then for each menu from the back its boxes and its texts. Menus are in front of every `TextOnScreen`, and the debug overlay in front of all. A box (`ScreenBoxes`, `BoxDraw`) is one quad with a colour, round corners and a border, smoothed over one pixel. Its object is made with the first menu, so a game without menus makes nothing new.
- **Cost.** A menu that does not change is not copied from the world again, not laid out and not sent to the GPU, as for texts. When the focus moves, no text is laid out and no glyph is drawn into the atlas; the boxes (56 bytes each) and the quads of the glyphs are sent again, as for a text that changes (ADR-0019). The input system computes the rectangles of the menu in front in each frame: a few additions for each item. The counters of `ScreenBoxes` and of the layouts show it in the tests of REQ-UI-005 and REQ-UI-007.
- **HUD and prompt.** A HUD is a `TextOnScreen`. A prompt is a `TextOnScreen`, or a `Menu` with a label when it needs a panel behind it. A game writes them in every frame; the same text costs nothing.
- **Requirements** are in a new area, `UI`.

The public names are for the maintainer to choose: `Menu`, `MenuItem`, `MenuLook`, `BoxLook`, `MenuState`, `MenuPressed`, `MenuWantsCursor`, `MenuInput`, `UiPlugin`, `MenuLayout`, `Rect`, `ScreenArea` and `MenuAssets` in `vibe-engine`, with `ScreenSize` next to `DisplayScale`; `ScreenBoxes`, `BoxDraw`, `BoxBorder` and `BoxCounters` in `vibe-renderer`; `take`, `take_all` and `is_taken` of `Keyboard` and `Mouse`; `set_suspended` and `is_suspended` of `CursorGrab`. None of them has a type of `bevy_ecs` in its signature.

## Consequences

- Games get menus, not a toolkit: buttons and labels in a column. An inventory in a grid, a settings page with sliders and toggles, a list that scrolls and a text field each need a widget, a requirement and code here. A layout beyond a column can use taffy under `MenuLayout`.
- The focus moves up and down only. A grid needs neighbours found by place, as Unity's Automatic and Godot's closest control do.
- The look changes at once when the focus moves. A transition, as Unity's fade of a colour tint, would be a field of the look.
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
