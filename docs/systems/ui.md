# User Interface

| Part | Where | Page |
|---|---|---|
| Menus of a game: buttons and labels, focus, input | `vibe_engine::ui`, the component `Menu` | This page |
| The editor's interface | `vibe-editor`, drawn with egui and docked with `egui_tiles` | [Editor](../editor/user-interface.md) |
| Text: fonts, layout, drawing on the screen | `vibe-text` and the `text` module of `vibe-renderer` | [Text](text.md) |
| Text of a game on the screen | `TextOnScreen`, a component | [Text](text.md#text-on-the-screen) |
| Text of a game in the world | `TextInWorld`, a component | [Text](text.md#text-in-the-world) |
| The debug overlay of games | `vibe-engine`, `DebugOverlay` | [Text](text.md#debug-overlay) |

egui is used by the editor only. Games do not depend on it.

## A menu

A menu is the component `Menu` on an entity: a column of buttons and labels on a panel. The engine lays it out, draws it over the finished picture, moves the focus with the keyboard and the mouse, and sends the event `MenuPressed` with the name of the button that was pressed and `MenuFocusMoved` when the focus moves.

```rust
use vibe_engine::ecs::{Commands, EventReader};
use vibe_engine::prelude::*;

fn show_main_menu(mut commands: Commands) {
    let menu = Menu::new()
        .label("Vibe Puzzle")
        .button("start", "Start")
        .button("quit", "Quit");
    commands.spawn(menu);
}

fn on_pressed(mut pressed: EventReader<MenuPressed>) {
    for event in pressed.read() {
        match event.button.as_str() {
            "start" => { /* load the first level */ }
            "quit" => { /* end the program */ }
            _ => {}
        }
    }
}
```

A pause menu names the button that Escape presses:

```rust
use vibe_engine::prelude::*;

let pause = Menu::new()
    .label("Paused")
    .button("resume", "Resume")
    .button("restart", "Restart level")
    .button("main_menu", "Main menu")
    .button("quit", "Quit")
    .with_back("resume");
```

A game shows and hides it with `visible`, or spawns and removes the entity. A scene file names the component `Menu`; a field that it leaves out has its default ([REQ-UI-001](../requirements/ui/REQ-UI-001.md)).

| Field | What it is | Default |
|---|---|---|
| `items` | `MenuItem::Button { name, label }` or `MenuItem::Label { text }`, from the top. The name of a button is what the event gives; the label is what is shown | None |
| `look` | Font, colours and sizes, see below | `MenuLook::default()` |
| `place`, `offset` | Where the panel is: one of the nine places of `ScreenPlace`, moved by the offset to the right and down | `Center`, 0, 0 |
| `order` | Of the menus that are shown, the one with the higher order is in front and takes the input | 0 |
| `visible` | Whether it is shown. A hidden menu costs nothing and takes no input | `true` |
| `back` | The name of the button that Escape presses | None |
| `modal` | Whether it takes all input while it is in front, see below | `true` |
| `units` | What the place, the offset and the lengths of the look are in: `MenuUnits::Window`, or `MenuUnits::ViewPixels` for the pixels of a fixed view, see below | `Window` |

## Layout

The items are in one column of rows. A row is as wide as a button, or as the widest text of the menu if that is wider, so a long label or a long text of a button is inside the panel. A row is at most a share of the width of the screen (`widest_row` of the look, 0.8 unless set), or of the view for a menu in the pixels of a fixed view: a text that is wider is broken into lines. A button is as high as the look says, or as the lines of its text if they are higher; a label is as high as its lines. The panel is around the rows with the padding. Lengths are in the units of the window size, and the scale of the display (`DisplayScale`) multiplies them, as for texts. Every edge is on a whole pixel ([REQ-UI-002](../requirements/ui/REQ-UI-002.md)).

The texts are measured without a GPU, so a game without a window has the same layout. A program that needs the rectangles of a menu, such as a test that clicks a button, asks for them with the measurer of the world, the resource `MenuTexts`, which has the fonts of the game:

```rust
use vibe_engine::prelude::*;
use vibe_engine::ui::{MenuLayout, MenuTexts, ScreenArea};

fn rows_of(world: &mut World, menu: &Menu) -> MenuLayout {
    let screen = ScreenArea { size: [1280, 720], scale: 1.0 };
    let mut texts = world.resource_mut::<MenuTexts>();
    MenuLayout::of(menu, screen, &mut texts)
}
```

A measurer that a program makes itself, `MenuTexts::new()`, has the built-in font only: for a menu with a font of its own it gives other rows than the game. A character that neither the font of a menu nor the built-in font has comes from another loaded font of the game: the first that has it, in the order of the paths of the font files. The menus are measured and drawn with the same fonts, so the rows that react to the mouse are the rows on the screen.

## Menus in the pixels of a fixed view

A game of pixel art that draws a fixed view (`Smoothing::FixedView`, such as 480 × 270 shown 4 times in a window of 1920 × 1080) lays a menu out in the pixels of that view with `MenuUnits::ViewPixels` ([REQ-UI-008](../requirements/ui/REQ-UI-008.md), [ADR-0131](../decisions/ADR-0131-menus-in-the-pixels-of-a-fixed-view.md)):

```rust
use vibe_engine::prelude::*;

let mut look = MenuLook::default();
look.text = TextLook::new(8.0).with_font("fonts/pixels.ttf");
look.label_size = 16.0;
look.button = [96.0, 14.0];
look.gap = 4.0;
look.padding = 6.0;
let pause = Menu::new()
    .with_look(look)
    .label("PAUSED")
    .button("resume", "RESUME")
    .at(ScreenPlace::Center, [0.0, -8.0])
    .with_units(MenuUnits::ViewPixels);
```

Its place, offset, sizes, the sizes of its fonts and the widths of its borders, outlines and shadows are then pixels of the view: it is laid out as in a screen of the view's size at a scale of 1, and the scale of the display does not change it. The engine draws it on a picture at the size of the view and shows that picture with the view: in a window that shows the view N times, each pixel of the menu is a square of N × N pixels, from the corner of the view, so letters and borders are on whole pixels of the view at any whole factor. Nothing of it reaches the border around the view, also a panel larger than the view. In a window smaller than the view, it is made smaller with the view. The cursor is found over its buttons through the same corner and factor; `MenuArea` gives both, for a game or a test that needs to know where a button is in the window.

Without a fixed view, `ViewPixels` is the same as `Window`. Texts on the screen (`TextOnScreen`) are always drawn at the size of the window.

## Look

| Field of `MenuLook` | What it is |
|---|---|
| `text` | The `TextLook` of all texts: font file, size, colour, outline, shadow. A text is centred in its row as a whole; its alignment places the lines of a text of several lines inside it |
| `label_size` | The size of the font of a label |
| `button` | The width and height of a button. A text that is wider makes every row of the menu as wide as it is |
| `widest_row` | The largest width of a row, as a share of the width of the screen from 0 to 1. A text that is wider is broken into lines |
| `gap`, `padding` | The space between two items, and between the items and the edge of the panel |
| `panel`, `normal`, `focused`, `pressed` | A `BoxLook` for the panel, and for a button that is normal, has the focus, or is held down with the mouse |

A `BoxLook` has a `color`, a `border` with a `border_color`, a `corner` radius, and a `text_color` for the text on it, or none for that of `text`. Colours are linear RGBA. `Menu::without_panel()` leaves the panel out. The font is an asset, loaded and waited for as that of a text ([REQ-UI-006](../requirements/ui/REQ-UI-006.md)).

## Focus and input

Of the menus that are shown and have a button, the one with the highest order is in front. It alone reacts ([REQ-UI-003](../requirements/ui/REQ-UI-003.md)):

| Input | What happens |
|---|---|
| The menu starts to take the input | Its first button has the focus, unless the game gave it to another with `MenuState::focus` |
| Arrow down, Tab | The focus goes to the next button; after the last comes the first |
| Arrow up, Shift+Tab | The focus goes to the button before |
| Enter, Space | The button with the focus is pressed |
| Escape | The button that `back` names is pressed |
| The pointer moves over a button | That button has the focus |
| The left button goes down and up over the same button | That button is pressed |

The engine adds `MenuState` to each menu: the button with the focus and the one that is held down. The pointer is found against the layout at the size of the last picture, the resource `ScreenSize`, so a click lands on what the player saw.

While a menu is in front, it takes input from the systems after it ([REQ-UI-004](../requirements/ui/REQ-UI-004.md)). A modal menu takes all keys, all mouse buttons, the motion and the wheel: the player does not walk or turn under a pause menu. A menu that is not modal takes only arrow up and down, Tab, Enter, Space, Escape when it has a `back`, and the left button over its panel. See [Input](input.md#input-that-a-menu-takes).

The resource `MenuWantsCursor` is true while a menu takes the input. Then the engine frees and shows the cursor that a game holds for its camera, and holds it again when the menu is gone, unless the game, the focus or the release key gave it back meanwhile ([REQ-UI-004](../requirements/ui/REQ-UI-004.md)). The game does nothing for it.

## Events and a game's own keys

The menu in front tells the game what the player did ([REQ-UI-009](../requirements/ui/REQ-UI-009.md)):

| Event | When |
|---|---|
| `MenuPressed` | A button was pressed: `menu`, the `button` name, and `by`, what pressed it |
| `MenuFocusMoved` | The focus is on another button at the end of the frame: `menu`, `from` and `to`, the numbers of the items, and `by` |

`by` is a `MenuInputFrom`: `Keyboard`, `Mouse` or `Game`. Both events are sent in the frame of the change, so a system of `Update` reads them in that frame. No `MenuFocusMoved` is sent when the menu comes up and its first button gets the focus, when the game gives the focus with `MenuState::focus`, or when the focus stays: a held key, the cursor within the button that has the focus.

A game gives keys or a device of its own to the menus with the event `MenuCommand`: `Previous`, `Next`, `Press` and `Back`, which the menu in front does as arrow up, arrow down, Enter and Escape. A system that sends them goes into the group `MenuControls` of the phase `Input`: it runs before the menus, so it sees the keys before a modal menu takes them and the menu acts in the same frame. In an app of a `Game` the group runs after the input of the window and the requests for scenes; the order check finds nothing to complain about.

```rust
use vibe_engine::ecs::{Commands, EventReader, EventWriter, Res};
use vibe_engine::prelude::*;

fn w_and_s(keyboard: Res<Keyboard>, mut menus: EventWriter<MenuCommand>) {
    if keyboard.just_pressed(KeyCode::W) {
        menus.send(MenuCommand::Previous);
    }
    if keyboard.just_pressed(KeyCode::S) {
        menus.send(MenuCommand::Next);
    }
}

fn tick(mut moved: EventReader<MenuFocusMoved>, mut commands: Commands) {
    for _ in moved.read() {
        commands.spawn(AudioSource::new("sounds/tick.wav").not_spatial());
    }
}

fn add_menu_systems(app: &mut App) {
    app.add_system_in(Phase::Input, w_and_s.in_group(MenuControls));
    app.add_system(tick);
}
```

## Drawing

Menus are drawn over the finished picture, in the render pass of the texts on the screen: first every `TextOnScreen`, then the picture of the menus in the pixels of a fixed view, then each other menu from the back, its boxes and then its texts. The menus in the pixels of the view are drawn on their picture from the back, each its boxes and then its texts; that picture is drawn again only when one of them changes. The debug overlay is in front of all. A box is one quad, with round corners and a border ([REQ-UI-005](../requirements/ui/REQ-UI-005.md)).

A menu that does not change is not laid out again, and nothing of it is sent to the GPU. When the focus moves, no text is laid out again; the boxes and the quads of the glyphs are sent again. A game without menus makes no GPU object for them, and one without a menu in the pixels of a view none for that picture.

## HUD and prompts

A HUD is a `TextOnScreen` that a game writes in every frame ([Text](text.md#text-on-the-screen)). A prompt such as "E: pick up" is a `TextOnScreen`, or a `Menu` with a label when it needs a panel behind it. A menu without buttons takes no input. Writing the same text again costs no layout and no upload ([REQ-UI-007](../requirements/ui/REQ-UI-007.md)).

```rust
use vibe_engine::prelude::*;

let prompt = Menu::new()
    .label("E: pick up")
    .at(ScreenPlace::Bottom, [0.0, -48.0]);
```

## Not there yet

Gamepads, touch, layouts other than a column, focus to the left and right, sliders, toggles, text fields, scrolling, images on buttons, sounds, and transitions of the look. Menus laid out by artists in the editor are not decided ([ADR-0029](../decisions/ADR-0029-game-ui.md#not-decided-here)).

The widget toolkit that the editor used before egui, `vibe-ui`, was removed from the workspace (issue #77).
