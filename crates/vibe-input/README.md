# vibe-input

The state of the keyboard, the mouse and touch for the Vibe game engine.

## What it offers

| Type | What it is |
|------|------------|
| `Keyboard` | Resource: which keys are down, went down or went up in this frame |
| `Mouse` | Resource: the pointer position and movement, the wheel, the buttons |
| `Touches` | Resource: the fingers on the screen, each a `Touch` with an id, a position and a phase |
| `InputActions` | Resource: names mapped to keys, mouse buttons, touch and the motion of the mouse, so that a game asks for "Jump" or for the value of "Move". Read from and written to a file of bindings in JSON |
| `ActionBindings` | The bindings of one name: buttons, two keys of an axis, four keys of a vector, the motion of the mouse times a sensitivity |
| `CursorGrab` | Resource of `vibe-core`, given here too: holds and hides the cursor in the window for a camera that turns with the mouse |
| `InputRecorder` | Resource: records the input of a run frame by frame, each frame one fixed step long, into an `InputRecording` |
| `InputPlayer` | Resource: plays an `InputRecording` in place of the devices of the window, one fixed step for each frame, and says when it has ended |
| `InputRecording` | The input of a run, frame by frame, and the step; written to and read from a file in JSON |
| `InputPlugin` | Adds the six resources, the systems that write the first three in each frame, and those of the recorder and the player |

`KeyCode`, `MouseButton`, `TouchPhase` and `WindowReport` are the types of `vibe-core`, re-exported here. There is no support for gamepads.

`InputPlugin` adds the systems to the phase `Input`. They read what the window reported (`vibe_core::WindowReport`) and write the resources, so every later system of a frame sees the same state. A `Game` and the default plugins of the engine add the plugin. A test sends reports by hand and reads the same state as a game with a window.

## Example

```rust
use vibe_core::ecs::{Res, ResMut};
use vibe_core::App;
use vibe_input::{
    ActionBindings, InputActions, InputPlugin, KeyCode, Keyboard, Mouse, MouseButton, Touches,
};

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
    if keyboard.pressed(KeyCode::W) {
        println!("forward");
    }
}

let mut app = App::new();
app.add_plugin(InputPlugin);
app.add_startup_system(bind);
app.add_system(jump);
app.update();
```

`InputActions` has `pressed`, `just_pressed` and `just_released` for the buttons of an action, `axis` and `vector` for its value, and `apply_file` and `write_file` for a file of bindings. `Keyboard` and `Mouse` have `pressed`, `just_pressed` and `just_released`. `Mouse` also has `position`, `delta` (how far the pointer moved), `raw_delta` (how far the mouse itself moved, also while the pointer is held in place) and `scroll`. `Touches` has `iter`, `get`, `first`, `is_touching`, `just_started` and `just_ended`. "Just pressed" and "just released" hold for one frame; a quick tap is both in the same frame.

## Documentation

[Input](../../docs/systems/input.md) in the book describes every method, actions with a value, the file of bindings, holding the cursor, the fly camera and the known limits.

## License

MIT License - see LICENSE file in repository root.
