# Asset Browser

The Asset Browser provides a file explorer for managing project assets within the Vibe Editor.

## Overview

The Asset Browser allows you to:

- Browse project files and folders
- View assets organized by type
- Search for specific assets
- Open scene files directly

## Location

The Asset Browser is located in the **left sidebar**, below the Hierarchy panel.

## File Types

| Type | Extensions | Description |
|------|------------|-------------|
| **Folder** | (directory) | Directory container |
| **GLTF Model** | `.gltf` | Text-based 3D model |
| **GLB Model** | `.glb` | Binary 3D model |
| **PNG Image** | `.png` | PNG texture |
| **JPG Image** | `.jpg`, `.jpeg` | JPEG texture |
| **Vibe Scene** | `.scene.json` | Scene file |

## Browsing

### Folder Navigation

| Action | Effect |
|--------|--------|
| **Click arrow** | Expand/collapse folder |
| **Click folder name** | Expand/collapse |

### File Selection

| Action | Effect |
|--------|--------|
| **Click file** | Select file |
| **Double-click scene** | Open scene file |

## Search

Type in the search box to filter assets by name.

## Filtering

The filter dropdown limits assets by type:

| Filter | Shows |
|--------|-------|
| **All** | All asset types |
| **Meshes** | `.gltf`, `.glb` files |
| **Textures** | `.png`, `.jpg` files |
| **Scenes** | `.scene.json` files |

## Opening Scenes

1. Navigate to a `.scene.json` file
2. **Double-click** to open
3. Scene loads in the editor

## Recommended Project Structure

```
your-project/
├── assets/
│   ├── models/
│   ├── textures/
│   └── audio/
├── scenes/
└── src/
```

---

*Last Updated: January 2026*
