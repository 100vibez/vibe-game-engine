# Benchmark

Draws fixed scenes with a moving camera and measures how fast the engine is. REQ-RND-015 says what it has to do.

## Use

```bash
cargo run --release -p vibe-benchmark                    # all scenes
cargo run --release -p vibe-benchmark -- sponza          # some scenes
cargo run --release -p vibe-benchmark -- --forward        # forward instead of deferred lighting
cargo run --release -p vibe-benchmark -- compare A B     # what changed between two reports
cargo run -p vibe-benchmark -- counts --check tools/benchmark/counts.json   # did the work change? See below
scripts/same_pictures.sh                                 # do the pictures stay the same? See below
cargo run --release -p vibe-benchmark -- stability tools/benchmark/stability/street.json   # does the picture jump or flicker? See below
cargo run --release -p vibe-benchmark -- light-curve      # how long does bounced light take after a change? See below
```

It opens no window and does not wait for a display. The scene with Intel Sponza needs its glTF version. `python3 scripts/fetch_sponza.py` downloads it from Intel, checks it and unpacks it into `external/sponza/`, where it is found. `VIBE_SPONZA`, with the path of the `.gltf` file, names a copy in another place.

The variable `WGPU_BACKEND` chooses the API below `wgpu`: `vulkan`, `dx12` or `metal`.

The report is `target/benchmark/<commit>-<lighting>-<api>.json`. It names the machine, the GPU and its driver, and is replaced when the same is measured again. `A` and `B` are paths of two such files.

| Scene | What it shows |
|---|---|
| `sponza` | Intel Sponza: a walk along the courtyard, into the arcade, and up into the gallery. Its light, its cameras and this path are in `examples/sponza-viewer`, with their units. That example shows the scene in a window |
| `objects-2500`, `objects-10000` | A field of cubes and spheres, each with its own material. Most are out of view |
| `lights-64`, `lights-1024` | 2,500 objects and point lights. The more lights, the less far each reaches |
| `materials-64`, `materials-1024` | The 2,500 objects of `objects-2500`, sharing 64 or 1,024 materials. Each material has its own three textures: colour, normals, and roughness with metalness. Neighbours have different materials |

The textures of the `materials` scenes are generated from the number of their material and written to `target/benchmark/materials` (128×128 pixels; 3,072 files, 36 MB, for `materials-1024`). A file is written again only when its bytes would differ.

Why these numbers: the renderer creates one bind group for the textures of each material and switches it between draws, and objects with the same material are drawn together. The objects and the camera are those of `objects-2500`, so the only difference is the number of materials. `materials-64` has about twice the 28 materials of Intel Sponza, each on about 40 objects, so drawing them together still saves work. `materials-1024` leaves two or three objects per material, so nearly every draw switches its textures, and its 3,072 textures are 40 times the 72 of Intel Sponza. Both have more textures than the 16 that a shader stage can read at the base level (`docs/rendering/design.md`), so on such a GPU they stay grouped by material. The textures are small, so that their number shows and not their size.

## M5 lamp budget

For REQ-RND-024 use the [six-object fixture and replay instructions](../../devlog/measurements/2026-12-m5-lamps/README.md).
The opt-in `lamp-budget 0` and `lamp-budget 1024` commands emit JSON with every frame time.
The stock `lights-1024` scene uses a different lamp layout and range.

## How it measures

- 1920×1080, with every effect on, including `indirect_light`.
- 450 frames with a still camera come first, so that the probes of the indirect light have settled. They do not count.
- Then 300 frames along a path that depends only on the number of the frame.
- Each frame waits for the GPU, so that its time is known. In a game, the CPU and the GPU work side by side, so a game can be faster.
- FPS is calculated from the time of all frames, and "slowest 1%" from the average of the slowest 1% of them.
- After that, the passes of 20 more frames are measured one by one. Waiting after each of them makes their sum larger than the time of a frame.

Run it twice and compare the two reports to see how much the numbers vary on a machine. On an Apple M5, the first run after a rest of two minutes or more is 5% to 11% faster than the runs that follow it. Close other programs that use the GPU.

To compare two versions of the engine, do not count the first run, then run the two in turn, five times each and without a pause, and compare the medians (REQ-RND-031, criterion 5, with the measurement behind it).

## Jumps and flicker

`stability` films walks of the camera through a scene and finds what changes from one frame to the next, although nothing in the scene does.

