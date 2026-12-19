# vibe-input

Use `InputPlugin` to turn window reports into keyboard, mouse and touch state
during the input phase. Systems later in the frame see the same state.

## Bind a jump action

Bind a single action to several devices with `InputActions`. Use `just_pressed`
for a jump that should trigger once and `pressed` for movement that continues
while the key is held. This example runs one frame without a window.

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

See [Input](https://docs-next.vibe-engine.com/systems/input) for axes, JSON
bindings, cursor control and how to record and replay input with `InputRecorder`
and `InputPlayer`.

## License

MIT License - see LICENSE file in repository root.
