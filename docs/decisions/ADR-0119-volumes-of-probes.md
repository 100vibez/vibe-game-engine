# ADR-0119: A room gets a volume of probes, a box placed by the user, read before the scene's grid and blended into it over one of its spacings

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#989) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-RND-073, REQ-RND-020. Issue #893, found in #854 (pull request #891); the reading in a pass of its own, issue #1004 |

## Context

Checked on `develop` at 2c335c48:

- `ProbeGrid::for_scene` (`gi/grid.rs`) spreads at most 4096 probes (`MAX_PROBES`) over the box of the scene, from 0.5 m to 2.5 m apart. A larger scene gets a grid that follows the view ([ADR-0100](ADR-0100-a-probe-grid-follows-the-view-into-the-scene.md)).
- `light_from_probes` (`probes.wgsl`) reads the eight probes of the cell around a place, weighted as in DDGI ([ADR-0097](ADR-0097-every-probe-of-the-cell-counts.md)). The surface shader calls it in `light_around` (`surface/indirect_probes.wgsl`). The rays of the probes call it for light that bounces more than once (`probe_trace.wgsl`).
- `Schedule` measures 1024 probes in a frame (`PROBES_PER_FRAME`), each in turn, 100 times. The epoch of a change of the scene makes every probe begin anew ([ADR-0138](ADR-0138-probes-begin-anew-when-the-scene-changes.md)).
- A probe takes 5.6 KB: 512 B of light and 2 KB of depths in the pictures that surfaces read, 1 KB and 2 KB more in the buffers that average them, and a state of 32 B. The 4096 probes of a grid take 23 MB.
- `ReflectionProbe` ([ADR-0095](ADR-0095-reflection-probes.md)) is a component with the half size of a box. Its box is centred on the entity, scaled by the entity's scale, and aligned with the world's axes. It counts fully inside and fades over a border outside, smaller boxes first.

The demo's Room (#854) is 10 × 3.5 × 10 m inside, on a street 40 m long with a house 10 m high across it. The grid of that scene has its probes 2.18 m apart. Two faults follow from that spacing:

- Daylight through the window filled about one cell, as a soft, cool patch.
- The ceiling is a slab 20 cm thick under the open sky. Along the cornice and the lower edges of the beams, about 1 % of the weight of the probes above the slab came through as bright wedges.

Pull request #891 put an attic over the ceiling, so that the probes above it see a dark space. It left the window as it was.

## Research

Sources read:

- **Majercik, Marrs, Spjut, McGuire 2021**, "Scaling Probe-Based Real-Time Dynamic Global Illumination for Production", JCGT 10(2), read in the arXiv version 2009.10796v2.
  - *Multiple volumes* (section 7.3 in that version): volumes of different densities may overlap.
  - *Blending*: a volume's weight falls "linearly from 1.0–0.0 at the last grid cell (starting at the second-to-last plane of probes)" on each axis. Weights are computed "starting from most to least dense", which is also the order of sampling. Volumes are skipped once the weights add up to 1.
  - *Finding the volumes of a point*: the prototype loops over all volumes in the deferred shader, which the authors call flexible but not the fastest. For fewer than about ten volumes a loop is fine. For more, they name one pass per volume, a tree of the boxes, or tiles.
  - *Section 6, probe states*: a probe should measure only while it shades a surface or is about to.
  - The paper gives no rule for sharing the cost of measuring among volumes, and no memory budget.
- **The documentation and shaders of the DDGI volumes of the RTXGI SDK** (`docs/DDGIVolume.md`, `rtxgi-sdk/shaders/ddgi/Irradiance.hlsl`, `samples/test-harness/shaders/IndirectCS.hlsl`, read on GitHub).
  - `DDGIGetVolumeBlendWeight` gives 1 inside the box of the volume's probes. Outside it, the weight falls linearly over one spacing on each axis, and the weights of the axes multiply.
  - The sample's indirect light loops over all volumes in their order. A comment there names sorting "by density, screen-space area" as left to do.
  - The documentation recommends "a probe every 2-3 meters for typical use cases". It says walls need a thickness "proportional to the probe density", or light leaks.
  - It gives no rule for sharing the update among volumes. Updates can be made less often or asynchronously.
