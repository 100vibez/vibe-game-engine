# vibe-assets

Use `vibe-assets` to load models and textures in a tool or to build an asset pack.
In a game, name files in components such as `Mesh` and `Material`. The engine resolves
those names against the asset root and loads the data in the background. See
[Rendering Basics](https://docs-next.vibe-engine.com/rendering/basics#where-files-are-read-from)
for paths, handles and load states.

## Inspect a model

`read_model` reads a model file into a `Model`. From a pack it reads the form of the engine
that the build step wrote; from files it reads the glTF or GLB file.

```rust,no_run
use vibe_assets::{read_model, AssetReader, ModelError};

fn main() -> Result<(), ModelError> {
    let model = read_model(&AssetReader::default(), "models/king.glb")?;
    for mesh in &model.meshes {
        for part in &mesh.primitives {
            println!("{:?}: {} vertices", mesh.name, part.positions.len());
        }
    }
    Ok(())
}
```

## Pack assets

This example supplies one file in memory and reads it back by its asset ID.

```rust
use std::io::{Cursor, ErrorKind};
use std::path::Path;
use vibe_assets::{build_asset_pack, guid_of_name, AssetReader, AssetRoot, AssetStore};

let reader = AssetReader::new(|file: &Path| {
    if file == Path::new("assets/words/hello.txt") {
        Ok(b"hello".to_vec())
    } else {
        Err(ErrorKind::NotFound.into())
    }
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

For files on disk, use `build_asset_pack_files` and `AssetStore::open_files`.
In `vibe-engine`, `Game::asset_pack` selects the pack for assets such as models
and textures. To load named scenes from a separate pack, use `Game::scene_pack`.
[Scenes from a pack](https://docs-next.vibe-engine.com/scenes/scene-driven-games#scenes-from-a-pack)
shows how to build and use that pack.

## Features

Both texture encoders are enabled by default through `encoder-block-compression`
and `encoder-texture-compressor`.

## License

MIT License - see LICENSE file in repository root.
