# Vibe Engine - Project Specification (v1)

> Historical design. Status and filenames below refer to the original proposal. See [current project and pack formats](README.md#earlier-designs) before using it.

**Status:** Draft
**Date:** 2026-01-08
**Related:** `asset-pack-architecture-v1.md`

---

## 1. Overview

This document specifies the Vibe Engine project structure, including the project descriptor file (`vibe.project.toml`), directory layout, and VCS configuration.

---

## 2. Project Descriptor (`vibe.project.toml`)

### 2.1 Full Schema

```toml
# Schema version for migration support
schema_version = 1

[project]
# Human-readable project name
name = "MyGame"
# Permanent UUID (never changes, even if project is renamed)
id = "7c7f4a8b-3b9c-4e52-9bbd-6f4b1d1d2c86"
# Optional description
description = "A sample game project"

[engine]
# Minimum engine version required
min_version = "0.6.0"
# Render pipeline: "forward", "deferred", "custom"
render_pipeline = "deferred"

[paths]
# Source asset directories (relative to project root)
content_roots = ["Content"]
# Configuration directory
config_root = "Config"
# Rust source code directory
source_root = "Source"
# Plugins directory
plugins_root = "Plugins"

[startup]
# Default scene to load (asset URI)
default_scene = "asset://Scenes/Main.vscene"

[targets.desktop]
enabled = true

[targets.web]
enabled = true

[editor]
# Auto-import assets when files change
auto_import = true
# Generate thumbnails for assets
thumbnails = true
# Default editor layout (optional)
default_layout = "default"
```

### 2.2 Field Descriptions

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `schema_version` | u32 | Yes | Schema version for migration |
| `project.name` | String | Yes | Human-readable project name |
| `project.id` | UUID | Yes | Permanent project identifier |
| `project.description` | String | No | Optional description |
| `engine.min_version` | SemVer | Yes | Minimum engine version |
| `engine.render_pipeline` | String | Yes | Render pipeline type |
| `paths.content_roots` | [String] | Yes | Asset source directories |
| `paths.config_root` | String | No | Config directory (default: "Config") |
| `paths.source_root` | String | No | Source directory (default: "Source") |
| `paths.plugins_root` | String | No | Plugins directory (default: "Plugins") |
| `startup.default_scene` | AssetUri | Yes | Scene to load on startup |
| `targets.<name>.enabled` | bool | No | Enable target platform |
| `editor.*` | varies | No | Editor preferences |

### 2.3 Rust Struct

```rust
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectDescriptor {
    pub schema_version: u32,
    pub project: ProjectInfo,
    pub engine: EngineRequirements,
    #[serde(default)]
    pub paths: ProjectPaths,
    pub startup: StartupConfig,
    #[serde(default)]
    pub targets: TargetConfigs,
    #[serde(default)]
    pub editor: EditorConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectInfo {
    pub name: String,
    pub id: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineRequirements {
    pub min_version: String,
    #[serde(default = "default_render_pipeline")]
    pub render_pipeline: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectPaths {
    #[serde(default = "default_content_roots")]
    pub content_roots: Vec<String>,
    #[serde(default = "default_config_root")]
    pub config_root: String,
    #[serde(default = "default_source_root")]
    pub source_root: String,
    #[serde(default = "default_plugins_root")]
    pub plugins_root: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartupConfig {
    pub default_scene: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TargetConfigs {
    #[serde(default)]
    pub desktop: TargetConfig,
    #[serde(default)]
    pub web: TargetConfig,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TargetConfig {
    #[serde(default)]
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EditorConfig {
    #[serde(default = "default_true")]
    pub auto_import: bool,
    #[serde(default = "default_true")]
    pub thumbnails: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_layout: Option<String>,
}

fn default_render_pipeline() -> String { "deferred".to_string() }
fn default_content_roots() -> Vec<String> { vec!["Content".to_string()] }
fn default_config_root() -> String { "Config".to_string() }
fn default_source_root() -> String { "Source".to_string() }
fn default_plugins_root() -> String { "Plugins".to_string() }
fn default_true() -> bool { true }
```

---

## 3. Project Directory Structure

### 3.1 Full Layout

```
MyGame/
├── vibe.project.toml          # Project descriptor (VCS)
├── Cargo.toml                 # Rust workspace (optional, VCS)
│
├── Content/                   # Source assets (VCS)
│   ├── Scenes/
│   │   ├── Main.vscene
│   │   └── Main.vscene.vmeta
│   ├── Prefabs/
│   │   ├── Player.vprefab
│   │   └── Player.vprefab.vmeta
│   ├── Materials/
│   │   ├── Default.vmat
│   │   └── Default.vmat.vmeta
│   ├── Textures/
│   │   ├── wood.png
│   │   ├── wood.png.vmeta
│   │   ├── stone.png
│   │   └── stone.png.vmeta
│   ├── Meshes/
│   │   ├── player.glb
│   │   └── player.glb.vmeta
│   ├── Audio/
│   │   ├── music.ogg
│   │   └── music.ogg.vmeta
│   ├── Shaders/
│   │   └── custom.wgsl
│   └── UI/
│       └── fonts/
│
├── Config/                    # Project settings (VCS)
│   ├── default.toml           # Default configuration
│   └── platforms/
│       ├── windows.toml
│       ├── linux.toml
│       ├── macos.toml
│       └── web.toml
│
├── Source/                    # Rust game code (VCS)
│   ├── lib.rs
│   └── systems/
│
├── Plugins/                   # Optional plugins (VCS)
│
├── Tools/                     # Project-specific tools (VCS)
│
└── .vibe/                     # Generated (NOT VCS)
    ├── AssetDb/
    │   ├── registry.bin       # Binary registry (fast load)
    │   └── registry.json      # Debug view (optional)
    ├── Cache/
    │   ├── textures/          # <guid>.ktx2
    │   ├── meshes/            # <guid>.meshcache
    │   ├── thumbs/            # <guid>.png
    │   └── shaders/           # <hash>.bin
    ├── Cooked/
    │   ├── windows/
    │   │   ├── assets.pack
    │   │   └── assets.index
    │   ├── linux/
    │   ├── macos/
    │   └── web/
    ├── Logs/
    │   └── editor.log
    └── User/
        ├── layout.json        # Editor window layout
        └── preferences.toml   # User preferences
```

### 3.2 Directory Purposes

| Directory | VCS | Purpose |
|-----------|-----|---------|
| `Content/` | Yes | Source assets (textures, meshes, scenes, etc.) |
| `Config/` | Yes | Project and platform configuration |
| `Source/` | Yes | Rust game code |
| `Plugins/` | Yes | Project-specific plugins |
| `Tools/` | Yes | Custom tooling scripts |
| `.vibe/` | No | All generated/cached data |
| `.vibe/AssetDb/` | No | Asset registry database |
| `.vibe/Cache/` | No | Import pipeline outputs |
| `.vibe/Cooked/` | No | Cook pipeline outputs (per platform) |
| `.vibe/Logs/` | No | Editor and runtime logs |
| `.vibe/User/` | No | Per-user editor preferences |

---

## 4. Asset Metadata (.vmeta)

### 4.1 Format

Every source asset has a sidecar `.vmeta` file (TOML format):

```
Content/Textures/wood.png       # Source asset
Content/Textures/wood.png.vmeta # Metadata sidecar
```

### 4.2 Schema

```toml
schema_version = 1
guid = "9b8dce7c-3c9c-4d01-bdb0-4a32d5e9f4b1"
source_path = "Content/Textures/wood.png"
type = "texture2d"

[import]
importer = "texture"
srgb = true
generate_mips = true
compression = "bc7"
```

### 4.3 Import Settings by Type

**Texture:**
```toml
[import]
importer = "texture"
srgb = true               # sRGB color space
generate_mips = true      # Generate mipmaps
compression = "bc7"       # BC7 (desktop), ASTC (mobile), ETC2 (web)
max_size = 2048           # Maximum dimension
```

**Mesh:**
```toml
[import]
importer = "mesh"
generate_lods = true      # Generate LOD levels
lod_levels = 4            # Number of LODs
quantize_vertices = true  # Quantize for compression
import_materials = true   # Import embedded materials
```

**Audio:**
```toml
[import]
importer = "audio"
streaming = false         # Stream from disk
sample_rate = 44100       # Target sample rate
channels = 2              # Mono/Stereo
```

**Scene/Prefab:**
```toml
[import]
importer = "scene"
# No additional settings for v1
```

---

## 5. Asset URIs

### 5.1 Format

```
asset://<type>/<identifier>
```

### 5.2 URI Types

| Type | Example | Usage |
|------|---------|-------|
| GUID | `asset://guid/9b8dce7c-3c9c-4d01-bdb0-4a32d5e9f4b1` | Serialized references (stable) |
| Path | `asset://Scenes/Main.vscene` | Human-readable (display) |

### 5.3 Rust Implementation

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetUri {
    Guid(AssetGuid),
    Path(AssetPath),
}

impl AssetUri {
    pub fn parse(s: &str) -> Result<Self, UriError> {
        if !s.starts_with("asset://") {
            return Err(UriError::InvalidScheme);
        }
        let rest = &s[8..];
        if rest.starts_with("guid/") {
            let guid_str = &rest[5..];
            let uuid = Uuid::parse_str(guid_str)?;
            Ok(AssetUri::Guid(AssetGuid::from_uuid(uuid)))
        } else {
            Ok(AssetUri::Path(AssetPath::new(rest)))
        }
    }

    pub fn to_string(&self) -> String {
        match self {
            AssetUri::Guid(guid) => format!("asset://guid/{}", guid.to_uuid()),
            AssetUri::Path(path) => format!("asset://{}", path.as_str()),
        }
    }
}
```

---

## 6. VCS Configuration

### 6.1 Recommended `.gitignore`

```gitignore
# Vibe Engine generated data
.vibe/

# Rust build artifacts
target/

# OS files
.DS_Store
Thumbs.db

# Editor temporary files
*.swp
*.tmp
*~

# IDE settings (optional - some teams commit these)
.idea/
.vscode/
*.sublime-*
```

### 6.2 What to Commit

| Path | Commit? | Notes |
|------|---------|-------|
| `vibe.project.toml` | Yes | Project descriptor |
| `Content/**` | Yes | Source assets |
| `Content/**/*.vmeta` | Yes | Asset metadata (GUIDs!) |
| `Config/**` | Yes | Project configuration |
| `Source/**` | Yes | Game code |
| `Plugins/**` | Yes | Plugins |
| `Cargo.toml` | Yes | Rust workspace |
| `.vibe/**` | No | All generated data |
| `target/**` | No | Rust build output |

### 6.3 Important: Commit `.vmeta` Files

The `.vmeta` files contain stable GUIDs. If not committed:
- Asset references will break when collaborating
- Reimporting will assign new GUIDs
- Scene files will have broken references

---

## 7. Editor Workflows

### 7.1 Opening a Project

1. User selects `vibe.project.toml` or project folder
2. Editor validates:
   - `schema_version` is supported
   - `engine.min_version` is satisfied
   - Required plugins are available
3. Mount content roots
4. Load or rebuild asset registry (`.vibe/AssetDb/`)
5. Start file watcher for auto-import
6. Run import queue (dirty assets only)
7. Open `startup.default_scene`

### 7.2 Creating a New Project

**Wizard inputs:**
- Project name
- Location
- Template (Blank 3D, 2D, PBR Demo, etc.)
- Engine version
- Target platforms
- Initialize Git repository

**Generated artifacts:**
- `vibe.project.toml` with new UUID
- `Config/default.toml`
- `Content/Scenes/Main.vscene` + `.vmeta`
- `.gitignore`
- Optional: `Cargo.toml` for Rust game code

### 7.3 Importing Assets

When a new file is added to `Content/`:
1. File watcher detects change
2. Editor checks for existing `.vmeta`
3. If no `.vmeta`: create one with new GUID
4. Run importer based on file extension
5. Output to `.vibe/Cache/`
6. Update asset registry

### 7.4 Building/Cooking

1. Determine cook roots (default scene + "always include" assets)
2. Resolve dependency closure
3. For each asset:
   - Check if cached cook is valid (cook key match)
   - If not, cook from cache to platform format
4. Run packer to generate `assets.pack` + `assets.index`
5. Output to `.vibe/Cooked/<platform>/`

---

## 8. Templates

### 8.1 Blank 3D Template

```
BlankProject/
├── vibe.project.toml
├── Content/
│   └── Scenes/
│       ├── Main.vscene
│       └── Main.vscene.vmeta
├── Config/
│   └── default.toml
└── .gitignore
```

**Main.vscene:**
```ron
(
  schema_version: 1,
  entities: [
    (
      id: "Camera",
      components: [
        (type: "Transform", position: [0.0, 2.0, 5.0]),
        (type: "Camera", fov_y_degrees: 60.0, near: 0.1, far: 2000.0),
      ],
    ),
    (
      id: "Sun",
      components: [
        (type: "Transform", position: [10.0, 20.0, 10.0]),
        (type: "DirectionalLight", intensity_lux: 80000.0, color: [1.0, 0.98, 0.95]),
      ],
    ),
  ],
)
```

### 8.2 PBR Demo Template

Includes:
- Sample meshes (sphere, cube, plane)
- PBR materials with textures
- HDR environment map
- Point/spot lights
- Camera with post-processing

---

## 9. Platform Configuration

### 9.1 Platform Config Files

`Config/platforms/windows.toml`:
```toml
[rendering]
texture_compression = "bc7"
shader_model = "6_0"

[audio]
backend = "wasapi"

[build]
executable_name = "MyGame.exe"
```

`Config/platforms/web.toml`:
```toml
[rendering]
texture_compression = "astc"
webgpu_required = true

[audio]
backend = "webaudio"

[build]
wasm_opt = true
```

---

## 10. Future Considerations

- **Project versioning:** Schema migration system
- **Multi-user:** Collaborative editing with lock files
- **Cloud sync:** Asset synchronization
- **Project settings UI:** Editor panel for editing `vibe.project.toml`
