# vibe-assets

Asset loading and management for the Vibe game engine.

## Overview

`vibe-assets` provides asset management:

- **Handle System** - Reference-counted asset handles
- **Asset Storage** - Type-safe asset containers
- **Texture Loading** - PNG, JPG, WebP images
- **GLTF Loading** - 3D models with materials
- **Load State Tracking** - Async loading status

## Features

### Types

| Type | Description |
|------|-------------|
| `Handle<T>` | Typed reference to an asset |
| `HandleUntyped` | Type-erased asset handle |
| `AssetId` | Unique asset identifier |
| `Assets<T>` | Storage container for assets |
| `LoadState` | Loading status enum |
| `AssetPath` | Normalized asset path |
| `AssetMeta` | Asset metadata |

### Asset Types

| Type | Description |
|------|-------------|
| `Texture` | GPU texture data |
| `MeshData` | Vertex and index data |
| `GltfScene` | Loaded GLTF scene |

## Usage

### Loading Textures

```rust
use vibe_assets::prelude::*;

fn setup(mut textures: ResMut<Assets<Texture>>) {
    // Load from file
    let handle = textures.load("textures/player.png");

    // Check if loaded
    match textures.get_load_state(&handle) {
        LoadState::Loaded => println!("Ready!"),
        LoadState::Loading => println!("Still loading..."),
        LoadState::Failed => println!("Failed to load"),
        LoadState::NotLoaded => println!("Not started"),
    }

    // Access loaded asset
    if let Some(texture) = textures.get(&handle) {
        println!("Size: {}x{}", texture.width, texture.height);
    }
}
```

### Loading GLTF Models

```rust
use vibe_assets::gltf_loader::GltfLoader;

fn load_model() -> Result<GltfScene, AssetError> {
    let scene = GltfLoader::load("models/character.gltf")?;

    for mesh in &scene.meshes {
        println!("Mesh: {} vertices", mesh.vertices.len());
    }

    for material in &scene.materials {
        println!("Material color: {:?}", material.base_color);
    }

    Ok(scene)
}
```

### Handle System

```rust
// Create handle
let handle: Handle<Texture> = assets.load("image.png");

// Clone handle (reference counted)
let handle2 = handle.clone();

// Check equality
assert_eq!(handle, handle2);

// Get asset ID
let id = handle.id();

// Convert to untyped
let untyped: HandleUntyped = handle.into();
```

### Asset Paths

```rust
use vibe_assets::AssetPath;

// Create from string
let path = AssetPath::new("textures/player.png");

// Normalize path
let path = AssetPath::new("./textures/../textures/player.png");
assert_eq!(path.as_str(), "textures/player.png");

// Get extension
assert_eq!(path.extension(), Some("png"));

// Get file name
assert_eq!(path.file_name(), Some("player.png"));
```

### Load States

```rust
pub enum LoadState {
    /// Asset loading has not started
    NotLoaded,
    /// Asset is currently loading
    Loading,
    /// Asset loaded successfully
    Loaded,
    /// Asset failed to load
    Failed,
}
```

## Supported Formats

### Images

| Format | Extension | Notes |
|--------|-----------|-------|
| PNG | `.png` | Recommended for sprites |
| JPEG | `.jpg`, `.jpeg` | Lossy, no alpha |
| WebP | `.webp` | Modern, good compression |

### 3D Models

| Format | Extension | Notes |
|--------|-----------|-------|
| GLTF | `.gltf` | Text format, separate files |
| GLB | `.glb` | Binary, single file |

## Asset Metadata

```rust
use vibe_assets::{AssetMeta, AssetType};

let meta = AssetMeta {
    path: AssetPath::new("models/tree.gltf"),
    asset_type: AssetType::Mesh,
    last_modified: Some(1703980800),
    size: Some(102400),
};
```

## Serialization

Asset paths and metadata are serializable:

```rust
use serde_json;

let path = AssetPath::new("textures/grass.png");
let json = serde_json::to_string(&path)?;
// "textures/grass.png"

let meta = AssetMeta::new(path, AssetType::Texture);
let json = serde_json::to_string(&meta)?;
```

## Error Handling

```rust
use vibe_assets::AssetError;

match assets.load_sync("missing.png") {
    Ok(handle) => println!("Loaded: {:?}", handle),
    Err(AssetError::NotFound(path)) => println!("File not found: {}", path),
    Err(AssetError::ParseError(msg)) => println!("Parse error: {}", msg),
    Err(e) => println!("Error: {:?}", e),
}
```

## Best Practices

### 1. Preload Assets

```rust
fn preload(mut assets: ResMut<Assets<Texture>>) {
    // Load during loading screen
    assets.load("player.png");
    assets.load("enemy.png");
    assets.load("tileset.png");
}
```

### 2. Use Handles, Not Paths

```rust
// Good: store handles
struct Player {
    sprite: Handle<Texture>,
}

// Avoid: store paths
struct Player {
    sprite_path: String,  // Requires lookup every time
}
```

### 3. Check Load State Before Use

```rust
fn render(assets: Res<Assets<Texture>>, player: Res<PlayerAssets>) {
    if let Some(texture) = assets.get(&player.sprite) {
        // Safe to use
    }
}
```

## Dependencies

- `image` - Image decoding
- `gltf` - GLTF parsing
- `vibe-core` - Core types
- `vibe-renderer` - GPU types

## License

MIT License - see LICENSE file in repository root.
