# Scene Management Implementation Plan

> **Historical record.** The steps and file paths implement the first phase of the [old scene proposal](scene-management-requirements.md).
> See [how the editor handles unsaved changes today](../../docs/editor/projects-and-scenes.md#unsaved-changes). [Archive index](README.md)

## Overview

This plan implements Phase 1 (Essential Workflow) from the requirements document, establishing a proper scene management workflow in the Vibe Editor.

---

## Phase 1: Unsaved Changes Protection

**Goal:** Never lose work without explicit user confirmation.

### Task 1.1: Create Confirmation Dialog Widget

**File:** `crates/vibe-editor/src/dialogs/confirm_save.rs` (new)

Create a modal dialog for save confirmation:

```rust
pub struct ConfirmSaveDialog {
    visible: bool,
    scene_name: String,
    pending_action: Option<PendingAction>,
    result: Option<ConfirmSaveResult>,
}

pub enum PendingAction {
    NewScene,
    OpenScene(PathBuf),
    OpenProject(PathBuf),
    CloseEditor,
}

pub enum ConfirmSaveResult {
    Save,      // Save then proceed
    DontSave,  // Discard and proceed
    Cancel,    // Abort operation
}
```

**UI Layout:**
```
┌─────────────────────────────────────────┐
│  Save Changes?                      [X] │
├─────────────────────────────────────────┤
│                                         │
│  "Scene Name" has unsaved changes.      │
│  Do you want to save before continuing? │
│                                         │
│     [Save]  [Don't Save]  [Cancel]      │
│                                         │
└─────────────────────────────────────────┘
```

### Task 1.2: Integrate Dialog into EditorApp

**File:** `crates/vibe-editor/src/app/mod.rs`

Add field:
```rust
confirm_save_dialog: ConfirmSaveDialog,
```

### Task 1.3: Add Confirmation Check to Scene Operations

**File:** `crates/vibe-editor/src/app/scene_ops.rs`

Modify these methods to check dirty state and show dialog:
- `new_scene()` → check before creating new
- `open_scene()` → check before opening
- Handle dialog result with deferred action

### Task 1.4: Add Exit Confirmation

**File:** `crates/vibe-editor/src/app/window_events.rs`

Modify close request handling:
- Check if scene is dirty
- If dirty: show dialog, defer close
- If clean or "Don't Save": proceed with close

---

## Phase 2: Proper Scene Naming

**Goal:** New scenes have meaningful, unique names.

### Task 2.1: Add Untitled Scene Counter

**File:** `crates/vibe-editor/src/app/mod.rs`

Add field:
```rust
untitled_scene_counter: u32,
```

Initialize to 0, increment each time a new untitled scene is created.

### Task 2.2: Update New Scene Creation

**File:** `crates/vibe-editor/src/state/mod.rs`

Modify `new_scene()` to accept a name parameter:
```rust
pub fn new_scene(&mut self, name: String) {
    self.scene = Some(SceneDocument::new_with_name(name));
    self.scene_path = None;
    self.dirty = true; // New scenes need saving
    self.selection.clear();
}
```

### Task 2.3: Update SceneDocument Construction

**File:** `crates/vibe-scene/src/document.rs`

Add method:
```rust
pub fn new_with_name(name: impl Into<String>) -> Self {
    Self {
        id: Uuid::new_v4(),
        name: name.into(),
        description: None,
        entities: Vec::new(),
        metadata: HashMap::new(),
    }
}
```

### Task 2.4: Generate Scene Name in EditorApp

**File:** `crates/vibe-editor/src/app/scene_ops.rs`

```rust
fn generate_untitled_name(&mut self) -> String {
    self.untitled_scene_counter += 1;
    if self.untitled_scene_counter == 1 {
        "Untitled Scene".to_string()
    } else {
        format!("Untitled Scene {}", self.untitled_scene_counter)
    }
}
```

---

## Phase 3: Default Scene Content

**Goal:** New scenes have useful default entities.

### Task 3.1: Create Default Scene Template

**File:** `crates/vibe-editor/src/app/scene_ops.rs`

Add method to populate new scene with defaults:
```rust
fn create_default_scene_content(&mut self) {
    let scene = self.state.scene_mut().expect("Scene must exist");

    // Add default camera
    scene.entities.push(EntityData {
        id: Uuid::new_v4(),
        name: "Main Camera".to_string(),
        parent: None,
        transform: Transform {
            position: Vec3::new(0.0, 5.0, -10.0),
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        },
        components: /* camera component data */,
        enabled: true,
        tags: vec![],
    });

    // Add directional light (sun)
    scene.entities.push(EntityData {
        id: Uuid::new_v4(),
        name: "Directional Light".to_string(),
        parent: None,
        transform: Transform::from_rotation(
            Quat::from_euler(EulerRot::XYZ, -0.5, 0.5, 0.0)
        ),
        components: /* directional light data */,
        enabled: true,
        tags: vec![],
    });
}
```

### Task 3.2: Call Default Content on New Scene

Update `new_scene()` to call `create_default_scene_content()`.

---

## Phase 4: Project Integration

**Goal:** Projects always have a usable scene.

### Task 4.1: Create Default Scene on Project Creation

**File:** `crates/vibe-editor/src/app/project_ops.rs`

In `ProjectState::create()`:
1. Create `Content/Scenes/` directory
2. Create `Main.scene.json` with default content
3. Update `vibe.project.toml` to set `default_scene = "Scenes/Main.scene.json"`

### Task 4.2: Auto-Create Scene When Opening Project Without Default

**File:** `crates/vibe-editor/src/app/project_state.rs`

In `open_project()`, after loading project:
```rust
// If no default scene, create one
if self.state.scene().is_none() {
    self.new_scene(); // Creates untitled scene with defaults
    self.log_to_console(LogLevel::Info, "Created new scene for project");
}
```

### Task 4.3: Update Window Title Logic

**File:** `crates/vibe-editor/src/app/input.rs`

Ensure window title always shows meaningful info:
- Project only: `Vibe Editor - ProjectName`
- Project + unsaved new scene: `Vibe Editor - ProjectName - Untitled Scene*`
- Project + saved scene: `Vibe Editor - ProjectName - SceneName`

---

## Phase 5: Scene Browser Integration

**Goal:** Double-click scenes in Asset Browser to open them.

### Task 5.1: Handle Scene File Double-Click

**File:** `crates/vibe-editor/src/app/panel_sync.rs`

In asset browser event handling:
```rust
AssetBrowserEvent::Opened { path, asset_type } => {
    if matches!(asset_type, AssetType::Scene) {
        // Check for unsaved changes first
        if self.state.is_dirty() {
            self.show_confirm_save_dialog(PendingAction::OpenScene(path));
        } else {
            self.open_scene(&path.to_string_lossy());
        }
    }
}
```

### Task 5.2: Update Asset Type Detection

Ensure `.scene.json` files are detected as `AssetType::Scene`.

---

## Phase 6: Console Feedback

**Goal:** Clear feedback for all scene operations.

### Task 6.1: Add Logging to Scene Operations

**File:** `crates/vibe-editor/src/app/scene_ops.rs`

Add console logging:
```rust
// In new_scene()
self.log_to_console(LogLevel::Info, &format!("Created new scene: {}", name));

// In open_scene()
self.log_to_console(LogLevel::Info, &format!("Opened scene: {} ({})", scene_name, path));

// In save_scene()
self.log_to_console(LogLevel::Info, &format!("Saved scene: {}", scene_name));
```

---

## File Changes Summary

| File | Change Type | Description |
|------|-------------|-------------|
| `dialogs/confirm_save.rs` | New | Save confirmation dialog |
| `dialogs/mod.rs` | Modify | Export new dialog |
| `app/mod.rs` | Modify | Add dialog + counter fields |
| `app/scene_ops.rs` | Modify | Confirmation checks, default content, naming |
| `app/project_ops.rs` | Modify | Default scene on project create |
| `app/project_state.rs` | Modify | Auto-create scene on project open |
| `app/window_events.rs` | Modify | Exit confirmation |
| `app/panel_sync.rs` | Modify | Scene double-click handling |
| `app/input.rs` | Modify | Window title updates |
| `state/mod.rs` | Modify | Accept name in new_scene |
| `vibe-scene/document.rs` | Modify | Add new_with_name constructor |

---

## Testing Checklist

### Manual Tests

- [ ] New project creates Main.scene.json with camera + light
- [ ] Opening project without default scene creates untitled scene
- [ ] New scenes are named "Untitled Scene", "Untitled Scene 2", etc.
- [ ] Dirty indicator (*) appears after any edit
- [ ] File → New Scene with dirty scene shows confirmation
- [ ] File → Open Scene with dirty scene shows confirmation
- [ ] File → Open Project with dirty scene shows confirmation
- [ ] Closing editor with dirty scene shows confirmation
- [ ] "Save" in dialog saves then proceeds
- [ ] "Don't Save" discards and proceeds
- [ ] "Cancel" aborts the operation
- [ ] Double-clicking .scene.json in Asset Browser opens it
- [ ] Console shows scene operation messages

### Integration Tests

- [ ] Project creation creates valid default scene file
- [ ] Default scene loads correctly on project open
- [ ] Scene save/load roundtrip preserves all data

---

## Implementation Order

```
Phase 1 (Protection) ──→ Phase 2 (Naming) ──→ Phase 3 (Defaults)
         │                                           │
         └───────────────────────────────────────────┘
                              │
                              ▼
                    Phase 4 (Project Integration)
                              │
                              ▼
                    Phase 5 (Asset Browser)
                              │
                              ▼
                    Phase 6 (Console Feedback)
```

**Estimated Files:** 11 files modified/created
**Dependencies:** Phases 1-3 can be parallelized, 4-6 are sequential

---

## Verification

After implementation:

1. **Run tests:**
   ```bash
   cargo test --package vibe-editor
   cargo test --package vibe-scene
   ```

2. **Manual verification:**
   ```bash
   cargo run --package vibe-editor
   ```
   - Create new project → should have Main scene with camera + light
   - Create new scene → should be "Untitled Scene"
   - Edit something → should show * in title
   - Try to close → should show confirmation dialog

3. **No regressions:**
   - Existing scene save/load works
   - Asset browser still functional
   - Project system intact
