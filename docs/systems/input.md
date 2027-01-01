# Input

The engine reads the keyboard, the mouse, touch and gamepads. `InputPlugin`, in `vibe-input`, keeps the state of each in a resource, and writes it at the start of every frame from what the window reported. `DefaultPlugins` adds the plugin, and so does `Game`.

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

`KeyCode` has every key that the window library names, with its name there ([REQ-INPUT-008](../requirements/input/REQ-INPUT-008.md)): the letters `A` to `Z`, the digits `Digit0` to `Digit9`, punctuation such as `Minus`, `BracketLeft` and `Semicolon`, the modifiers such as `ShiftLeft`, `ControlRight`, `AltLeft` and `SuperLeft`, navigation such as `Home`, `PageUp` and `Delete`, the arrows such as `ArrowUp`, the number pad such as `Numpad0` and `NumpadEnter`, and `F1` to `F35`. `KeyCode::ALL` lists them. A key that the system does not identify is not reported ([REQ-INPUT-001](../requirements/input/REQ-INPUT-001.md)).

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

`delta()` follows the pointer, so it is zero while the pointer cannot move: at the edge of the screen, or while the window holds it in place. `raw_delta()` does not depend on the pointer and goes on there ([REQ-INPUT-003](../requirements/input/REQ-INPUT-003.md)). It is (0, 0) unless the window has the focus and holds the cursor (`CursorGrab`, below): the system reports the motion of the mouse wherever the cursor is, and a mouse moved over another window must not turn the camera of the game ([REQ-INPUT-018](../requirements/input/REQ-INPUT-018.md)). Use `delta()` for what follows the pointer, such as dragging, and `raw_delta()` for a camera that turns with the mouse. The unit of `raw_delta()` is that of the device, not pixels, so a game multiplies it by a sensitivity that the player can set.

## What is under the mouse

The resource `CameraView` tells how the active camera showed the world in the last picture, which is what the player sees while the frame runs ([REQ-RND-042](../requirements/rendering/REQ-RND-042.md)). Its `ray` is everything that is seen at a point of the window, with and without perspective. Touches have their positions in the same pixels.

```rust,no_run
use vibe_engine::prelude::*;

/// Tells which point of the ground is clicked.
fn walk_to(mouse: Res<Mouse>, view: OptionalRes<CameraView>) {
    let Some(view) = view.get().filter(|_| mouse.just_pressed(MouseButton::Left)) else {
        return;
    };
    if let Some(goal) = view.ray(mouse.position()).meets_plane(Vec3::ZERO, Vec3::Y) {
        println!("walk to {goal}");
    }
}
```