```bash
cargo run --release -p vibe-benchmark -- stability tools/benchmark/stability/street.json
cargo run --release -p vibe-benchmark -- stability tools/benchmark/stability/street.json still turn   # some walks
cargo run --release -p vibe-benchmark -- stability <file> still --pictures=88,89                       # keep frames
```

It compares each pixel with the same point of the surface in the frame before, which it finds from the depth and the two places of the camera. What was hidden or outside the picture is left out. The picture is divided into parts of 24×24 pixels. All numbers are steps of 255, as the display gets them, of the colour that changed most.

**Read limits from the plain numbers.** They are taken from every change, without a rule:

| Number | Meaning |
|---|---|
| compared | The share of the picture that was compared with the frame before: the mean, and the frame with the least. When it is small, the other numbers say little |
| largest step of a part | The largest change of the mean colour of one part in one frame, with frame and place. Parts of which less than a quarter was compared are left out. A part is a mean over 24×24 pixels, so a small thing counts little: a lamp of 3×3 pixels that goes out in one frame is a step of 4, one of 5×5 of 11 |
| step of the whole picture | The mean change of all parts that were compared, for each frame, and the largest. Each part counts the same, also one at the edge of the picture with fewer pixels. An even change that is too small to see in one part shows here |

**The lists say where to look**, and not how good a picture is:

| Number | Meaning |
|---|---|
| jump | Parts side by side whose colour steps up, or down, by more than 2 in one frame, and by more than four times what it does in the four frames before and after. The step is their mean. Do not compare the number of jumps before and after a repair: steady flicker hides jumps, so less flicker can show more of them. Light that rises over five frames or more is no jump, and a flash of one frame is two |
| flicker, pixels | The mean change of a pixel from frame to frame. A moving picture always has some, because its pixels are sampled in other places. Do not compare a still camera with a moving one: in motion a pixel is compared with a mixture of four, which has less noise |
| flicker, parts | The mean change of a part. Noise cancels out here, and light that changes does not |
| worst 1 % | For each part, its mean change over the walk; then what the hundredth part of all parts reaches or exceeds |

### What it cannot tell from a fault

| In the picture | What it does to the numbers |
|---|---|
| Mirror images, highlights, and light in the air, while the camera moves | They move over the surface, so they count as changes of it |
| The glow round a lamp, while the camera moves | It counts as paint on what is behind the lamp. The nearer the lamp, the more it changes. When a bright reflection or a text in the world leaves the picture, its glow goes at once (REQ-RND-106 and REQ-RND-111 have the lights that do not) |
| Glass, water and other transparent things, while the camera moves | They are compared as the surface behind them |
| Light that changes evenly, a little in each frame | In the flicker it looks like noise of the same size. The steps of the whole picture have a sign and tell the two apart |
| Moving shadows and objects | They count as changes, so a scene should stand still |
| The edge between two surfaces that are at nearly the same distance | A pixel there is compared with a mixture of both |

With a camera that stands still, only light that changes evenly and moving things remain.

The same version, GPU and settings give the same numbers again. One exception: after `new_scene`, or when objects change during a walk, the scene for the rays of the light probes is built beside the frames, and a busy machine can take it into use some frames later.

The command writes `target/benchmark/stability/<file>/<walk>.json` with all numbers and all jumps. Pictures go beside it.

### A file with walks

It names a scene and the render settings of its project, relative to the file. Start the command in the folder that the scene names its models from, usually that of the project; what cannot be loaded is printed. The scene needs one active camera. If another entity carries it, it is taken from it: places are always those of the world. The scene `street` is made by this tool: houses and five lamps with bright bulbs.

```json
{
  "scene": "../Scenes/town.vscene",
  "render": "../Config/Rendering.json",
  "size": [1920, 1080],
  "walks": [
    { "name": "walk", "frames": 240, "from": [0, 1.7, 4], "turned": 10, "ahead": 1.4, "turning": 2 }
  ]
}
```

| Field of a walk | Meaning | Without it |
|---|---|---|
| `name`, `frames` | Its name, and how many frames count, at 60 a second | An error |
| `from`, `turned` | Where it begins, and degrees that the camera is turned to the left | The camera of the scene |
| `ahead`, `turning` | Metres per second in the direction of the first view, on the level, and degrees per second to the left | 0 |
| `moves` | The frames between which the camera moves | It moves all the time |
| `begin` | `"rested"`: once the light probes rest. `"shown"`: with the first picture that a game shows, once the light was measured. `"first"`: with the very first picture, which no player of a game sees. `{"after": 90}`: after 90 frames | `"rested"` |
| `set_from` | Where the camera waits, to be set to the beginning in one frame | It waits at the beginning |
| `new_scene` | Whether the light probes forget what they measured with the first frame, as when another scene is handed over. The scene stays the same | `false` |
| `change` | Render settings that are others, for example `{"bloom": false}` | None |

