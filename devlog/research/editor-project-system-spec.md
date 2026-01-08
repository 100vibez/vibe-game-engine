# Editor Project System Specification

## Overview

This document defines the requirements and implementation plan for integrating the v1 asset pack system into the vibe-editor, enabling proper project management, multi-scene workflows, and asset organization.

---

## Research Summary: Industry Patterns

### Project Management Patterns

| Feature | Unity | Unreal | Godot | Vibe (Proposed) |
|---------|-------|--------|-------|-----------------|
| **Launcher** | External Hub app | Integrated browser | Integrated manager | Integrated dialog |
| **Recent Projects** | Yes, with thumbnails | Yes, with thumbnails | Yes, simple list | Yes |
| **Templates** | Extensive (2D, 3D, VR, etc.) | Categories (Games, Film, etc.) | Basic | Basic (Empty, 3D Demo) |
| **Auto-load Last** | Optional checkbox | Optional checkbox | No | Optional |

### Project Structure Patterns

All major engines follow similar conventions:
- **Root project file** defines metadata and settings
- **Content folder** contains all assets
- **Clear separation** between source, config, and generated files
- **No empty folders** (VCS issues)

### Scene Management Patterns

| Feature | Unity | Unreal | Godot | Vibe (Proposed) |
|---------|-------|--------|-------|-----------------|
| **Multi-scene** | Additive loading | Persistent + Sublevels | Scene tabs | Scene tabs |
| **Default scene** | Build settings | Project settings | Main scene | `vibe.project.toml` |
| **Scene switching** | SceneManager API | Open Level / Streaming | Tab click | Tab click |

### Editor Layout Patterns

Common across all engines:
- **Hierarchy Panel**: Shows scene entity tree (NOT file system)
- **Content/Asset Browser**: Shows project files with search/filter
- **Inspector**: Properties of selected object
- **Viewport**: Central 3D/2D editing area
- **Dockable panels**: User-customizable layout

---

## Current State Analysis

### What Works
- Core editor loop and rendering
- Scene save/load (JSON format)
- Asset browser (filesystem-based)
- Undo/redo system
- Preferences persistence
- Dock layout system

### What's Missing
- No `vibe.project.toml` loading
- No project browser on startup
- No asset GUID system integration
- No asset pack support
- No multi-scene management
- Asset browser is filesystem-based, not project-aware

---

## Feature Requirements

### Phase 1: Project Browser & Startup Flow

#### 1.1 Project Browser Dialog
A modal dialog shown when:
- Editor starts with no project argument
- User selects "File > Open Project"
- User selects "File > New Project"

**UI Components:**
```
+--------------------------------------------------+
|                  Vibe Editor                      |
|                                                   |
|  Recent Projects                    [New Project] |
|  +--------------------------------------------+  |
|  | > MyGame         ~/Projects/MyGame         |  |
|  |   Last opened: 2 hours ago                 |  |
|  |                                            |  |
|  | > PlatformDemo   ~/Projects/PlatformDemo   |  |
|  |   Last opened: 3 days ago                  |  |
|  |                                            |  |
|  | > TestProject    ~/Projects/TestProject    |  |
|  |   Last opened: 1 week ago                  |  |
|  +--------------------------------------------+  |
|                                                   |
|  [Open Other...]              [Remove from List] |
+--------------------------------------------------+
```

