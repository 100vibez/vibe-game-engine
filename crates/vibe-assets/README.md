# vibe-assets

The assets of the Vibe game engine: names and handles, loaders for models and pictures, and asset packs.

## What it offers

| Type or module | What it is |
|------|------------|
| `AssetRoot`, `AssetReader` | Resources: the folder that asset paths are read against, and what reads the bytes of a file |
| `AssetPath`, `AssetNames` | The one spelling of a path, and the resource with the handle of each name |
| `Handle<T>`, `Assets<T>`, `LoadState` | A small value that names an asset, the store of the assets of one type, and whether an asset is loaded |
| `GltfLoader` | Models from glTF files (`.gltf` and `.glb`), with their materials and textures |
| `TextureLoader`, `HdrLoader` | Pictures (PNG, JPEG, WebP), and HDR pictures (`.hdr`) |
| `gpu_texture` | Textures as the GPU reads them: smaller copies, compression and a folder that keeps the result |
| `build_asset_pack`, `build_asset_pack_files`, `guid_of_name` | Write a list of assets into one pack file (`.vpack`) and its index (`.vidx`) |
| `AssetStore` | Reads assets out of a pack |
| `AssetGuid`, `VMeta`, `AssetRegistry` | Ids that stay the same when a file moves, the `.vmeta` file next to an asset, and the list of the assets of a project |
| `ProjectDescriptor` | The project file of a project, `<name>.vproject` |

A game does not call the loaders. It names an asset by text in a `Mesh`, a `Material` or a `Skybox`, and `vibe-engine` loads the file on other threads and keeps it in `Assets<T>`. This crate is for tools, and for code that wants the data itself.

## Examples

Load a model and look at its parts:

```rust,no_run
use vibe_assets::{GltfError, GltfLoader};

fn main() -> Result<(), GltfError> {
    let model = GltfLoader::load_from_file("models/king.glb")?;
    for mesh in &model.meshes {
        for part in &mesh.primitives {
            println!("{:?}: {} vertices", mesh.name, part.positions.len());
        }
    }
    Ok(())
}
```

Write assets into a pack and read one back. Here both the files and the pack are in memory; `build_asset_pack_files` and `AssetStore::open_files` do the same on the disk:

```rust
use std::io::{Cursor, ErrorKind};
use std::path::Path;
use vibe_assets::{build_asset_pack, guid_of_name, AssetReader, AssetRoot, AssetStore};

let reader = AssetReader::new(|file: &Path| match file.to_str() {
    Some("assets/words/hello.txt") => Ok(b"hello".to_vec()),
    _ => Err(ErrorKind::NotFound.into()),
});

let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
let root = AssetRoot::new("assets");
let report = build_asset_pack(&root, &reader, &["words/hello.txt"], &mut pack, &mut index)
    .expect("the file can be read");
assert_eq!(report.names, ["words/hello.txt"]);

let mut store = AssetStore::open(pack, &index).expect("the index belongs to the pack");
let hello = store.load_raw(&guid_of_name("words/hello.txt")).expect("it is in the pack");
assert_eq!(hello, b"hello");
```

A game reads all its assets from such a pack with `Game::asset_pack`. Scene files are not read from a pack yet.

## Features

Both are on by default. They choose the encoders for compressed textures:

- `encoder-block-compression`
- `encoder-texture-compressor`

## Documentation

- [Rendering Basics](../../docs/rendering/basics.md#where-files-are-read-from): the asset root, handles, and when an asset is loaded and removed
- [Materials](../../docs/rendering/materials.md): the textures of a material and of a model
- [ADR-0013](../../docs/decisions/ADR-0013-assets.md): how assets are to work, and what is still planned

## License

MIT License - see LICENSE file in repository root.
