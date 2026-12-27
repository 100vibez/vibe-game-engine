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

## Amendment of 2026-12-26 (issue #1300): the rows of a menu follow its texts

**What was wrong.** The layout of the decision gives every item the width of a button of the look and measures no text. A label or a text of a button that was wider ran out of the panel. The demo showed it three times: the line that says how to pause, about 770 pixels of text on a panel of 328, and the two messages that name a level, "Loading" and "Cannot load", whose length the game does not know when it is written.

**Decision.** The Layout rule becomes (REQ-UI-002, criteria 1, 4, 6 and 7):

- Every row of a menu is as wide as a button of the look, or as the widest text of the menu, whichever is more. The panel is around that. A menu whose texts fit is laid out exactly as before.
- **The upper end.** A row is at most a share of the width of the screen, `MenuLook::widest_row`, 0.8 unless a look sets it. For a menu in the pixels of a fixed view (ADR-0131) the screen is that view: the share is of the width of the view, which is the same part of its picture in a window of any size. A text that is wider is broken into lines of that width by the text layout (`vibe-text` breaks between words, and inside a word that is itself wider). A label is as high as its lines, as it already was for a text with line breaks of its own; a button with a broken text is as high as the look says or as its lines, whichever is more. A button of the look that is wider than the share keeps its width, because the width of a button is the game's choice. So a message of any length stays on the screen as long as its lines fit in the height.
- **Where the widths come from.** The texts are measured on the CPU: `vibe-text` lays a text out without a GPU, and the fonts are assets in the world. One function, `measured` in `crates/vibe-engine/src/ui/measure.rs`, lays a menu out from its texts, and both sides call it: the system that finds the cursor with the fonts of the resource `MenuTexts`, which `UiPlugin` adds, and the renderer with the fonts that it draws with. Both sets of fonts are made from the font files of the same store, so both get the same layout from the same menu, in the same frame, as long as every character of the menu's texts is in the font of the menu or in the built-in font (see Limits). The renderer is no source of the layout: a game without a window has the layout that the picture would have, and the first frame that of every later one.
- **New in the public interface:** `MenuTexts`, `MenuLook::widest_row`, and `MenuLayout::of` takes `&mut MenuTexts` as its third argument.

**Why two sets of fonts and not one.** The renderer draws with a shared borrow of the world (the stores of assets), and it alone knows the size of its target and the fixed view of the game; the world of a renderer that stands alone has neither a render configuration nor the resource of the menus' fonts. One set would mean that the renderer changes a resource of the world while it draws, or that the layout is made when the world is read, with a size that is only known for certain when the target is. The font files are shared between the two sets, not copied; each set has its own tables of the faces and its own kept layouts.

**Cost.** The system that finds the cursor asks for the kept layout of each text of the menu in front in each frame, which is a lookup in a table; a text is laid out again only when it, its look, the scale or the width of its row changes. A world with menus has one more set of fonts, with the built-in font and the fonts that its menus name. Not measured.

**Limits.**

- **The two sets of fonts are not the same set.** `MenuTexts` has the fonts that menus name; the renderer's set has every font of every text that it drew, in the order of the first drawing. A character that the font of a menu does not have is taken from the built-in font, and after that from the other loaded fonts in the order in which they were loaded. So a menu with a character that neither its own font nor the built-in font has can be measured with another glyph than it is drawn with: the drawn rows and the rows that react to the mouse then differ. No game of the repository has such a menu. Repaired by the further amendment below (issue #1440).
- A font that a game replaces under its handle, or takes out of its store, is followed by both sets in the next frame: each asks the store whether the data of its fonts is out of date (REQ-ASSET-030) and starts again from the store when it is.
- A `MenuTexts` that a program makes itself has the built-in font only, and keeps every layout that it made. A program that needs the rows of a menu of the game uses the one of the world.
- The block of a text is centred in its row. The lines of a text of several lines, also of one that the engine broke, are placed inside the block as the alignment of the look says, which is to the left unless the look sets it.
- No space is added around a text: a button whose text is the widest of the menu has it from edge to edge. A look gives its buttons the width that suits their texts.
- While the font of a menu is loading, the renderer does not draw the menu, and the cursor is found against the layout in the built-in font.
- A text with so many lines that the panel is higher than the screen is not cut. No menu of the engine scrolls.

**Options that were not taken.**

- *The renderer measures, and leaves the layout that it drew in the world for the input of the next frame.* The renderer would become a source of the state of the game: a game without a renderer would have other places for its buttons than one with, and the first frame other places than the second.
- *The game gives each menu a width that fits.* It is what a look could always do, and it would have repaired the hint. The two messages with a name in them would have stayed, and every game would meet the fault again.
- *A text that does not fit is cut, with three dots.* The message of a level that could not be loaded would lose its reason, which is the part a player needs.

## Further amendment of 2026-12-26 (issue #1440): one set of fonts for a world, in the order of the paths