| Method | Returns |
|---|---|
| `ray(point)` | The ray that is seen at a point of the window. It starts at the near plane of the camera |
| `point_of(world)` | Where a point of the world is in the window, in pixels. `None` when it is behind the camera or nearer than the camera draws. It can be outside the window |
| `corner()` | Where the top left corner of the picture is in the window: (0, 0), unless the picture is a [view of a fixed size](../rendering/sprites.md#a-view-of-a-fixed-size) with a border around it |
| `size()` | The size of the picture in pixels of the window. The picture covers the window from `corner()` to `corner() + size()` |

`Ray::meets_plane(point, normal)` gives the point where the ray meets a plane: `Vec3::ZERO, Vec3::Y` for the ground, `Vec3::ZERO, Vec3::Z` for a game in the plane of X and Y. `None` means that the ray does not meet it. To find a body, give `ray.origin` and `ray.direction` to `PhysicsWorld::ray_cast` ([Physics](physics.md)).

There is no `CameraView` before the first picture and while no camera is active, so a system takes it as `OptionalRes`. For another camera or another size, make one with `CameraView::new`, and with `shown_at(corner, factor)` for a picture that is shown at a place of the window and larger or smaller. A program without a window puts the size of its window into the world, as `ScreenSize`; with a fixed view in its `RenderConfigResource`, the view is found from both.

## Input that a menu takes

A menu that is shown takes the keys and the mouse buttons that it uses, so that the game does not also act on them ([REQ-UI-004](../requirements/ui/REQ-UI-004.md)). `Keyboard::take(key)` and `Mouse::take(button)` keep one key or button, `take_all()` keeps all of them, and for the mouse also the motion and the wheel. Until the end of the frame, a taken key or button reads as up, not pressed and not released, and a taken delta as zero. The position of the pointer is not taken. `is_taken` tells whether something took it. Named actions read these states, so they follow.

The menu system takes input in the phase `Input`, in the group `MenuInput` ([User Interface](ui.md)). A system of a game that gives its own keys to the menus, as `MenuCommand`s, goes into the group `MenuControls`, which runs before it ([REQ-UI-009](../requirements/ui/REQ-UI-009.md)). Another system of that phase that has to see the input under a menu runs `.before(MenuInput)`.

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

## Gamepads

`Gamepads` holds every gamepad that is connected ([REQ-INPUT-021](../requirements/input/REQ-INPUT-021.md)). A gamepad can be plugged in and removed while the game runs. `in_hand()` gives the one that was used last, which is what a game with one player wants.

```rust,no_run
use vibe_engine::input::{GamepadButton, Gamepads, Stick};
use vibe_engine::prelude::*;

fn drive(pads: Res<Gamepads>) {
    let Some(pad) = pads.in_hand() else {
        return;
    };
    let (steer, _) = pad.stick(Stick::Left);
    let (brake, throttle) = (pad.left_trigger(), pad.right_trigger());
    if pad.just_pressed(GamepadButton::Start) {
        println!("pause at {steer} {throttle} {brake}");
    }
}
```

| Method of `Gamepad` | Returns |
|---|---|
| `stick(Stick::Left)`, `stick(Stick::Right)` | Where the stick stands, x to the right and y up, never longer than 1 |
| `left_trigger()`, `right_trigger()` | How far the trigger is pulled, from 0 to 1 |
| `pressed(button)`, `just_pressed(button)`, `just_released(button)` | The state of a button, as for keys |
| `down()` | The buttons that are down |
| `raw(axis)` | A stick or a trigger as the device gave it |
| `id()` | Its number, the same for as long as it is connected |

A button is named by its place, not by what is printed on it: `South` is the lowest of the four under the right thumb, `Start` the small one right of the middle.

A stick that nobody touches does not stand exactly in its middle, so a part of its way does not count: 0.15 for a stick and 0.05 for a trigger, and the value grows from 0 after that ([REQ-INPUT-022](../requirements/input/REQ-INPUT-022.md)). `Gamepads::set_dead_zone` changes both, each between 0 and 1.

**A stick that is held when its gamepad is found reads 0 until it moves**, and so does a trigger: the system gives no value before. So 0 does not say that the stick stands in its middle. A game should not act on it as on a wish to go straight on: let the keys count while the stick reads 0, as a stick that nobody touches does, and before a start that depends on the steering, let the player move the stick once. After a load, after a recording and with the focus again, a stick or a trigger that is held through counts by the next step, and a button when it is pressed anew.

A gamepad that the engine does not know can have its buttons in other places or a stick turned round. `Gamepads::set_layout` puts that right with a `GamepadLayout`, which a game can keep with the settings of the player ([REQ-INPUT-023](../requirements/input/REQ-INPUT-023.md)). The log names every gamepad that is connected, and says once when none was found. On a gamepad that the engine does not know the triggers can be missing altogether, which a layout does not put right. A player can then name them in the environment variable `SDL_GAMECONTROLLERCONFIG`.

As the keys, a gamepad counts only while the window has the focus, and is in a [recording](#recording-and-playing-input). When a recording starts, every gamepad is let go, so a button that is held through it counts when it is pressed anew. Its end lets go of nothing. A program without a window reads no gamepad of the machine by itself; a test sends `WindowReport::Gamepad`, and the focus through an `InputGate`: a `WindowReport::Focused` that it sends as an event lets go of the keys, and not of a gamepad. A system reads `Gamepads`, not the reports: those of a gamepad do not come as events. `cargo run -p vibe-input --example gamepads` writes what the gamepads of the machine do. Gamepads are read on Linux, macOS and Windows. A program that builds `vibe-engine` without its feature `gamepad` opens none and does not build the library that reads them: its `Gamepads` then hold only what a recording plays and what a test sends. There are none yet in a browser, on phones and tablets, in named actions, in the menus of the engine, and in a game that the editor plays in its Viewport ([ADR-0238](../decisions/ADR-0238-gamepads-read-beside-the-window.md)).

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

`pressed`, `just_pressed` and `just_released` take the name and the three input resources. They are true when any of the buttons of the action is: a key, a mouse button or touch. A touch binding stands for any finger: pressed while one touches the screen, just pressed when one starts, just released when one ends. An action with a name that was not added is never pressed. `add_action` with a name that exists replaces its bindings; `remove_action` removes it, `get_bindings` gives them, and `is_empty` tells whether there is no action at all.

### Actions with a value

An action also has a value. `vector` gives it in two dimensions, x to the right and y up; `axis` gives its x. They take the same arguments as `pressed`.

| Binding | Made with | Value |
|---|---|---|
| A key, a mouse button, touch | `with_key`, `with_mouse_button`, `with_touch` | (1, 0) while it is down |
| Two keys | `with_axis(negative, positive)` | -1, 0 or 1 on x; 0 while both are down |
| Four keys | `with_vector(up, down, left, right)` | One key gives length 1; two keys at right angles give a diagonal of length 1, not 1.41 |
| The motion of the mouse | `with_mouse_motion(sensitivity)` | `Mouse::raw_delta` of the frame times the sensitivity, with y up. `InputBinding::MouseMotion` with `invert_y` turns y around |

The keys and buttons of one action are added, and a sum longer than 1 is shortened to 1, so W and the up arrow together are not faster than one of them ([REQ-INPUT-009](../requirements/input/REQ-INPUT-009.md)). The motion of the mouse is added after that, with no limit ([REQ-INPUT-010](../requirements/input/REQ-INPUT-010.md)). The keys of an axis or of four directions, and the motion of the mouse, give a value only: they do not make the action pressed.

```rust
use vibe_engine::input::{ActionBindings, InputPlugin};
use vibe_engine::prelude::*;

fn bind(mut actions: ResMut<InputActions>) {
    actions.add_action(
        "Move",
        ActionBindings::new()
            .with_vector(KeyCode::W, KeyCode::S, KeyCode::A, KeyCode::D)
            .with_vector(KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::ArrowLeft, KeyCode::ArrowRight),
    );
    // Radians for each unit of the mouse.
    actions.add_action("Look", ActionBindings::new().with_mouse_motion(0.002));
}

fn walk_and_look(actions: Res<InputActions>, keyboard: Res<Keyboard>, mouse: Res<Mouse>, touches: Res<Touches>) {
    let (right, forward) = actions.vector("Move", &keyboard, &mouse, &touches);
    let (yaw, pitch) = actions.vector("Look", &keyboard, &mouse, &touches);
    println!("walk {right} {forward}, turn {yaw} {pitch}");
}

let mut app = App::new();
app.add_plugin(InputPlugin);
app.add_startup_system(bind);
app.add_system(walk_and_look);
app.update();
```

The motion of the mouse in an action is that of one frame. Multiply a speed of walking by the time of the frame, but not the turn: the mouse moved that far in that frame.

### Bindings from a file

A player changes the bindings in a file, which the game reads over its own ([REQ-INPUT-012](../requirements/input/REQ-INPUT-012.md)). The file is JSON, because the game writes it, as every text file that a program writes ([ADR-0017](../decisions/ADR-0017-file-formats.md)). Each action has a list of bindings; each binding is written by its name in snake case, and keys and buttons by their names:

```json
{
  "actions": {
    "Jump": [{ "key": "Space" }, "touch"],
    "Look": [{ "mouse_motion": { "sensitivity": 0.002, "invert_y": false } }],
    "Move": [{ "vector": { "up": "W", "down": "S", "left": "A", "right": "D" } }],
    "Turn": [{ "axis": { "negative": "Q", "positive": "E" } }],
    "Use": [{ "key": "F" }, { "mouse_button": "Left" }, { "mouse_button": { "Other": 4 } }]
  }
}
```

| Method | Does |
|---|---|
| `apply_file(path)` | Each action that the file names gets the bindings of the file; the other actions keep those of the game. When the file is missing, or is not a file of bindings, nothing changes, the reason goes to the log (information for a missing file, a warning for a bad one) and is returned as a `BindingsError` |
| `write_file(path)` | Writes every action, the actions in the order of their names. A game can write its defaults for the player to change |
| `from_json(text)`, `to_json()` | The same, with the text |

A file is read whole or not at all: one bad binding leaves every action as the game set it. The game names the file and the folder; the engine gives it no ending of its own.

```rust,no_run
use vibe_engine::input::ActionBindings;
use vibe_engine::prelude::*;

let mut actions = InputActions::new();
actions.add_action("Jump", ActionBindings::new().with_key(KeyCode::Space));
// Missing on the first run: the game's bindings stay.
let _ = actions.apply_file("controls.json");
```

## Holding the cursor

A first-person game holds the cursor in the window and hides it, so that the mouse turns the camera as far as the player moves it, and a click does not land in another window. The resource `CursorGrab`, which every `App` has, does it ([REQ-INPUT-011](../requirements/input/REQ-INPUT-011.md)):

| Method | Does |
|---|---|
| `grab()` | Holds and hides the cursor. Does nothing while the window does not have the focus, and returns whether the cursor is held |
| `release()` | Frees and shows the cursor |
| `is_grabbed()` | Whether the cursor is held |
| `set_release_key(Some(key))` | A key whose press frees the cursor, such as `KeyCode::Escape`. There is none by default |
| `set_suspended(true)`, `is_suspended()` | Frees and shows the cursor for a while, and holds it again after if the game still asks. The engine does it while a menu takes the input |

The cursor is also freed when the window loses the focus, for example on Alt+Tab or Cmd+Tab. It is not held again by itself when the focus comes back: the game calls `grab` again, usually when the player clicks into the window.

While a menu takes the input, the cursor is free and `is_grabbed` is false, but what the game asked for is kept: when the menu is gone, the cursor is held again ([REQ-UI-004](../requirements/ui/REQ-UI-004.md)). A release key frees the cursor for good, so a game whose pause menu should give the hold back when it closes needs none.

```rust
use vibe_engine::prelude::*;

fn set_up(mut cursor: ResMut<CursorGrab>) {
    cursor.set_release_key(Some(KeyCode::Escape));
}

fn click_to_play(mouse: Res<Mouse>, keyboard: Res<Keyboard>, mut cursor: ResMut<CursorGrab>) {
    if mouse.just_pressed(MouseButton::Left) && !cursor.is_grabbed() {
        cursor.grab();
    }
    if keyboard.just_pressed(KeyCode::Escape) {
        println!("show the pause menu");
    }
}
```

In the phase `Input` the resource follows the focus and the release key from what the window reported, so every later system of the frame sees the same state. In the phase `Collect`, when the state changed, the window is told: it locks the cursor in place where it can (macOS, Wayland, the web), and keeps it inside the window where it cannot (Windows, X11). While it is held, and only then, the motion of the mouse is in `Mouse::raw_delta` and in actions of the motion of the mouse ([REQ-INPUT-018](../requirements/input/REQ-INPUT-018.md)); `Mouse::delta` and `Mouse::position` follow the hidden cursor, which may not move. When the window refuses to hold the cursor, the reason goes to the log and the cursor stays visible.

## Recording and playing input

A run of a game can be recorded and played again, so that a test plays a level the same way each time ([ADR-0031](../decisions/ADR-0031-recorded-input.md)). `InputPlugin` adds the resources `InputRecorder` and `InputPlayer`, and their systems at the very start of the phase `Input`, before the clock.

**Recording** ([REQ-INPUT-013](../requirements/input/REQ-INPUT-013.md)). From the first frame after `InputRecorder::start` until `stop`, each frame keeps the reports of input that its systems see: keys, mouse buttons, the pointer, the motion of the mouse itself, the wheel, touches and the focus, but not a new size of the window. Each recorded frame is one fixed step long (`FixedTime::step`, 1/60 s by default), whatever the clock of the machine says, so the phase `FixedStep` runs once in it. With a window, a frame that took less than a step waits for the rest, so the game runs at its real speed on a fast display; without one, no frame waits. After `stop`, the clock is as it was.

**The file** ([REQ-INPUT-014](../requirements/input/REQ-INPUT-014.md)). `InputRecording::write_file` writes JSON: the step in nanoseconds, the number of frames, and each frame that has input on a line of its own. Every number reads back to the same bits. The game or the test names the file; the engine gives it no ending.

```json
{
  "step_nanos": 16666666,
  "frame_count": 300,
  "frames": [
    {"frame":0,"input":[{"key":{"key":"W","pressed":true}}]},
    {"frame":12,"input":[{"raw_motion":{"x":3.5,"y":-1.0}},{"mouse_button":{"button":"Left","pressed":true}}]}
  ]
}
```

**Playing** ([REQ-INPUT-015](../requirements/input/REQ-INPUT-015.md), [REQ-INPUT-016](../requirements/input/REQ-INPUT-016.md)). `InputPlayer::play` or `play_file` plays a recording from the next frame on: the reports of frame n reach the systems in the n-th frame, and each frame is one step of the recording long. While it plays, the resource `InputSource` is `Recording`, and the window loop holds back what the keyboard, mouse and touch of the window report; a new size still gets through. `has_ended` is true from the frame that plays the last frame. In the frame after that, the window's input comes back, the keys, buttons and touches that the recording left down are released, and the clock and the fixed step are as they were. `stop` ends the playing early.

A playthrough test records nothing by hand: it plays a file that was recorded once, and checks the state at the end ([REQ-INPUT-017](../requirements/input/REQ-INPUT-017.md)):

```rust,no_run
use vibe_engine::prelude::*;

let mut app = Game::new().into_app();
app.world_mut()
    .resource_mut::<InputPlayer>()
    .play_file("tests/courtyard.json")
    .expect("a recording");
while !app.world().resource::<InputPlayer>().has_ended() {
    app.update();
}
// Check that the level was finished.
```

The same recording gives the same run when the game is the same: its levels, its systems and its bindings. A change of the game can make a recording miss, and then it is recorded again. A game that uses random numbers seeds them when the recording starts. Physics gives the same numbers only on processors of the same kind. On another kind a recording reaches the same steps of a level, which is what a playthrough test checks, not the same positions (REQ-INPUT-017, ADR-0031, "Processors of another kind").

### When loading takes a different number of frames

Use recording by game step ([REQ-INPUT-020](../requirements/input/REQ-INPUT-020.md)) when input must resume at the first playable frame of a level. Choose one of these for a run.

- Record with `InputRecorder::start_with_loads()`. Take the recording with `stop()`.
- Read it with `InputRecording::read_file(path)` and pass it to `InputPlayer::play_with_loads(recording)`. Ordinary playback refuses this format.

Call `loads().request("camp")` on the recorder or player before the next step, even for an instant load. Keep the returned visit with that request. When every part of the level can accept input, call `loads().ready(&visit)`. For an error or Quit call `loads().fail(&visit, "cancelled")`. Check `loads().failure()` before checking for a successful end. An interrupted recording with a trailing wait cannot play. `InputRecording::write_file` refuses a recording whose declared load did not finish, returning `RecordingError::Invalid` with the destination and step before it creates or replaces the file.

Keep updating the app. When `loads().loading_input()` gives `Some(reports)`, handle those reports in the loading view and skip gameplay updates. Fixed systems do not run on these frames. Spawn the same set of presentation objects in the same order for each visit, whatever the length of the wait. Insert any resources they need before the first wait. Losing focus or pressing the release key still frees the cursor. A key held from the menu must be released before pressing it in the level. A windowless runner feeds live reports through `InputGate::admit`. Sending game events directly bypasses the window gate.

Version 2 saves the destination, visit number and next step for each wait ([ADR-0150](../decisions/ADR-0150-input-across-loads.md)).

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

Whether a recorded frame waits for its time with a real window is checked by hand. What a real gamepad gives is checked by hand, not by a test in the checks. There is no text input in the characters that the keyboard layout gives, no binding of an action to the wheel or to a combination of keys, and no processor of a value of a named action beyond the sensitivity and the inverted y of the mouse. The dead zone of a gamepad is one of `Gamepads`, not of an action. Whether a real window holds the cursor is checked by hand, not by a test.
