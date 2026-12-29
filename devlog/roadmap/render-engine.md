# Render Engine Roadmap (Consolidated)

Single source of truth for render-engine work across `crates/vibe-engine` and
`crates/vibe-renderer`. The four plans that it replaced are in
`devlog/archive/rendering-2026-01/`.

The steps are those of the [Renderer Design](../../docs/rendering/design.md#order-of-the-work), which
says why they are in this order, what each one needs and when it is done. This page tracks their
state. The steps replace the phases that were here before 2026-12-03.

For what works today and for known problems, see [rendering status](../status/rendering.md).
Everything that is open, with its issue where there is one, is in the [backlog](rendering-backlog.md).
The work in progress is tracked on GitHub in #1353 (the light of the moving picture is stable) and
then #1329 (the finish of the picture); the maintainer set this order on 2026-12-25. The tracker of
the steps, #86, was closed on that day, as this page says the same and is kept current. A line of
open work without an issue has none on purpose: the requirements and issues of a step are written
shortly before it starts.

**Last updated:** 2026-12-25 for the issues closed on that day (#1107). The whole page was last
checked against `develop`, the merged pull requests and the issues on 2026-12-16 (#933)

---

## Done before the steps

- [x] Automated tests for every feature, run in CI (`crates/vibe-engine/tests/render_features/`).
- [x] Normals, roughness and reflectance for SSAO and SSR.
- [x] Motion vectors for camera movement, and TAA that uses them.
- [x] SSR that follows the material and replaces the sky reflection where a ray hits.
- [x] Debug views that match the picture, and the correct mip range for sky reflections.
- [x] SSAO quality tiers and a blur that respects edges.
- [x] Point and spot light shadows.
- [x] Directional shadows that stay still while the camera moves.
- [x] Normal maps that follow the glTF convention, and mipmaps for textures.

## Step 1: Measure

- [x] Generated benchmark scenes and a fixed camera path (REQ-RND-015). In `tools/benchmark`, with scenes for many materials, the counters and a check of them in CI.
- [x] Counters per frame, checked in CI (REQ-RND-013, #89, #337). The comparison with a capture of a GPU debugger is not recorded.
- [x] CPU and GPU timings per pass (REQ-RND-014, #90, #355), shown in the viewer of Sponza (#483).
- [x] Comparison with a path-traced reference (REQ-RND-019), in `tools/reference` (#116): a picture made by another program (#272), a moving camera (#288) and TAA of a still picture (#305). Flicker between frames is not measured. The pictures of reflections on the screen and of indirect light alone are not there yet (`tools/reference/README.md`, "Not there yet"; criterion 5 of REQ-RND-019).
- [ ] Time per frame of each level of the demo on the M5 and the RTX machine, with limits taken from shipped engines (#931, milestone M4 of the demo).

## Step 2: Reference scene

- [x] Materials and textures from model files (REQ-RND-009, REQ-RND-010).
- [x] Transparency mode from model files (REQ-RND-011).
- [x] Double-sided surfaces from model files (REQ-RND-012).
- [x] Shadows with holes for materials with an alpha cutoff.
- [ ] The base scene of Intel Sponza looks right and is measured (stage A, REQ-RND-016, accepted on 2026-12-12). It is fetched (`scripts/fetch_sponza.py`, #328) and found with nothing to set (#734), drawn, measured and shown in a window (`examples/sponza-viewer`). Its normal maps look as in the supplied pictures since #557, and it has the light of a clear day (#742). Its metal doors do not look right; REQ-RND-016 lists the differences. Open in #483: the maintainer accepts them, and a person uses the keys of the viewer.
- [x] Cheaper ambient occlusion (REQ-RND-017).
- [x] Shadow maps that are kept (REQ-RND-018), for the sun.

## Step 3: Render scene

- [x] Keep the buffers of objects between frames.
- [x] A still frame makes no GPU objects (REQ-RND-035, verified in #382). `objects-10000` was 4.4% slower on 2026-12-12, where 3% is allowed; the measurements of 2026-12-20 were accepted for criterion 6.
- [x] Skip objects outside the view.
- [x] Draw equal objects as instances.

## Step 4: Shader library

- [ ] Shader modules and variants. Each piece of maths exists once. Functions that are still copied are listed in the backlog, section 5.
- [x] A build for development reads its shaders from the sources, makes again the passes that read a changed file, and keeps the last ones when a file does not compile (#926, ADR-0121, REQ-RND-074).
- [ ] Reversed depth.
- [ ] At most four bind groups, and the picture tests at the base level. The shader of surfaces uses seven.

## Step 5: Frame graph

The first half is decided in `docs/decisions/ADR-0010-borders-in-the-renderer.md`, with its own steps (#217). All six are done (#225, #228, #265, #274, #384, #421, #431): REQ-RND-029 and REQ-RND-030 are verified.

- [x] Typed resources. Missing inputs are reported when the graph is built, with the name of the pass (#274, #384).
- [ ] Views: several in one frame. A program can draw a scene into a texture of its own (REQ-RND-036), one view at a time.
- [x] Features that a game can add, at three points, and its own version of ambient occlusion (#431).
- [ ] Keep passes and sky textures when the window is resized. A pass is kept for one size today.
- [x] Build debug passes only when a debug view is on (#412).
- [x] A new renderer compiles only the pipelines that its frame uses (#774).

## Step 6: Assets and materials

- [ ] Loading in the background, with a budget. Files are read off the main thread with a budget of time per frame (REQ-ASSET-009). A budget of memory, and placeholders until an asset is there, are left.
- [x] Compressed textures (REQ-RND-025, REQ-RND-026).
- [x] How a texture is sampled and imported is set for each texture (#627, REQ-RND-041), and a setting says that green points down in a normal map (#557, REQ-RND-038).
- [x] A material places its textures at their size in metres (#660, ADR-0041, REQ-RND-046).
- [x] The glow of a glTF model has its emissive strength, in the units of its exporter (#819, REQ-RND-059).
- [x] Thin transmission in glTF models and a warning about JPEG opacity in the demo (#820, REQ-RND-081, REQ-DEMO-013).
- [ ] The texture table.
- [ ] Shared materials and surface functions. The editor's side, a material as a file of the project, is #671.
- [x] Keep omitting absent optional fields from the text of `Material` ([#462](https://github.com/100vibez/vibe-game-engine/issues/462#issuecomment-7880822108)).
  A runtime scene keeps the material as text if any of the six fields is absent. With all six present, the material can use binary encoding.
  The encoder checks that reading the component back consumes all the bytes and gives the same values ([REQ-SCENE-027](../../docs/requirements/scene/REQ-SCENE-027.md#notes)).
  Revisit the format only if measurements on real levels show that loading materials takes enough time to justify a change.
- [x] Skies from HDR images (REQ-RND-022), set by the illuminance that they give without their sun (REQ-RND-049).

## Step 7: Light

- [x] Clusters (REQ-RND-024).
- [ ] A debug view of how full the clusters are.
- [ ] Shadow atlas that keeps maps which did not change. The keeping is built: a map of a point or spot lamp is drawn again only when something in it changed (#1293, #1301, REQ-RND-092). The atlas is not: the maps are layers of one array, all of one size.
- [x] Automatic exposure (REQ-RND-023), as a light meter gives it (#741).
- [x] Physical units: lux, candela and cd/m², and the exposure of the camera in EV100 (#658, ADR-0040, REQ-RND-047).
- [x] Local exposure: a region far brighter than middle grey, such as a daylit window seen from a room, keeps its detail (#967, #999, ADR-0125, REQ-RND-075).
- [x] The sun's shadows reach over what a camera far from the scene shows, and a floor does not shadow itself in large cascades (#872, ADR-0117, REQ-RND-072).
- [x] REQ-RND-024 criterion 4 (#482). On the Apple M5, 1,024 lamps added [0.736 ms across the camera path](../measurements/2026-12-m5-lamps/README.md). Nine of 300 views exceeded 1 ms.
- [ ] Area lights. No source was studied yet.

## Step 8: Motion

- [x] Motion vectors for moving objects.
- [ ] Skinning.
- [x] Temporal anti-aliasing on the HDR image. It is steady with an orthographic camera (#638), and sprites keep their light and leave no trail while the camera turns (#880, #898).
- [ ] Upscaling. Studied (#276, #290); the temporal pass upscales in #283, which also compares it once with the smoothing at low size and a sharpening filter, as ADR-0005 asks. Not built: it comes after the repairs of temporal smoothing (#1338, closed; #1328, open), in one pull request, and is judged with `vibe-benchmark stability`.
- [ ] Temporal accumulation for SSR.

## Step 9: GPU-driven drawing

- [ ] Frustum test and draw commands on the GPU.
- [ ] Skip objects that are hidden behind others.
- [x] Levels of detail, made by hand and chosen on the CPU (REQ-RND-155, ADR-0226). Not on the GPU yet.
- [x] A mesh at many places without an entity for each, from code (REQ-RND-158, ADR-0228, #1622).
- [ ] Places in scene files and packs, wind, and the last places of a tile shrinking before they go (#1622).

## Step 10: Indirect light and air

- [x] Light probes that measure indirect light with rays. Since 2026-12-12: a surface reads all eight probes of its cell (#832, REQ-RND-063), the grid of a large scene lies where the view comes down into it (#838, REQ-RND-066), a probe on a face is moved out along its normal (#843, REQ-RND-069), and the probes begin anew when the scene of their rays changes (#892, REQ-RND-071).
- [x] Probes at the surfaces around the camera in a large scene: a room has the light of its place at every distance (#1462, #1455, ADR-0191, REQ-RND-110).
- [x] Volumes of probes: boxes around a room, with probes closer together than the scene's grid, read at half resolution before the deferred lighting (#893, #1004, ADR-0119, REQ-RND-073).
- [x] A change of the colour or glow of a surface passes from the light of the probes before to the new light over 118 frames, without a flash (#950, ADR-0140, REQ-RND-080).
- [ ] Objects that move as part of the rays.
- [x] Glowing surfaces light their surroundings whatever their size, and a lamp and its bulb count once (#1330, ADR-0181, REQ-RND-102).
- [x] Bounced light changes in steps that are not seen, from the first picture on, and old light leaves the probes (#1330, #1322, ADR-0184, REQ-RND-105). Open: how long a change of scene is held as a setting (#1399).
- [ ] The bounced light of a lamp that moves. Measured on 2026-12-20; the rest of the repairs is part of the stability of the moving picture (#1353): #1324 and #1325.
- [x] Reflection probes: boxes placed by hand, drawn when the scene changes (#763, ADR-0095, REQ-RND-060 to 062).
- [x] A physical atmosphere: the sky without a picture is lit by the sun of the scene (#658, ADR-0040, REQ-RND-048), with the ground of the air below the horizon (#746, REQ-RND-054) and a table that is finer near the horizon (#769, REQ-RND-056). Surfaces are seen through its air (#756, ADR-0072, REQ-RND-055).
- [ ] The air of aerial perspective is shadowed (#770).
- [x] Fog lit by the sun and the sky, with the sky seen through it (#995, ADR-0129, REQ-RND-077, REQ-RND-078).
- [x] Light and shadows in the fog, for shafts of sun and cones of lamps (#762, ADR-0174, REQ-RND-094).
- [ ] Shadows in the air of the sky (#770).
- [ ] Refraction. No source was studied yet.
- [ ] Limits for indirect light, and a technique that meets them. The second round of the study is not continued (maintainer, 2026-12-25). Its state is in section 9 of the [study](../research/study-rays-and-indirect-light.md), and what was not tried is in the [backlog](rendering-backlog.md), section 7. No issue: one is opened when limits or a new technique are taken up. The faults found since are repaired under #1353.

## Step 11: World content

- [x] Depth of field: a camera has a lens with focus and aperture (#1343, ADR-0179, REQ-RND-099).
- [x] Sprites with a blur of their own (#1343, ADR-0179, REQ-RND-100).
- [ ] Motion blur.
- [ ] Decals (#818).
- [x] Hide the repeats of a texture on large surfaces (#765, ADR-0192, REQ-RND-085).
- [ ] Particles, terrain, vegetation, water.
- [x] Bloom spreads a part of all light, without a threshold, and adds no light (#969, ADR-0126, REQ-RND-076).
- [x] A scene sets the strength and the width of its bloom (#1337, ADR-0177, REQ-RND-097).
- [x] A scene sets the colours of its picture: white balance, tints, contrast, saturation (#1340, ADR-0178, REQ-RND-098).
- [x] A project or a scene sharpens its picture, which brings back most of the fine detail that temporal smoothing takes (#1328, ADR-0207, REQ-RND-135).
- [x] A scene chooses its tone curve; `AgX` keeps the hue of bright warm light (#1336, ADR-0197, REQ-RND-119).
- [x] The long triangles of a built-in shape are divided, so that the ground of a new scene stays still on a graphics card (#1342, ADR-0198, REQ-RND-120).
- [x] The glow of a lamp leaves the picture and comes into it without a jump (#1362, ADR-0187, REQ-RND-106), and so does that of sprites, transparent bodies and the sun (#1442, ADR-0193, REQ-RND-111).
- [x] Small lamps give bloom their light under temporal smoothing, down to half a pixel (#1338, #1384, #1383, ADR-0182, ADR-0206, REQ-RND-103). Open: faint points in the picture itself, and the slow start of a small lamp that is turned on (#1383).
- [x] The glow of distant lamps is steady while the camera turns (#1496, ADR-0194, REQ-RND-112).
- [x] The glow of lamps beside the picture neither wavers nor falls in stairs (#1482, #1483, #1484, #1485, #1487, #1522, ADR-0195, REQ-RND-106).
- [x] Things thinner than a pixel flicker about a third as much once the picture has stood still for about two seconds, under temporal smoothing (#1398, ADR-0186, REQ-RND-021).
- [x] Such things no longer become bright at once after a motion, and fade when a scene lets go of them (#1478, ADR-0205, REQ-RND-021).
- [x] A scene has film grain and the vignette of a lens (#1351, ADR-0180, REQ-RND-101).
- [ ] Glare.
- [ ] Output for HDR displays. No source was studied yet.

## Step 12: Web

- [ ] The renderer in a browser, at the base level. The web with WebGPU is a target of the engine, and OpenGL is not supported (maintainer, 2026-12-25, #1268). The plan, in nine steps, is in #1264. Step 1 is in progress there: the engine compiles for the web and CI checks it. Nothing has run in a browser yet.

## Orthographic cameras and 2D

Next to the steps, see `docs/decisions/ADR-0014-2d-games.md` (accepted on 2026-12-13). All of its steps are done, and its tracker #803 is closed.

- [x] An orthographic camera has a height, and its width follows the picture (#624, REQ-RND-039). Reflections, fog, lamps and the sun's cascades follow it (#706, #801, REQ-RND-058).
- [x] Blended objects are drawn in the order of their depth along the view (#625, REQ-RND-040).
- [x] A point of the window is turned into a point of the world, and back (#626, REQ-RND-042).
- [x] A frame without 3D objects, in which a colour reaches the screen as it is stored (#654, REQ-RND-043).
- [x] Sprites, sheets and lists of frames, and the first 2D example game (#628, #655, #657, REQ-RND-044, REQ-RND-045, REQ-RND-050).
- [x] A camera that keeps pixel art sharp (#656, ADR-0043, REQ-RND-051), and a view of a fixed size in pixels, shown by a whole factor (#629, REQ-RND-064).
- [x] Tile maps, drawn in blocks by the sprite pass (#630, ADR-0081, REQ-RND-065).
- [x] A 2D mode of the editor's viewport (#631).
- [x] Tens of thousands of moving sprites in few draw calls (#632, ADR-0102, REQ-RND-067).
- [x] Sprites that face the camera in a 3D scene (#799, ADR-0106, REQ-RND-068).
- [x] Layers that follow the camera by a part (#849, ADR-0111, REQ-RND-070).
- [ ] Lights in 2D. Studied and decided (#800, ADR-0078), not built. No issue yet.

## Text

Next to the steps, see `docs/decisions/ADR-0004-text-rendering.md` (accepted).

- [x] Fonts and layout in their own crate (`vibe-text`), and the debug overlay on top (#101, #339). REQ-TEXT-002, 003 and 004 are verified; 001 is implemented. The test of 001 criterion 2 runs on Linux, macOS and Windows (#496). The tests of 003 lay out ten scripts with fonts of the tests (#497).
- [x] Text on the screen for games (REQ-TEXT-005, verified; #484).
- [x] Text in the world (REQ-TEXT-006, verified; #485).

## For the editor

- [x] The viewport draws with the engine's renderer (#321), into a texture of its own (REQ-RND-036), with the render settings of the project (#681, ADR-0045, REQ-RND-052).
- [x] Play shows the game in the viewport (ADR-0076): the channel and the game without a window (#859), and its frames as IOSurfaces on macOS (#860).
- [ ] Shared textures with DirectX 12 on Windows (#861), which waits for a Windows machine (#1373). Vulkan on Linux is built (#1251, ADR-0169, REQ-CORE-029).
- [x] Unlit and Wireframe views for the view mode (#705, ADR-0146, REQ-RND-082, REQ-RND-083).

## Faults seen in the demo

- [x] Sometimes 22 to 35 s from the renderer's start to its first picture (#863). Not seen again: on 2026-12-21, 14 launches of one, three and six copies together on Linux took about 6 s at most, nearly all of it the making of pipelines. The issue is closed and is opened again with a trace if a long start returns.

## Studies

A technique is chosen by a study before it is built (`docs/decisions/ADR-0005-choosing-rendering-techniques.md`). The order, and the sources so far, are in the [survey](../research/rendering-survey-2026-12-03.md).

The [Renderer Record](../../docs/rendering/record.md) (#1237) describes every pass and feature of `develop` and sets each against current research: how old its technique is, the state of the art, the gap to 2027–2030 and the directions. Its proposals become work only when the maintainer chooses them.

- [ ] Shading, light units and exposure. The energy of rough surfaces is done, see `docs/decisions/ADR-0006-light-and-frame.md`. Light units and exposure are decided in ADR-0040 and local exposure in ADR-0125. Shading models are not compared
- [ ] Geometry and shading architecture. Before step 5. Deferred is in use and measured on an Apple M5 and an RTX 2080 Super, a visibility buffer is not compared
- [ ] Temporal anti-aliasing and motion. Built before its study (ADR-0006), and studied since: [anti-aliasing](../research/study-anti-aliasing.md) (#290) and [temporal upscaling](../research/study-temporal-upscaling.md) (#275, a proposal whose quality is not measured yet). Flicker is not measured against a reference
- [ ] Shadows of the sun. Built before its study, see ADR-0006. ADR-0117 changed the cascades of a camera far from the scene
- [x] Ambient occlusion. [Done](../research/study-ambient-occlusion.md), except for motion
- [x] Compressed textures. [Done](../research/study-texture-compression.md), measured on a GPU with 8 GB too. The picture limit that was missed there is met since #344 (#181)
- [ ] Casting rays, indirect light and denoising. [First round](../research/study-rays-and-indirect-light.md) on an Apple M5, and the rays on an RTX 2080 Super (#184, #364). The maintainer rejected its pictures, so the limits of REQ-RND-028 are withdrawn. The second round was paused on 2026-12-05 and is not continued (see step 10)
- [ ] Reflections and many lights, with the same rays
- [x] Sparkling highlights of normal maps. [Compared](../research/study-normal-spread.md) in two rounds, and built as the large commercial renderers do it: the roughness texture gets the spread of the normal map, and a material can let curvature widen its highlight. ADR-0098, REQ-RND-057 (#759). Limits A to D of the study stay missed on some panels. The study is not repeated (maintainer, 2026-12-25): the method of ADR-0098 stays, and the question is opened again if `vibe-benchmark stability` shows highlights that flicker in a film
- [x] Lights in 2D. [Study](../research/study-lights-2d.md) and ADR-0078 (#800). Not built

## During all steps

- [x] Reload changed shaders and settings while the game runs, and keep the old ones on an error. Shaders: in a build for development (#926, ADR-0121, REQ-RND-074); the shaders of text, of the boxes of menus and of the BRDF table are not read from the sources. Settings: a setting changed while the game runs gives the picture of a fresh start, and the editor sends the project's render settings to the game during Play (#968).
- [x] Controls in the editor for features and quality levels: `Edit > Project Settings...` has a row for each choice (#681, ADR-0045), and the Environment pane holds the scene's sky, sun, ambient light, fog and exposure (#994).
