# The showcase scene next to the Archive · RTX 2080 SUPER · 22 December 2026

The baseline for the later steps of the showcase scene (#1256, part of #558).
`demo/project/Content/Showcase/SunlitArchive.vscene` is a copy of the Archive with a window of
2.4 × 1.3 m in the left wall of the first room of shelves. It is not a level of the game.

**The window and its sun add nothing that can be measured**: the GPU times of the six pairs
differ by at most 0.03 ms, and those of one view by up to 0.06 ms from run to run.

| View | Lamps | Archive, GPU | Showcase, GPU | Archive, clock | Showcase, clock |
|---|---|---|---|---|---|
| `light`: the window and its sunlight | off | 6.51 | 6.52 | 7.76 | 7.61 |
| | on | 7.71 | 7.72 | 9.84 | 9.84 |
| `sun`: almost against the sun | off | 6.49 | 6.47 | 7.85 | 7.74 |
| | on | 7.65 | 7.66 | 9.66 | 9.67 |
| `hall`: along the hall | off | 6.32 | 6.33 | 7.42 | 7.35 |
| | on | 7.65 | 7.64 | 9.76 | 9.52 |

Times are in ms at 2560 × 1440 with the render settings of the demo, Vulkan, driver 615.78.08.
GPU is the median over 300 frames of the sum of all passes; clock is the median of 300 frames
with the timers off, each waited for. [times.txt](times.txt) has each pass.

**Not in the baseline: a frame that draws the shadows of the sun again.** The camera and the
scene stand still, and the pass of the sun's shadows takes 0.002 ms or less. The shadows of the
lamps are in it (`local_shadows`, 0.35 ms with the lamps on).

## Light

| | Archive | Showcase |
|---|---|---|
| Sun, lux | 40,000 | 15,000 |
| Sky, lux | 14,000 | 5,000 |
| Exposure, EV100 | 7.2 | 8 |

The sun keeps its direction and colour. It is weaker so that the lamps still count next to it.

## Known limits

- The pale halo around the window is bloom: without bloom it is gone, without local exposure it
  stays.
- The blue patch on the ceiling is the point light `Emergency0`, 1.2 m below it. The Archive has
  it too, and no model of a lamp shows where it comes from.
- The Archive has white dots where its beams meet the left wall: the sun comes through the edge
  that the roof and the wall share. The roof of the showcase reaches over the walls, which closes
  it.
- Along the hall with the lamps off, about 310 pixels at the right shelf change by 20 or more of
  255 between still frames; in the Archive none do. The cause has not been looked into.

## Draw and measure again

```sh
python3 scripts/fetch_demo_content.py
VIBE_SHOWCASE_OUT=<folder> cargo test -p vibe-demo --release --test pictures \
    the_showcase_next_to_the_archive -- --ignored --nocapture
```

It writes each picture, a map of what changes between still frames, and `times.txt`.
