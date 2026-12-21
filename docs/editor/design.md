# Editor Interface Design

> **Status: proposed** on 2026-12-14 (tracker issue #661, step 1). This page describes the interface the editor should grow into. It is not what the editor shows today: for that, see [User Interface](user-interface.md). Each step of the work is an issue that names a section of this page; a step that does not fit this page changes either itself or the page.

## Goal

An editor whose interface stands next to the editors of shipped engines and the best creative tools, judged by eye on screenshots of the real editor. A first look should say that this is a professional tool: quiet chrome, the scene in the centre, icons that say what each thing is, every state visible, nothing that looks like a default.

What the leading editors share was studied pane by pane in a comparison kept outside this repository (this repository names no other engine). Its findings are the source of the choices below; where they differ, this page says which way the editor goes and why.

## Principles

1. **The scene first.** The viewport is the largest pane and the chrome around it is darker and quieter than any content. Nothing in the chrome uses a saturated colour except the accent and the axis colours.
2. **One accent.** One blue marks selection, focus and the primary action. A second colour is used only for state: play mode, success, warning, error.
3. **An icon and a word.** A toolbar button may be an icon alone when it has a tooltip with its name and shortcut. Rows and tiles show an icon of their kind beside their name; a kind is never told by colour alone.
4. **Dense, not cramped.** Rows and fields are 24 points high, on a spacing scale of 4. Labels line up in a column.
5. **Every state is visible.** Hover, pressed, focused, selected, selected in a pane without focus, disabled, changed from the default, playing.
6. **An empty pane teaches.** It says what it is for and what to do next.
7. **The keyboard reaches everything.** Every command has a menu item; frequent ones have a shortcut shown in the menu and the tooltip.

## Design language

The values below are the tokens of the editor's theme. Code names a token, never a raw colour, so a later light theme or a theme of higher contrast is a second table.

### Colour

Contrast is the WCAG 2.2 ratio against the surface named. Targets: 4.5:1 for text (WCAG 1.4.3), 3:1 for icons that carry meaning and the borders of fields and buttons (WCAG 1.4.11), on every surface they appear on. Disabled text is exempt and is kept near 3.5:1 so that it can still be read. The test `crates/vibe-editor/tests/theme.rs` computes every ratio of this table from the tokens and checks it against the targets.

| Token | Value | Use | Contrast |
|---|---|---|---|
| `bg.base` | `#111214` | The window behind the panes, the gaps between them, tab strips, the top and status bars | |
| `bg.panel` | `#1A1B1E` | The body of a pane | 1.09:1 on `bg.base` |
| `bg.stripe` | `#1D1E22` | Every second row of a list, a faint stripe on `bg.panel` | text 13.5:1, `text.secondary` 7.6:1 on it |
| `bg.raised` | `#232428` | Section headers, buttons, overlays on the viewport, menus | |
| `bg.hover` | `#2C2E33` | A row or button under the pointer | |
| `bg.active` | `#36383E` | A button being pressed | |
| `bg.input` | `#131417` | Text and number fields: inset, darker than the pane | |
| `scrim` | black at 55% | Behind text and marks drawn over the picture of the viewport | |
| `line.subtle` | `#2A2B30` | Lines between sections | |
| `line.strong` | `#6B6E76` | The outline of fields and buttons, of a menu and of a toast; the box of a check box is `text.disabled` | 3.4:1 on `bg.panel`, 3.0:1 on `bg.raised` |
| `text.primary` | `#E6E7EA` | Text | 13.9:1 on `bg.panel`, 14.9:1 on `bg.input` |
| `text.secondary` | `#ACAFB6` | Labels of properties, inactive tabs, hints | 7.8:1 on `bg.panel`, 4.5:1 on `selection` |
| `text.disabled` | `#6E717A` | Disabled items, placeholders | 3.5:1 on `bg.panel` |
| `accent` | `#4C8DFF` | Focus ring, selected tool icon, progress, links | 5.4:1 on `bg.panel` |
| `accent.fill` | `#2961C6` | The background of a selected toggle or a primary button, with `text.primary` | text 4.7:1 on it |
| `selection` | `#204276` | The background of selected rows and tiles | text 8.1:1, `text.secondary` 4.5:1 on it |
| `selection.inactive` | `#2F3238` | Selection in a pane without focus | text 10.4:1, `text.secondary` 5.9:1 on it |
| `axis.x` | `#F0565C` | X in fields and gizmos | 5.1:1 on `bg.panel` |
| `axis.y` | `#7DC24B` | Y | 8.0:1 |
| `axis.z` | `#4F8EF7` | Z | 5.4:1 |
| `state.success` | `#4CC38A` | Done, built, saved | 7.8:1 |
| `state.warning` | `#F0B43C` | Warnings | 9.3:1 |
| `state.error` | `#F2555A` | Errors | 5.1:1 |
| `state.play` | `#F08C2E` | Play mode: the Play button while a game runs, the frame of the viewport | 7.0:1 |
| `kind.folder` | `#D9A54A` | Folder icons | 7.7:1 |
| `text.on-kind` | `#111214` (`bg.base`) | Text on a colour of a kind | 7.1:1 or more on each colour of a kind |

Icons of a kind take a colour of their kind, each at least 3:1 on `bg.panel` (`kind.mesh` blue `#7FB0FF`, `kind.light` `state.warning`, `kind.camera` violet `#B48CF0`, `kind.sky` cyan `#6CC4E8`, `kind.character` `state.success`, `kind.material` pink `#E88BC4`, `kind.sound` `state.play`, `kind.texture` `state.success`, `kind.scene` the violet of cameras, `kind.gameplay` lime `#B5D55B` for triggers and the components of a game, `kind.physics` teal `#4CCFBF` for colliders, `kind.other` `text.disabled`). The colour helps a glance; the icon's shape carries the meaning. A game names the icon and the colour of the kind of its own components, from the icons of the editor and these colours ([ADR-0094](../decisions/ADR-0094-the-kind-of-a-component-of-a-game.md)).

The selection outline in the viewport stays orange (`#FFA028`), which reads on both sky and ground; the gizmo keeps the axis colours.

### Spacing and shape

| Token | Value |
|---|---|
| Spacing scale | 2, 4, 6, 8, 12, 16, 24 points |
| Row and field height | 24 (fields 22 inside a 24 row) |
| Tab strip of a pane | 30 |
| Top bar | 36 |
| Status bar | 26 |
| Gap between panes | 4, in `bg.base` |
| Inner margin of a pane | 8 horizontal, 6 vertical |
| Indent of a tree level | 14 |
| Corner radius | 4 for fields and buttons, 6 for overlays, menus and tabs, 8 for windows and toasts |
| Shadow | menus, dialogs and toasts only: offset 6, blur 20, black at 43% |

### Type

Inter 4.1 (SIL Open Font License 1.1), bundled. Regular, Medium and SemiBold are each a font family of their own, as egui chooses no weight by itself ([ADR-0037](../decisions/ADR-0037-editor-icons-and-type.md)). JetBrains Mono NL, which comes with the engine, is the monospace font.

| Style | Font | Size (points) | Use |
|---|---|---|---|
| Body | Inter Regular | 12.5 | Rows, fields, menus, buttons |
| Label | Inter Regular, `text.secondary` | 12.5 | Names of properties |
| Section | Inter SemiBold | 12.5 | Headers of component sections, toasts' titles |
| Heading | Inter SemiBold | 14 | Titles of dialogs and empty states |
| Small | Inter Regular | 11 | Status bar, kinds under tiles, secondary lines |
| Mono | JetBrains Mono NL | 12 | Console, statistics, paths |

All sizes scale with the interface scale (egui's points per pixel), which the editor offers from 75% to 200%.

### Icons

Phosphor 2.1.2 (MIT), regular and fill, bundled as two fonts ([ADR-0037](../decisions/ADR-0037-editor-icons-and-type.md)).

**Why this set.** Five open sets were checked against the 67 meanings the editor needs: kinds of entity, component and file; play, pause, step and stop; the select, move, rotate and scale tools; world and local space; snapping; visibility and lock; search, more, add, settings; info, warning, error, success; the panes.

| Set | Licence | Meanings found | Weights | At 14 to 16 points |
|---|---|---|---|---|
| Phosphor 2.1.2 | MIT | 67 of 67 | six; fill shares every code point | Stroke of 1/16 of the size: whole pixels at 16 |
| Lucide 1.91.0 | ISC | 67 | one stroke | Stroke of 1/12: 1.33 points at 16, soft at 1x |
| Tabler 3.58.0 | MIT | 66 | outline in three strokes; a filled subset at other code points | As Lucide |
| Material Symbols | Apache 2.0 | 67 | axes of one variable font, which egui cannot choose | Fill and weight out of reach |
| Remix Icon 4.9.1 | its own licence since 2026 | not counted | | |

Phosphor wins on the two things that show most: a consistent, crisp line at the sizes of a dense interface, and a fill weight at the same code points, so that a state (on, playing, visible) is a change of font, not a different icon.

**How icons are drawn.** The icon fonts are font families of their own (`icons`, `icons-fill`), never a fallback of the text font: Inter maps 745 code points of the Private Use Area where icon fonts put their icons, and Phosphor maps a to z for its ligatures, so mixing them in one family draws wrong glyphs (the first prototype drew an arrow for "cube" and the letter "M" for "more"). An icon beside text is one layout of two sections. No new crate is needed.

**Where code points come from.** Never typed. `scripts/editor_icons.py` reads `selection.json` from the font's release package and writes `icons.rs`, one constant per meaning with the official name beside it. A test draws every constant and fails if the font lacks it; a contact sheet of all of them is checked by eye when the table changes.

| Size | Use |
|---|---|
| 16 | Rows, tabs, toolbar buttons (in a 26 point square) |
| 14 | Status bar, inline in fields |
| 18 | The top bar's play controls |
| 28 to 64 | Empty states, folder tiles |

Regular is the default; fill marks a state that is on (Play while playing, a pressed toggle) and solid shapes such as folders.

## Layout


From top to bottom:

1. **Top bar** (36, `bg.base`): the editor's mark and the menus at the left; **Play, Pause, Step and Stop centred** in one group; at the right the project's name, Build and Settings.
2. **Scene tabs**: one per open scene, the active one in `bg.panel` with a line of `accent` along its top, an unsaved scene marked with a dot in place of its close button. The close button shows on the active tab and on the tab under the pointer, where it also replaces the dot.
3. **The panes**, each with a tab that has an icon and a name: Hierarchy at the left (20% of the width), a group of Inspector and Environment at the right (20%), and between them the Viewport (70% of the height) above a group of Assets and Console. 4 points of `bg.base` between panes; the line under the pointer turns `accent` when it can be dragged.
4. **Status bar** (`bg.base`): the last message at the left; at the right work in progress, the selection count, the camera and the notifications.

The scene tabs and the panes' tabs are two strips today; a later step may put the scene tabs into the Viewport's tab strip to save 30 points.

## Panes

### Top bar and play controls

- The play group is a segmented control of four 30 by 24 buttons with fill icons. Play is `state.success` while editing; while a game runs it is filled with `state.play` and cannot be pressed again; Pause shows the same fill while paused. Step advances one frame while paused.
- Tooltips give the name and shortcut: Play (F5), Pause (F6), Step (F7), Stop (Shift+F5).
- Restart Scene (Ctrl+Shift+F5) follows Stop in the group, while the game plays in the Viewport: the game spawns the scene again without a new Play (ADR-0115, step 4).
- While the game is being built for Play, the Play button shows a spinner and the status bar shows the stage and progress (issue #659).
- In play mode the Viewport has a 2 point frame of `state.play`, and the scene tabs are disabled. The whole editor is not tinted: a tint hides colours the user is judging.
- Build is a button with an icon and its word; its progress is in the status bar like any long work.
- This moves the play controls out of the Viewport's toolbar: REQ-EDITOR-029 ("The viewport has the play controls") is replaced by the step that does it.

### Viewport


The picture fills the pane; the controls float over it in rounded groups of `bg.raised` at 92%, 8 points from the edges.

- **Top left: tools.** Select, Move, Rotate, Scale (Q, W, E, R) as one segmented control of icons; the active tool is `accent.fill`. Beside it a second group: world or local space (one button that shows the current one), snapping on or off with its step ("0.25 m"), which opens a popover with the steps for moving, rotating and scaling.
- **Top right: view.** The view mode (Lit, Unlit, Wireframe, and later the buffers of the renderer), the projection (Perspective, Top, Front, Side; orthographic), the camera speed (also changed by the wheel while flying), and toggles for the grid and the statistics.
- **Under them, at the right: the axis gizmo.** A circle of 40 points, each positive axis a filled disc with its letter, each negative a ring. A click on a disc turns the view to look along that axis; a click on the centre switches perspective and orthographic; dragging it orbits.
- **Bottom left: statistics** (when on): frame rate and time, entities and objects drawn, resolution and backend, in Mono on black at 55%.
- **Messages** over the picture (what it leaves out, an empty scene) sit at the bottom centre in a pill of `bg.raised`.
- **Markers** stand for what the picture does not show (lights, cameras, sounds, triggers, probes, empty entities): the kind's icon on a disc of its colour, smaller and fainter far away, dimmed behind the scene, under the gizmo. A group of entities or the collider of a drawn thing has none. A Gizmos menu beside the grid toggle shows or hides each group and sets the icon size.
- When the pane is narrow, the right group folds into one "View" menu before anything overlaps.

### Hierarchy

- A header with a search field (icon inside, placeholder "Search entities") and an Add button that opens the Create menu. Search filters rows and keeps their parents, dimmed.
- Rows of 24 points over the full width, with a faint stripe on every second row. From the left: the caret of the children, the icon of the entity's kind, its name. At the right, on hover, on the selected row, or always when not default: the eye (visible, hidden) and the lock (selectable, locked).
- The kind is taken from the components: camera, light, sky, character, door or trigger, mesh, sprite, tile layer, collider only, empty. An entity that is disabled shows its name in `text.disabled` and its icon at 45%.
- Selection: `selection` with a 2 point bar of `accent` at the left; `selection.inactive` when another pane has focus.
- Drag to reparent: a line between rows to put the entity there, a frame on a row to make it a child.
- Double click or F2 renames in place.
- Empty states: no scene ("Open or create a scene"), an empty scene ("Add an entity with + or drop a model from Assets"), no match ("No entity matches "…"").

### Inspector


- **Header** of the entity: the enabled checkbox, the icon of its kind, its name as a field over the full width; under it the kind and a short id in `text.disabled`. Tags are chips under the name.
- **Sections**, one per component, the Transform first: a header bar of 28 points in `bg.raised` with a caret, the component's icon in its colour, its name in Section style, and at the right a menu (Reset, Copy, Paste values, Remove, Move up and down). A changed value shows a dot at the left of its label; the menu of a property resets it.
- **Property grid:** labels in a column of the same width in every section (114 points, resizable for the whole pane), in `text.secondary`, written as words ("Half Extents", not "half_extents"); the field fills the rest. Dragging the label changes a number like dragging the field.
- **Vectors:** three fields of equal width, each with its axis letter on a strip of the axis colour at its left. Every vector of every component looks the same.
- **Colours:** a swatch that opens a picker (hue strip, saturation and brightness, hex, bytes and linear values), and three or four numbers in one row; never a second line.
- **Choices** are drop-downs with a caret icon; **assets** are a field with the asset's icon and name, a button to pick and a drop target.
- **Add Component** at the bottom, a full-width button that opens a searchable list grouped by origin (the engine's, the game's).
- **Search properties** in the pane's header when the entity has more than one section.
- **Several entities:** the shared components, a mixed value shown as "—".
- **Empty state:** a circle with the select icon, "Nothing selected" and "Select an entity in the Viewport or the Hierarchy to see and change its components."

### Environment

- The sky, the sun, the ambient light, the fog and the exposure of the active scene, always there for every scene, in a tab beside the Inspector ([ADR-0127](../decisions/ADR-0127-the-environment-pane.md)).
- One section per part, with the bar, rows and fields of the Inspector. The bar of a part that an entity holds names that entity in a chip at its right, which selects it.
- The sun's direction as its elevation and its azimuth in degrees, not as a vector.
- A part that the scene lacks says in one line what the scene does without it, and has a button with the add icon: Add Sky, Add Sun, Add Ambient Light, Add Fog, Add Exposure.

### Assets


- **Toolbar:** Import, the search field, a filter by kind (a pill with the funnel icon and the kind shown), and at the right the size slider, grid or list, and Refresh.
- **Folder tree** at the left: folder icons in `kind.folder` (open when expanded), carets, full-width rows like the Hierarchy. Hover or keyboard focus reveals the entire name of a truncated folder.
- **Breadcrumbs** over the grid: each folder of the path can be clicked, the count of items at the right.
- **Tiles** of about 100 by 150 points at the default size: a square card of 88 points on `bg.input` with a 2 point strip of the kind's colour at its bottom, the name on up to two lines (broken after `_`, `-` or `.`; when still too long, the second line keeps the end of the name after an ellipsis, as names often differ only at their end), and the kind in Small text. Files of a known kind are named without their extension; the whole name is in the tooltip. Models, textures and scenes show a fitted picture when ready. Other kinds keep their icon. Folders are a large folder icon without a card.
- Kinds: Model, Texture, Sky (`.hdr`, `.exr`), Sound, Scene, and other files, whose kind is their extension ("TXT file").
- Files that belong to another file (the `.bin` of a glTF, the `.vmeta` beside an asset) are not shown.
- The size slider goes from 48 to 160 points; under 64 the grid becomes a list with columns (name, kind, size, changed).
- **Import** copies files into the folder shown; a glTF model comes with the files it names, in a folder of its own ([ADR-0050](../decisions/ADR-0050-import-copies-into-the-content-folder.md)). Files dropped on the window are imported the same way.
- Empty states: an empty folder ("Drop files here or Import"), no match.

### Console

- Rows in Mono with an icon of the level (info, warning, error) in its colour, the time in `text.disabled`, the message; repeated messages counted, not repeated.
- A toolbar with the search, toggles per level with their counts, Clear, and "Clear on Play".
- A click on a row that names a file opens it.

### Project browser

- **One browser, two places.** At start without a project it is the welcome window: it fills the editor's window, centred on `bg.base`, with no panes behind it and nothing to cancel. File > Open Project and New Project show the same browser as a dialog over the editor, with Cancel.
- **The side** (224 points, `bg.base`): the editor's mark in a tile of `accent.fill`, its name and version, and two pages, Recent Projects and New Project, as items of 32 points; the page shown is `bg.active` with its icon in `accent`.
- **Recent Projects:** a search field and Open Other... over the list. Each project is a row of 56 points: a picture of 36 points (its initials on a colour of a kind, no two alike while seven are free, until a project has a picture of its own), the name in Inter Medium, the folder under it in Small text cut in its middle, when it was last opened at the right, and on hover a button that removes it from the list. The first row is selected when the browser opens; the arrows, Home and End choose, Enter opens, Delete removes. A project whose folder is gone is grey with "Missing" in `state.warning` and cannot be opened.
- **New Project:** the templates as two cards side by side (Empty; Sun and Sky), the chosen one with an outline of `accent` and a tick, which give the saved start scene `Content/Scenes/Main.vscene` of the project; the name and the location in a column of labels; the folder that Create makes.
- **The footer** of a page: at the left what the keys do, the reason an action failed in `state.error`, or a spinner and the project that opens; at the right Cancel and the page's primary button (Open, Create) in `accent.fill`, the one that Enter takes.

### Notifications and progress

- **Long work** (building, compiling the game, importing, thumbnails, a save or the opening of a project that takes longer than half a second) shows in the status bar: a spinner icon, the stage in words, the units done of the planned ("112 / 240"), a bar of 140 points in `accent`, the time so far and a cancel button. Several tasks show the first and a count; a click opens a list of all of them. This is where issue #659 puts the progress of Play and Build.
- **Toasts** at the bottom right, over the panes: a card of 300 points in `bg.raised` with a border of `line.strong`, an icon of the state, a title in Section style, a line in Small text of at most two rows (which may end with a link, such as "Show in folder"), and a close button. A new toast slides in from the right over 150 ms. Success disappears after 5 seconds; warnings and errors stay until closed and are also in the Console.
- The bell in the status bar lists the toasts of the session.
- Nothing long blocks the editor with a modal dialog.

## Interaction rules

- **Focus** is a 2 point ring of `accent` around a field or a row, shown when the keyboard moved it.
- **Hover** lightens to `bg.hover` within 80 ms; nothing moves on hover.
- **Tooltips** after 500 ms, with the name and the shortcut.
- **Numbers** are dragged on the field or its label by about a hundredth of their value per point (Shift ten times slower, Ctrl or ⌘ ten times faster; REQ-EDITOR-272), typed after a click, and accept arithmetic. A drag is one step of undo.
- **Context menus** on every row, tile and section header, with the same items as the menus and their shortcuts.
- **Shortcuts** as [Keyboard Shortcuts](keyboard-shortcuts.md), plus F7 for Step, F2 for rename, Ctrl+F for the search of the pane under the pointer, and Ctrl+Shift+P for a command palette of every menu item (a later step).
- **Disabled** controls stay where they are, in `text.disabled`, with a tooltip that says why.

## Empty states

| Where | Title | Hint |
|---|---|---|
| Editor, no project | The welcome window ("Project browser"); with no recent project, "No recent projects" | "Create a project, or open one from its folder.", with Open Other... and New Project... |
| Viewport, no scene | "No scene open" | "Open a scene from Assets or create one with File > New Scene" |
| Hierarchy, empty scene | "This scene is empty" | "Add an entity with + or drop a model from Assets" |
| Inspector, nothing selected | "Nothing selected" | "Select an entity in the Viewport or the Hierarchy to see and change its components." |
| Inspector, an asset | The asset's preview, kind and settings (ADR-0026) | |
| Assets, empty folder | "This folder is empty" | "Drop files here or Import" |
| Assets or Hierarchy, no match | "Nothing matches "…"" | "Clear the search" as a link |
| Console, no messages | "No messages" | |

Each is an icon of 28 points in a circle of `bg.raised`, the title in Heading style, and the hint in `text.secondary`, centred in the pane.

## Accessibility

- Text meets 4.5:1 and meaningful icons 3:1 on every surface they appear on (the tables above).
- No state is told by colour alone: axes have letters, kinds have icons, the selected tool has a fill, play mode has the filled button as well as its colour.
- Every control keeps an accessible name, so the tests of the editor still find it by name.
- The interface scale goes from 75% to 200%; a theme of higher contrast is a second table of tokens, not other code.

## Mock-ups

The mock-ups for this page are screenshots of a throwaway prototype in the editor itself (theme, icons, top bar, viewport overlays, Hierarchy, Inspector, Assets, status bar and a toast), made with the demo project. Values in them that the editor does not have yet (the snap step, the camera speed, the drawn count, the progress and the toast) are mock values.


What the prototype does not yet reach, and the steps must:

- Fields of components that are vectors or colours do not use the vector field yet, and a colour's alpha drops to a second line.
- Drop-downs and checkboxes are egui's own; they need the caret icon and a checkbox of the theme.
- The scene tabs and the panes' tabs are two strips.
- The markers of cameras and lights in the viewport are the old dark discs; they should be the kind's icon on a disc of its colour.
- No pane shows the difference between a selection with and without focus, and play mode was not shown.

## Steps

Each is an issue, done in this order; each is judged by screenshots of the real editor, before and after, against this page.

| Step | Issue | Content |
|---|---|---|
| 1 | #663 Theme, type and icons | Tokens, fonts, icon fonts, `icons.rs` and its script, the panes' tabs, focus and hover rules |
| 2 | #664 Top bar and play controls | Menus and play group in one bar, Build, play mode frame; replaces REQ-EDITOR-029 |
| 3 | #665 Hierarchy | Header, rows, kinds, eye and lock, drag lines, empty states |
| 4 | #666 Inspector | Header, sections, property grid, vector and colour fields, Add Component, multi-selection, empty state |
| 5 | #667 Assets | Toolbar, tree, breadcrumbs, tiles, list, hidden companion files, empty states |
| 6 | #668 Viewport overlays | Tool and view groups, snapping, camera speed, axis gizmo, statistics, markers |
| 7 | #669 Notifications and progress | Status bar tasks and toasts; Play and Build progress itself is #659 |

The issues are linked from tracker #661.
