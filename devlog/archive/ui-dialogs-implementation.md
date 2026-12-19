# Phase G: Dialog System

> **Historical record.** These dialogs used the retired `vibe-ui` toolkit.
> See [Projects and Scenes](../../docs/editor/projects-and-scenes.md) for the workflow in the egui editor. [Archive index](README.md)

**Status:** ✅ Complete
**Priority:** High
**Completed:** January 2026

---

## Overview

Modal dialog system for the Vibe Editor, enabling user interactions like project creation, confirmations, alerts, and custom forms.

## Implementation Summary

All phases complete:

| Component | File | Status |
|-----------|------|--------|
| Dialog widget | `vibe-ui/src/widgets/dialog.rs` | ✅ Complete |
| DialogManager | `vibe-ui/src/widgets/dialog_manager.rs` | ✅ Complete |
| CreateProjectDialog | `vibe-editor/src/dialogs/create_project.rs` | ✅ Complete |

**Features implemented:**
- Modal dialogs with backdrop dimming
- Draggable by title bar
- Keyboard shortcuts (Escape to cancel, Enter to confirm)
- Builder API for configuration
- DialogResult state machine
- Text input fields with cursor editing
- CharInput event routing

## Goals

1. **Modal dialogs** - Block background UI interaction while open
2. **Draggable windows** - Reposition dialogs by dragging title bar
3. **Keyboard support** - Escape to cancel, Enter to confirm, Tab for focus
4. **Reusable framework** - Support various dialog types (alert, confirm, custom)
5. **First use case** - Create/Load Project dialog

---

## Architecture

### Design Decision: Dialog as Widget + DialogManager

The system follows established patterns from Popup and MenuBar widgets:

- **Dialog widget** - Renders via `draw_overlay()` method to overlay draw list
- **DialogManager** - Coordinates lifecycle, ensures modal behavior
- **Two-pass rendering** - Backdrop + dialog rendered after main UI

### Why This Approach

| Alternative | Pros | Cons |
|-------------|------|------|
| Dialog as Widget | Fits existing architecture, reuses patterns | Requires overlay integration |
| Separate system | Clean separation | More integration work, duplicates code |
| Pure overlay | Simple rendering | No widget tree for content |

**Chosen:** Dialog as Widget - leverages existing Popup/Menu patterns, allows any widget as content.

---

## Data Structures

### DialogResult

```rust
/// Result of a dialog action
#[derive(Debug, Clone, PartialEq)]
pub enum DialogResult {
    /// Dialog confirmed (OK, Yes, etc.)
    Confirmed,
    /// Dialog cancelled (Cancel, No, Close)
    Cancelled,
    /// Custom button clicked
    Custom(String),
    /// Dialog still open (no result yet)
    Pending,
}
```

### DialogButton

```rust
/// Button configuration for dialogs
#[derive(Debug, Clone)]
pub struct DialogButton {
    /// Button ID (for result matching)
    pub id: String,
    /// Display label
    pub label: String,
    /// Whether this is the primary/default button
    pub primary: bool,
    /// Whether pressing Enter activates this button
    pub is_confirm: bool,
    /// Whether pressing Escape activates this button
    pub is_cancel: bool,
}
```

Helper constructors:
- `DialogButton::ok()` - OK button with Enter binding
- `DialogButton::cancel()` - Cancel button with Escape binding
- `DialogButton::custom(id, label)` - Custom button

### Dialog Widget

```rust
pub struct Dialog {
    base: WidgetBase,

    // Configuration
    title: String,
    content: Option<WidgetHandle>,
    buttons: Vec<DialogButton>,

    // State
    is_visible: bool,
    position: Vec2,
    size: Size,
    dragging: bool,
    drag_offset: Vec2,
    result: DialogResult,
    hovered_button: Option<usize>,
    pressed_button: Option<usize>,

    // Appearance
    title_bar_height: f32,      // Default: 28.0
    button_area_height: f32,    // Default: 48.0
    background: Option<Color>,
    title_bar_color: Option<Color>,
    border_color: Option<Color>,
    show_backdrop: bool,        // Default: true
    backdrop_color: Color,      // Default: black @ 50% alpha
    shadow_offset: Vec2,        // Default: (4, 4)
    padding: f32,               // Default: 16.0
    button_spacing: f32,        // Default: 8.0
}
```

### DialogManager

```rust
/// Manages dialog lifecycle and modal behavior
pub struct DialogManager {
    /// Stack of active dialogs (supports nested dialogs)
    dialog_stack: Vec<WidgetHandle>,
    /// Pending dialog to show (deferred to next frame)
    pending_show: Option<WidgetHandle>,
}
```

---

## Rendering Approach

### Two-Pass Overlay System

Following the established MenuBar pattern:

1. **Main pass** - Regular widget tree renders
2. **Overlay pass** - Dialogs render to `overlay_draw_list`

### Draw Order (within dialog)

1. Backdrop (fullscreen semi-transparent)
2. Shadow (offset behind dialog)
3. Background (rounded rect)
4. Title bar (with title text, optional close button)
5. Content area (delegated to content widget)
6. Button area (action buttons)
7. Border (outline)

### Integration Point

```rust
// In panel_sync.rs or dialog_sync.rs
pub fn draw_dialog_overlay(&mut self) {
    if let Some(active) = self.dialog_manager.active_dialog() {
        let theme = self.ui.theme().clone();
        let screen_size = self.ui.size();
        let mut ctx = DrawContext::new(&mut self.overlay_draw_list, &theme);

        if let Some(dialog) = self.ui.get::<Dialog>(active) {
            dialog.draw_overlay(&mut ctx, screen_size);
        }
    }
}
```