- **The manual of an offline-baked irradiance volume of a 3D modelling program** (Blender's EEVEE, read in search results; its pages refused a direct fetch).
  - Where volumes overlap, the smaller one has priority.
  - A volume's influence is full inside its box and fades outside it, over a distance, into the world's light or another volume's.
  - Rooms should get grids aligned with them, and a smaller grid where samples look wrong.
- **Not read:** Hooker 2016, "Volumetric Global Illumination at Treyarch" (SIGGRAPH Advances); its slides did not load. The practice that volumes are placed by hand for each room or area comes from the sources above and the issue.

What the sources agree on:

- Volumes are boxes that a person places, denser than the global grid.
- A point reads the volumes that cover it, densest or smallest first, and the global grid takes what is left.
- Weights fall linearly over one cell at the border, on each axis.
- For a handful of volumes, a loop in the shader is fine.

## Options considered

### 1. How a volume is placed

1. **A component `ProbeVolume { half_size, spacing }`** (chosen). It is placed like `ReflectionProbe`: centred on the entity, scaled by its scale, aligned with the world's axes. A person knows where the rooms are; the engine does not.
2. **Volumes made by the engine**, from the geometry (bricks that subdivide where surfaces are). This is the published way for automatic placement, but it needs a sparse structure, and indirection in every read. It is not needed for a room, and it would be a second design next to the grid.

### 2. Where its probes lie, and where it counts

1. **Full inside the box, fading over one spacing outside; probes from one spacing below the box to at least one spacing above it** (chosen). The box can be the inside of the room. Floor, walls and ceiling then lie on its faces and get all of its light, as with `ReflectionProbe` (ADR-0095, option 5.1). A place in the fading band has its eight probes in the volume. This is RTXGI's weight, with the box of the user in place of the box of the probes.
2. **Full only up to the second-to-last plane of probes** (Majercik et al. 2021). The walls of a room whose box is the inside would get nothing from it. The box would have to be larger than the room by a cell, which reaches through thin walls.

### 3. How a place reads volumes and the grid

1. **Densest first, then smallest; each takes its weight of what the ones before it left; the grid takes the rest** (chosen). This is the order of Majercik et al. 2021, with ADR-0095's rule of the smaller box for volumes of equal spacing. Inside one volume the grid is not read, so a room reads eight probes as before. In the band at the border it reads sixteen.
2. **A sum of all volumes and the grid, normalised by their weights.** Where a coarse volume overlaps a dense one, the coarse one would bring its leaks back in.
3. **Only the densest volume that covers the place, without blending.** It is cheaper at the border, but there is a step of light at the face of each box.

### 4. How volumes share measuring with the grid

1. **One turn over all probes: the volumes' first, nearest the camera first, then the grid's; 1024 probes in a frame as before** (chosen). The cost of a frame that measures does not grow. A still scene rests after 100 turns, as before. The turn is longer by the probes of the volumes. After a change of the scene, the volumes near the camera are measured first. The count of measurements that turns the rays (ADR-0138) stays one number for all probes.
2. **A share of each frame for the volumes, for example half.** The grid would rest later or sooner depending on the volumes. ADR-0138's count of measurements would need one per share.
3. **More probes in a frame when there are volumes.** A frame that measures would cost more than today, which the issue rules out.
4. **Measure only the volumes near the camera** (Majercik et al. 2021, section 6). Volumes that wake later would show their light arriving. This is left for a level with many rooms, when it has one.

### 5. Memory and limits

1. **One set of buffers for the grid and the volumes: the grid's 4096 places, then room for the volumes in steps of 1024 probes, at most 4096; at most 8 volumes are read** (chosen). The volumes are a storage buffer of 8 × 64 B. A scene without volumes keeps 23 MB. The Room adds 3072 places, 17 MB. When the probes of the volumes do not fit, or more than 8 volumes are in the scene, those nearest the camera are taken. A volume that alone needs more than 4096 probes gets a larger spacing.
2. **Buffers and bindings of their own for the volumes.** Every shader that reads probes would get three more bindings, and the surface shader's group 6 has 15 already.
3. **A fixed budget of 4096 probes shared by grid and volumes.** No memory more, but the grid of every scene with a volume would get coarser outside it.

## Decision

Option 1 of each.

- **The component** `ProbeVolume { half_size, spacing }` is in `vibe-renderer` (`gi/volumes.rs`). It is registered and described in `vibe-scene`, so that scene files and the editor's Inspector have it. The spacing is clamped to 0.25 m to 2.5 m. The default is a box of 10 m with probes 1 m apart, 2197 probes.
- **Layout** (`VolumeLayout::lay_out`): the volumes are taken nearest the camera's view line first, at most 8 and 4096 probes. Their probes follow the grid's 4096 places in the buffers, the nearest volume first. The layout stays while the same volumes are taken. A change of a volume, or of which are taken, makes every probe begin anew, as a change of the scene does (ADR-0138).
- **Reading** (`light_from_probes` in `probes_volumes.wgsl`): the volumes are read densest first, then smallest. A volume's weight is `probe_volume_weight` (`probe_common.wgsl`). A loop finds the first two volumes that cover the place, without reading probes. The first takes `weight × trust` of the light, where `trust` is 0 when none of its eight probes is usable. The second, or the grid when there is no second, takes its weight of what is left. At most two sets of eight probes are read, outside of the loop. Where two volumes and the grid meet, the grid's part is left to the sky; boxes placed as rooms seldom overlap that way.
- **Only scenes with volumes read them.** As with reflection probes (ADR-0095), the first volume of a scene puts the frame together again with the reading of volumes. Without one, surfaces use `probes_grid.wgsl`, which reads the grid with the code of before. The rays of the probes always read volumes.
- **The deferred lighting does not read the probes of a scene with volumes** (issue #1004). A compute pass after the G-buffer, `volume_light` (`volume_light.wgsl`), finds the light of the probes, volumes and grid, at every second pixel in each direction, and brings it to each pixel. The deferred lighting reads it with one load (`surface/probes_screen.wgsl`, `SurfaceShader::volume_light`). Transparent objects, texts in the world, reflection probes and a frame with forward lighting read the volumes in their shaders (`SurfaceShader::probe_volumes`).
  - Three kernels read the samples one after the other, each with one cage that the compiler knows: the first volume, the second, and the grid for what is left. The second and the grid read a sample's light so far first, and stop when it needs nothing more.
  - A sample keeps the two lights times their shares in RGB9E5 and the sum of the shares in a half float, 12 bytes (`rgb9e5.wgsl`).
  - `upsample` weights the four samples around a pixel by their closeness, by how far they lie off the plane of the pixel's surface, and by how far their surfaces face another way. A pixel that no sample is like takes the nearest sample. Each sample is found once for the pixels of a workgroup, and a pixel reads only those that its closeness counts: one, two or four (issue #1324).
  - The light of probes changes slowly over a surface, and the deferred lighting computed it at every pixel. Reading it at a quarter of the pixels is the usual practice for diffuse light from probes and other low-frequency indirect light.
- **The volumes are a storage buffer**, `ProbeResources::volumes`, bound to the surfaces only when they read them. A first version kept them in the grid's uniform, after its 64 bytes: read with a loop index, they made every lit pixel slower by about 1.4 ms at 2560 × 1440, also where no volume was near.
- **Measuring** (`Schedule`, `probe_update.wgsl`, `probe_trace.wgsl`): one turn over the volumes' probes and then the grid's. Each probe has its own place and spacing (`probe_place`). Relocation and the limit of the depths use the probe's own spacing.
- **The demo's Room** gets a volume the size of its inside, 0.75 m apart, 17 × 8 × 17 = 2312 probes. The attic stays: it is the house.

## Why the reading moved out of the surface shader (issue #1004)

With the reading in the surface shader, a frame of the Room with its volume took 1.7 to 2.7 ms longer. The figures of registers and occupancy of the shaders could not be read: Xcode's `metal` compiler is there, but no tool of the command line reports them. So the cause was found by elimination. Each step timed the passes on their own (`measure_passes`, the median of 25 frames each), or whole frames with two renderers in turn, as below:

| Version | What changes | Result |
|---|---|---|
| The surface shader reads volumes; the volume moved 200 m away | No pixel reads a volume | +1.40 to 1.48 ms a frame |
| The same shader, told that there are no volumes (`volume_count` 0) | The code of volumes is there, but not entered | −0.30 to +0.40 ms |
| A constant index in place of the loop's; the first volume loaded outside the loop; the volumes in a storage buffer | — | +1.4 to 2.8 ms (the machine was busier) |
| The reading moved to a compute pass at each pixel, one kernel that reads a volume or the grid, chosen at run time | Volume 200 m away | `opaque` −2.80 ms, the pass +4.07 ms |
| The same pass, with only the read of the grid in it | — | the pass +3.20 ms |
| Three kernels, each with one known cage, at each pixel | Volume in the Room | `opaque` −2.58 ms, the pass +3.64 ms; a frame +0.95 ms |
| This decision: the three kernels at every second pixel, and `upsample` | Volume in the Room | `opaque` −2.77 ms, the pass +2.58 ms; a frame −0.29 to −0.49 ms |

What this shows:
- Reading eight probes at each pixel takes about 3 ms of the deferred lighting at 2560 × 1440.
- A read whose cage is chosen at run time, or a kernel that can read either a volume or the grid, takes about 1.4 ms more, also for a pixel that reads only the grid. The extra is the same whether the volume is in view or 200 m away, and it goes away when that code is not entered.
- So the cost was in the kind of code that reads probes, not in the volume's probes, and not in the work per pixel. Register pressure that lowers how many pixels run at once is the likely mechanism, but it is not measured.

## Consequences

- In the room of the test of REQ-RND-073, criterion 5, the floor in front of the window differs from the calculated sky through the window by 18.5 % on average with the volume, and by 43.3 % with the grid alone. Near the window, the grid alone lit the floor 2.3 times as bright as calculated. Probes 0.5 m or 1 m apart give 18.0 % and 13.8 %. The rest is that a probe 0.25 m to 0.75 m above the floor sees more of the window than the floor does.
- Under a ceiling 20 cm thick with nothing above it, the cornice and the ceiling of a closed room get at most 5 × 10⁻⁵ of the sky with the volume, and up to 2.2 × 10⁻³ with the grid alone. The Room without its attic shows no wedges.
- An open floor across the border of a volume keeps the light of the sky alone within 0.7 %, without a step (REQ-RND-073, criterion 3).
- **Cost.** Measured on an Apple M5 at 2560 × 1440:
  - Method: whole frames by the clock, two renderers of the same view of the demo's Room drawing frame by frame in turn, one with the Room's volume and one without, the median of 600 frames each.
  - The machine was shared with other work. Two equal renderers differed by −0.05 to 0.00 ms.

  | View | Without | With | Difference |
  |---|---|---|---|
  | Front, at rest | 21.0 to 23.5 ms | 20.7 to 23.0 ms | −0.49 to −0.29 ms |
  | Window corner, at rest | 23.6 to 28.7 ms | 23.1 to 28.3 ms | −0.45 to −0.38 ms |
  | Orbiting about the middle of the room | 24.1 to 24.3 ms | 23.6 to 23.8 ms | −0.53 to −0.47 ms |

  - Timed on their own, the passes of the front view give `opaque` −2.77 ms and `volume_light` +2.58 ms.
  - With the volume, a frame of the Room is a little faster than without: the deferred lighting reads no probe, and the pass reads them at a quarter of the pixels.
  - Some rounds are left out of the ranges, because other work made every frame 8 to 25 ms longer: one of the corner (+2.15 ms) and one of the orbit (−0.15 ms).
- **The pictures of the Room.** Against the reading at each pixel, the release demo at frame 900 differs by 0.02 % to 0.05 % on average, and by up to 46 to 75 of 255 at single pixels along edges. No new edge or halo shows.
- **The tests of REQ-RND-073 measure the same as at each pixel:** 18.3 % at the window, at most 5.2 × 10⁻⁵ of the sky at the cornice, and no seam.
- **Scenes without volumes keep their shaders to the byte.** The rays of the probes read volumes with the code of before. A first version of this change gave their reading one call for each cage, which changed one picture of `scripts/same_pictures.sh` by one step at single pixels.
- A frame that measures still measures 1024 probes. The Room's scene rests after 600 frames, before 400: ⌈(grid + 2312) / 1024⌉ × 100, with between 3072 and 3832 probes in its grid. A lamp switched on reaches every probe within 6 frames, before 4.
- Memory: 5.6 KB for each place of a volume's probe, in steps of 1024 places (5.8 MB). The buffers do not shrink while the renderer lives. When they grow, every probe begins anew in them.
- Scenes without a volume: the same pictures (`scripts/same_pictures.sh`), with the surface shader of before. The probes have one buffer more, the volumes' 512 B. A scene with volumes and deferred lighting has two more: the light of each pixel and of each sample, 12 bytes each (44 MB and 11 MB at 2560 × 1440).
- Limits:
  - Volumes are boxes aligned with the world's axes; the entity's rotation is not used.
  - A volume that reaches through a thin wall into the next room brings that room's probes into the band at its border.
  - The editor does not draw the boxes yet, as for reflection probes.
  - Volumes that change, or a camera that changes which volumes are taken when there are more than fit, make every probe begin anew.
  - With forward lighting, and for transparent objects and texts in the world, the volumes are read in the surface shader, and cost more there.
