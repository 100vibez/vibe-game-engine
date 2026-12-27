# Study: levels chosen by the hardware, in every area of the engine

| Field | Value |
|---|---|
| Issue | #1585, tasks 1 and 2 |
| Date | 2026-12-28 |
| State | Written. The levels are a proposal and wait for the maintainer |

## Question

The engine is to run on a weak device, on a middle one and on a strong one, and every area is to
have levels for them. What does each area have today, on which hardware was it measured, and what
should the levels be?

Read from the code on `develop` at `83d03d0e`. "Not measured" means that no number was found in the
repository; it is not a guess about the result.

## The answer in short

- **Nothing in the engine chooses a level by the hardware.** The device is asked what it *can* do
  (compressed textures, ray queries, GPU timers), never how fast it is.
- **Only the renderer has levels**, for five of its parts: shadows of the sun, shadows of lamps,
  contact shadows, ambient occlusion and reflections. Fast edge smoothing has its own four. A
  project sets them by hand, one by one, the same for every machine.
- **No other area has levels**: bounced light, lit air, textures, models, physics, sound and worlds
  have fixed numbers, or one setting that a game chooses once.
- **The lowest class does not run at all today.** No game of the engine runs on a phone, on a
  television or in a browser, and nothing was ever measured on one.
- **Even the least set of the renderer is made for a desktop.** See
  [What the sets cost today](#what-the-sets-cost-today).

## The proposed levels

| Level | Hardware | Picture | Rate | Whole frame | GPU part | CPU part |
|---|---|---|---|---|---|---|
| **Basic** | A middle phone of about 2021, or the chip of a television. No hardware rays, 4 to 6 GB of memory shared with the system | 1280×720, scaled up to the display | 30 per second | 33.3 ms | 22 ms | 22 ms |
| **Standard** | Apple M5, RTX 2080 SUPER | 1920×1080 on the M5, 2560×1440 on the RTX | 60 per second | 16.7 ms | 13 ms | 8 ms |
| **Extended** | A card with hardware rays that is faster than these two | 2560×1440 or more | 60 per second | 16.7 ms | 13 ms | 8 ms |

- The rates are those of #1594. The other columns are proposed here.
- The CPU and the GPU work side by side, so each has its own limit and they are not added.
- The rest of the frame is a reserve. Basic keeps a third, because a phone lowers its clock when it
  gets warm: the time counts after ten minutes of play, not in the first one.
- The RTX 2080 SUPER has hardware rays, but the maintainer put it in the middle level. So Standard
  does not need rays, and Extended is not "has rays" but "has rays and time to spare".
- The names are new on purpose. `Low` to `Ultra` stay the names of the steps of one effect; a level
  is a set with one entry for each area.

**What a level may change:** how a thing looks or sounds, and how far. **What it may not change:**
what a player can know or do: the rules, the speed, what blocks a shot, which enemy is heard. A
game must be playable and complete on Basic.

## What the sets cost today

Measured for this study on an Apple M5 on 28 December 2026, at `83d03d0e`: whole frames in ms, 300
frames of a moving camera, the mean of two rounds taken in turn. The rounds differ by up to 8 %.
The program was `vibe-benchmark` with a local change that chooses the set and the size.

| Set | Sponza 720p | Sponza 1080p | 2,500 objects 720p | 2,500 objects 1080p |
|---|---|---|---|---|
| Nothing: no shadow, no smoothing, light from the sky | 2.1 | 3.1 | 0.9 | 1.4 |
| Least: shadows of the sun at Low, fast smoothing | 2.5 | 3.9 | 1.2 | 1.9 |
| Low: sun, lamps, occlusion and reflections at Low, temporal smoothing, bloom, light from the sky; no contact shadows and no exposure of regions | 5.1 | 8.6 | 3.0 | 4.9 |
| New project, with sun, lamps, occlusion and reflections at Low | 6.8 | 12.0 | 6.3 | 9.7 |
| New project: what a project starts with today | 7.7 | 13.5 | 6.8 | 10.2 |
| New project, with those four at Ultra | 11.6 | 23.2 | 9.7 | 15.9 |

- **A new project keeps the frame of Standard** in these two scenes: at most 13.5 of the 16.7 ms.
  Nothing else of a game runs there, so Sponza leaves little room.
- **Ultra is not a set for the M5**: 23.2 ms at 1080p. No set of today was measured on a card that
  is stronger than the RTX 2080 SUPER, so nothing shows that Ultra fits Extended.
- **The step from Low to High is small** where bounced light is on: 6.8 against 7.7 ms at 720p.
  Bounced light, temporal smoothing and bloom have no lower step, so choosing Low saves little.
- **Basic cannot be read from this table.** How many times slower a phone is, is not known here. If
  it were ten times, the 22 ms of Basic would be 2.2 ms on the M5. Then even "Least" would miss it
  in Sponza, and "Low" would take more than twice as long. This is an example and not an estimate. The table has both CPU and GPU time.

## Each area today

"Chosen by" says who decides today.

### The picture

| Area | Settings with levels | Values | Default in code / new project | Chosen by | Measured on |
|---|---|---|---|---|---|
| Shadows of the sun (`csm/cascade.rs`) | Low, Medium, High, Ultra | 1 cascade to 50 m at 1024 px without blending; 2 to 100 m at 2048 px; 4 to 200 m at 2048 px; 4 to 500 m at 4096 px with a wider filter | off / High | project file | M5: 1.28 ms with a moving camera (2,500 objects); RTX 2080 SUPER: 1.9 ms (Sponza) |
| Shadows of lamps (`local_shadows.rs`) | Low, Medium, High, Ultra | 512, 1024, 1024, 2048 px a map; always at most 24 maps, a point lamp takes six | off / High | project file | RTX: 0.35 ms in the Archive. A kept map costs nothing (REQ-RND-092) |
| Contact shadows (`contact_shadows.rs`) | Low to Ultra in code only | 4 steps to 0.3 m; 8 to 0.5 m; 12 to 0.7 m; 16 to 1.0 m | off / on, one fixed set | project file: on or off | Not measured alone |
| Ambient occlusion (`ssao/mod.rs`) | Low, Medium, High = Ultra | 1 slice with 3 steps; 1 with 6; 2 with 6; always half size | off / Medium | project file | M5: 0.86 to 1.4 ms at 1080p, above the 1.2 ms of REQ-RND-017 in Sponza |
| Reflections on the screen (`ssr/settings.rs`) | Low, Medium, High, Ultra | 32, 64, 96, 128 steps; Low and Medium at half size | off / Medium | project file | M5: 1.1 to 1.2 ms for Medium |
| Reflection probes (`reflection_probes/`) | none | At most 16 | by the scene | scene | M5: up to 1.24 ms at 1440p when light changes in every frame (REQ-RND-062) |
| Bounced light (`gi/`) | on or off | 1,024 probes a frame with 96 rays each; 4,096 probes in the grid and 4,096 in up to 8 volumes; rays in compute shaders on every GPU | off / on | project file | M5: 1.5 ms with a moving camera, more after a change of light |
| Shadows by rays (`rays/`) | Rays by hardware or by software; one or four samples | | off / off | project file; `Auto` asks the device for ray queries | RTX 2080 SUPER only |
| Light in the air (`lit_air.rs`) | on or off | 32×32×32 cells, 2 steps in each | off / off | project file | M5: up to 1.03 ms; RTX: up to 0.98 ms, both at 1440p |
| Smoothing of edges (`fxaa.rs`, temporal) | Off, Fast, Temporal; Fast has Low to Ultra (3, 5, 8, 12 steps) in code only | Temporal has one set | off / Temporal | project file | M5: 1.2 to 1.5 ms for Temporal |
| Size of the picture | One factor for drawing smaller than the window | Any part of it, scaled up with a linear filter. Scaling up over time is a study only ([temporal upscaling](study-temporal-upscaling.md)) | 1 | game code | Not measured as a level |
| Lighting of surfaces | Deferred or forward | | Deferred | project file | M5, Sponza: 3.1 ms deferred, 6.7 ms forward |
| Number of lamps | none | 1,024 lamps in cells of the view | – | scene | M5: 0.74 ms more for 1,024 lamps (REQ-RND-024) |
| Decals (REQ-RND-087) | none | | by the scene | scene | See REQ-RND-088 |
| Bloom, exposure, focus, grain, sharpening | on or off | | bloom and exposure of regions off / on | project file, scene | M5: bloom 0.48 ms, exposure 0.24 ms, tone curve 0.29 ms |
| The editor's own picture (`session/rendering.rs`) | none of its own | It draws with the settings of the project; without a project with High shadows | High shadows | code | Not measured as an area |

### Content

| Area | Today | Chosen by | Measured on |
|---|---|---|---|
| Format of textures | BC blocks where the GPU reads them. Everything else gets uncompressed textures, four times as large. No ASTC and no ETC2: ADR-0008 leaves them for later | the device, by what it can read | M5 and RTX: Sponza has 1,678 MB of textures |
| Size of textures | Always the size of the file with all its smaller copies. `max_size` in a `.vmeta` file is read and has no effect (REQ-RND-041) | nobody | – |
| Texture filter | 16 samples along the slope, for every material | code | Not measured alone |
| Detail of models | One mesh at every distance. `generate_lods`, `lod_levels` and `quantize_vertices` exist as import settings and have no effect. Coarser copies are made for rays only (`gi/proxy.rs`) | nobody | – |
| Many equal objects | Drawn together when mesh and material are equal. Each is an entity that the CPU checks against the view | code | M5: 10,000 objects, 9.6 ms a frame with every effect |
| Particles and effects | Do not exist | – | – |
| Skeletons and animation of models | Do not exist | – | – |

### The rest of the engine

| Area | Today | Chosen by | Measured on |
|---|---|---|---|
| Physics | 60 steps a second, at most 8 in a frame, 4 solver iterations. The parallel solver of the library is not turned on | game code | M5: 0.86 ms for the heap of ADR-0215; x86-64: 2.5 ms for the same |
| Voices of sound | `max_voices` = 32; the weakest gives way (REQ-AUDIO-012). One setting for every machine | game code | Intel Core i7-9700K: 32 voices of rain take four fifths of a buffer of 512 frames |
| Music and long sounds | Decoded while they play, but the whole file is in memory | the scene, for each source | – |
| Size of a world and its loading | Cells of 128 m in 4 levels, loaded within 128 m and removed 16 m further; 2 ms a frame for placing and removing. No limit in memory or in number of cells | game code | i7-9700K without a picture: longest frame 1.8 to 2.3 ms (REQ-SCENE-039) |
| Reading of files | Threads by the number of cores | the device | – |
| Text and interface | One quality | – | Not measured as an area |
| Input | Keyboard, mouse and touch points. No gamepad, and no control on the screen for a touch display | – | – |
| Where it runs | Linux and macOS. Windows is not tested. The crates compile for a browser, but no game runs there: #1264, #1422 | – | M5 and RTX 2080 SUPER; nothing weaker |

## The proposal for each area

**Bold** marks what does not exist today. The numbers for Basic are first guesses to be measured on
a device of that class.

### The picture

| Area | Basic | Standard | Extended |
|---|---|---|---|
| Lighting of surfaces | **A short path: forward, one pass over the picture, few textures for each surface** | Deferred | Deferred |
| Size of the picture | 720p, scaled up with the linear filter that exists, **lower when the frame is late** | Full, **or scaled up over time** | Full |
| Shadows of the sun | Low: 1 map of 1024 px to 50 m | High | Ultra |
| Shadows of lamps | **At most 4 maps** of 512 px | High, 24 maps | Ultra, **more maps**, or rays |
| Contact shadows | Off | Medium | High |
| Ambient occlusion | Off; what is baked into the material stays | Medium | High |
| Reflections | Probes only, **made at build time** | Medium and probes | High and probes, **or rays** |
| Bounced light | **Stored light, no rays while playing** (#1598), sky elsewhere | Probes with rays in compute shaders (#1580) | The same probes with **hardware rays and more samples** |
| Light in the air | **Fog without a volume** | 32×32×32 | **Finer cells** |
| Smoothing | Fast, Low | Temporal | Temporal |
| Lamps on one surface | **A limit for each object** | No limit for each object | The same |
| Bloom | **A smaller chain** | On | On |
| Focus and exposure of regions | Off | On | On |
| Texture filter | **2 to 4 samples** | 16 | 16 |
| Editor's own picture | Not a target: the editor runs on a desktop | Standard, **or Basic to see what a phone shows** | Standard |

### Content

| Area | Basic | Standard | Extended |
|---|---|---|---|
| Format of textures | **ASTC, with ETC2 where it is missing** | BC | BC |
| Largest texture | **1024 px** | 2048 px | 4096 px |
| Memory of all textures | **256 MB** | **2 GB** | **4 GB** |
| Triangles in view | **0.2 million, by coarser copies** | **2 million** | **5 million** |
| Particles | **A few hundred, moved by the CPU** | **Some ten thousand on the GPU** | **More of the same** |

### The rest of the engine

| Area | Basic | Standard | Extended |
|---|---|---|---|
| Physics | 60 steps, the same results: it is a rule of the game and has no levels. **Loose debris that nothing depends on may be left out** | All debris | All debris |
| Voices of sound | 16 to 24 | 32 to 48 | 48 to 72 |
| World around the player | Load within 160 m, **72 MiB for cells** | 240 m, **128 MiB** | 320 m, **190 MiB** |
| Far places | **Stand-ins** (#1621), 2 places in detail | **Stand-ins**, 3 in detail | **Stand-ins**, 4 in detail |
| Loading budget in a frame | 2 ms, **checked on a phone** | 2 ms | 2 ms |
| Input | **Controls on the screen, gamepad** | Keyboard, mouse, **gamepad** | The same |

The rows of voices, world and far places are those of the contract of the open-world game (#1594); its audit has an issue for each gap.

## What does not exist for the lowest class

| Area | What is missing |
|---|---|
| Running at all | An app for a phone or a television, or a game in a browser (#1264) |
| Rendering path | One with few passes. Today's passes read and write whole pictures many times, and the chips of phones pay most for exactly that |
| Bounced light | Light that is stored and not computed. #1598 is the first part. Nothing is decided for a scene whose lamps change |
| Shadows of lamps | A limit on their number. The size has a low step, the number has none |
| Lit air, exposure, bloom, temporal smoothing | A cheaper form. They can only be turned off |
| Reflections | Probes that are made at build time. Today a reflection probe is drawn while the game runs |
| Textures | A format that phones read, a limit on their size, and a limit on their memory |
| Models | Coarser copies by distance |
| Particles | Everything, for every level |
| Physics | A measured time on such a processor |
| Sound | A measured number of voices. 32 may already be too many: they take four fifths of the time on a desktop processor of 2018 in the worst case |
| Worlds | A limit in memory (#1619). A device with little memory closes a game that takes too much |
| Input | Buttons and sticks on the screen, a gamepad, a remote control |
| Tests | A device. Which one, and whether it is reached as an app or through a browser, is open |

## Choosing a level

Not designed here; task 3 of #1585 needs it. What the lists above ask of it:

1. A project keeps one set for each level. A set that is missing follows from the one above it.
2. The engine picks the level at the first start, from what the device is and from a short timed
   picture. A name of a GPU alone is not enough: the same chip is slower in a thin phone.
3. The player can choose another one, and the choice is kept.
4. A program can be started with a level, so that the editor, the tests and the benchmark show Basic
   on a desktop. That checks how it looks and that nothing is missing. It does not check the time.

## An order for the work

1. The choice itself with the levels that exist, and the benchmark for each level.
2. The levels of the renderer that only need numbers: maps of lamps, texture filter, bloom.
3. Size and format of textures, then coarser copies of models.
4. Stored light (#1598) and the short path for Basic.
5. A first run on a device of the lowest class. **Earlier is better**: until then every number for
   Basic is a guess, and points 3 and 4 could aim at the wrong limit.

## Open questions for the maintainer

1. Are the three names, rates and sizes of the picture right?
2. Which phone or television is the test device, and is it reached as an app or through a browser?
3. Does Basic have to show light that changes (a carried torch, a switched lamp) as bounced light,
   or is direct light enough there?