## The curve of bounced light

```bash
cargo run --release -p vibe-benchmark -- light-curve                   # all scenes and changes
cargo run --release -p vibe-benchmark -- light-curve hall lamp-off sun # one scene, two changes
cargo run --release -p vibe-benchmark -- light-curve --path-traced     # with the path-traced light beside it
cargo run --release -p vibe-benchmark -- light-curve --torch           # a lamp that is carried through the scenes
cargo run --release -p vibe-benchmark -- light-curve --torch-times     # what the GPU needs for it
```

Changes a scene that is at rest and measures each picture after it: how far is it from the light that the engine ends with? The three scenes, `room`, `hall` and `street`, are boxes of one grey under an even sky (`src/curve/scenes.rs`). The changes follow one another in this order, each once the probes rest: `new-scene`, `lamp-off`, `lamp-on`, `sun` (moved by 10°), `door` (opened to a lit room), `camera` (set 60 m away) and `level` (handed over and measured before it is shown, as a game loads one). When only some are named, the others are left out, and the scene is as if they had not happened. A small room has no place 60 m away, and the street has no door.

A picture of 640×360 is divided into 576 parts of 20×20 pixels. The final light of a part is its mean in 32 pictures at rest.

| Column | Meaning |
|---|---|
| seen | How much the change is seen: the largest and the mean difference of a part before and after it, in steps of 255 |
| within 10 %, 5 %, 2 % | The last frame in which more than 1 in 20 parts were farther from their final light |
| last change | The last frame in which a part changed by more than half a step of 255 |
| rests | The frame in which the engine stopped measuring light |
| largest step | The largest change of a part from one picture to the next, after the first picture |
| from path-traced | How far the final light is from the path-traced one: 19 of 20 parts at most, and all light together |

After `camera` the whole picture is another one, and its first frames have direct light and shadows that are new too.

The distance from the path-traced light counts all light, not only what bounces: the edges of the sun's shadows, and the far end of the hall, where the engine draws no shadow of the sun beyond 50 m, are in it.

`--no-smoothing` leaves out the temporal smoothing and `--no-steps` shows at once what was measured, to see what each adds to the wait. The curves are `target/benchmark/light-curve/<scene>-<change>.json`, with every picture. The numbers are frames, not times, and two runs on one machine give the same ones: 19 curves of two runs on an Apple M5 were equal in every digit.

`--path-traced` needs Blender, as [the reference pictures](../reference/README.md) do, and draws 13 pictures with `tools/reference/cycles.py`, in 6 minutes on an Apple M5. They are kept beside the curves, and drawn again when a scene changes. Without the option, those that are there are used.

## The same pictures

A change that restructures the renderer has to leave every picture as it was (REQ-RND-031).

```bash
scripts/same_pictures.sh                    # the working copy against origin/develop
scripts/same_pictures.sh <commit>           # against another commit
scripts/same_pictures.sh <commit> --shader  # for a change of a shader
```

The script builds the commit in `target/same`, draws a fixed set of pictures with both, and fails when one differs. It then names the picture and writes the difference, forty times brighter, to `target/same/after/difference`.

| Limit | Meaning |
|---|---|
| none | Every byte is equal. For a change that touches no shader |
| `--shader` | No channel differs by more than 1 of 255, and the mean difference is at most 0.01% |

The set, at 640×360, after 40 frames in which the camera moves:

- A small scene with every feature on, with deferred and with forward lighting, and with the defaults of the engine.
- The same with each feature off in turn, with FXAA, at half the render scale, with each curve of tone mapping and with each debug view.
- The small scene in each kind of fog that has no curve (exponential with both ways of lighting, linear, exponential squared, falling off with height, and lit with the air as a volume), and with a look of three bands on every material, with both ways of lighting and in fog (REQ-RND-159, criterion 10).
- Each scene of the benchmark with every feature on.
- `game-2d`: the 2D game of `examples/sprite-game`, in its meadow without the title screen, 40 frames after its start and without input. The game runs without a window, and what it then shows is drawn.

Two runs of the same code give equal pictures on one machine. Pictures of two machines or two drivers are not compared. The two steps can also be run alone:

