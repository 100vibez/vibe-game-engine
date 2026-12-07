# vibe-input

Input handling for the Vibe game engine.

## Overview

`vibe-input` provides unified input handling:

- **Keyboard** - Key states with press/release detection
- **Mouse** - Position, movement, buttons, scroll
- **Touch** - Multi-touch support with phases
- **Actions** - Abstract input bindings

## Features

### Resources

| Resource | Description |
|----------|-------------|
| `Keyboard` | Keyboard key states |
| `Mouse` | Mouse position and buttons |
| `Touches` | Active touch points |
| `InputActions` | Named action bindings |

`InputPlugin` adds these resources, and the systems of the phase `Input` that write the first three in each frame from what the window reported (`vibe_core::WindowReport`). A `Game` and the default plugins of the engine add the plugin. A test sends reports by hand and reads the same state as a game with a window.

## Usage

### Keyboard Input

```rust
fn player_movement(keyboard: Res<Keyboard>, mut query: Query<&mut Transform, With<Player>>) {
    for mut transform in &mut query {
        // Check if key is currently held
        if keyboard.pressed(KeyCode::KeyW) {
            transform.position.z -= 0.1;
        }
        if keyboard.pressed(KeyCode::KeyS) {
            transform.position.z += 0.1;
        }

        // Check if key was just pressed this frame
        if keyboard.just_pressed(KeyCode::Space) {
            // Jump!
        }

        // Check if key was just released
        if keyboard.just_released(KeyCode::ShiftLeft) {
            // Stop sprinting
        }
    }
}
```

### Mouse Input

```rust
fn camera_look(mouse: Res<Mouse>, mut query: Query<&mut Transform, With<Camera>>) {
    // Get mouse position (pixels)
    let pos = mouse.position();

    // Get mouse movement since last frame
    let delta = mouse.delta();

    // Check mouse buttons
    if mouse.pressed(MouseButton::Left) {
        // Rotate camera
        for mut transform in &mut query {
            transform.rotation *= Quat::from_rotation_y(-delta.x * 0.01);
        }
    }

    // Scroll wheel
    let scroll = mouse.scroll_delta();
    if scroll.y != 0.0 {
        // Zoom in/out
    }
}
```

### Touch Input

```rust
fn touch_handler(touches: Res<Touches>) {
    // Iterate all active touches
    for touch in touches.iter() {
        match touch.phase {
            TouchPhase::Started => {
                println!("Touch started at {:?}", touch.position);
            }
            TouchPhase::Moved => {
                println!("Touch moved to {:?}", touch.position);
            }
            TouchPhase::Ended => {
                println!("Touch ended at {:?}", touch.position);
            }
            TouchPhase::Cancelled => {
                println!("Touch cancelled");
            }
        }
    }

    // Get specific touch by ID
    if let Some(touch) = touches.get(0) {
        // First touch point
    }

    // Check touch count for gestures
    if touches.len() == 2 {
        // Pinch/zoom gesture
    }
}
```

### Input Actions

Define abstract actions that can be bound to multiple inputs:

```rust
fn setup_input(mut actions: ResMut<InputActions>) {
    // Bind multiple keys to one action
    actions.bind("move_forward", KeyCode::KeyW);
    actions.bind("move_forward", KeyCode::ArrowUp);

    actions.bind("move_back", KeyCode::KeyS);
    actions.bind("move_back", KeyCode::ArrowDown);

    actions.bind("jump", KeyCode::Space);
    actions.bind("attack", MouseButton::Left);
}

fn player_update(actions: Res<InputActions>) {
    if actions.pressed("move_forward") {
        // Move forward (W or Up arrow)
    }

    if actions.just_pressed("jump") {
        // Jump (Space)
    }
}
```

## Key Codes

Common key codes:

```rust
// Letters
KeyCode::KeyA, KeyCode::KeyB, ..., KeyCode::KeyZ

// Numbers
KeyCode::Digit0, KeyCode::Digit1, ..., KeyCode::Digit9

// Arrows
KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::ArrowLeft, KeyCode::ArrowRight

// Modifiers
KeyCode::ShiftLeft, KeyCode::ShiftRight
KeyCode::ControlLeft, KeyCode::ControlRight
KeyCode::AltLeft, KeyCode::AltRight

// Function keys
KeyCode::F1, KeyCode::F2, ..., KeyCode::F12

// Special
KeyCode::Space, KeyCode::Enter, KeyCode::Escape
KeyCode::Backspace, KeyCode::Tab
```

## Mouse Buttons

```rust
MouseButton::Left
MouseButton::Right
MouseButton::Middle
MouseButton::Back
MouseButton::Forward
```

## Best Practices

### 1. Use Delta Time for Movement

```rust
fn movement(time: Res<Time>, keyboard: Res<Keyboard>, mut query: Query<&mut Transform>) {
    let dt = time.delta_seconds();
    let speed = 5.0;

    for mut transform in &mut query {
        if keyboard.pressed(KeyCode::KeyW) {
            transform.position.z -= speed * dt;  // Frame-rate independent
        }
    }
}
```

### 2. Use Actions for Rebindable Controls

```rust
// Good: uses actions
if actions.pressed("jump") { }

// Avoid: hardcoded keys
if keyboard.pressed(KeyCode::Space) { }
```

### 3. Handle Touch as Click Fallback

```rust
fn interact(mouse: Res<Mouse>, touches: Res<Touches>) {
    let clicked = mouse.just_pressed(MouseButton::Left)
        || touches.iter().any(|t| t.phase == TouchPhase::Started);

    if clicked {
        // Handle interaction
    }
}
```

## Platform Notes

### Web

Keyboard events require canvas focus. Touch events work automatically.

### Mobile

- No keyboard (use on-screen controls)
- Touch is primary input
- Consider gesture recognition

### Desktop

- Full keyboard support
- Mouse with scroll wheel
- Touch on touchscreen devices

## Dependencies

- `winit` - Window events
- `bevy_ecs` - Resource storage
- `vibe-core` - Core types

## License

MIT License - see LICENSE file in repository root.
