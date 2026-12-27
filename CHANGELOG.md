# Changelog

## Unreleased

Selected changes on the development branch. The first release is subject to the
[release readiness checks](devlog/process/sdlc.md#46-integration). The entries below
carry no commitment to ship a particular feature.

### Projects and scenes

- Use a project file ending in `.vproject` and scenes ending in `.vscene`. When
  moving an older project, check scene paths in the project file after renaming.
  See [the project guide](docs/editor/projects-and-scenes.md),
  [REQ-ASSET-015](docs/requirements/assets/REQ-ASSET-015.md) and
  [REQ-SCENE-032](docs/requirements/scene/REQ-SCENE-032.md).
- A component can name an asset by its identity, the GUID in the `.vmeta` file beside
  it, and then finds it after a move. Paths work as before. Keep the `.vmeta` files in
  version control. Two assets with one GUID are an error that names both; before, the
  later one took the place of the first. The editor gives a file that was copied with its
  `.vmeta` a GUID of its own when it can tell which one is the copy. See
  [the guide](docs/rendering/basics.md#naming-an-asset-by-its-identity) and
  [REQ-ASSET-014](docs/requirements/assets/REQ-ASSET-014.md).

### Editor

- Drop a picture, a sound or a scene from the Assets pane on a field of the Inspector that takes
  it, as a model. See [REQ-EDITOR-299](docs/requirements/editor/REQ-EDITOR-299.md).
- A file that changes in a linked folder reaches the game that plays in the Viewport, and
  `--name-assets-by-identity` converts the scenes in linked folders too.
- Change only the capital and small letters of an asset's name, as from `hero.png` to `Hero.png`.
- Undo and redo a rename, a move, a new folder, a copy or a deletion in the Assets pane.
  Ctrl+Z (Cmd+Z on macOS) is for files after a click in that pane, else for the scene, and the
  Edit menu says which step it takes back. See
  [the guide](docs/editor/asset-browser.md#undo-and-redo) and
  [REQ-EDITOR-304](docs/requirements/editor/REQ-EDITOR-304.md).
- Delete an asset in the Assets pane on macOS and Linux. It goes to the trash of the system
  after a question that lists what uses it. See [the guide](docs/editor/asset-browser.md#delete)
  and [REQ-EDITOR-302](docs/requirements/editor/REQ-EDITOR-302.md).
- Duplicate an asset in the Assets pane with Ctrl+D (Cmd+D on macOS). The copy keeps the
  import settings and gets an identity of its own. See
  [the guide](docs/editor/asset-browser.md#duplicate) and
  [REQ-EDITOR-301](docs/requirements/editor/REQ-EDITOR-301.md).
- Make a folder in the Assets pane: right-click a folder or the empty space and choose
  **New Folder...**. See [the guide](docs/editor/asset-browser.md#make-a-folder) and
  [REQ-EDITOR-300](docs/requirements/editor/REQ-EDITOR-300.md).
- Assets in a linked folder get an identity, so a scene can name them by it. The editor makes
  their `.vmeta` files in that folder. See
  [the guide](docs/editor/asset-browser.md#what-is-listed) and
  [REQ-ASSET-014](docs/requirements/assets/REQ-ASSET-014.md).
- Rename an asset in the Assets pane with F2, and move it by dragging it onto a folder. Scenes
  that name it by its identity still find it. A list shows first what names it by its path. A
  glTF model takes its own files along. See [the guide](docs/editor/asset-browser.md#rename-and-move)
  and [REQ-EDITOR-276](docs/requirements/editor/REQ-EDITOR-276.md).
- A save names every asset of a scene by its identity, so a moved file is still found. The
  Inspector shows the path that the asset has now. To convert all scenes of a project at
  once, run `vibe-editor --name-assets-by-identity <folder>`; it changes nothing else in
  the files. Asset names in game code and the start scene stay paths. `Scenes` and worlds
  take an identity too. A field of your own component that is declared as an asset now holds
  an identity: open its file with `AssetRoot::file_of`. Build a game again before you play it
  in the editor. See
  [REQ-EDITOR-299](docs/requirements/editor/REQ-EDITOR-299.md).
- Repair the scenes of a project whose `.vmeta` files were lost:
  `vibe-editor --name-assets-by-old-path <folder>` finds each asset by the path that the
  scene still has. See [the guide](docs/rendering/basics.md#naming-an-asset-by-its-identity)
  and [REQ-EDITOR-303](docs/requirements/editor/REQ-EDITOR-303.md).
- When playing in the viewport, Stop keeps scene edits by default. Choose
  **Edit → Undo Changes Made During Play** before the next scene edit to revert them
  together. See [REQ-EDITOR-262](docs/requirements/editor/REQ-EDITOR-262.md) and
  [PR #952](https://github.com/100vibez/vibe-game-engine/pull/952).

### Rendering

- An orthographic view of a large scene has the light of its rooms and shades as a view with
  perspective has it. See [REQ-RND-110](docs/requirements/rendering/REQ-RND-110.md).
- A still picture with temporal smoothing is no longer brighter by up to 0.1 %. What a pixel remembers
  about thin things counted as light. See
  [ADR-0205](docs/decisions/ADR-0205-thin-things-come-and-go-step-by-step.md#correction).
- The picture can be sharpened, which brings back fine detail that temporal smoothing takes:
  `"sharpness": 0.5` in the render settings of the project, or a value of its own in a scene's
  `SceneFilm`. The default is 0, and pictures stay as they were. `RenderChoices` is no longer
  `Eq`, because the value has decimals. See
  [Sharpness](docs/rendering/post-processing.md#sharpness) and
  [REQ-RND-135](docs/requirements/rendering/REQ-RND-135.md).
- A lamp smaller than a pixel keeps its glow under temporal smoothing, down to half a pixel. When
  it is turned off, its glow fades within 40 frames and is not gone at once. See
  [the guide](docs/rendering/post-processing.md),
  [REQ-RND-103](docs/requirements/rendering/REQ-RND-103.md) and
  [ADR-0206](docs/decisions/ADR-0206-a-lamp-under-a-pixel-is-waited-for.md).
- A built-in shape that is scaled to hundreds of metres is drawn in triangles of at most
  128 m, so that what is drawn on it stays still on a graphics card when the camera turns:
  the pattern of the ground of a new scene flickered on an RTX 2080 SUPER. The grid of the
  editor has no gaps at the horizon on such a card. See
  [REQ-RND-120](docs/requirements/rendering/REQ-RND-120.md) and
  [ADR-0198](docs/decisions/ADR-0198-long-triangles-of-built-in-shapes-are-divided.md).
- A scene can choose its tone curve in place of that of the project: `tone_curve` of
  `SceneGrade`, or the row Tone Curve of Color Grading in the Environment pane. `AgX`
  brings bright warm light towards white where the default turns it yellow. A scene
  that names no curve keeps its picture. See
  [the guide](docs/rendering/post-processing.md#the-tone-curve-of-a-scene) and
  [REQ-RND-119](docs/requirements/rendering/REQ-RND-119.md).
- Dithering: the picture gets noise of one step before it is rounded to 8 bits, so a
  slow change of a dark colour no longer shows as bands. It is on by default with a
  pattern that stays, so a picture that asserts exact bytes changes by a step: set
  `"dithering": "Off"` in the render settings of the project, or `dithering` of a scene's
  `SceneFilm`. The ready configuration for 2D games has none. See
  [Dithering](docs/rendering/post-processing.md#dithering) and
  [REQ-RND-108](docs/requirements/rendering/REQ-RND-108.md).
- With fast smoothing, film grain is added before the picture is rounded to 8 bits, as it is
  without: the picture stays light in floats until the last pass, which adds the grain and the
  dithering and rounds once. A pass of a game at `Point::AfterToneMapping` now reads and writes
  light in floats on every target, and is drawn under the grain: take the format of its texture
  from `FrameBuilder::tone_mapped_desc`. Fast smoothing finds its edges in light on every
  target; in a browser it read encoded values before. With fast smoothing the frame takes
  14.7 MB more at 2560 × 1440. See
  [the record](docs/decisions/ADR-0188-noise-before-the-rounding.md) and
  [REQ-RND-108](docs/requirements/rendering/REQ-RND-108.md).
- The glow of a lamp no longer disappears at once when the lamp leaves the picture: bloom also
  draws what glows just beside it. This holds for solid and transparent bodies, sprites, tiles
  and the sun. A picture with a bright place near its edge gets a little darker at the rim. Set
  `edge` of a scene's `SceneBloom` to 0 for the picture of before. See
  [Bloom](docs/rendering/post-processing.md#bloom),
  [REQ-RND-106](docs/requirements/rendering/REQ-RND-106.md) and
  [REQ-RND-111](docs/requirements/rendering/REQ-RND-111.md).
- The border of bloom takes its memory, 146 MiB at 2560 × 1440, only when a light first comes near
  the edge of the picture. See [REQ-RND-106](docs/requirements/rendering/REQ-RND-106.md).
- The glow of distant lamps no longer flickers while the camera turns under temporal
  smoothing. See [REQ-RND-112](docs/requirements/rendering/REQ-RND-112.md).
- The glow of a lamp just beside the picture no longer wavers or falls in stairs when the lamp
  moves slowly, and a lamp that comes out from behind a wall there brightens as evenly as one
  in the picture. See [REQ-RND-106](docs/requirements/rendering/REQ-RND-106.md).
- Light that bounces changes in steps that the eye does not see, from the first picture of
  a scene on. By default 90 % of the light of a lamp that is switched has arrived after
  1.2 to 2 seconds at 60 frames a second, where it took 0.6 to 1.5. Set
  `SceneBouncedLight::largest_step` higher, or to 0 for light at once. See
  [REQ-RND-105](docs/requirements/rendering/REQ-RND-105.md).
- A lamp and its glowing body light a room once. If a candle beside a lamp loses its
  light, or a lamp with two bulbs is too bright, say whose glow it is with `GlowOfLamp`.
  See [REQ-RND-102](docs/requirements/rendering/REQ-RND-102.md).
- A normal map from a file with 16 bits for each channel keeps them, so a highlight on
  a nearly flat surface no longer shows the lines of 8 bits, in a browser as well, which keeps
  such a map as floats. Such a map is not compressed; `"normal_bits": "eight"`
  in the picture's `.vmeta` file gives the compressed map of before. See
  [REQ-ASSET-031](docs/requirements/assets/REQ-ASSET-031.md) and
  [Materials](docs/rendering/materials.md).

### Game systems

- A game whose first scene or world cannot be loaded says so on the screen, with its name and the
  reason. It showed an empty world and nothing else. See
  [the guide](docs/scenes/scene-driven-games.md) and
  [REQ-SCENE-002](docs/requirements/scene/REQ-SCENE-002.md).
- A build has the assets in the fields that your component types declare as assets. Such a
  file was left out without a word. A build now fails when the file is missing, and names the
  scene and the entity. See [the guide](docs/scenes/scene-driven-games.md#a-build-of-a-project)
  and [REQ-ASSET-024](docs/requirements/assets/REQ-ASSET-024.md).
- A character that walks very slowly climbs a step within its limit. With 60 steps of the
  simulation in a second it did not under 0.006 m/s, with 240 not under 0.024 m/s. See
  [REQ-PHYS-021](docs/requirements/physics/REQ-PHYS-021.md).
- A character that starts or is put too low in a mesh of triangles comes out of it, from any
  depth less than its height. It stayed in the ground from 0.5 m and fell through from 1.4 m.
  See [REQ-PHYS-022](docs/requirements/physics/REQ-PHYS-022.md).
- A shape cast is exact to 1 mm over up to 400 m, on boxes and meshes of up to 1 km and on
  round colliders and hulls of up to 100 m, where it was off by up to 25 cm. Only a cast that
  nearly goes along a round side, or the top of a cylinder or a hull, ends early by more. A
  character no longer misses a large wall. A
  step with characters takes as long as before or less. In a release build a cast of a
  box or a cylinder onto a cylinder or a hull takes up to about a third longer, and one of a
  ball onto a ball 0.1 to 0.3 µs, about ten times as long. Most others are faster. See
  [REQ-PHYS-018](docs/requirements/physics/REQ-PHYS-018.md).
- The renderer follows a store of assets that a game changes itself. After
  `Assets::get_mut` or `insert_with_id` over an asset, the asset is drawn with the copy
  of before until the copy of the new data is ready; before, the first copy stayed for
  good. A used asset with a file that a game takes out of its store is read again from
  the file. See [REQ-ASSET-030](docs/requirements/assets/REQ-ASSET-030.md).

- A scene has the same settings (ambient light, fog, bloom, grading, film,
  bounced light) whichever scene came before it. A setting that the new scene does not have goes back to what the
  program had set, or its resource goes away; before, that of the scene before stayed.
  A system that reads such a resource takes `OptionalRes`. See
  [REQ-SCENE-025](docs/requirements/scene/REQ-SCENE-025.md) and
  [the guide](docs/scenes/scene-driven-games.md#how-long-the-settings-of-a-scene-last).
- A game can set a simultaneous voice limit and per-source priorities. See
  [REQ-AUDIO-012](docs/requirements/audio/REQ-AUDIO-012.md) and
  [PR #1043](https://github.com/100vibez/vibe-game-engine/pull/1043).
- A menu is as wide as its texts need: a label or a button text that is wider than a
  button of the look widens every row, and a text wider than a share of the screen
  (`MenuLook::widest_row`, 0.8 by default) is broken into lines. `MenuLayout::of` takes
  the new `MenuTexts` as a third argument, and a `MenuLook { .. }` that names every field
  needs the new one or `..MenuLook::default()`. See
  [REQ-UI-002](docs/requirements/ui/REQ-UI-002.md) and [the menu guide](docs/systems/ui.md).
- A character that the font of a text lacks comes from the first loaded font of the game that
  has it, in the order of the paths of the font files, and no longer in the order in which the
  files happened to be read or drawn. Menus are measured and drawn with the same fonts, so a
  menu with such a character reacts to the mouse where it is drawn. Moving or renaming a font
  file can change which font gives such a character.
- Menus report focus changes and accept game-defined key bindings. See
  [REQ-UI-009](docs/requirements/ui/REQ-UI-009.md) and
  [PR #1042](https://github.com/100vibez/vibe-game-engine/pull/1042).

## Historical milestones

The monthly notes below describe work at the time. Their counts, plans and references
to earlier editor widgets are preserved for historical context.

---

## January 2026

### Completed

- **Asset Pack System v1** - Complete binary asset packaging system with 291 tests passing. New modules: pack, index, project, registry, packer, store, vmeta, guid, uri. Key features: binary pack format (.vpack/.vidx), zstd/lz4 compression, deterministic builds, GUID-based asset identity, asset:// URI scheme, project descriptor support.
- **Code Refactoring (Phase 2)** - Refactored app/mod.rs from 1408 → 981 lines, extracted 9 focused modules: window_events, context_menus, input, menus, playmode, prefs, scene_ops, tools. Fixed all clippy warnings in vibe-editor.
- **Code Refactoring (Phase 1)** - Split 6 large modules (>2000 LOC) into 40 focused files: asset_browser, auto_render, pbr, taa, menu, mod.rs
- **GPU-Driven Rendering (Phase 1)** - Render graph, GPU scene buffers, frustum culling, indirect drawing
- **TAA** - AAA-quality temporal anti-aliasing with compute shader, Halton jitter, variance clipping
- **Fog System** - Linear, exponential, exponential squared modes with height fog
- **Contact Shadows** - Screen-space ray marching for fine shadow detail
- **FXAA** - Production-grade implementation with quality presets
- **Editor Context Menus** - Right-click menus with submenus for viewport and hierarchy
- **Editor Copy/Paste** - Multi-selection support with undo/redo
- **SplitPanel Widget** - Resizable split panes with hover states and cursor icons
- **TabControl Widget** - Tabbed containers with closable tabs
- **DockContainer Widget** - Flexible docking layout with binary split tree, splitter drag, panel management
- **Editor Layout System** - Panel registry, layout presets (Standard, Wide, Debug), layout switching via menu
- **Dialog System** - Modal dialogs with backdrop, draggable title bar, keyboard shortcuts (Escape/Enter)
- **DialogManager** - Dialog lifecycle management, event routing, stack support for nested dialogs
- **Dropdown Widget** - Selection widget with expandable options list, keyboard navigation (Up/Down/Enter)
- **Create Project Dialog** - Editor dialog with text inputs for project name and location
- **Renderer Overhaul (Phase 2)** - Render graph pipeline builder, modular pass system with resource declarations, debug visualization passes (depth/HiZ/overdraw/shadow cascades), HiZ pyramid generation fix (per-mip uniform buffers), improved CSM/PBR integration, frame capture system, and runtime configuration hooks

### In progress in January 2026

- Layout persistence to preferences
- Drag-and-drop panel rearrangement

---

## December 2025

### Completed

- **Post-Processing Pipeline** - HDR, Bloom, Tonemapping (ACES, Reinhard, etc.), SSAO
- **IBL GPU Migration** - 97% faster startup with GPU compute for irradiance/prefilter maps
- **PBR Rendering** - Cook-Torrance BRDF, metallic-roughness workflow
- **Shadow Mapping** - PCF filtering with configurable quality
- **Multi-Light Support** - Directional (4), Point (64), Spot (32) lights
- **Editor Foundation** - 3D viewport, hierarchy panel, property inspector, asset browser
- **Undo/Redo System** - Command-based history with keyboard shortcuts
- **vibe-ui Core Widgets** - Button, TextBox, Tree, Panel, Menu, PropertyGrid

---

## November 2025

### Completed

- **Physics Integration** - Rapier 3D with rigid bodies, colliders, forces, ray casting
- **Asset Pipeline** - GLTF loading, texture management, HDR environment maps
- **Input System** - Keyboard, mouse, touch support
- **Scene Serialization** - JSON-based scene format with spawner

---

## October 2025

### Completed

- **Core Foundation** - ECS, game loop, transform hierarchy
- **Basic Rendering** - wgpu integration, mesh rendering, basic materials
- **Project Setup** - Workspace structure, CI/CD, multi-crate architecture
