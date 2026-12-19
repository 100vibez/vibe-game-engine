# Scene Management Requirements

> **Historical record.** The R numbers belong to this early editor proposal.
> See [Projects and Scenes](../../docs/editor/projects-and-scenes.md) and the [current requirement for unsaved changes](../../docs/requirements/editor/REQ-EDITOR-034.md). [Archive index](README.md)

## Overview

This document defines requirements for a proper scene management workflow in the Vibe Editor, enabling a professional development experience.

---

## R1: Startup Behavior

### R1.1: Project Open with Default Scene
- When a project is opened and has a configured `default_scene`, load it automatically
- **Status:** ✅ Already implemented

### R1.2: Project Open without Default Scene
- When a project is opened with NO default scene configured:
  - Automatically create a new untitled scene
  - Scene should have basic setup (camera, directional light)
  - Mark as dirty so user knows to save
- **Status:** ❌ Not implemented (currently shows empty state)

### R1.3: New Project Creation
- When creating a new project:
  - Create a default scene at `Content/Scenes/Main.scene.json`
  - Set it as the project's `default_scene` in config
  - Load it into the editor
- **Status:** ❌ Partially implemented (creates Scenes folder but no default scene)

---

## R2: Scene Naming

### R2.1: New Scene Naming
- New unsaved scenes should be named with incrementing numbers:
  - "Untitled Scene" (first)
  - "Untitled Scene 2" (second)
  - "Untitled Scene 3" (third)
- Counter persists within editor session
- **Status:** ❌ Not implemented (always "Untitled Scene")

### R2.2: Scene Name from File
- When a scene is saved, its `name` field should update to match filename (without extension)
- Example: Saving as "Level1.scene.json" → name becomes "Level1"
- **Status:** ❌ Not implemented

### R2.3: Scene Rename
- User should be able to rename scene via:
  - Scene Properties panel
  - Right-click in hierarchy root → "Rename Scene"
- Renaming marks scene as dirty
- **Status:** ❌ Not implemented

---

## R3: Unsaved Changes Handling

### R3.1: Dirty Indicator - Window Title
- Show `*` after scene name when dirty
- **Status:** ✅ Already implemented

### R3.2: Dirty Indicator - Scene Tab (Future)
- When tabs are implemented, show `●` or `*` on dirty tabs
- **Status:** 📋 Future (requires R5)

### R3.3: Close Confirmation Dialog
- When closing a dirty scene (via New Scene, Open Scene, Open Project, or Exit):
  - Show confirmation dialog: "Save changes to [SceneName]?"
  - Options: "Save", "Don't Save", "Cancel"
  - "Save" → saves then proceeds
  - "Don't Save" → discards and proceeds
  - "Cancel" → aborts the operation
- **Status:** ❌ Not implemented

### R3.4: Exit Confirmation
- When closing the editor with unsaved changes:
  - Same dialog as R3.3
  - If multiple dirty scenes (future), list all of them
- **Status:** ❌ Not implemented

---

## R4: Scene Operations

### R4.1: New Scene
- Create empty scene with:
  - Unique UUID
  - Name following R2.1 rules
  - Default camera at (0, 5, -10) looking at origin
  - Default directional light (sun)
- Mark as dirty (needs saving)
- Clear scene path (no file association)
- **Status:** ❌ Partially implemented (no default entities, no incrementing name)

### R4.2: Open Scene
- Show file dialog filtered to `.scene.json`, `.vibe`, `.json`
- Default to project's `Content/Scenes/` directory
- Trigger R3.3 if current scene is dirty
- Load scene and update all UI
- **Status:** ✅ Mostly implemented (missing dirty check)

### R4.3: Save Scene
- If scene has path: save to that path
- If no path: trigger Save As
- Update `name` field from filename (R2.2)
- Clear dirty flag
- Update recent files
- **Status:** ✅ Implemented

### R4.4: Save Scene As
- Show file dialog for destination
- Default filename: `[scene.name].scene.json`
- Default directory: project's `Content/Scenes/`
- Update scene path after save
- Update scene name from filename (R2.2)
- **Status:** ✅ Mostly implemented (missing name update)

### R4.5: Save All (Future)
- Save all dirty scenes in one operation
- **Status:** 📋 Future (requires R5)

---

## R5: Multi-Scene Support (Future Phase)

### R5.1: Scene Tabs
- Tab bar above viewport showing open scenes
- Each tab shows: scene name + dirty indicator
- Click tab to switch active scene
- Close button on each tab (triggers R3.3)
- **Status:** 📋 Future

### R5.2: Scene Switching
- Switching scenes preserves:
  - Selection state per scene
  - Viewport camera position per scene
  - Undo history per scene
- **Status:** 📋 Future

### R5.3: Maximum Open Scenes
- Configurable limit (default: 10)
- Warning when approaching limit
- **Status:** 📋 Future

---

## R6: Scene Browser Integration

### R6.1: Double-Click to Open
- Double-clicking `.scene.json` in Asset Browser opens the scene
- Triggers R3.3 if current scene is dirty
- **Status:** ❌ Not implemented

### R6.2: Scene Thumbnails (Future)
- Generate preview thumbnails for scene files
- Show in Asset Browser grid view
- **Status:** 📋 Future

### R6.3: Create Scene from Asset Browser
- Right-click in Asset Browser → "New Scene"
- Creates scene file at current location
- Opens the new scene
- **Status:** ❌ Not implemented

---

## R7: Project Integration

### R7.1: Default Scene Configuration
- Project settings should allow setting default scene
- UI in Project Settings panel
- Stored in `vibe.project.toml` under `[startup]`
- **Status:** ❌ Not implemented (field exists but no UI)

### R7.2: Scene Path Resolution
- Scenes should be referenced by path relative to Content root
- Example: `Scenes/Level1.scene.json`
- **Status:** ✅ Implemented

### R7.3: Recent Scenes (Per Project)
- Track recently opened scenes per project
- Show in File menu → "Recent Scenes"
- Maximum 10 entries
- **Status:** ❌ Not implemented

---

## R8: Console/Status Feedback

### R8.1: Scene Operations Logging
- Log to console panel:
  - "Created new scene: Untitled Scene"
  - "Opened scene: Level1 (Content/Scenes/Level1.scene.json)"
  - "Saved scene: Level1"
  - "Scene has unsaved changes"
- **Status:** ❌ Partially implemented

### R8.2: Status Bar Scene Info (Future)
- Show current scene name in status bar
- Show entity count
- Show dirty indicator
- **Status:** 📋 Future (requires status bar)

---

## Implementation Priority

### Phase 1: Essential Workflow (This Implementation)
- R1.2: Auto-create scene on project open
- R1.3: Default scene on project creation
- R2.1: Incrementing untitled names
- R3.3: Close confirmation dialog
- R3.4: Exit confirmation
- R4.1: New scene with default entities

### Phase 2: Polish
- R2.2: Name from filename
- R6.1: Double-click to open scenes
- R7.1: Default scene UI
- R7.3: Recent scenes menu
- R8.1: Better console logging

### Phase 3: Multi-Scene (Future)
- R5.x: Scene tabs and multi-document
- R6.2: Scene thumbnails
- R8.2: Status bar

---

## Acceptance Criteria

A proper scene workflow is achieved when:

1. ✅ Opening any project results in a usable scene (loaded or created)
2. ✅ New scenes have unique, incrementing names
3. ✅ User is NEVER able to lose work without explicit confirmation
4. ✅ Scene names are visible and meaningful
5. ✅ Dirty state is clearly indicated
6. ✅ Save/Save As work intuitively
7. ✅ Scenes integrate properly with project structure
