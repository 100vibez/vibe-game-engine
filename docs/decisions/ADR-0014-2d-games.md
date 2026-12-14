# ADR-0014: A 2D game uses the same world, transform and frame as a 3D game, and sprites are one more feature of the frame

| Field | Value |
|---|---|
| Status | Accepted by the maintainer on 2026-12-13: the recommendation of each of the nine decisions, with two changes (see [Acceptance](#acceptance)) |
| Date | 2026-12-10 |
| Serves | No requirement yet. Each issue of the [strategy](#strategy) writes its own (issue #373) |

## Acceptance

On 2026-12-13 the maintainer accepted the recommendation of each of the nine decisions, with two changes:

1. **Old scene files are not brought up to date** when the fields of the orthographic camera change (decision 3). No old form is kept while the engine is in heavy development.
2. **The 2D criteria of physics are in one requirement** (decision 6). Those of REQ-PHYS-008 and REQ-PHYS-012 moved to [REQ-PHYS-007](../requirements/physics/REQ-PHYS-007.md), which waits for the 2D backend.

The examples, the capabilities and the rules below describe `develop` of 2026-12-10. What changed until the acceptance:

- The frame is put together from features in slots (step 4 of ADR-0010), so the sprite feature does not have to wait. `Surface` has no version "none" yet.
- Text for games is drawn on the screen ([ADR-0019](ADR-0019-screen-text.md)) and in the world ([ADR-0021](ADR-0021-text-in-the-world.md)), and a game has menus ([ADR-0029](ADR-0029-game-ui.md)). The pass of the texts in the world comes after the transparent objects and writes motion; sprites can use it or follow it.
- The viewport of the editor draws with the engine's renderer ([ADR-0018](ADR-0018-scene-renderer.md)), and the entry point takes a `Camera` (rule 8).
- A setting beside an asset is read when a game loads the asset ([ADR-0026](ADR-0026-settings-beside-an-asset.md)). The settings of rule 5 have their place there.
- The 2D backend of `vibe-physics` compiles again. No test runs it, and CI does not build it.
- There are sounds ([ADR-0027](ADR-0027-sound.md)).

## Context

Issue #314 asked whether the 2D backend of `vibe-physics` is built, split or dropped. The maintainer answered that 2D has to be looked at as a whole, with examples and a strategy, and that the goal is an architecture that can easily be adapted for 2D games. Physics does not matter for now, and a placeholder stays (#314).

The engine draws 3D scenes. What it has on `develop` of 2026-12-10 that a 2D game could use:

- `Transform` (`crates/vibe-core/src/components/transform.rs`) has a 3D position, a rotation as a quaternion and a 3D scale. The hierarchy and the world transform work for any of them.
- `Camera` (`crates/vibe-renderer/src/camera.rs`) has an orthographic projection beside the perspective one.
- The frame (`crates/vibe-renderer/src/pipeline_builder.rs`) is a list of passes for solid objects, transparent objects, shadows, light and the steps after them. Step 3 of [ADR-0010](ADR-0010-borders-in-the-renderer.md) is open (#274); step 4 makes the passes features in slots.
- Text is drawn on the screen for the debug overlay only (`crates/vibe-renderer/src/text/`, drawn after the frame in `crates/vibe-engine/src/render/setup.rs`).
- `vibe-physics` has a `2d` feature, which only works with `3d` off. It does not build (#314).

There is no sprite, no tile map, no way to draw a picture with its colours as stored, and no editor view for a flat scene.

## Examples

Six kinds of 2D game, and what each needs from the engine.

### 1. A platformer in pixel art

Pictures of 16 × 16 pixels, a picture of 320 × 180 pixels scaled to the window, a character that runs and jumps, tiles for the level, backgrounds that move slower than the level.

- Every pixel of the art is a square of the same size on the screen, at any window size. No blur, no pixel that is wider than its neighbour.
- Sprites cut from one picture (a sheet), and a list of frames with times for each movement.
- A camera that follows the player and moves in whole pixels of the art.
- Tiles, and collision with them. Platforms that are solid only from above.
- Layers that move at other speeds, for the feeling of depth.

### 2. A top-down game with a tile map

A map of 200 × 200 tiles in several layers (ground, walls, things on the ground), seen from above, or at an angle on a diamond grid. Characters walk behind and in front of walls.

- A tile map that is drawn fast and edited in a tool. A map is too large to be one entity for each tile in a scene file.
- Characters drawn in the order of their height on the screen: what is lower on the screen is in front.
- Tiles that are animated (water) and tiles that block movement.
- Only the part of the map that is in view costs time.

### 3. A puzzle or card game

Cards that the player drags, a board, a score, buttons. No physics. Smooth art that looks right at every window size and on screens with a high pixel density.

- A window point turned into a point of the world, and the card under it found.
- Text on the screen and on cards, sharp at every size.
- Smooth scaling: linear filtering, mipmaps, no pixel rule.
- Movement over time from one place to another (cards that fly to a place).
- The same game with mouse and touch.

### 4. A shooter with thousands of moving sprites

Tens of thousands of bullets on the screen, all moving every frame, many from the same sheet.

- One row of data for each sprite, and few draw calls for all of them.
- A cost that grows with the number of sprites that changed, and not more than that.
- Collision of many small shapes. Often simple tests of circles and boxes are enough.
- Glow around bright bullets.

### 5. A 2D game with lights and normal maps

A dark level lit by torches. Each sprite has a second picture with the direction of its surface, so that light from the left lights its left side.

- Lamps in the plane of the game, with colour, range and a height above the plane.
- A sprite with a normal map, lit by these lamps.
- Shadows of walls in the plane, and glow.
- Unlit sprites beside lit ones: the interface and effects.

### 6. A game that mixes 2D and 3D

Two forms of it are common:

- A 3D scene with flat pictures in it: characters as sprites that always face the camera, health bars over 3D characters, trees as pictures in a 3D forest.
- A 2D game in front of a 3D background: the play happens in one plane, and 3D models behind it give depth with a perspective camera.

What it needs:

- Sprites and 3D objects in one frame, hidden by each other through depth.
- Sprites that work with a perspective camera as well as with an orthographic one.
- 2D physics in a plane of a 3D world.

## Capabilities

What the examples need, what the engine has, what is missing, and what in the present design would block it or make it hard. "Examples" names the numbers above.

| Capability | Examples | Today | Missing | What blocks it or makes it hard |
|---|---|---|---|---|
| Camera and units | All | `Projection::Orthographic` with `left`, `right`, `bottom`, `top` (`crates/vibe-renderer/src/camera.rs`). A world unit is a metre: physics uses it | A camera described by its height in world units, whose width follows the window. A way to say how many pixels of a picture make one world unit | `collect_camera_data` (`crates/vibe-engine/src/render/extraction.rs`) uses the four values as stored, and the window's aspect only for perspective. `Camera::update_aspect` has no caller. `EntityBuilder::camera_orthographic` (`crates/vibe-scene/src/builder.rs`) makes a square view. An orthographic picture is stretched when the window is not square |
| Pixel-exact scaling | 1, 2 | A render size as a ratio of the window (`OutputSettings::scale` in `crates/vibe-renderer/src/pipeline_config.rs`) and a pass that scales to the display (`pass/scale_pass.rs`) | A fixed render size in pixels; scaling by a whole factor with the nearest pixel; a camera that moves in whole pixels of the art | The scale pass and `blit.rs` sample with linear filtering. The render size is only a ratio |
| Sprites and sheets | All | A textured `Mesh` with `PrimitiveType::Plane` and a `Material` with `base_color_texture` can stand for a sprite | A sprite component: a picture, a rectangle of it, a size, a point to turn around, a colour, mirroring. A sheet: a picture with named rectangles | The plane lies in the XZ plane. Every `Material` is lit by the PBR shader, and the scene gets a default sun when it has no light (`build_lighting` in `extraction.rs`). `Material` has no rectangle of a texture, so each frame of a sheet needs its own picture or its own mesh. A texture's transparency blends only when the material's colour has an alpha below 1 (`surface_kind` in `crates/vibe-engine/src/render/state/scene_objects.rs`) |
| Batching | 4, all | Solid objects with the same mesh and material are drawn as instances from one table (`crates/vibe-renderer/src/objects.rs`) | Rows of sprites in one buffer, sorted, and drawn with few calls | Each blended object is a draw of its own (`ObjectTable::list_back_to_front`). A row has a 4 × 4 model matrix and a normal matrix. Extraction reads every drawn entity in every frame (`collect_renderable_entities`) |
| Draw order and layers | 1, 2, 5, 6 | Depth test for solid objects. Blended objects are sorted by the distance of their centre from the camera's position | An order by depth along the view, the same in every frame when two depths are equal. An order by the height on the screen for top-down games | `list_back_to_front` (`objects.rs`) sorts by distance to a point. With an orthographic camera this gives a wrong order for objects that are far to the side |
| Tile maps | 1, 2 | Nothing | Tiles as data of one entity, drawn in blocks; tile sets; an asset file for a map; animated tiles | A map as one entity for each tile makes scene files large and slow to load: [ADR-0011](ADR-0011-scenes-and-worlds.md) measured 848 MB and 4.2 s for a scene of a million entities |
| Transforms | All | One `Transform`, the hierarchy, the world transform computed for what changed (`crates/vibe-core/src/systems/transform.rs`) | Short ways to set a 2D position and an angle | Nothing blocks. The 2D physics code, which does not build today (#314), already writes x, y and the angle and keeps z (`write_pose` in `crates/vibe-physics/src/systems.rs`) |
| Animation of sprites | 1, 2, 4, 5 | Nothing | A list of frames with times, as an asset; a system that changes the frame of a sprite. Movement over time from one value to another | Nothing blocks. It is a system in the phase `Update` that writes a component, as [ADR-0012](ADR-0012-ecs-border.md) asks |
| Text and interface | All | `vibe-text` lays out text. `vibe-renderer` draws it on the screen in one pass of instanced quads (`text/pipeline.rs`). Only the debug overlay uses it | Text for games on the screen (stage 2 of [ADR-0004](ADR-0004-text-rendering.md)); text in the world; an interface inside games (not decided, ADR-0004 stage 4) | The overlay is drawn after the frame graph, outside it (`render_debug_overlay` in `setup.rs`) |
| Lights in 2D | 5 | Point and spot lights, lists of lamps per block of the view (`light_clusters.rs`), which find the block of a point from the view depth and the projection matrix, and so work with both projections | Sprites with a normal map that the lamps light; shadows in the plane | Sprites are not surfaces of the deferred path. Shadows in a plane are another technique than shadow maps |
| Physics in 2D | 1, 2, 4, 6 | The `2d` feature of `vibe-physics`, which does not build. A placeholder stays (#314) | A 2D backend that builds and is tested; colliders from tiles | The features `2d` and `3d` exclude each other, so a game cannot have both. `vibe-engine` takes the default, 3D |
| Input | All | `Keyboard`, `Mouse` (window pixels), `Touches`, `InputActions` (`crates/vibe-input/src/`) | A window point turned into a point of the world for the active camera, for both projections; the sprite under a point | Nothing blocks. The editor has `screen_to_ray` (`crates/vibe-editor/src/picking.rs`); the engine has nothing like it |
| Audio | All | `vibe-audio` is empty | Sounds at all | Nothing that is particular to 2D |
| Scene format | All | JSON with `Transform` (rotation as a quaternion) and components from the component registry (`crates/vibe-scene/src/registry.rs`) | The new components in the registry; a tile map in a file of its own | An angle in a plane is written as a quaternion, which is hard to edit by hand |
| Editor view | All | An orbit camera with perspective (`crates/vibe-editor/src/viewport.rs`), a grid in the XZ plane (`grid.rs`), picking with a ray against boxes, entities drawn as cubes (`entity_renderer.rs`) | A view from the front with an orthographic camera, moved and zoomed in the plane; a grid in the XY plane; a gizmo for x, y and the angle; picking of sprite rectangles; a tile painter | The viewport does not use the engine's renderer yet (#321) |
| Assets | All | Textures are read, compressed (BC by default, `TextureSettings` in `crates/vibe-engine/src/render/texture_settings.rs`) and given mipmaps. One sampler for all materials: linear, anisotropic, repeat (`create_material_sampler` in `crates/vibe-renderer/src/texture_utils.rs`). `.vmeta` files describe import settings (`crates/vibe-assets/src/vmeta.rs`) and are not read when a game loads a texture (since ADR-0026 one of them is: where green points in a normal map) | Sampling and import for each texture: nearest pixel, no mipmaps, no compression for pixel art. Sheets, frame lists, tile sets and maps as kinds of asset. The size of a picture where systems can read it | A texture on the GPU is known by its name and its use (`crates/vibe-engine/src/render/textures.rs`); there is no place for how it is sampled. Block compression changes the colours of pixel art |
| Colours as stored | 1, 2, 3 | `Tonemapping::None` exists | A frame in which the colour of a sprite reaches the screen as it is in the file | The default tone mapping is ACES (`OutputSettings::default`). Lighting and exposure apply to every surface |

## Decisions

Each question has its options and a recommendation. The maintainer accepted the recommendations (see [Acceptance](#acceptance)).

### 1. The transform of a 2D thing

1. **The same `Transform`.** A 2D thing uses x and y of the position, a rotation around the z axis, x and y of the scale. z is its depth.
2. **A 2D transform type** with a 2D position, an angle and a 2D scale, with its own hierarchy and its own world transform.
3. **A 2D transform from which the engine derives `Transform`**, as it derives `GlobalTransform`.

**Recommendation: 1.** The hierarchy, the world transform, physics, the scene format, the editor's gizmo and the copy for the renderer exist once and work for both. Example 6 needs one space for both. A 2D thing pays 20 more bytes than it needs, and a quaternion for one angle. Short ways to make a 2D transform and to read its angle can be added to `Transform` with the first 2D requirement.

Option 2 doubles every part that reads a transform and makes example 6 a special case. Option 3 has two components that can disagree, and a system that copies one into the other for every moved entity.

### 2. What decides the order of drawing

1. **The depth along the view.** With a 2D camera that is the world z. A layer is a range of z that the game chooses. Two equal depths are drawn in the same order in every frame.
2. **A component with a layer and an order inside it**, apart from z.
3. **Both**: the component first, the depth after it.

**Recommendation: 1.** One rule for sprites and 3D objects, and the depth test between them works without a second mechanism. A top-down game orders by the height on the screen with a system that sets z from y; the engine can offer that system later. Option 2 cannot mix with 3D objects, because the depth test does not know layers.

### 3. Units and the camera

1. **World units, as for 3D.** An orthographic camera is described by the height of its view in world units, and its width follows the aspect of the target, as for the perspective camera. A sprite says how many pixels of its picture make one world unit.
2. **Pixels as world units** for 2D games.

**Recommendation: 1.** Physics, sound and the mix with 3D stay in metres. A game that thinks in pixels sets one world unit to its tile size. This changes the fields of `Projection::Orthographic` in scene files. Files with the old fields are not brought up to date (see [Acceptance](#acceptance)).

For pixel-exact pictures, two versions, both needed:

- **a. The camera fits whole pixels.** The view is drawn at the size of the window; the height of the camera is chosen so that one pixel of the art is a whole number of screen pixels, and the camera moves in whole pixels of the art. No new pass. Sprites can turn smoothly.
- **b. A small picture, scaled.** The view is drawn at a fixed size (for example 320 × 180) and scaled by the largest whole factor that fits, with the nearest pixel, with borders around it. Every pixel is the same size, also when sprites turn.

**Recommendation: a first, b second.** a needs only the camera and nearest sampling. b needs a fixed render size and a scaling step with the nearest pixel, which build on the two sizes of the frame (#282, done). In ADR-0010 terms it is a version of the slot "Smoothing", which delivers the picture at full size: it scales and smooths nothing.

### 4. How sprites enter the frame

1. **Sprites as meshes with materials.** A sprite is a quad and a `Material`, drawn by the passes of solid and transparent objects.
2. **A sprite feature in the same frame.** Sprites are rows of their own, copied from the world by their own extraction. One pass draws the visible rows, sorted by depth, as instances. It reads and writes the lit picture and the depth of `FrameTargets` (ADR-0010, section 2). A 2D game sets every 3D slot to "none" and tone mapping to none.
3. **A second renderer for 2D**, with its own frame, writing to the window directly.

**Recommendation: 2.** One frame serves all six examples: 3D objects and sprites hide each other through depth; scaling, glow, screen text, capture, picture tests and the editor's viewport work for 2D at once. A 2D frame pays for one picture with more bits per colour and one final pass, which is small.

Option 1 lights and tone maps every sprite, needs a material for each frame of a sheet, and draws each blended sprite alone. Option 3 makes example 6 impossible and gives the editor two renderers to embed.

In ADR-0010 terms, sprites are a slot after "Transparent objects" and before "Smoothing". It delivers sprites, tiles and text in the world in the lit picture, and reads the lit picture and the depth. Its versions are "one pass of sorted instances" and "none". The default is "none" when no entity has a sprite, so a 3D game pays nothing. A row of a sprite holds its world transform, the rectangle of its texture, its colour and the number of its texture. The quads with which the renderer draws glyphs have nearly the same shape (`GlyphInstance` in `crates/vibe-renderer/src/text/pipeline.rs`), so text in the world can use the same pass.

Sprites and transparent 3D objects that overlap are each sorted in their own pass. A sprite is then always in front of a transparent 3D object at the same place. This limit is accepted until a game needs more.

### 5. Tile maps

1. **One entity for each tile.**
2. **One entity for each layer of a map, with the tiles as data in a grid**, in a file of its own that the component names by text ([ADR-0013](ADR-0013-assets.md)). The renderer cuts a layer into blocks and makes rows for each block once, and again only when a tile of it changes.
3. **One quad for each layer**, with a shader that looks up each tile in a texture of tile numbers.

**Recommendation: 2,** with the rows of a block drawn by the sprite pass. Option 1 makes a map of 40,000 tiles into 40,000 entities in a scene file. Option 3 is the fastest to draw and makes tiles that turn, tiles of several sizes and tiles on a diamond grid hard; it can become a second version if a measurement asks for it.

### 6. Physics in 2D, later

Today a placeholder stays (#314). When a 2D game needs physics:

1. **One crate with two features**, as today. The features exclude each other.
2. **A crate for 2D beside the crate for 3D**, both built in every CI run. A game adds the plugin it needs.
3. **One crate with both backends built at once**, and the choice made by the plugin.

**Recommendation: 2 or 3, decided when it is needed**, not 1. Features that exclude each other cannot both be on in one build, so example 6 and CI with all features never get the 2D code. Whatever the shape, the 2D backend has components with 2D values, writes x, y and the angle into `Transform`, and keeps z, as `write_pose` does today.

### 7. Scene files

1. **No new format.** A 2D thing is an entity with a `Transform` and 2D components that the component registry knows. A tile map is its own file, named by text.
2. **A second kind of scene file for 2D.**

**Recommendation: 1.** Rule 7 of ADR-0012 and decision 4 of ADR-0011 already ask for one registry and one path. Whether the text form accepts a single angle in place of a quaternion is left to the requirement for the editor's 2D view.

### 8. The editor

1. **A 2D mode of the same viewport**: an orthographic camera that looks along -z, moved and zoomed in the plane; a grid in the XY plane; a gizmo for x, y, the angle and the 2D scale; picking against the rectangles of sprites; later a tile painter. The mode is a setting of each scene in the editor.
2. **A second editor or a second viewport for 2D.**

**Recommendation: 1, after #321**, when the viewport draws with the engine's renderer. A 2D mode is then a camera and a set of tools.

### 9. Lights in 2D, later

1. **No light**: sprites show their colours as stored. The first version.
2. **Sprites with a normal map are surfaces of the deferred path**, and the lamps that exist light them.
3. **A light feature of its own for 2D**, with a picture of the light in the plane and shadows from the outlines of walls.

**Recommendation: 1 now.** 2 or 3 is chosen by a study (ADR-0005) when example 5 becomes a goal. Shadows in a plane need a study in any case.

## Strategy

### Order of steps

The smallest first. Each step is its own issues and requirements, and leaves the engine working.

| # | Step | Depends on | Issue |
|---|---|---|---|
| 0 | The rules for current work below are accepted with this record | | Done |
| 1 | Small parts without a new pass: the orthographic camera by its height, following the window; the order of blended objects along the view, stable for equal depths; a window point to a world point and back for the active camera; sampling and import settings for each texture | | #624, #625, #626, #627 |
| 2 | **The first 2D example game.** Sprite component; sheets with frames; a system that plays frame lists; the sprite slot; the 2D configuration of the frame (3D slots none, tone mapping none); the camera that fits whole pixels (decision 3a); text on the screen for games (done, ADR-0019) | 1 | #628. The maintainer says when it starts |
| 3 | A fixed render size, scaled by a whole factor with the nearest pixel (decision 3b) | 2 | #629 |
| 4 | Tile maps: the component, tile sets, the map file, drawing in blocks | 2 | #630 |
| 5 | The 2D mode of the editor | 1; picking of sprites needs 2 | #631 |
| 6 | Many sprites: only changed rows are copied and uploaded, and textures in one table, with a requirement measured with example 4 | 2; step 5 of ADR-0012 | #632 |
| Later | 2D physics (decision 6) | | #633 |
| Later | Lights in 2D (decision 9); sprites that face the camera in 3D (example 6) | | Each its own issue and decision |

The **first example game** is small on purpose: a character from one sheet, with a frame list for walking, moves with the keyboard over a field of sprites, collects things and shows a score as text on the screen. The camera follows it and keeps the pixel art sharp. It has no physics: the game tests boxes for overlap in its own system. It needs steps 1 and 2 and nothing else, and it becomes the 2D scene of the picture tests of REQ-RND-031.

### Rules for current work

Work that is in progress or planned for 3D has to follow these rules, so that 2D is not blocked later. A requirement or a design of the renderer, the assets or the editor is measured against them, as against the rules of ADR-0012.

1. **No part of the frame assumes a perspective camera.** Code that needs the depth along the view reads it from the view and projection matrices, or uses view space z, and not the distance to the camera's position or a formula for perspective depth. Today's code that breaks it:
   - `ObjectTable::list_back_to_front` in `crates/vibe-renderer/src/objects.rs` sorts blended objects by the distance of their centre to the eye point.
   - `collect_camera_data` in `crates/vibe-engine/src/render/extraction.rs` ignores the window's aspect for an orthographic camera, and `Camera::update_aspect` has no caller.
   - `shaders/shadow_cascades_debug.wgsl` turns depth into distance with the perspective formula (a debug view). `shaders/motion_vectors.wgsl` has the same function, unused.
   - `shaders/ssao.wgsl` already handles both projections and shows how.
2. **The frame works without its 3D parts.** Every 3D slot of ADR-0010 can be "none", and a frame with all of them "none" draws what else there is, at no cost for the rest. A configuration exists in which a colour of a texture reaches the screen as it is stored: no tone mapping, no exposure, no light. The default sun and ambient light of `build_lighting` (`extraction.rs`) are a default for 3D scenes, not a part of every frame.
3. **What the renderer draws is not only a mesh with a material.** The copy step and the render scene (ADR-0012 step 5, the work of ADR-0013 in #369, ADR-0010 step 4) keep one extraction and one set of rows for each kind of drawn thing. Nothing assumes that a drawn thing has a `MeshSource`, normals, tangents or a PBR material. `RenderableEntity` in `extraction.rs` is the mesh kind, not the only kind.
4. **The render size and the step to full size are open to pixel art.** The work on upscaling (#283, #285) and on the slot "Smoothing" of ADR-0010, which delivers the picture at full size, allows a render size that is fixed in pixels, not only a ratio of the window, and leaves room for a version of that slot that scales by a whole factor with the nearest pixel. Today `OutputSettings::scale` is a ratio, and `pass/scale_pass.rs` and `blit.rs` filter linearly.
5. **How a texture is sampled and imported is a property of the texture.** The work on assets (ADR-0013, #369) keeps a place for the filter, the repeat mode, the mipmaps and the compression of each texture. Today one sampler serves all materials (`create_material_sampler`), and every colour texture is compressed.
6. **Blended objects can be drawn many at a time.** The order is a sorted list of rows, and rows next to each other with the same pipeline and texture are one draw. Today each blended object is a draw of its own.
7. **There is one transform.** No second transform type is added. Code that writes the pose of a thing in a plane keeps its z.
8. **The editor's view is a camera.** The entry point for drawing a scene into the editor's texture (#321) takes a view and a projection, or a `Camera`, and does not assume the orbit camera.

## Consequences

- A 2D game is a configuration of the engine, not a second engine. Improvements to the frame, the assets, the editor and the ECS reach 2D games without extra work.
- A pure 2D game carries the frame graph, a picture with more bits per colour and a last pass. That is more than a renderer made only for 2D would do. If a measurement on a weak machine shows that it matters, a lighter version of the slots is the answer, not a second renderer.
- The orthographic camera changes in scene files. Files with the old fields have to be changed by hand.
- The sprite pass is a new technique. Under ADR-0010 it waited for step 4, which is done.
- Sprites in front of transparent 3D objects are sorted apart from them (decision 4).
- The rules for current work add checks to the review of the renderer, assets and editor work in progress: #274, #283, #285, #321, #369.
- What becomes harder: a game that wants a layer order that is independent of depth has to set z; a 2D entity stores a quaternion for one angle; the editor has to keep two modes of its viewport working.

## Not decided here

- **The names** of the components, assets, settings and the slot. Each pull request lists them as choices for the maintainer (decision 13 of ADR-0012).
- **The numbers**: how many sprites at what time for each frame, and the size of a block of tiles. They are set in requirements from measurements.
- **The file format of tile maps**, and whether maps made in other tools are read.
- **2D physics**: its shape (decision 6) and the placeholder of today (#314).
- **Lights and shadows in 2D** (decision 9).
- **An interface inside games**: buttons, panels, layout (ADR-0002 and ADR-0004 stage 4).
- **Several views at once**, such as a separate camera for the interface or a map in a corner (ADR-0010, "Views").
- **Sounds**, particles, skeletons made of sprites, and sprites that always face the camera in a 3D scene.