```bash
cargo run --release -p vibe-benchmark -- pictures <folder>         # draws the set
cargo run --release -p vibe-benchmark -- same <before> <after>      # compares two folders
```

## Ground from a grid of heights

Two programs measure a terrain (REQ-RND-161, REQ-RND-162, REQ-PHYS-046). Both take the folder of a terrain; none is in the repository.

```bash
cargo run --release -p vibe-benchmark -- ground <terrain folder, or none> <folder for the pictures> \
    [--size=1920x1080] [--fov=58] [--sun=<degrees aside>,<degrees high>] [--ground=low|medium|high|ultra] \
    [--without=shadows,contact,occlusion,probes,reflections,local,bloom,smoothing] \
    --eye=<name>,<x>,<y>,<z>,<look x>,<look y>,<look z> ...
```

draws the terrain alone under a sun, with the choices of a new project, from each eye: the time until the first frame, the memory of the process and of the maps on the GPU, and for each eye the median of 300 frames, the counts of draws and triangles, the time of each pass and the picture. `none` in place of the folder gives the same frame without ground, to compare with.

```bash
cargo run --release -p vibe-benchmark --bin ground-memory -- <terrain folder> [--drive=<x>,<z>,<to x>,<to z>,<m/s>]
```

counts, with an allocator of its own and without a GPU, the bytes that the colliders of the terrain hold and those that the engine keeps of the folder. It then compares the finest posts with every second one of them: how far the posts that are left out lie from the triangles of the rest, and with `--drive` a kart that coasts along a line over both.

## Counts

Each scene of the report has the counts of REQ-RND-013: draw calls, triangles, the buffers, textures, bind groups and pipelines that were created, and the bytes sent to the GPU. They are given for the first frame, which loads the scene, and for all measured frames together, and do not depend on the speed of the machine. `compare` prints those that changed.

```bash
cargo run -p vibe-benchmark -- counts                                     # writes target/benchmark/counts.json
cargo run -p vibe-benchmark -- counts --check tools/benchmark/counts.json # fails when a count differs
```

`counts` draws the smallest size of each generated scene (`objects-2500`, `lights-64`, `materials-64`) at 320×180 with deferred lighting, for one frame and then 30 frames along the path, and measures no time. Its textures are not compressed, because whether they are depends on the GPU. It takes a few seconds on a GPU. CI runs `counts --check` on every pull request that changes the renderer, the engine or the benchmark, and on every push to `develop`, in the job `Renderer counts`, on Mesa's software driver; a failed run has the new `counts.json` in its artifact `renderer-counts`. When a change of the renderer changes the counts on purpose, copy `target/benchmark/counts.json` to `tools/benchmark/counts.json` in the same pull request.

## Textures

Each run reports the memory that the textures of materials need, and the time for reading, preparing and uploading them.

```bash
cargo run --release -p vibe-benchmark -- sponza --first-start             # compresses all textures again
cargo run --release -p vibe-benchmark -- sponza --textures=off            # or block_compression, texture-compressor
```

Compressed textures are kept in `target/benchmark/textures`. `--first-start` deletes that folder first, so the run shows how long a game takes when it is started for the first time.

### A lamp that is carried

`--torch` takes the lamp of each scene in the hand, 1.5 m above the ground, and walks with it at 1.5 m/s for 15 seconds, in place of the changes. The camera stands still. At eight places of the first ten seconds the picture is compared with the one that the engine ends with when the lamp stays there.

| Column | Meaning |
|---|---|
| from its light at rest | How far 19 of 20 parts are from the light with the lamp at rest there, at most, and all light together |
| of all | The bounced light of the lamp, as a part of all light of the picture |
| away, strength | How far that bounced light alone is from the one at rest, and how much of it there is |
| behind by | After how many frames, of the 300 that follow, the bounced light is most like that of this place, and how far it still is from it then. Where much is left, it is noise that decides and the number says little |
| flicker | As `stability` measures it, in pictures with a gamma of 2.2 and no tone curve |
| shakes | How far a pixel is from the mean of the frame before and the one after, in steps of 255. Light that changes evenly has none of it |

The light that comes straight from the lamp is filmed in a black world without bounced light and taken away. The lines "nothing bounces" are that film on the light of the scene without the lamp: what is left there is the lamp itself and the temporal smoothing.

`--torch-times` prints the passes that take longer in the walk than at rest, at 2560×1440. Run it with nothing else on the GPU. The time of a pass is what it added to the frame, so work that runs beside another pass can be counted there.