**Features:**
- Recent projects list (stored in preferences)
- Project metadata display (name, path, last opened)
- Double-click or Enter to open
- "New Project" button opens creation wizard
- "Open Other..." for browsing to existing project
- "Remove from List" to clear recent entry (doesn't delete files)

#### 1.2 Create Project Wizard
Multi-step dialog for new project creation:

**Step 1: Project Info**
- Project name (validated, no special chars)
- Project location (folder browser)
- Project UUID (auto-generated)

**Step 2: Template Selection**
- Empty Project (minimal setup)
- 3D Starter (camera, light, floor)
- Future: More templates

**Step 3: Confirmation**
- Summary of what will be created
- Create button

**Creates:**
```
ProjectName/
├── vibe.project.toml
├── Content/
│   └── Scenes/
│       └── Main.vscene
├── Config/
│   └── default.toml
└── .vibe/
    └── (generated on first import)
```

#### 1.3 Startup Flow Changes

```
┌─────────────────────────────────────────────────────────────┐
│                        Editor Start                          │
└─────────────────────────────────────────────────────────────┘
                              │
                              ▼
              ┌───────────────────────────────┐
              │   Command line project arg?   │
              └───────────────────────────────┘
                     │                │
                    Yes              No
                     │                │
                     ▼                ▼
          ┌─────────────────┐  ┌───────────────────────┐
          │  Load Project   │  │ Auto-load last pref?  │
          └─────────────────┘  └───────────────────────┘
                     │                │           │
                     │               Yes         No
                     │                │           │
                     │                ▼           ▼
                     │    ┌─────────────────┐  ┌──────────────┐
                     │    │  Load Last      │  │ Show Project │
                     │    │  Project        │  │ Browser      │
                     │    └─────────────────┘  └──────────────┘
                     │                │              │
                     ▼                ▼              │
              ┌─────────────────────────────────────┐
              │        Load Default Scene           │
              └─────────────────────────────────────┘
                              │
                              ▼
              ┌─────────────────────────────────────┐
              │         Editor Main Loop            │
              └─────────────────────────────────────┘
```

### Phase 2: Project Integration

#### 2.1 Project State in Editor
```rust
pub struct ProjectState {
    /// Loaded project descriptor
    pub descriptor: ProjectDescriptor,

    /// Resolved paths for this project
    pub paths: ResolvedPaths,

    /// Project root directory
    pub root: PathBuf,

    /// Whether project has unsaved changes
    pub dirty: bool,
}
```

#### 2.2 EditorState Changes
```rust
pub struct EditorState {
    // Existing fields...

    /// Current project (None if no project loaded)
    pub project: Option<ProjectState>,

    /// Currently open scenes (tabs)
    pub open_scenes: Vec<OpenScene>,

    /// Active scene index
    pub active_scene_index: usize,
}

pub struct OpenScene {
    pub document: SceneDocument,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub guid: Option<AssetGuid>,
}
```

#### 2.3 Asset Browser Integration
- Show project content root when project is open
- Use `AssetGuid` for asset identification
- Support `.vmeta` sidecar files
- Display asset type icons based on `AssetTypeId`

### Phase 3: Multi-Scene Support

#### 3.1 Scene Tabs
Add scene tab bar above viewport:
```
+--------------------------------------------------+
| [Main.vscene] [Level1.vscene] [UI.vscene*] [+]   |
+--------------------------------------------------+
|                                                   |
|                    Viewport                       |
|                                                   |
+--------------------------------------------------+
```

Features:
- Click tab to switch active scene
- Asterisk (*) indicates unsaved changes
- Close button (X) on hover
- [+] button to create new scene
- Drag to reorder tabs
- Middle-click to close

#### 3.2 Hierarchy Panel Changes
- Shows hierarchy of **active scene only**
- Scene name in header
- Can drag entities between scenes (when multiple open)

#### 3.3 Scene Operations
- New Scene (Ctrl+N)
- Open Scene (Ctrl+O)
- Save Scene (Ctrl+S)
- Save Scene As (Ctrl+Shift+S)
- Save All Scenes
- Close Scene
- Close All Scenes

### Phase 4: Asset System Integration

#### 4.1 Asset Import Pipeline
When assets are added to Content folder:
1. Detect new/modified files (file watcher)
2. Generate `.vmeta` sidecar if missing
3. Show import settings dialog (optional)
4. Cache processed assets in `.vibe/Cache/`

#### 4.2 Asset Browser Enhancements
- Show asset GUIDs in tooltip
- Filter by asset type (using `AssetTypeId`)
- Show import status (imported, needs reimport, error)
- Context menu: Reimport, Show in Explorer, Copy GUID

#### 4.3 Asset References
- Scenes reference assets by GUID
- Asset browser drag-drop creates GUID reference
- Missing assets show warning in Inspector

---

## Implementation Plan

### Phase 1: Project Browser (Priority: High)

| Task | Description | Files |
|------|-------------|-------|
| 1.1 | Create `ProjectBrowser` dialog widget | `dialogs/project_browser.rs` |
| 1.2 | Create `CreateProjectWizard` dialog | `dialogs/create_project_wizard.rs` |
| 1.3 | Add `RecentProjectsManager` | `state/recent_projects.rs` |
| 1.4 | Modify startup flow in `EditorApp` | `app/mod.rs`, `main.rs` |
| 1.5 | Add project loading logic | `app/project_ops.rs` |
| 1.6 | Update preferences schema | `preferences.rs` |
| 1.7 | Add File menu items | `ui/menu_bar.rs` |

### Phase 2: Project State (Priority: High)

| Task | Description | Files |
|------|-------------|-------|
| 2.1 | Add `ProjectState` struct | `state/project.rs` |
| 2.2 | Update `EditorState` | `state/mod.rs` |
| 2.3 | Integrate `ProjectDescriptor` from vibe-assets | `state/project.rs` |
| 2.4 | Update asset browser to use project paths | `panels/asset_browser/` |
| 2.5 | Add project-aware file operations | `app/project_ops.rs` |

### Phase 3: Multi-Scene Support (Priority: Medium)

| Task | Description | Files |
|------|-------------|-------|
| 3.1 | Create `SceneTabBar` widget | `widgets/scene_tabs.rs` |
| 3.2 | Add `OpenScene` tracking | `state/mod.rs` |
| 3.3 | Update hierarchy to show active scene | `panels/hierarchy.rs` |
| 3.4 | Add scene switching logic | `app/scene_ops.rs` |
| 3.5 | Update save/load for multi-scene | `app/scene_ops.rs` |
| 3.6 | Add "Save All" functionality | `app/scene_ops.rs` |

### Phase 4: Asset Integration (Priority: Medium)

| Task | Description | Files |
|------|-------------|-------|
| 4.1 | Integrate `AssetGuid` in asset browser | `panels/asset_browser/` |
| 4.2 | Add `.vmeta` file handling | `panels/asset_browser/` |
| 4.3 | Add file watcher for auto-import | `app/file_watcher.rs` |
| 4.4 | Create import settings dialog | `dialogs/import_settings.rs` |
| 4.5 | Update scene serialization for GUID refs | vibe-scene crate |

### Phase 5: Polish & UX (Priority: Low)

| Task | Description | Files |
|------|-------------|-------|
| 5.1 | Add project thumbnails | `state/recent_projects.rs` |
| 5.2 | Add project templates | `templates/` |
| 5.3 | Add keyboard shortcuts | `input/shortcuts.rs` |
| 5.4 | Add drag-drop scene reordering | `widgets/scene_tabs.rs` |
| 5.5 | Add "Recent Scenes" submenu | `ui/menu_bar.rs` |

---

## UI Mockups

### Project Browser
```
┌────────────────────────────────────────────────────────────────┐
│                         Vibe Editor                             │
│                                                                 │
│  ┌─────────────────────────────────────────────────────────┐   │
│  │                    Recent Projects                       │   │
│  ├─────────────────────────────────────────────────────────┤   │
│  │  📁 MyGame                                               │   │
│  │     ~/Projects/MyGame                                    │   │
│  │     Last opened: 2 hours ago                             │   │
│  │  ─────────────────────────────────────────────────────  │   │
│  │  📁 PlatformDemo                                         │   │
│  │     ~/Projects/PlatformDemo                              │   │
│  │     Last opened: 3 days ago                              │   │
│  │  ─────────────────────────────────────────────────────  │   │
│  │  📁 TestProject                                          │   │
│  │     ~/Projects/TestProject                               │   │
│  │     Last opened: 1 week ago                              │   │
│  └─────────────────────────────────────────────────────────┘   │
│                                                                 │
│  [Open Project...]     [New Project]     [Remove Selected]     │
│                                                                 │
│  ☐ Always load last opened project                             │
└────────────────────────────────────────────────────────────────┘
```

### Main Editor with Scene Tabs
```
┌────────────────────────────────────────────────────────────────┐
│ File  Edit  Window  Help                              [─][□][×]│
├────────────────────────────────────────────────────────────────┤
│ [Select] [Move] [Rotate] [Scale]  |  [▶ Play] [⏸] [⏹]         │
├──────────────┬─────────────────────────────────┬───────────────┤
│              │ [Main.vscene][Level1*][+]       │               │
│  Hierarchy   │                                 │   Inspector   │
│  ──────────  │                                 │   ─────────   │
│  ▼ Main      │                                 │               │
│    ├ Camera  │        3D Viewport              │   Transform   │
│    ├ Light   │                                 │   ─────────   │
│    └ Ground  │                                 │   Position    │
│              │                                 │   Rotation    │
├──────────────┤                                 │   Scale       │
│              │                                 │               │
│  Assets      │                                 │   Components  │
│  ──────────  │                                 │   ──────────  │
│  📁 Content  │                                 │   + Add       │
│    📁 Scenes │                                 │               │
│    📁 Models │                                 │               │
│    📁 Mats   │                                 │               │
├──────────────┴─────────────────────────────────┴───────────────┤
│ Console                                                        │
│ [INFO] Project loaded: MyGame                                  │
│ [INFO] Scene opened: Main.vscene                               │
├────────────────────────────────────────────────────────────────┤
│ MyGame | Main.vscene* | Entities: 3 | FPS: 60                  │
└────────────────────────────────────────────────────────────────┘
```

---

## File Format Updates

### Scene File (.vscene)
Update to include asset GUID references:
```json
{
  "version": 2,
  "name": "Main",
  "guid": "550e8400-e29b-41d4-a716-446655440000",
  "entities": [
    {
      "id": "...",
      "name": "Player",
      "components": {
        "mesh": {
          "asset": "asset://guid/550e8400-e29b-41d4-a716-446655440001"
        },
        "material": {
          "asset": "asset://guid/550e8400-e29b-41d4-a716-446655440002"
        }
      }
    }
  ]
}
```

### Project Settings (vibe.project.toml)
Already defined in `devlog/research/vibe-project-spec.md`

---

## Success Criteria

### Phase 1 Complete When:
- [ ] Editor shows project browser on startup (when no project loaded)
- [ ] Can create new project with wizard
- [ ] Can open existing project
- [ ] Recent projects are tracked and displayed
- [ ] Default scene loads when project opens

### Phase 2 Complete When:
- [ ] Project state is tracked in EditorState
- [ ] Asset browser shows project content root
- [ ] Window title shows project name
- [ ] Status bar shows project info

### Phase 3 Complete When:
- [ ] Multiple scenes can be open as tabs
- [ ] Can switch between scene tabs
- [ ] Hierarchy shows active scene only
- [ ] Save/Save All works for multiple scenes

### Phase 4 Complete When:
- [ ] Assets have GUIDs assigned via .vmeta
- [ ] Asset browser shows GUID info
- [ ] Scenes reference assets by GUID
- [ ] Missing asset references show warnings

---

## Dependencies

- `vibe-assets` - ProjectDescriptor, AssetGuid, VMeta
- `vibe-scene` - SceneDocument (needs GUID support)
- `vibe-ui` - Dialog widgets, tab bar widget

---

## Open Questions

1. **File watcher**: Use `notify` crate or custom polling?
2. **Template storage**: Embed in binary or external files?
3. **Migration**: How to handle opening old scene files without GUIDs?
4. **Multi-scene play mode**: Play all open scenes or just active?

---

## References

- [Unity Hub Documentation](https://docs.unity3d.com/hub/manual/index.html)
- [Unreal Project Browser](https://dev.epicgames.com/documentation/en-us/unreal-engine/using-the-project-launcher-in-unreal-engine)
- [Godot Project Manager](https://docs.godotengine.org/en/stable/tutorials/editor/project_manager.html)
- [Vibe Project Spec](./vibe-project-spec.md)
- [Asset Pack Architecture](./asset-pack-architecture-v1.md)
