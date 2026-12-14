# REQ-RND-016: The reference scene can be fetched, viewed and measured

| Field | Value |
|---|---|
| ID | REQ-RND-016 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Step 2 of the Renderer Design, `docs/rendering/design.md`; analysis in issue #80 |
| Crates | `sponza-viewer` (an example), `vibe-benchmark`; `scripts/fetch_sponza.py` |

## Requirement

Anyone with the repository SHALL be able to fetch the base scene of Intel Sponza, walk through it in a window, and measure it, with one command for each.

## Rationale

The design measures progress with a real scene. The base scene of Sponza has 405 parts, 28 materials, 3.75 million triangles and 72 textures of 4096×4096 pixels. Its 24 lights have no intensity, so sun and sky have to be defined by us, in a way that other engines can copy.

## Acceptance criteria

1. A script fetches the scene from Intel, checks the file, and unpacks only what is needed into a folder that git ignores. No file of the scene is in the repository.
2. The viewer and the benchmark find the scene that the script fetched, on any machine and with nothing to set. `VIBE_SPONZA` names a copy in another place. Without the scene, they say which command fetches it.
3. The viewer shows the scene with the materials of its file. Move and turn the camera with keys, jump to the six cameras of the file, and switch effects on and off. It shows the FPS and the frame time, averaged over a short time so that they can be read. A key switches between waiting for the display and drawing as fast as possible, because the display otherwise limits the FPS.
4. Sun, sky, exposure and the settings of the cameras are in one place, used by the viewer and the benchmark, and written down with their units.
5. From each of the six cameras, the materials match the pictures that come with the scene. Known differences, such as light that is missing until a later step, are listed.
6. The benchmark has a camera path that passes through the ground floor and the gallery.
7. The credits that the license asks for are shown with the scene and in the documentation.

## Verification

Criteria 1 to 4, 6 and 7 by running the commands, and by tests where neither the scene nor a window is needed. Criterion 5 by putting our pictures next to the ones of the scene. They are not in the repository, so the result is written down here.