**What was wrong.** The first limit of the amendment above: the menus were measured with one set of fonts and drawn with another. The two did not hold the same fonts, and not in the same order, so a character that the font of a menu lacks could be measured in one font and drawn in another. The rows on the screen were then not the rows that react to the mouse.

**Decision** (REQ-UI-002, criterion 8).

- **One set.** A world has one set of parsed fonts. `MenuTexts` holds it, and the renderer of that world takes it from there; both lay out with it. A world without menus, such as a view of the editor, has the set of its renderer alone. The reason against one set in the amendment above was that the renderer has only a shared borrow of the world while it draws: the set is therefore behind a lock, which each use takes for one statement. Systems and the drawing run one after the other, so nothing ever waits for it.
- **Every loaded font.** The set has the built-in font and every loaded font of the store, whether a text names it or not. A character that the font of a text lacks comes from the built-in font and then from the first font of the game that has it.
- **The order** is by the path of each font's file, as the table of names holds it, whether the font was named by that path or by its identity, and then by the handle; a font without a name comes after those with one. Naming a font by its identity therefore does not change the order; moving or renaming the font file can. The order of loading was not taken: files are read on threads, so it differs from run to run, and the store does not record it.
- **When the set follows the store.** After the assets of a frame are loaded and removed, and again where the renderer begins the texts of a frame, which serves a world without that system. A font whose place is after those of the set is added. Any other change makes the set again from the built-in font: a font that left its store or has other data there (REQ-ASSET-030), and a font whose place is before another. Both sides then drop what they made from the old set, the layouts and the glyphs. The menus that react to the input of a frame are measured with the fonts that the frame before was drawn with.
- **`vibe-text` is told the order.** Its rule was the order of adding, and it left that order to the shaping library, which takes the faces in the order of their places in its database: a font with "Emoji" in its name came first, and a font added after a file with several faces came before that file. `Fonts` now gives the library the families in the order of adding, as its list of common replacements, and makes the library's font system again around the same faces when a font is added. No change of its public interface.

**What it means for a game maker.** A character that the font of a text or of a menu lacks comes from the built-in font if that has it, and then from the first font of the game that has it, by the paths of the font files: of `fonts/a.ttf` and `fonts/b.ttf` the first gives it, whichever was loaded or named first, on every run and on every machine. A font counts from the moment it is loaded, also when no text names it. To choose which font gives such characters, give its file the path that comes first; moving or renaming a font file can change which font gives them. The project cannot give another order: that is not built.

**Cost.** Measured without a GPU on an Intel Core i7-9700K, in a release build, with a full font of Chinese, Japanese and Korean of 19.5 MB as the font of the game (three runs):

| What | Time | Memory that stays |
|---|---|---|
| A new set with the built-in font | 2 to 10 µs | 1 KB |
| Adding the font | 13 to 19 µs | 2 KB |
| The first text in it, which reads the tables of the font | 0.09 to 0.22 ms | 121 KB |
| The same text again, not kept | 0.05 to 0.09 ms | none |
| Ten more fonts, each making the order again | 0.03 to 0.04 ms for all ten | |
| The first text after the order was made again | 0.10 to 0.12 ms | |

So the second set, which a world with menus no longer has, cost about 0.12 MB and up to a fifth of a millisecond once for the texts in such a font; the bytes of the font files were shared before as they are now. A game with many fonts and no menu has one set, as before. Making the order again takes about 3 µs for a font, and the next text reads the tables of its fonts again, about 0.05 ms once. Not measured: the time of a frame in a game.

On an Apple M5, in a release build, with another font of these languages (23 MB) and a text of four characters, in five runs of one program: a new set 1 to 3 µs, adding the font 1 to 2 µs, the first text in it 0.005 to 0.010 ms, the same text again 0.002 to 0.009 ms, ten more fonts 0.014 to 0.026 ms together, and the first text after that 0.005 to 0.011 ms. The first of the five runs, with nothing in memory, took 13 µs, 20 µs and 0.27 ms for the first three.

**Options that were not taken.**

- *Two sets made by the same function.* Equal rows too, with twice the tables, and two places that must follow the store at the same moment.
- *The order of loading.* See above.
- *An order that the project gives.* Nothing asks for it yet; the path of a file is a rule that a game maker can see and change.
- *Faces added in order to a new database each time.* The order would still rest on the places in the database of the shaping library, which is no promise of that library.

**Limits.**

- The list of replacements holds fonts in the weight of the text. A text in another weight, which the engine's texts do not have, takes the faces of other weights after the list in the order of the shaping library.
- The shaping library takes the names of its list for the life of the program, so each family name is kept once for that long: one short name for each font file that a program ever names.
- When a font arrives whose place is before another, every glyph of the texts is made again in that frame.
- Two worlds, such as a game and a renderer that stands alone with a copy of its menus, have a set each. They show the same rows when the same fonts are loaded in both.
- A `MenuTexts` that a program makes itself has the built-in font only, as before.
