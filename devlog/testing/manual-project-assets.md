# Manual Testing: Project & Asset System Integration

This guide provides step-by-step instructions for manually testing the project/asset system integration in the Vibe Editor.

## Prerequisites

Use a fresh editor profile with automatic reopening off. Use a new temporary directory for these tests and substitute its path for `~/Projects` throughout. Only open trusted projects. Opening a game project can run code through the background build.

```bash
cargo run --package vibe-editor
```

## Test 1: Welcome window

- [ ] A fresh launch shows Recent Projects without scene tabs, panes or a Cancel button.
- [ ] Choose New Project. Escape returns to Recent Projects. Escape again leaves the welcome window open.

## Test 2: Create New Project

**Goal:** Verify project creation creates correct structure and initializes systems.

### Steps
1. Launch editor
2. Click "New Project" in Project Browser (or File > New Project)
3. Enter project name: `TestProject`
4. Enter location: `~/Projects` (or any writable directory)
5. Leave Sun and Sky selected and click Create.

### Expected Results
- [ ] Project directory created at `~/Projects/TestProject/`
- [ ] `TestProject.vproject` file exists in project root
- [ ] `Content/Scenes/Main.vscene` opens as a saved scene with a sun, sky, camera and floor.
- [ ] `.vibe/` directory created with subdirectories:
  - [ ] `.vibe/AssetDb/`
  - [ ] `.vibe/Cache/`
  - [ ] `.vibe/Built/`
  - [ ] `.vibe/Logs/`
  - [ ] `.vibe/Thumbnails/`
  - [ ] `.vibe/Saved/`
- [ ] Assets shows the Scenes folder
- [ ] Window title includes project name
- [ ] The scene tab shows Main without unsaved changes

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
2. Reopen TestProject so the editor scans its assets again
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
- [ ] VMeta files contain valid JSON with GUID:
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
- [ ] Asset Browser shows same assets as before

---

## Test 5: Registry Cache Persistence

**Goal:** Verify the registry is saved and loaded from cache.

### Steps
1. With TestProject open and assets scanned
2. Choose **File > Save Project**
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
- [ ] On reopen, the terminal log at info level shows "Loaded X cached assets from ..."
- [ ] Registry cache is updated on save

---

## Test 6: Open Existing Project

**Goal:** Verify opening a project loads its assets correctly.

### Steps
1. Restart the editor
2. Choose Open Other... in the project browser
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
- [ ] Undo removes the new entity

## Test 8: Supported Asset Types

1. Use **Import** to copy a PNG, GLB and text file into Content. Confirm the originals are unchanged.
2. Check the [file kinds](../../docs/editor/asset-browser.md#what-is-listed) in tiles and list view.
3. Switch between Textures, Models, Scenes, Other and All kinds.

- [ ] The scene filter finds `Main.vscene`. Text files appear under Other.
- [ ] Hidden files and `.vmeta` entries are absent.
- [ ] A second import of the PNG chooses a numbered name and leaves the first file intact.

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
2. Reopen the project to scan its assets

### Expected Results
- [ ] Folder hierarchy displayed correctly
- [ ] Can expand/collapse folders
- [ ] Assets in nested folders have VMeta files
- [ ] Each sidecar records the matching asset GUID and type.

---

## Test 10: Search and Filter

**Goal:** Verify Asset Browser search and filtering.

### Steps
1. With multiple assets loaded
2. Type in search box
3. Choose filters from the menu (All kinds, Textures, Models)

### Expected Results
- [ ] Search filters assets by name
- [ ] Kind filters show only matching asset types
- [ ] Clear search button works
- [ ] Results update immediately

---

## Cleanup

Close the editor and remove only the temporary test directory created for this run.

## Reporting Issues

If any test fails, note:
1. Which test failed
2. What was expected vs actual behavior
3. Any error messages in console or terminal
4. Steps to reproduce

File issues at: https://github.com/100vibez/vibe-game-engine/issues
