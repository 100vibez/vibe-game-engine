# Input

The engine reads the keyboard, the mouse and touch. `InputPlugin`, in `vibe-input`, keeps the state of each in a resource, and writes it at the start of every frame from what the window reported. `DefaultPlugins` adds the plugin, and so does `Game`. There is no support for gamepads.

## Where the state comes from

The window loop sends each key, move of the pointer, motion of the mouse itself, mouse button, turn of the wheel and touch into the world as a `WindowReport` event, and changes nothing else ([REQ-CORE-013](../requirements/core/REQ-CORE-013.md)). In the phase `Input`, after the clock, three systems of `InputPlugin` read the reports and write the resources `Keyboard`, `Mouse` and `Touches`. Each first clears what holds for one frame only, such as "pressed in this frame", then applies the reports in the order in which they came. See [The App and the Frame Loop](../architecture/app-and-frame-loop.md#one-frame).

Every system of a later phase sees the same state in one frame. A test sends reports by hand, and gets the state that a window would give:

```rust
use vibe_engine::core::WindowReport;
use vibe_engine::input::InputPlugin;
use vibe_engine::prelude::*;

let mut app = App::new();
app.add_plugin(InputPlugin);
app.world_mut().send_event(WindowReport::Key { key: KeyCode::Space, pressed: true });
app.update();

let keyboard = app.world().resource::<Keyboard>();
assert!(keyboard.pressed(KeyCode::Space));
assert!(keyboard.just_pressed(KeyCode::Space));
```

A system reads the state as resources:

```rust,no_run
use vibe_engine::prelude::*;

fn shoot(keyboard: Res<Keyboard>, mouse: Res<Mouse>) {
    if keyboard.just_pressed(KeyCode::Space) || mouse.just_pressed(MouseButton::Left) {
        println!("shoot");
    }
}
```

"Just pressed" and "just released" hold for one frame. A key or button that went down and up again between two frames is both just pressed and just released, and not pressed ([REQ-INPUT-005](../requirements/input/REQ-INPUT-005.md)). A system of the phase `FixedStep` runs zero or more times in a frame, so it can miss them or see them twice. Read them in the phase `Update`.

When the window loses the focus, every key, mouse button and touch that is down is released, and shows as just released in that frame ([REQ-INPUT-004](../requirements/input/REQ-INPUT-004.md)). A key that is still held when the window gets the focus back is not down for the game until it is pressed again.

## Keyboard

| Method | Returns true when the key |
|---|---|
| `pressed(key)` | Is down |
| `just_pressed(key)` | Went down in this frame |
| `just_released(key)` | Went up in this frame |

`KeyCode` names the letters `A` to `Z`, the digits `Digit0` to `Digit9`, the four arrows `ArrowUp`, `ArrowDown`, `ArrowLeft` and `ArrowRight`, `Space`, `Enter`, `Escape`, `Tab`, `Backspace`, the left and right `Shift`, `Control` and `Alt` keys, such as `ShiftLeft`, and `F1` to `F12`. A key that is not in this list, such as Home or a key of the number pad, is not reported ([REQ-INPUT-001](../requirements/input/REQ-INPUT-001.md)).

A key is named by its place on the keyboard, not by what is printed on it: `KeyCode::W` is the key at the place of W on a US keyboard, whatever the layout.

## Mouse

| Method | Returns |
|---|---|
| `position()` | Where the pointer is, in pixels from the top left corner of the window. While it is outside the window, where it was last |
| `delta()` | How far the pointer moved in this frame, in pixels: the sum of its moves |
| `raw_delta()` | How far the mouse itself moved in this frame, to the right and down, as the device measured it |
| `scroll()` | How far the wheel turned in this frame, to the side and up or down. A wheel with steps gives lines; a touchpad gives pixels |
| `pressed(button)`, `just_pressed(button)`, `just_released(button)` | The state of a button, as for keys |

`MouseButton` is `Left`, `Right`, `Middle`, or `Other(n)` for any other button. The back and forward buttons are `Other(3)` and `Other(4)`.

The first place of the pointer after the start, and the first one after it came into the window, add nothing to `delta()`: there is no earlier place to measure the move from ([REQ-INPUT-002](../requirements/input/REQ-INPUT-002.md)).

`delta()` follows the pointer, so it is zero while the pointer cannot move: at the edge of the screen, or while the window holds it in place. `raw_delta()` does not depend on the pointer and goes on there ([REQ-INPUT-003](../requirements/input/REQ-INPUT-003.md)). Use `delta()` for what follows the pointer, such as dragging, and `raw_delta()` for a camera that turns with the mouse. The unit of `raw_delta()` is that of the device, not pixels, so a game multiplies it by a sensitivity that the player can set.

## Input that a menu takes

A menu that is shown takes the keys and the mouse buttons that it uses, so that the game does not also act on them ([REQ-UI-004](../requirements/ui/REQ-UI-004.md)). `Keyboard::take(key)` and `Mouse::take(button)` keep one key or button, `take_all()` keeps all of them, and for the mouse also the motion and the wheel. Until the end of the frame, a taken key or button reads as up, not pressed and not released, and a taken delta as zero. The position of the pointer is not taken. `is_taken` tells whether something took it. Named actions read these states, so they follow.

The menu system takes input in the phase `Input`, in the group `MenuInput` ([User Interface](ui.md)). A system of that phase that has to see the input under a menu runs `.before(MenuInput)`.

## Touch

`Touches` holds the fingers that touch the screen. Each is a `Touch` with an `id` that stays the same from start to end, its `position`, its `start_position` and its `phase`.

| Method | Returns |
|---|---|
| `iter()` | Every finger that touches the screen |
| `get(id)` | One finger, by its id |
| `first()` | One of the fingers, for an interaction with one finger |
| `is_touching()` | Whether any finger touches the screen |
| `just_started()` | The fingers that touched the screen in this frame |
| `just_ended()` | The fingers that left the screen in this frame, or whose touch was cancelled by the system or by the window losing the focus. The `phase` of the last two is `Cancelled` |

## Named actions

`InputActions` maps a name to keys, mouse buttons and touch, so that a game asks for "Jump" and not for the space bar. `InputPlugin` inserts an empty one ([REQ-INPUT-006](../requirements/input/REQ-INPUT-006.md)). One that the game inserts itself, before or after the plugin, is kept.

```rust
use vibe_engine::input::{ActionBindings, InputPlugin};
use vibe_engine::prelude::*;

fn bind(mut actions: ResMut<InputActions>) {
    actions.add_action(
        "Jump",
        ActionBindings::new()
            .with_key(KeyCode::Space)
            .with_mouse_button(MouseButton::Left)
            .with_touch(),
    );
}

fn jump(actions: Res<InputActions>, keyboard: Res<Keyboard>, mouse: Res<Mouse>, touches: Res<Touches>) {
    if actions.just_pressed("Jump", &keyboard, &mouse, &touches) {
        println!("jump");
    }
}

let mut app = App::new();
app.add_plugin(InputPlugin);
app.add_startup_system(bind);
app.add_system(jump);
app.update();
```

`pressed`, `just_pressed` and `just_released` take the name and the three input resources. They are true when any of the bindings of the action is. A touch binding stands for any finger: pressed while one touches the screen, just pressed when one starts, just released when one ends. An action with a name that was not added is never pressed. `add_action` with a name that exists replaces its bindings; `remove_action` removes it, `get_bindings` gives them, and `is_empty` tells whether there is no action at all.

## The fly camera

`FlyCameraPlugin` moves the camera that the frame is drawn from ([REQ-RND-033](../requirements/rendering/REQ-RND-033.md)) with the keyboard, and turns it with the mouse while the right button is held ([REQ-INPUT-007](../requirements/input/REQ-INPUT-007.md)). It is for moving around a scene while developing. It reads the resource `FlyCameraSettings`:

| Setting | Default |
|---|---|
| `speed` | 3 units per second |
| `boost_multiplier` | 3, while either Shift key is held |
| `key_forward`, `key_backward` | W, S |
| `key_left`, `key_right` | A, D |
| `key_up`, `key_down` | E, Q |
| `turn_button` | The right mouse button |
| `turn_sensitivity` | 0.003 radians for each pixel that the pointer moves |

`FlyCameraSettings::with_arrow_keys()` uses the arrow keys in place of W, A, S and D. Forward, back, left and right follow the direction of the camera; up and down follow the world.

The camera turns left and right about the world's up axis, and up and down to 89 degrees from the horizon. It follows the pointer, which stays free, so a turn ends where the pointer reaches the edge of the screen: let go of the button, move the pointer back and go on. The rotation is that of the camera's own `Transform`, so a camera whose parent is turned does not follow the axes of the world.

## Known limitations

The engine has no function that grabs or hides the pointer, there are no gamepads, no text input in the characters that the keyboard layout gives, and no binding of an action to the wheel or to a combination of keys.
