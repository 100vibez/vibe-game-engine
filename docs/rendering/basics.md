# Rendering Basics

The renderer draws every entity that has a `Transform`, a `Mesh` and a `Material`, seen from an active camera. The renderer considers entities with a `Transform` and a `Camera` whose `is_active` flag is true. With several active cameras, the first in entity order wins and the engine logs a warning.

## Cameras

A camera looks along its local -Z axis. `looking_at` sets the rotation for you and keeps the horizon level. It uses the current position, so call `position` first:

```rust,no_run
use vibe_engine::prelude::*;

let mut scene = SceneDocument::new("Cameras");
scene
    .spawn("Main camera")
    .position(0.0, 5.0, 10.0)
    .looking_at(Vec3::new(0.0, 1.0, 0.0))
    .camera_perspective(60.0) // vertical field of view in degrees
    .build();
```

`camera_orthographic(height)` creates a camera without perspective, whose view is `height` world units high. `spawn_camera()` is short for a 60° perspective camera.

The width of the view follows the shape of the picture, with both kinds of camera: a wider window shows more at the sides, and nothing is stretched ([REQ-RND-039](../requirements/rendering/REQ-RND-039.md)). To zoom a camera without perspective, change its `height`. It has to be a finite number above 0. Any other is drawn as 10, and the log has a warning. For pixel art, the component `PixelArtView` [fits such a camera to whole pixels](sprites.md#a-camera-that-keeps-it-sharp).

In code, `Projection::Perspective` stores the field of view in radians. Scene files store it in degrees. It stores no aspect ratio: the width follows the picture.

`near` has to be smaller than `far`, both finite, and with perspective above 0. Other planes, two equal values among them, would give a projection that is not a finite number: such a camera is drawn with `near` 0.1 and `far` 1000, and the log has a warning.

If a scene has no active camera, the renderer looks at the origin from `(0, 5, 10)`. Only one camera is drawn.

## Meshes

| Builder method | Shape |
|---|---|
| `mesh_cube()` | Cube with sides of 1 |
| `mesh_plane()` | Flat 1 × 1 square facing up, visible from above |
| `mesh_sphere()` | Sphere with a diameter of 1 |
| `mesh_cylinder(radius, height)` | Closed cylinder standing along Y |
| `mesh_capsule(radius, height)` | Cylinder with round ends. `height` is the straight part |
| `mesh_asset(path)` | Model from a `.gltf` or `.glb` file |

```rust,no_run
use vibe_engine::prelude::*;

let mut scene = SceneDocument::new("Meshes");
scene
    .spawn("Pillar")
    .position(2.0, 1.0, 0.0)
    .mesh_cylinder(0.3, 2.0)
    .material(Material::from_rgb(0.8, 0.8, 0.7))
    .build();
// With the materials of the file
scene
    .spawn("Crate")
    .mesh_asset("assets/models/crate.glb")
    .build();
// With one material for the whole model
scene
    .spawn("Red Crate")
    .position(3.0, 0.0, 0.0)
    .mesh_asset("assets/models/crate.glb")
    .material(Material::from_rgb(0.8, 0.1, 0.1))
    .build();
```

A model file is loaded with the transforms of its nodes applied. Without a `Material`, each part is drawn with its own material from the file. With a `Material`, the whole model is drawn with that one. [Materials](materials.md#materials-of-models) says what is read from the file. Every other mesh needs a `Material` to be drawn. A file that cannot be loaded is reported once in the log, and the entity is not drawn.

### Levels of detail

A thing far away does not need all of its triangles. A model file can carry the same thing several times, from fine to coarse, and each instance is drawn in the level that fits its size on the screen ([REQ-RND-155](../requirements/rendering/REQ-RND-155.md)).

Name the objects in the modelling program, and export all of them into one file, each at the same place:

| Name of the node | Drawn |
|---|---|
| `tree_LOD0` | Close by, with all that hangs on it |
| `tree_LOD1` | Farther away |
| `tree_LOD2` | Farthest. It can be a few crossed cards, or an empty node, which draws nothing |
| `stump` | In every level |

The levels change at a size on the screen: the diameter of the ball around the model, as a part of the height of the picture. Without a word about it, `tree_LOD1` takes over when the ball covers half of the height, and each further level at half of the size before. Other sizes go into `import` of the `.vmeta` file beside the model:

```json
{
  "schema_version": 1,
  "guid": "5a0f1c1e-6d0e-4c1b-9c6d-2f6f0c9f7a11",
  "type": "mesh",
  "import": {
    "lod_sizes": [0.4, 0.15, 0.02]
  }
}
```

With three levels there are two changes. The third number is the size below which the tree is not drawn at all. A tree under which one stands is larger than the picture, so numbers above 1 are useful. The size is that in the middle of the picture, so turning the camera changes nothing. There can be 16 levels, `_LOD0` to `_LOD15`.

- A level gives way to the next within a quarter of a second, in a fine pattern of pixels. Coarse levels that have the outline and the colour of the finer one are not noticed.
- Shadows are drawn from coarser levels than the picture. Keep a coarse level within the finer one, or it can put a shadow on it.
- Colliders, bounced light and rays use the finest level.
- **Levels of detail** in the [project settings](../editor/projects-and-scenes.md#project-settings), `mesh_levels` in code, says how soon levels change: `Low` at half of the distance of `High` and at once, `Off` never.
- `FrameCounts::camera` and `FrameCounts::sun_maps` have the triangles and draw calls of the picture and of each shadow map of the sun.

### One mesh at many places

Grass, scrub and stones are thousands of equal things. An entity for each of them costs time in every frame, also when it is not drawn. Give one entity the list of their places instead ([REQ-RND-158](../requirements/rendering/REQ-RND-158.md)):

```rust,no_run
use vibe_engine::prelude::*;

fn spawn_tufts(world: &mut World) {
    let tufts = [Vec3::new(2.0, 0.0, -3.0), Vec3::new(2.4, 0.0, -3.1)];
    let places = tufts.map(|position| Place {
        rotation: Quat::from_rotation_y(position.x),
        scale: 0.8,
        ..Place::at(position)
    });
    world.spawn((
        Transform::default(),
        Mesh::asset("assets/models/tuft.glb"),
        Places::new(places).thinned(30.0, 90.0),
    ));
}
```

The mesh is drawn once at each place and not where the entity is. A place is a position, a turn and one scale, seen from the entity, and the places move with it. They are not entities: nothing can be asked of one of them, no ray of the bounced light meets them, and no collider stands there. A stone that a car can hit stays an entity.

- `thinned(near, far)`: up to `near` metres from the camera every place is drawn, from `far` on none, and between them fewer and fewer. The same ones stay when the camera moves, and the same ones are drawn in every run and on every machine.
- The places are sorted into tiles, cubes of 16 m (`Places::in_tiles` takes another side). A frame decides for a tile, not for a place: all things of a tile have one level of detail, that of the nearest of them, and change it in the same frame.
- All tiles of one mesh that are at the same level of detail are one draw call for each of its materials.
- Shadows of the sun follow the same thinning, measured from where the shadow map was made. A map is kept while the camera stays within a tenth of what the map reaches, so out where the last things stand, one can be without its shadow for that stretch, or a shadow without its thing. A tile whose largest thing is smaller than a texel of a map is not on it.
- The places of an entity that moves move as an entity does, also for what is smoothed over time. A camera without perspective draws every place: nothing is smaller far away on its picture.
- A material that is blended with what is behind it is not drawn at places. Use one with holes (`alpha_cutoff`).
- **Places** in the [project settings](../editor/projects-and-scenes.md#project-settings), `places` in code, has the levels of hardware: `Low` has a quarter of the places of each tile (rounded up, so a thing alone in its tile stays), to half of the distances, without shadows of the sun, `Medium` five eighths to three quarters of the distances, `Off` none.
- Each place takes 272 bytes on the GPU for each material of the mesh. A list is made in code for now; scene files and packs do not hold it yet.

### Where files are read from

The path of a model, of a texture of a `Material`, of the picture of a `Sprite` or a `Skybox`, of the sheet of a `SpriteAnimation` and of the font of a `TextOnScreen` or a `TextInWorld` is read against the **asset root**. A game names the root before it runs:

```rust,ignore
Game::new()
    .resource(AssetRoot::new("/opt/chess/assets"))
    .scene("scenes/board.json")
    .run();
```

Without `AssetRoot`, the root is the working directory of the process.

- A path that is absolute is read as it is.
- Two spellings of one path are one file: `models/king.glb`, `./models/king.glb` and `models\king.glb` are the same. The case of letters counts.
- A file that a model file names is read against the folder of the model file.
- The root does not apply to the path of a scene file.
- Set the root once, before the first frame. A change later does not reach the entities that exist.

#### Naming an asset by its identity

A path breaks when the file moves. Every field that takes a path of an asset also takes its identity, the GUID in the `.vmeta` file beside it, which the editor makes:

```text
asset://guid/550e8400-e29b-41d4-a716-446655440000?path=models/white%20king.glb
```

- The asset is found after you move or rename the file together with its `.vmeta`.
- The path after `?path=` is only for the person who reads the scene. You can leave it out, and the engine does not use it. When it is old, the log says so once for each asset. Write `%`, `#`, `?`, `&` and spaces in it as `%25`, `%23`, `%3F`, `%26` and `%20`.
- A path and an identity of the same file are one asset, which is read once.
- An identity that no asset has, or that two assets have, makes the asset [failed](#whether-an-asset-is-loaded), with an error that names it. The editor [gives a copy an identity of its own](../editor/asset-browser.md) when it can tell which file is the copy.
- `Scenes`, the cells of a world and a scene inside a scene take the identity of a scene too.
- The editor writes identities when it saves a scene, and shows the path that each asset has now. `vibe-editor --name-assets-by-identity <folder of the project>` converts all scenes of a project without a window. Its exit code is 1 when a name could not be converted.
- **When the `.vmeta` files of a project were lost**, the editor makes new ones, and no identity in the scenes finds its asset. Get the old files back if you can, from version control or from the first project. If not, run `vibe-editor --name-assets-by-old-path <folder of the project>`. It does what the option above does, and gives each such name the identity of the file at the path after `?path=`. It lists what it found: look at the list, since another file can be at an old path now.
- **These stay paths, and have to be changed by hand when the file moves** (a [move in the editor](../editor/asset-browser.md#rename-and-move) changes the start scene, and lists the others): the names of scenes and assets in the code of a game, `startup.default_scene` in the project file, and the names inside an asset file, such as the picture of a sprite sheet.
- The identities are read once, when the game starts. A game that plays in the editor's Viewport is told when a `.vmeta` changes.
- A build has the identities in its pack. In a browser, identities work with a pack only.
- The engine reads the `.vmeta` files under `AssetRoot` on a thread while the game starts. Without `AssetRoot`, the first frame that uses an identity waits for them. Hidden folders, and those with a file `CACHEDIR.TAG` such as Cargo's `target`, are left out. 10,000 of them take 0.05 to 0.2 s, and up to 0.3 s the first time after the computer starts ([ADR-0189](../decisions/ADR-0189-assets-are-named-by-identity.md)).

### The handle of an asset

A game names an asset by text. For each entity the engine keeps a second component with the **handle** of every asset that the text names. A handle is a small value that is copied and compared.

| The game writes | The engine keeps | With |
|---|---|---|
| `Mesh` that names a model | `MeshAssets` | `model()` |
| `Material` that names a texture | `MaterialAssets` | `base_color()`, `metallic_roughness()`, `normal()`, `emissive()`, `ao()` |
| `Sprite` that names a picture | `SpriteAssets` | `picture()` |
| `SpriteAnimation` that names a sheet | `SpriteAnimationAssets` | `sheet()` |
| `Skybox` that names a picture | `SkyboxAssets` | `picture()` |
| `TextOnScreen` that names a font | `TextOnScreenAssets` | `font()` |
| `TextInWorld` that names a font | `TextInWorldAssets` | `font()` |

- Two entities that name the same file have equal handles, however the path is spelled.
- The handle is there from the frame in which the name is written, for a system in the phase `Collect` or later. It follows the name when the name changes, and goes when the component goes.
- A `Mesh` of a primitive shape, a `Material` without a texture, a `Sprite` or a `Skybox` without a picture and a `TextOnScreen` or a `TextInWorld` without a font have no handle component.
- A game reads these components and does not write them. They are not part of a scene file.

### A file is read once

The engine reads the file of a model, of a texture, of the picture of the sky and of a font once, however many entities name it and however they spell its path.

- A model that one entity draws with a `Material` and another without one is read once, and both draw the same meshes.
- The pictures that a model file names are read with the model. A `Material` that names one of them shows the same picture, and the file is read once.
- A file that cannot be read is reported once and is not asked for again.

The engine reads every such file through the resource `AssetReader`. Without one it reads the disk. A game or a test can give another one, for example one that reads from memory:

```rust,ignore
Game::new()
    .resource(AssetReader::new(|file| my_archive.read(file)))
    .run();
```

Set the reader before the first frame. The reader gets the file under the asset root.

A game can read all its assets from one pack in place of files ([REQ-ASSET-013](../requirements/assets/REQ-ASSET-013.md)). A tool of the game writes the pack with `build_asset_pack_files`, from a list of names ([REQ-ASSET-012](../requirements/assets/REQ-ASSET-012.md)):

```rust,ignore
use vibe_engine::assets::{build_asset_pack_files, AssetReader, AssetRoot};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let names = ["models/king.glb", "textures/board.png"];
    build_asset_pack_files(
        &AssetRoot::new("assets"),
        &AssetReader::default(),
        &names,
        "game.vpack".as_ref(),
        "game.vidx".as_ref(),
    )?;
    Ok(())
}
```

```rust,ignore
Game::new()
    .asset_pack("game.vpack", "game.vidx")
    .scene("scenes/board.json")
    .run();
```

- The game names its assets as before, by their paths against the asset root. No component and no scene changes.
- No file under the root is opened. A name that the pack does not have is an asset that failed; the file is not read in its place.
- A model is written into the pack in the form of the engine, under the name of its source file ([REQ-ASSET-018](../requirements/assets/REQ-ASSET-018.md)). The game reads that form and does not read the glTF file. The buffers of the model are inside the form. A picture that a material of the model shows as a file of its own stays an asset of its own and has to be in the list too, once for all the models that show it.
- What a model file has and the form does not carry, such as skins or cameras, is in `AssetPackReport::left_out`, by model.
- A game refuses a model whose form is of another version of the engine, with an error that says to build the pack again.
- `vibe_engine::assets_of_scenes` makes the list from scenes: every model, picture, sky picture, font and sound that their entities name, with the pictures of each model. `SceneAssets::build_pack_files` then writes the pack, and takes a second list for the assets that only code names.
- `Game::asset_pack_bytes` takes the pack and its index from memory.
- A scene file is not read from the pack.
- The resource `AssetNames` gives the handle of a name without an entity, and the name of a handle.

`AssetPlugin` adds this. It is one of the `DefaultPlugins`.

### Whether an asset is loaded

The engine starts to load an asset in the frame in which an entity names it. Other threads read and decode the file, and frames go on. Some frames later the asset becomes loaded or failed, in the phase `Derive`. Until then the entity is drawn without it: a model and a sprite are not there, and a texture is the default texture.

The renderer then makes its own copies of a loaded asset: the textures of a picture, and the meshes of a model. Threads make them too, so frames go on, and the entity is drawn without the asset until its copies are there. A model without a `Material` appears when its meshes and all the textures of its file are made.

- **The stores** are the resources `Assets<Model>` for models, `Assets<EncodedImage>` for the pictures of materials, `Assets<HdrImage>` for sky pictures, `Assets<FontFile>` for fonts, `Assets<Sound>` and `Assets<StreamedSound>` for sounds ([Audio](../systems/audio.md#sounds-are-assets)), and `Assets<Sheet>` for [sheets](sheets.md). `load_state` answers for a handle with `Loaded`, `Failed` with the reason, or `Loading`. `get` gives the data of a loaded asset.
- **The events** `AssetLoaded` and `AssetFailed` are sent once for each asset, with its handle and its name.
- **The marks** are components that the engine keeps on entities. `WaitingForAssets` is on an entity that names an asset that is not loaded yet, and `FailedAssets` is on one that names an asset that failed.

```rust,ignore
fn show_the_world(
    waiting: Query<(), With<WaitingForAssets>>,
    queue: Res<AssetQueue>,
    mut screen: ResMut<Screen>,
) {
    if waiting.is_empty() && queue.copying() == 0 {
        *screen = Screen::Game;
    }
}
```

The marks say that the assets are loaded. `AssetQueue::copying` says how many copies the renderer is still making, so 0 means that the picture shows what is loaded. The renderer writes the count when it has drawn a frame: read both in the phase `Update`, where they fit together.

A model that failed is not drawn. A texture that failed is replaced by the default texture, the picture of a sprite by white, and a font that failed by the built-in font. Each failure is written to the log once, and the file is not read again while the program runs.

A picture whose file is damaged after its first bytes is `Loaded` at first. The renderer finds the damage when it makes the texture, and the asset becomes `Failed` in the next frame, with its event and its mark.

A handle that no entity has named has the state `NotLoaded`. So has the handle of an asset that was removed.

The engine has no setting that makes a frame wait for an asset. A game that wants to wait reads the marks, as above. Two resources help:

- `AssetQueue` counts the files that are still read (`reading`), the assets that are read and wait to be taken (`finished`), and the copies that the renderer is still making (`copying`).
- `AssetBudget` is the time that the engine may use in one frame to take finished assets into the stores and to send finished copies to the GPU. It takes at least one of each. The default is 2 milliseconds.

`SceneRenderer` and `HeadlessRenderer` are different: they load every asset and wait for every copy before they draw a frame, so a picture never misses one.

### When an asset is removed

The engine counts the **uses** of each asset. A use is a component that names the asset, on an entity that exists. A model also uses the pictures that its file names.

An asset that nothing has used for a wait is removed, in the phase `Derive`: its data leaves the store, its state is `NotLoaded` again, and the renderer frees its meshes and textures. An entity that names it later gets the same handle, and the file is read again. An asset that is used again before the wait is over is kept.

The wait is the resource `AssetRemovalWait`. The default is 5 seconds. With a wait of zero, an asset is removed in the frame in which its last use ended.

```rust,ignore
Game::new()
    .resource(AssetRemovalWait(Duration::from_secs(30)))
```

A handle alone does not keep an asset. To keep one loaded without an entity, for example the models of the next level, **hold** it:

```rust,ignore
fn hold_the_next_level(mut holds: ResMut<AssetHolds>, mut names: ResMut<AssetNames>) {
    let tree: Handle<Model> = holds.hold(&mut names, "models/tree.glb");
    // Later, when the level is over:
    holds.end(tree);
}
```

A held asset starts to load in the frame of the hold and is not removed until the hold ends. Two holds of one asset need two ends. A name whose file is missing gives a handle too, and its state becomes `Failed`.

An asset that failed keeps its state when its last use ends.

### When a game changes a store itself

A game can also change a store of assets with its own hands: `Assets::get_mut` gives the data of an asset to be changed, `insert_with_id` puts other data under a handle, and `remove` and `clear` take data out. The renderer follows the store:

- An asset that is taken out is no longer drawn in the next frame, and its copies on the GPU are freed.
- An asset with other data is drawn in every frame: with the copy of before until the copy of the new data is ready, then with that one. Threads make the copy, and no frame waits for it, so the new data is seen one frame later at the earliest, and later for a model with pictures inside its data, which are compressed again. A model is always drawn whole: its mesh, its materials and its pictures are of the same data.

```rust,ignore
fn wave_the_flag(mut models: ResMut<Assets<Model>>, flag: Res<Flag>) {
    if let Some(cloth) = models.get_mut(&flag.0) {
        // Move the corners of the cloth. The flag is drawn in every frame, a frame or
        // more behind the store: one copy of it is on its way at a time, and each one
        // that arrives is shown.
    }
}
```

- `get_mut` counts as a change whenever it is called, also when nothing is written: ask for the data only in the frames in which it changes.
- A model that changes often should name its pictures as files of their own. Pictures inside the data of the model are made into textures again with every copy.
- An asset with a file that is taken out while an entity still names it is read again from its file. If the game puts data of its own under the handle while the file is read, the game's data stays.
- Data that the game made itself, under a name that is no file, is looked for as a file when it is taken out while an entity names it: the state of the asset becomes `Failed`. Data under the handle again makes it `Loaded`, but it is drawn only after something else changed what is drawn, for example an entity that is spawned (finding #1432).
- A sound that is playing goes on with the data that it started with. A sound that starts later plays what the store holds.
- The colliders that the engine makes from a model or from a tile layer follow such a change too. A collider made from a model keeps its shape until the new one is cooked, which can take some frames (REQ-PHYS-027, REQ-PHYS-029).

## Parents and children

A child is placed relative to its parent. This applies to meshes, cameras and lights:

```rust,no_run
use vibe_engine::prelude::*;

let mut scene = SceneDocument::new("Hierarchy");
let car = scene.spawn("Car").position(10.0, 0.0, 0.0).build();
scene
    .spawn("Roof light")
    .parent(car)
    .position(0.0, 2.0, 0.0) // two units above the car
    .component("PointLight", &PointLight::new(Vec3::ONE, 8.0))
    .build();
```

The direction of a directional or spot light is a field of the light, relative to its entity. Rotating the entity or one of its parents turns the light, like the headlights of a car. On an entity without rotation, the direction is the one in the world.

## Vertex data

A mesh built in code uses `MeshData`, with 48 bytes per vertex:

| Location | Field | Type | Offset |
|---|---|---|---|
| 0 | `position` | `[f32; 3]` | 0 |
| 1 | `normal` | `[f32; 3]` | 12 |
| 2 | `uv` | `[f32; 2]` | 24 |
| 3 | `tangent` | `[f32; 4]` | 32 |

`tangent.xyz` points along U. `tangent.w` is +1 or -1 and gives the direction of V: `bitangent = cross(normal, tangent.xyz) * tangent.w`. Triangles are counter-clockwise seen from the front, and their backs are not drawn, except on transparent materials.

## Rendering without a window

`HeadlessRenderer` draws a scene into an image, through the same code as `Game`. The automated rendering tests use it:

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;

fn main() -> Result<(), String> {
    let mut scene = SceneDocument::new("Offscreen");
    scene.spawn_cube().build();

    let config = RenderConfig::default();
    let mut renderer = HeadlessRenderer::new(scene, config, 640, 360)?;
    let image = renderer.render(1)?; // draws one frame
    image.save("cube.png").map_err(|err| err.to_string())?;
    Ok(())
}
```

Pass a larger frame count when TAA is on, as it needs several frames to settle.

## Rendering into a texture of your own

For this example add `wgpu = "31"` under `[dependencies]` in the game’s `Cargo.toml` to name the GPU types directly.

A program that has a window and a GPU device already, such as a tool with an interface, draws a scene with `SceneRenderer`. The picture is the one that `Game` draws. The program gives the texture and, if it wants, a camera that is not in the scene:

```rust,no_run
use vibe_engine::advanced::RenderContext;
use vibe_engine::assets::AssetRoot;
use vibe_engine::prelude::*;
use vibe_engine::render::{SceneRenderer, TextureSettings};

fn example(
    gpu: (wgpu::Instance, wgpu::Adapter, wgpu::Device, wgpu::Queue),
    format: wgpu::TextureFormat,
    view: &wgpu::TextureView,
    scene: &SceneDocument,
) -> Result<(), Box<dyn std::error::Error>> {
    // `gpu` is the instance, the adapter, the device and the queue of the program.
    let context = RenderContext::on_device(gpu, format, (1280, 720));
    let (config, textures) = (RenderConfig::default(), TextureSettings::default());
    let mut renderer = SceneRenderer::new(context, config, &textures, AssetRoot::default())?;

    // In every frame:
    renderer.show(scene)?; // costs little when the scene did not change
    renderer.look_from(Vec3::new(0.0, 2.0, 8.0), Quat::IDENTITY, Camera::default());
    renderer.draw(view, 1.0 / 60.0)?;
    Ok(())
}
```

Make the instance with `RenderContext::instance`: it offers the [graphics APIs](../getting-started/specs.md#graphics-apis) that the engine draws with, and not OpenGL. Ask for the device with `RenderContext::request_device`: the renderer needs more than the default limits of `wgpu`.
