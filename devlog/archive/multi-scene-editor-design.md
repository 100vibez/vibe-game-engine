# Multi-Scene Editor Design

> **Historical record.** This proposal describes the transition from a single scene to several open scenes.
> See [how scene tabs work today](../../docs/editor/projects-and-scenes.md#scenes) and [their requirement](../../docs/requirements/editor/REQ-EDITOR-036.md). [Archive index](README.md)

## The Problem

The current editor treats scenes as single-document:
- `EditorState.scene: Option<SceneDocument>` - only ONE scene
- `EditorState.dirty: bool` - single dirty flag
- `EditorState.selection: Vec<Uuid>` - single selection
- `CommandHistory` - single undo stack

**This doesn't match how games work:**
- Projects have MANY scenes (levels, menus, cutscenes)
- Developers switch between scenes frequently
- Each scene has independent state (selection, edits, camera view)
- The project defines a default/startup scene

---

## Requirements

### R1: Project Contains Multiple Scenes
- Scenes stored in `Content/Scenes/*.scene.json`
- Project config (`vibe.project.toml`) defines `startup.default_scene`
- Asset Browser shows all scenes with scene icons
- Double-click scene in Asset Browser opens it

### R2: Multiple Scenes Open Simultaneously
- Editor can have N scenes open at once
- Only ONE scene is "active" (rendered in viewport)
- Each open scene has independent:
  - Dirty state
  - Selection
  - Undo/redo history
  - Viewport camera position (optional, for later)

### R3: Scene Tab Bar UI
- Horizontal tab bar above viewport
- Each tab shows: `[icon] SceneName [*] [X]`
  - `*` = unsaved changes indicator
  - `X` = close button
- Click tab = switch to that scene
- Middle-click tab = close
- Drag tabs to reorder (future)
- Context menu: Close, Close Others, Close All, Save, Set as Default

### R4: Scene Lifecycle
- **New Scene**: Creates untitled scene, adds tab, becomes active
- **Open Scene**: Loads from file, adds tab (or focuses if already open), becomes active
- **Save Scene**: Saves active scene, clears dirty flag
- **Close Scene**: If dirty → confirm dialog, then removes tab
- **Close All**: Prompts for each dirty scene

### R5: Keyboard Shortcuts
- `Ctrl+N` - New Scene
- `Ctrl+O` - Open Scene dialog
- `Ctrl+S` - Save active scene
- `Ctrl+Shift+S` - Save As
- `Ctrl+W` - Close active scene
- `Ctrl+Tab` - Next scene tab
- `Ctrl+Shift+Tab` - Previous scene tab

### R6: Default Scene
- Project settings UI to set default scene
- When project opens: load default scene (or create untitled if none)
- Menu: "Set as Default Scene" for active scene

---

## Architecture Changes

### Current State (Single Scene)

```
EditorApp
├── state: EditorState
│   ├── scene: Option<SceneDocument>
│   ├── scene_path: Option<String>
│   ├── dirty: bool
│   └── selection: Vec<Uuid>
└── command_history: CommandHistory
```

### New State (Multi-Scene)

```
EditorApp
├── scene_manager: SceneManager
│   ├── open_scenes: Vec<OpenScene>
│   ├── active_index: Option<usize>
│   └── untitled_counter: u32
└── (command_history moves into each OpenScene)

OpenScene
├── document: SceneDocument
├── path: Option<PathBuf>
├── dirty: bool
├── selection: Vec<Uuid>
├── command_history: CommandHistory
└── tab_id: TabId  // For UI identification
```

### New Components

#### 1. SceneManager (`crates/vibe-editor/src/scene/manager.rs`)
```rust
pub struct SceneManager {
    /// All currently open scenes
    open_scenes: Vec<OpenScene>,
    /// Index of the active (visible) scene, if any
    active_index: Option<usize>,
    /// Counter for untitled scene names
    untitled_counter: u32,
}

impl SceneManager {
    pub fn new_scene(&mut self) -> &mut OpenScene;
    pub fn open_scene(&mut self, path: &Path) -> Result<&mut OpenScene, Error>;
    pub fn close_scene(&mut self, index: usize) -> Option<OpenScene>;
    pub fn active_scene(&self) -> Option<&OpenScene>;
    pub fn active_scene_mut(&mut self) -> Option<&mut OpenScene>;
    pub fn set_active(&mut self, index: usize);
    pub fn find_by_path(&self, path: &Path) -> Option<usize>;
    pub fn iter(&self) -> impl Iterator<Item = &OpenScene>;
    pub fn has_unsaved_changes(&self) -> bool;
}
```

#### 2. OpenScene (`crates/vibe-editor/src/scene/open_scene.rs`)
```rust
pub struct OpenScene {
    /// The scene document
    pub document: SceneDocument,
    /// File path (None for unsaved scenes)
    pub path: Option<PathBuf>,
    /// Whether scene has unsaved changes
    pub dirty: bool,
    /// Currently selected entities in this scene
    pub selection: Vec<Uuid>,
    /// Undo/redo history for this scene
    pub command_history: CommandHistory,
    /// Display name for tab
    pub display_name: String,
    /// Unique ID for tab widget
    pub tab_id: u64,
}

impl OpenScene {
    pub fn new_untitled(name: String) -> Self;
    pub fn from_file(path: &Path) -> Result<Self, Error>;
    pub fn save(&mut self) -> Result<(), Error>;
    pub fn save_as(&mut self, path: &Path) -> Result<(), Error>;
    pub fn mark_dirty(&mut self);
    pub fn is_dirty(&self) -> bool;
}
```

#### 3. SceneTabBar Widget (`crates/vibe-ui/src/widgets/scene_tabs.rs`)
```rust
pub struct SceneTabBar {
    tabs: Vec<TabInfo>,
    active_tab: Option<usize>,
    hovered_tab: Option<usize>,
    close_hovered: Option<usize>,
}

pub struct TabInfo {
    pub id: u64,
    pub name: String,
    pub dirty: bool,
}

pub enum SceneTabEvent {
    TabClicked(usize),
    TabCloseClicked(usize),
    TabMiddleClicked(usize),
    TabContextMenu(usize, Vec2),
}
```

---

## UI Layout

### Current Layout
```
┌─────────────────────────────────────────────────────────────┐
│ Menu Bar                                                     │
├─────────────────────────────────────────────────────────────┤
│ Toolbar                                                      │
├───────────┬─────────────────────────────────┬───────────────┤
│           │                                 │               │
│ Hierarchy │         Viewport                │   Inspector   │
│           │                                 │               │
├───────────┼─────────────────────────────────┤               │
│           │                                 │               │
│   Asset   │         Console                 │               │
│  Browser  │                                 │               │
└───────────┴─────────────────────────────────┴───────────────┘
```

### New Layout (with Scene Tabs)
```
┌─────────────────────────────────────────────────────────────┐
│ Menu Bar                                                     │
├─────────────────────────────────────────────────────────────┤
│ Toolbar                                                      │
├───────────┬─────────────────────────────────┬───────────────┤
│           │ [Main*] [Level1] [Menu] [+]     │               │  ← Scene Tabs
│ Hierarchy ├─────────────────────────────────┤   Inspector   │
│           │                                 │               │
│           │         Viewport                │               │
│           │                                 │               │
├───────────┼─────────────────────────────────┤               │
│           │                                 │               │
│   Asset   │         Console                 │               │
│  Browser  │                                 │               │
└───────────┴─────────────────────────────────┴───────────────┘
```

The tab bar sits between toolbar and viewport, showing all open scenes.

---

## Migration Path

### Phase 1: SceneManager Infrastructure
1. Create `OpenScene` struct with per-scene state
2. Create `SceneManager` to manage multiple scenes
3. Migrate `EditorState` scene fields to `SceneManager`
4. Update `EditorApp` to use `SceneManager`
5. All existing code paths continue working (single scene)

### Phase 2: Tab Bar Widget
1. Create `SceneTabBar` widget in vibe-ui
2. Add tab bar to editor layout (above viewport)
3. Wire tab click events to switch active scene
4. Wire close button to close scene (with confirmation)

### Phase 3: Multi-Scene Operations
1. Update `new_scene()` to add tab, not replace
2. Update `open_scene()` to add tab or focus existing
3. Update `save_scene()` to save active scene only
4. Add `close_scene()` with dirty check
5. Update hierarchy/inspector to show active scene only

### Phase 4: Polish
1. Scene double-click in Asset Browser
2. Keyboard shortcuts (Ctrl+Tab, Ctrl+W)
3. Tab context menu
4. "Set as Default Scene" feature
5. Remember open scenes on project close/reopen (optional)

---

## File Changes Summary

### New Files
| File | Purpose |
|------|---------|
| `crates/vibe-editor/src/scene/mod.rs` | Scene module |
| `crates/vibe-editor/src/scene/manager.rs` | SceneManager |
| `crates/vibe-editor/src/scene/open_scene.rs` | OpenScene |
| `crates/vibe-ui/src/widgets/scene_tabs.rs` | SceneTabBar widget |

### Modified Files
| File | Changes |
|------|---------|
| `crates/vibe-editor/src/app/mod.rs` | Replace EditorState scene fields with SceneManager |
| `crates/vibe-editor/src/app/scene_ops.rs` | Update all scene operations |
| `crates/vibe-editor/src/app/ui_builder.rs` | Add tab bar to layout |
| `crates/vibe-editor/src/state/mod.rs` | Remove scene fields (moved to SceneManager) |
| `crates/vibe-ui/src/widgets/mod.rs` | Export SceneTabBar |

---

## Open Questions

1. **Per-scene viewport camera?**
   - Should switching scenes restore camera position?
   - Adds complexity but improves UX

2. **Maximum open scenes?**
   - Unlimited or capped (e.g., 20)?
   - Memory considerations for large scenes

3. **Scene preview thumbnails in tabs?**
   - Nice to have but complex to implement
   - Could show on hover

4. **Drag-drop to reorder tabs?**
   - Standard UX but adds implementation effort
   - Can defer to later

---

## Acceptance Criteria

A proper multi-scene editor when:

1. ✅ Can create multiple new scenes (each gets a tab)
2. ✅ Can open multiple existing scenes
3. ✅ Clicking tab switches active scene
4. ✅ Each scene has independent selection
5. ✅ Each scene has independent undo/redo
6. ✅ Dirty indicator per scene
7. ✅ Close scene prompts if dirty
8. ✅ Double-click scene in Asset Browser opens it
9. ✅ Ctrl+Tab cycles through open scenes
10. ✅ Window title shows active scene name
