# REQ-RND-016: The reference scene can be fetched, viewed and measured

| Field | Value |
|---|---|
| ID | REQ-RND-016 |
| Area | Rendering |
| Priority | High |
| Status | Accepted |
| Source | Step 2 of the Renderer Design, `docs/rendering/design.md`; analysis in issue #80 |
| Crates | An example, to be decided in the issue; `scripts/fetch_sponza.py` |

## Requirement

Anyone with the repository SHALL be able to fetch the base scene of Intel Sponza, walk through it in a window, and measure it, with one command for each.

## Rationale

The design measures progress with a real scene. The base scene of Sponza has 405 parts, 28 materials, 3.75 million triangles and 72 textures of 4096×4096 pixels. Its 24 lights have no intensity, so sun and sky have to be defined by us, in a way that other engines can copy.

## Acceptance criteria

1. A script fetches the scene from Intel, checks the file, and unpacks only what is needed into a folder that git ignores. No file of the scene is in the repository.
2. Without the scene, the viewer and the benchmark say which command fetches it.
3. The viewer shows the scene with the materials of its file. Move and turn the camera with keys, jump to the six cameras of the file, and switch effects on and off. It shows the FPS and the frame time, averaged over a short time so that they can be read. A key switches between waiting for the display and drawing as fast as possible, because the display otherwise limits the FPS.
4. Sun, sky, exposure and the settings of the cameras are in one place, used by the viewer and the benchmark, and written down with their units.
5. From each of the six cameras, the materials match the pictures that come with the scene. Known differences, such as light that is missing until a later step, are listed.
6. The benchmark has a camera path that passes through the ground floor and the gallery.
7. The credits that the license asks for are shown with the scene and in the documentation.

## Verification

Criteria 1 to 4, 6 and 7 by running the commands. Criterion 5 by putting our pictures next to the ones of the scene, in the pull request.

## Notes

Depends on REQ-RND-009 to REQ-RND-012 for the materials, and on REQ-RND-015 for measuring.

The file is `main_sponza.zip`, 3,987,608,266 bytes, SHA-256 `b8bb853884ab1566b3beb35666bd09882a4e0dc16661e4684e103792cf0229b9` on 2026-12-03, from <https://cdrdv2.intel.com/v1/dl/getContent/830833>. Its license file contains CC BY 4.0, and above it the sentence "For personal use and educational use. Limited commercial use for marketing and print purposes." The scene is therefore a test scene only, and is not shipped with the engine or a game.

`scripts/fetch_sponza.py` meets criterion 1. It downloads the file, checks its size and SHA-256, and unpacks 83 of its files (2.2 GB) into `external/sponza/main_sponza/`, which git ignores: the glTF file, its buffer, the 72 textures it uses, the license and the eight pictures of the scene. Each is checked against `scripts/fetch_sponza.sha256`. The FBX, USD and 3ds Max files and the 65 textures the glTF file does not use stay in the archive. The script prints the value of `VIBE_SPONZA`.

The textures are compressed when the scene is loaded for the first time (REQ-RND-025), and need 1.56 GiB of GPU memory. They are loaded while the first frame waits, which stays so until step 6.

Not covered: the curtains, ivy, trees and candles (stage C of the design), and the HDR sky of the scene (step 6).

State on 2026-12-12. Built: the script of criterion 1. The benchmark and `vibe-reference` have a scene `sponza`, and without the scene they say which command fetches it (part of criterion 2). The path of the benchmark goes along the courtyard, into the arcade and up (`tools/benchmark/src/scenes.rs`), which is part of criterion 6. Not built: the viewer (criteria 2 and 3), one place for sun, sky, exposure and cameras (criterion 4), the comparison with the pictures of the scene (criterion 5), and the credits (criterion 7).

Accepted by the maintainer on 2026-12-12 (#471).