| Criterion | How |
|---|---|
| 1 | By running `scripts/fetch_sponza.py`, which checks every file against `scripts/fetch_sponza.sha256` (#328) |
| 2 | `req_rnd_016_without_the_scene_the_message_names_the_command`, `req_rnd_016_the_command_fetches_to_the_place_that_is_read` and `req_rnd_016_the_fetched_scene_is_used_unless_the_variable_names_another` in `examples/sponza-viewer/src/lib.rs`. By running the viewer and the benchmark without `VIBE_SPONZA`, and the viewer with a path that does not exist |
| 3 | `req_rnd_016_*` in `examples/sponza-viewer/src/viewer/tests.rs`, `effects.rs` and `average.rs`: the keys change the camera, the configuration and the text, and the numbers are averages of half a second. The run in a window is described below |
| 4 | `examples/sponza-viewer/src/lib.rs` has the table of values and units; `settings.rs` and `cameras.rs` have the values. `req_rnd_016_the_scene_has_the_light_of_the_settings`. The numbers of the cameras were compared with the file, and all 48 are equal. `vibe-benchmark pictures` draws the same 29 pictures as before the move, Sponza among them, equal in every byte |
| 5 | Met in part, see below |
| 6 | `req_rnd_016_the_path_goes_through_the_ground_floor_and_the_gallery` in `cameras.rs`, with heights taken from the triangles of the file, and by running the benchmark |
| 7 | `req_rnd_016_the_credits_are_always_shown`, `req_rnd_016_the_credits_name_the_authors_the_source_and_the_license`. They are in the window, in the [Quick Start](../../getting-started/quick-start.md) and in the README of the viewer |

The status becomes `Verified` when the maintainer accepts the differences of criterion 5 as listed, or they are gone, and when a person has used the keys in the window.

### Criterion 3, the run in a window

On 2026-12-12, on an RTX 2080 Super with Vulkan and Wayland, in a release build and a window of 2530×1378 pixels. A script inside the program sent the key events that the window sends, and the pictures of the window were saved and looked at: the six cameras, each of the eight effects off, moving and turning, the times of the passes, and the text hidden. With `V`, the present mode went from `Fifo` (60 FPS) to `Immediate` (134 FPS) and back. Not checked: real keys under a hand, and how the movement feels.

On 2026-12-14 the maintainer ran the viewer on a Mac, after fetching the scene with the script, and found that the scene and the keyboard work well. The mouse was not mentioned.

### Criterion 5, the six cameras

On 2026-12-12, and again on 2026-12-14 with the light of #742 and the exposure of #741, `sponza-viewer pictures` drew each camera at 1920×1080. `Render_Main_A` to `Render_Main_F` show `PhysCamera001` to `PhysCamera006` in this order.

**What matches.** The cameras: patches of 64×64 pixels were searched in the other picture by their edges. 298 of 324 were found, the others are too dark or too flat. 259 of them lie on the same pixel, and most of the rest within two. The textures are on the right parts, at the right size and in the right direction, and the stone, the plaster, the yellow ceiling and the inscription have the same patterns and similar colours.

**What differs:**

| Difference | Cause |
|---|---|
| Our pictures are 1.6 to 2.2 times as bright on average, and the places in the sun lose their detail: 9% of the pixels are brighter than 0.8, and 3% of theirs | Exposure. Ours counts in stops and leaves out the brightest tenth, so it follows the shade, which fills most of each picture. Theirs was chosen by hand. The dark places are alike: the darkest tenth of the pixels is at sRGB 27 here and at 21 there |
| Another colour of the light in the shade | Our sky is that of a clear day (REQ-RND-048). Theirs is an HDR picture |
| Edges of the sunlight lie a little differently | Our sun. The node `SUN` of the file does not help: its light goes towards +Z, and the supplied pictures show light towards -Z |
| The roof tiles are pale | They are brighter in our picture, and the curve of the tone mapping takes colour from bright places |
| Lanterns have white panes instead of glass, and their bulbs are hidden | The file gives `lamp_glass_01` as opaque, with a grey of 0.61. Render_Main_E itself has blue panes, and `Render_Main_E_Fix` clear ones with a light inside |
| No daylight through the holes of the shutter at the entrance | Probably the panes behind it: the file gives `glass` as opaque and black. Not checked further |
| The metal doors are nearly black. Compared with the wall beside them they have a fourteenth of the brightness they have in the supplied picture | Not settled. The file says dark metal (metalness 0.81, reflectance about 4%), which is dark in any renderer that follows glTF. Reflections indoors come only from the coarse probes, and the tone mapping darkens dark places further. A path-traced picture would tell the parts apart |
| The lamps and the light of the lanterns are off | All 24 lights of the file have an intensity of 0 |

Nothing was tuned for this comparison, and the renderer was not changed for it.

**What differed and does not any more.** Until #742 the scene had a constant light of 0.1 everywhere, also in closed corners. The arcades were light where theirs are nearly black: the darkest tenth of the pixels was at sRGB 89. A path tracer showed that the engine does not need that light. The first camera was drawn with Blender Cycles, with a sun of 4, an even sky of 0.218 (a clear day has this ratio) and 8 bounces, and with the engine and its probes. The engine has 101% of the light of the whole picture. Sorted by the light of the path tracer, the brighter five tenths are within 7%, the next three have 1.1 to 1.3 times the light, and the darkest two 1.5 to 1.9 times, where the noise of the path tracer counts too. The other cameras were not compared.

The relief of the stone was turned around from top to bottom: pits of the sunlit walls looked like bumps. The green channel of the normal maps of the file points down, as 3ds Max uses it, and glTF says up. All 23 maps show it: the slopes that they store fit together as one surface only with green pointing down. With the green channel negated in a copy of the textures, the correlation of the vertical changes of brightness with the supplied picture rose from 0.16 to 0.74 on the sunlit wall of camera 5, and from -0.19 to 0.70 on that of camera 6. Since #557 the script writes a setting beside each map that says so (REQ-RND-038), and the engine shows the pits. A copy of the scene from before gets the settings by running the script again with the same folder.

## Notes

Since #742 the light has real values: a sun of 100,000 lux, the sky of a clear day, and a camera with EV100 10. Pictures and times of the benchmark from before and after cannot be compared. The scenes of `vibe-reference` keep a sun of 4 and an even sky, because they compare light before the exposure.

Depends on REQ-RND-009 to REQ-RND-012 for the materials, and on REQ-RND-015 for measuring.

The file is `main_sponza.zip`, 3,987,608,266 bytes, SHA-256 `b8bb853884ab1566b3beb35666bd09882a4e0dc16661e4684e103792cf0229b9` on 2026-12-03, from <https://cdrdv2.intel.com/v1/dl/getContent/830833>. Its license file contains CC BY 4.0, and above it the sentence "For personal use and educational use. Limited commercial use for marketing and print purposes." The scene is therefore a test scene only, and is not shipped with the engine or a game.

`scripts/fetch_sponza.py` meets criterion 1. It downloads the file, checks its size and SHA-256, and unpacks 83 of its files (2.2 GB) into `external/sponza/main_sponza/`, which git ignores: the glTF file, its buffer, the 72 textures it uses, the license and the eight pictures of the scene. Each is checked against `scripts/fetch_sponza.sha256`. The FBX, USD and 3ds Max files and the 65 textures the glTF file does not use stay in the archive. It writes a `.vmeta` file beside each of the 23 normal maps. Since #734 the programs look for the scene in that folder; before, `VIBE_SPONZA` had to be set on every machine.

The textures are compressed when the scene is loaded for the first time (REQ-RND-025), and need 1.56 GiB of GPU memory. Threads load them while frames go on (REQ-ASSET-009), and the viewer says that it is loading.

Not covered: the curtains, ivy, trees and candles (stage C of the design), and the HDR sky of the scene (step 6).

The settings are in the library of the example, so `vibe-benchmark` and `vibe-reference` depend on an example. The two rounded cameras of `tools/reference/src/scenes.rs` stay there, because the measurements of that tool were made with them.

The path of the benchmark did not change. It goes along the courtyard and the arcade on the ground floor for two thirds of its frames, then rises through the vault. About the last 29 of its 300 frames are in the gallery, over 4 m.

The settings of the normal maps (#557) changed the pictures of the benchmark that show Sponza. Pictures from before and after cannot be compared.

Accepted by the maintainer on 2026-12-12 (#471).