---

## Event Handling

### Modal Behavior

When a dialog is visible, it **consumes ALL events** to prevent background interaction:

```rust
pub fn handle_event_at(&mut self, event: &UiEvent, ...) -> bool {
    if !self.is_visible {
        return false;
    }

    // All events consumed when dialog is open
    match event {
        UiEvent::MouseButton { .. } => { /* handle */ true }
        UiEvent::MouseMove { .. } => { /* handle */ true }
        UiEvent::KeyDown { .. } => { /* handle */ true }
        _ => true  // Consume everything
    }
}
```

### Keyboard Shortcuts

| Key | Action |
|-----|--------|
| Escape | Activate cancel button (if any) |
| Enter | Activate confirm button (if any) |
| Tab | Cycle focus within dialog |
| Shift+Tab | Reverse cycle focus |

### Title Bar Dragging

- Mouse down on title bar starts drag
- Track offset from mouse to dialog position
- Mouse move updates position
- Clamp to screen bounds
- Mouse up ends drag

### Focus Trapping

Focus must remain within the dialog:
- Tab cycles through: content focusables → buttons → back to content
- Focus cannot escape to background widgets

---

## Builder API

```rust
// Simple confirm dialog
let dialog = Dialog::new("Confirm Delete")
    .with_size(300.0, 150.0)
    .with_button(DialogButton::ok().with_label("Delete"))
    .with_button(DialogButton::cancel());

// Custom dialog with content
let content = Container::new().with_layout(...);
let content_handle = ui.add_widget(content);

let dialog = Dialog::new("Create New Project")
    .with_content(content_handle)
    .with_size(450.0, 300.0)
    .with_button(DialogButton::custom("create", "Create").with_primary(true))
    .with_button(DialogButton::cancel())
    .with_backdrop(true)
    .centered();
```

---

## Implementation Phases

### Phase G.1: Core Dialog Widget ✅

**File:** `crates/vibe-ui/src/widgets/dialog.rs`

| Feature | Description | Status |
|---------|-------------|--------|
| Dialog struct | All fields as specified above | ✅ |
| DialogResult enum | Confirmed, Cancelled, Custom, Pending | ✅ |
| DialogButton struct | With helper constructors | ✅ |
| Builder methods | with_title, with_content, with_size, with_button, etc. | ✅ |
| Basic rendering | draw_overlay() with backdrop, shadow, background | ✅ |
| Title bar | Render title text, handle drag start | ✅ |

### Phase G.2: Event Handling ✅

| Feature | Description | Status |
|---------|-------------|--------|
| Modal blocking | Consume all events when visible | ✅ |
| Title bar drag | Full drag-to-move implementation | ✅ |
| Button clicks | Hover/press states, click detection | ✅ |
| Keyboard shortcuts | Escape, Enter handling | ✅ |
| Result management | Set result on button click/keyboard | ✅ |

### Phase G.3: DialogManager ✅

**File:** `crates/vibe-ui/src/widgets/dialog_manager.rs`

| Feature | Description | Status |
|---------|-------------|--------|
| Dialog stack | Support nested dialogs | ✅ |
| show()/close_top() | Lifecycle management | ✅ |
| handle_event() | Route events to active dialog | ✅ |
| active_dialog() | Get current dialog handle | ✅ |

### Phase G.4: Editor Integration ✅

**Modified:** `crates/vibe-editor/src/app/mod.rs`

| Feature | Description | Status |
|---------|-------------|--------|
| dialog_manager field | Add to EditorApp | ✅ |
| Event routing | Dialog → Menu → UI order | ✅ |
| Overlay rendering | draw_dialog_overlay() | ✅ |

### Phase G.5: Create Project Dialog ✅

**File:** `crates/vibe-editor/src/dialogs/create_project.rs`

| Feature | Description | Status |
|---------|-------------|--------|
| Project name input | Custom InputField with cursor | ✅ |
| Project path input | Default to Documents/home dir | ✅ |
| Create button | Primary action | ✅ |
| Cancel button | Secondary action | ✅ |
| CharInput handling | Text editing support | ✅ |

---

## File Structure

```
crates/vibe-ui/src/widgets/
    dialog.rs           # NEW: Dialog widget
    dialog_manager.rs   # NEW: DialogManager
    mod.rs              # MODIFY: export dialog, dialog_manager

crates/vibe-ui/src/
    lib.rs              # MODIFY: export Dialog, DialogManager, DialogResult

crates/vibe-editor/src/app/
    dialog_sync.rs      # NEW: Dialog overlay drawing
    mod.rs              # MODIFY: add dialog_manager, event routing
```

---

## Testing Strategy

### Unit Tests

- Dialog builder methods
- DialogResult state transitions
- DialogButton constructors
- Position/size calculations
- Screen bounds clamping

### Integration Tests

- Modal event blocking
- Keyboard shortcuts
- Focus trapping
- Drag behavior
- Button click handling

### Manual Testing

- Open dialog, verify backdrop
- Drag by title bar
- Click buttons
- Press Escape/Enter
- Tab through elements
- Resize window with dialog open

---

## Success Criteria

1. Dialog renders centered with backdrop
2. Title bar drag repositions dialog
3. Buttons show hover/press states
4. Escape closes dialog with Cancelled result
5. Enter activates confirm button
6. Background UI is not interactive while dialog open
7. Create Project dialog fully functional

---

## Dependencies

- Existing: vibe-ui widget system, overlay rendering
- No new external dependencies required

---

*Created: January 2026*
*Completed: January 2026*
