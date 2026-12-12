# Manual Testing: Project & Asset System Integration

This guide provides step-by-step instructions for manually testing the project/asset system integration in the Vibe Editor.

## Prerequisites

```bash
# Build and run the editor
cargo run --package vibe-editor
```

---

## Test 1: No-Project State

**Goal:** Verify the editor handles no-project state correctly.

### Steps
1. Launch the editor without a project (fresh start or cancel project browser)
2. Observe the Asset Browser panel

### Expected Results
- [ ] Asset Browser shows "No project loaded" message
- [ ] Asset Browser shows hint text: "Open or create a project to browse assets"
- [ ] Dragging assets (if any visible) to viewport shows warning in log

---

## Test 2: Create New Project

**Goal:** Verify project creation creates correct structure and initializes systems.

### Steps
1. Launch editor
2. Click "New Project" in Project Browser (or File > New Project)
3. Enter project name: `TestProject`
4. Enter location: `~/Projects` (or any writable directory)
5. Click "Create"

### Expected Results
- [ ] Project directory created at `~/Projects/TestProject/`
- [ ] `TestProject.vproject` file exists in project root
- [ ] `Content/` directory created
- [ ] `.vibe/` directory created with subdirectories:
  - [ ] `.vibe/AssetDb/`
  - [ ] `.vibe/Cache/`
  - [ ] `.vibe/Built/`
  - [ ] `.vibe/Logs/`
  - [ ] `.vibe/Thumbnails/`
  - [ ] `.vibe/Saved/`
- [ ] Asset Browser now shows Content directory (may be empty)
- [ ] Window title includes project name
- [ ] Console shows "Created project 'TestProject' at ..."
- [ ] Console shows "Scanned 0 assets"

### Verify Structure
```bash
# In terminal, check created structure
ls -la ~/Projects/TestProject/
ls -la ~/Projects/TestProject/.vibe/
cat ~/Projects/TestProject/TestProject.vproject
```

---

## Test 3: Add Assets and Verify VMeta Creation

**Goal:** Verify assets are discovered and VMeta sidecar files are created.

### Steps
1. With TestProject open, manually add test files to Content directory:
   ```bash
   # Copy some test assets
   cp /path/to/some/image.png ~/Projects/TestProject/Content/
   cp /path/to/some/model.glb ~/Projects/TestProject/Content/
   mkdir ~/Projects/TestProject/Content/Textures
   cp /path/to/another/texture.jpg ~/Projects/TestProject/Content/Textures/
   ```
2. In editor, click "Refresh" in Asset Browser (or reopen project)
3. Observe Asset Browser and console output

### Expected Results
- [ ] Asset Browser shows the added files with correct icons
- [ ] Console shows "Scanned X assets" where X matches file count
- [ ] VMeta files created alongside each asset:
  ```bash
  ls ~/Projects/TestProject/Content/
  # Should show: image.png, image.png.vmeta, model.glb, model.glb.vmeta
  ls ~/Projects/TestProject/Content/Textures/
  # Should show: texture.jpg, texture.jpg.vmeta
  ```
- [ ] VMeta files contain valid TOML with GUID:
  ```bash
  cat ~/Projects/TestProject/Content/image.png.vmeta
  # Should show schema_version, guid, source_path, type, etc.
  ```

---

## Test 4: GUID Persistence

**Goal:** Verify asset GUIDs remain stable across editor sessions.

### Steps
1. With TestProject open and assets scanned
2. Note the GUID of an asset:
   ```bash
   cat ~/Projects/TestProject/Content/image.png.vmeta | grep guid
   # Record this GUID
   ```
3. Close the editor
4. Reopen editor and open TestProject
5. Check the GUID again

### Expected Results
- [ ] GUID in VMeta file is identical before and after restart
- [ ] Console shows "Loaded X cached assets from ..." (if registry was saved)
- [ ] Asset Browser shows same assets as before

---

## Test 5: Registry Cache Persistence

**Goal:** Verify the registry is saved and loaded from cache.

### Steps
1. With TestProject open and assets scanned
2. Save any scene (Ctrl+S or File > Save)
3. Check for registry cache:
   ```bash
   ls -la ~/Projects/TestProject/.vibe/AssetDb/
   # Should show registry.bin
   ```
4. Note the file size and modification time
5. Close and reopen editor
6. Open TestProject
7. Observe console output

### Expected Results
- [ ] `registry.bin` exists in `.vibe/AssetDb/`
- [ ] On reopen, console shows "Loaded X cached assets from ..."
- [ ] If new assets were added, console shows "Found X new assets in ..."
- [ ] Registry cache is updated on save

---

## Test 6: Open Existing Project

**Goal:** Verify opening a project loads its assets correctly.

### Steps
1. Close any open project
2. File > Open Project (or use Project Browser)
3. Navigate to TestProject directory
4. Select the project

### Expected Results
- [ ] Asset Browser updates to show project's Content directory
- [ ] Console shows "Opened project: TestProject"
- [ ] Console shows asset scan results
- [ ] Window title updates with project name
- [ ] Recent Projects list includes TestProject

---

## Test 7: Asset Drag-Drop (Requires Scene)

**Goal:** Verify drag-drop from Asset Browser to viewport.

### Steps
1. With project open, create a new scene (Ctrl+N)
2. Drag a .glb model from Asset Browser to viewport
3. Observe the scene hierarchy

### Expected Results
- [ ] Entity created in hierarchy with model name
- [ ] Entity positioned at drop location in 3D space
- [ ] Console shows asset loading message

### Without Project
1. Close project (if possible) or start fresh
2. Try to drag-drop to viewport

### Expected Results
- [ ] Warning in log: "Cannot drop asset: no project loaded"

---

## Test 8: Supported Asset Types

**Goal:** Verify different asset types are recognized.

### Steps
1. Add files with different extensions to Content:
   - `.png`, `.jpg`, `.jpeg`, `.webp` - Textures
   - `.glb`, `.gltf` - Meshes
   - `.scene`, `.scn` - Scenes
   - `.ogg`, `.wav`, `.mp3` - Audio
   - `.mat`, `.material` - Materials
   - `.txt`, `.md` - Should be ignored (Unknown type)

2. Refresh Asset Browser

### Expected Results
- [ ] Textures show with texture icon
- [ ] Meshes show with mesh icon
- [ ] Scenes show with scene icon
- [ ] Unknown types are NOT shown in Asset Browser
- [ ] VMeta files only created for recognized types

---

## Test 9: Nested Directory Structure

**Goal:** Verify nested folders work correctly.

### Steps
1. Create nested structure:
   ```bash
   mkdir -p ~/Projects/TestProject/Content/Characters/Player
   mkdir -p ~/Projects/TestProject/Content/Environment/Props
   cp some.png ~/Projects/TestProject/Content/Characters/Player/
   cp other.glb ~/Projects/TestProject/Content/Environment/Props/
   ```
2. Refresh Asset Browser

### Expected Results
- [ ] Folder hierarchy displayed correctly
- [ ] Can expand/collapse folders
- [ ] Assets in nested folders have VMeta files
- [ ] Relative paths in VMeta are correct (e.g., "Characters/Player/some.png")

---

## Test 10: Search and Filter

**Goal:** Verify Asset Browser search and filtering.

### Steps
1. With multiple assets loaded
2. Type in search box
3. Click filter buttons (All, Textures, Meshes, etc.)

### Expected Results
- [ ] Search filters assets by name
- [ ] Type filters show only matching asset types
- [ ] Clear search button works
- [ ] Results update immediately

---

## Cleanup

After testing, you can remove test projects:
```bash
rm -rf ~/Projects/TestProject
```

---

## Reporting Issues

If any test fails, note:
1. Which test failed
2. What was expected vs actual behavior
3. Any error messages in console or terminal
4. Steps to reproduce

File issues at: https://github.com/anthropics/claude-code/issues
