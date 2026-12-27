# ADR-0190: The air is lit from the probes, and the edges of shadows in it are searched for

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1493 on 2026-12-26 |
| Date | 2026-12-26 |
| Serves | [REQ-RND-109](../requirements/rendering/REQ-RND-109.md), [REQ-RND-094](../requirements/rendering/REQ-RND-094.md), issues #1390 and #1389 |
| Changes | [ADR-0174](ADR-0174-light-of-lamps-in-the-air.md): its limit "The fog under a roof keeps the light of the sky", and the samples of the sun. [ADR-0100](ADR-0100-a-probe-grid-follows-the-view-into-the-scene.md): where the grid is for a camera near the floor of a high scene, and for a flat view from outside |

## Context

The fog has the light of the open sky in closed form at every place ([ADR-0129](ADR-0129-fog-lit-by-the-sun-and-the-sky.md)). ADR-0174 takes the light of the sun away where shadows keep it from the air, but not that of the sky. A closed room glows.

Beams of the sun had stripes. Each cell looked at the shadow map at two fixed distances, so the edge of a beam could only move by half a cell.

## Decision

### The light around the air

- **The probes light the air** where a scene has `LitAir::Volume` and `IndirectLight::Probes`. There is no setting: the glow was an error and not a look.
- **The volume holds the difference** between the light around a place and the light of the open sky, times the part of the picture that the fog of the cell takes. That part is computed in the same closed form as the reader's. In a dark room the two cancel, and in the open nothing is stored. Readers did not change.
- **All directions count.** The light is the mean over four matt surfaces that face the corners of a tetrahedron. A single direction then counts between 0.82 and 1.15 of what it should. With one surface up and one down, as the closed form has the sky, it counts between 0 and 2; three of the six cards in the rooms with windows were then 18 to 33 % too dark.
- **The probes are read in the cells of the volume**, in a small pass before it. Larger cells leave bands along the walls: 9.5 of 255 with 64 × 36 and 4.9 with 96 × 54 across. Deeper ones reach through the walls.
- **The light behind a wall stays there.** A cell asks at its begin, and 0.18 of the distance between two probes nearer to the eye, as surfaces do. It does not stop at the surface in its column: that was tried, and beside the outline of a door the open air changed by up to 12.7 of 255 in one frame, each time the outline came to the next column. Asked at the middle of the cell, the daylight behind a wall of 0.2 m came to the front of it, in bands that crawled: 1.0 % of the light of the fog outside, in fog of 0.04 per metre. Now it is 0.08 %, and as much with the light of the probes off: what is left is rounding. The price is that the air near the eye is darker than it should be, by 18 to 20 % at 4 m in the rooms below. Asked at the middle but no farther than the surface, that is 14 to 16 %, and a wall needs six times the light to hide the outline.
- **The mean of each probe** is found once in a frame, so a cell reads one value of a probe and not four.
- **The reach of the probes has an edge of its own.** A grid that follows the camera moves by whole cells, and its light ends within half a cell. The air takes the probes up to a box that moves with the camera, 1.5 cells inside the grid, and lets go of them over 2 cells. Where the grid holds the end of the scene, the box opens beyond it.
- **The grid stays while a camera in the scene turns.** In a large scene higher than 7.5 m, no grid can have an eye near the floor in its middle. The grid then followed the line of the view, and a turn just above the horizon threw it far ahead: in a hall of 60 × 30 × 240 m by 159 m, and the picture changed by up to 200 of 255 in one frame. Now the grid is as near to such a camera as it can be. In the picture test of this turn, 0.01 degrees in a frame, the air and the walls change by 0.01 beyond what the turn itself moves. For a camera outside the scene the grid lets go of the view line as it gets flat.
- **The air changes with the walls.** It reads the probes as surfaces see them, so while they gather it follows the setting of the scene for bounced light ([ADR-0184](ADR-0184-bounced-light-changes-in-small-steps.md)).

### The edges of shadows

- A cell looks at the shadow map at the ends of 2 to 8 even parts. Each part holds at most 0.6 % of the light that the ray can take from fog, unless the cell has all 8. In thin fog, and behind much fog, parts are longer. With only one, a cell would look at nothing but the ends that it shares with its neighbours.
- Where the two ends of a part differ, two halvings find the edge between them.

More looks without the search left more flicker, not less. The numbers are below.

### Only the air that is seen is filled

- The pass runs after the depth of the surfaces. A first step finds the farthest surface in each column, as far as its readers mix it with those beside it. No light is looked for behind that place.
- **Nothing is kept from frame to frame**, so air that comes into view is right in its first frame.
- The cells behind the end hold the light before it. No reader gets there: surfaces, sky, sprites, text, glass and water are all drawn with a test against the same depth. A new reader without that test would see the fog end there.
- Below the open sky a column has no end, and nothing is saved. That view sets the cost.

## Consequences

The path-traced pictures are from a public test room of 8 × 4 × 20 m with walls of 50 % grey, fog of 0.01 per metre and black cards at 4, 10 and 17 m. The fog in front of a card is all that is seen of it. In cd/m²:

| Room | Card at | Path traced | Before | Asked at the middle of a cell | Now |
|---|---|---|---|---|---|
| Windows, even sky | 4 m | 1.24 | 45.67 | 1.14 (−7 %) | 0.99 (−20 %) |
| | 10 m | 2.32 | 95.39 | 2.56 (+10 %) | 2.43 (+5 %) |
| | 17 m | 3.30 | 156.16 | 3.91 (+18 %) | 3.84 (+16 %) |
| The same with the sun | 4 m | 3.20 | 45.64 | 3.00 (−6 %) | 2.64 (−18 %) |
| | 10 m | 24.01 | 109.05 | 22.86 (−5 %) | 22.02 (−8 %) |
| | 17 m | 49.85 | 179.39 | 44.65 (−10 %) | 42.98 (−14 %) |
| No windows | 4, 10 and 17 m | 0 | 45.7, 95.4, 156.2 | 0.02, 0.08, 0.15 | 0.02, 0.08, 0.15 |
| No room, only the ground | 4 m | 30.00 | 45.61 | 34.20 (+14 %) | 34.31 (+14 %) |
| | 10 m | 67.45 | 95.39 | 71.38 (+6 %) | 71.58 (+6 %) |
| | 17 m | 113.32 | 156.16 | 117.35 (+4 %) | 117.45 (+4 %) |

**In the rooms the air near the eye is now too dark**, by 18 to 20 % at 4 m. That is the price of asking at the begin of a cell. It was kept because the middle brings the outline on the wall of a dark room back, six times as strong.

**Outdoors the air is darker near the ground**, since the ground gives back less light than the sky. The old value was 38 to 52 % too bright there.

**Cost.** On an Apple M5 at 2560 × 1440, with no other work but services of the system. The times of single passes overlap on this card, so whole frames with and without the light in the air were timed in turns: medians of 200 pairs, three runs. The last form was timed once while other programs were at work; the scenes were not kept, so its quiet time was measured later in others (below).

| View | Before | First form | Second form | Last form, one run |
|---|---|---|---|---|
| Room with windows and the sun, fog of 0.04 per metre | 0.37 to 0.38 ms | 0.69 to 0.73 ms | 0.72 to 0.73 ms | 0.69 ms |
| Open street with the sun, 0.01 | 0.43 to 0.44 ms | 0.77 to 0.78 ms | 0.78 to 0.81 ms | 0.78 ms |
| Up to the sky from this street, 0.01 | 0.41 ms | 0.87 to 0.97 ms | 0.91 to 0.94 ms | 0.89 ms |
| The same, 0.04 | 0.40 to 0.41 ms | 0.97 to 0.99 ms | 1.01 to 1.03 ms | 0.99 ms |
| The same, 0.005 | | 0.81 to 0.82 ms | 0.88 to 0.89 ms | 0.88 ms |
| The same, 0.002 | | 0.78 to 0.80 ms | 0.88 to 0.91 ms | 0.87 ms |

The first form looked once at the sun in a cell of thin fog and asked the probes at the middle of a cell. The second also stopped a column at its own surface, and the last does not. In thin fog the second look takes about 0.07 ms and the way the probes are asked 0.03 to 0.06 ms. In the worst view they take up to 0.01 and 0.01 to 0.03 ms.

The aim of ADR-0174 was 1.0 ms. The worst view found, up to the sky in fog of 0.04, is above it, so the limit is now 1.05 ms (REQ-RND-109, criterion 9): the outline on the wall of a dark room is seen, 0.03 ms are not. One round while other programs were at work gave 1.07 ms. A shorter run with only two of the views read about 0.05 ms less for every form, for a reason that was not found. In the worst view no column has an end. Without the end at the surfaces, the mean of each probe and the parts that follow the light, the pass took up to 2.6 ms.

**The last form on a quiet Apple M5**, in scenes built anew: a room of 8 × 4 × 12 m with three windows, and a street 10 m wide between houses of 8 to 14 m on a ground of 120 m, both under a sun of 100,000 lux. The same size and way of timing, three rounds. The numbers do not compare one by one with the table above:

| View | At the merge of this record (1e3679df) | On 27 December (c0d11814) |
|---|---|---|
| Room with windows and the sun, fog of 0.04 per metre | 0.81 to 0.82 ms | 0.81 ms |
| Along the street, 0.01 | 0.83 ms | 0.87 ms |
| Up to the sky from this street, 0.01 | 0.97 ms | 1.02 ms |
| The same, 0.04 | **1.07 to 1.08 ms** | **1.14 ms** |
| The same, 0.005 | 0.95 ms, once 1.10 | 0.99 to 1.04 ms |
| The same, 0.002 | 0.94 to 0.95 ms | 1.00 ms |

**The limit of 1.05 ms does not hold in this view.** It was passed by 0.03 ms at the merge, and is by 0.09 ms now. The 0.04 to 0.07 ms that came since in the street came with the probes at surfaces (#1570): just before it, the rounds without other load read as at the merge. The room has one grid and no such probes, and has none of it. The strength of the sun counts: with one so weak that it does not show beside the sky, the same view took 0.77 ms.

On an RTX 2080 SUPER, with the same scenes, size and way of timing, three runs. The last form has its own table below:

| View | Before | First form | Second form |
|---|---|---|---|
| Room with windows and the sun, fog of 0.04 per metre | 0.23 to 0.27 ms | 0.52 to 0.55 ms | 0.57 ms |
| Open street with the sun, 0.01 | 0.23 to 0.24 ms | 0.50 to 0.52 ms | 0.51 to 0.58 ms |
| Up to the sky from this street, 0.01 | 0.20 to 0.22 ms | 0.47 to 0.50 ms | 0.53 to 0.59 ms |
| The same, 0.04 | 0.21 to 0.23 ms | 0.50 to 0.53 ms | 0.57 to 0.62 ms |

**The last form on the RTX 2080 SUPER** (923a68ee, 27 December), in a room and a street built to the description above, so the numbers do not compare one by one with the table before. Whole frames with and without the light in the air, in turns: the median of the differences of 200 pairs, three rounds. The clock of the card was 1965 to 1980 MHz:

| View | Last form | Its pass alone |
|---|---|---|
| Room with windows and the sun, fog of 0.04 per metre | 0.33 to 0.34 ms | 0.28 ms |
| Along the street, 0.01 | 0.41 to 0.44 ms | 0.39 ms |
| Up to the sky from this street, 0.01 | 0.38 to 0.41 ms | 0.35 to 0.36 ms |
| The same, 0.04 | 0.38 to 0.41 ms | 0.35 to 0.36 ms |
| The same, 0.005 | 0.37 to 0.41 ms | 0.35 to 0.36 ms |
| The same, 0.002 | 0.37 to 0.41 ms | 0.35 to 0.36 ms |

The thickness of the fog does not show on this card. The limit of REQ-RND-109, criterion 9, is for the Apple M5.

Lamps in view together with probes, volumes of probes, and 3840 × 2160 are not measured. The new texture takes 5.5 MB.

**Flicker of beams** in the room with windows and the sun, in fog of 0.04 per metre, while the camera moves 2 cm in a frame, against 64 looks in a cell, in 1280 × 720 pixels:

| | Pixels that change by more than 2 of 255 in a frame | Largest change |
|---|---|---|
| Two looks in a cell | 20,109 | 12.4 |
| Parts of 0.15 m, no search | 2,887 | 4.7 |
| **Parts of 0.6 % of the light, with the search** | 53 | 2.9 |
| Parts of 0.4 %, with the search | 8 | 2.3 |

The first two rows are from an earlier form, with probes read in larger cells. Parts of 0.4 % take 1.06 ms in the worst view. In fog of 0.005 per metre no pixel changes by more than 1.4 of 255, and in fog of 0.002 none by more than 0.6.

## Limits

- **The air is as good as the probes.** They stand up to 2.5 m apart, and light through a thin wall or a small window has their errors (#1455).
- **The air repeats steps of the probes that `SceneBouncedLight` does not hold.** While they gather, the light that leaks through the walls of a closed room jumps. At an exposure that shows 1.2 cd/m² as white, below a sky of 1,000 cd/m², a part of the bare walls steps by up to 16 of 255 in a frame, and a part of the air by up to 2.6. In 227 of 299 frames a part of the air changes by more than 0.5.
- Beyond the reach of the probes the air has the light of the open sky, also in a closed hall (#1462).
- **The reach.** Where the grid follows the camera, the air has all of the probes' light up to 17.5 m to each side of the grid's middle and none from 22.5 m on. Up and down, in a scene higher than 12.5 m, it has all of it only at the height of the middle and none 5 m above or below. Near the floor of the hall above, stairs of 5 cm in a frame change a part of the picture by up to 2.1 of 255 in a frame, and a jump of 1.2 m by up to 1.2 (#1511). At half its height the jump changes it by 0.01.
- **A camera outside the scene** still moves the grid when it turns. In a model of a land 2,000 m wide, a turn of a quarter of a degree moves it by up to about 0.3 of the height of the camera above the scene: 5 m from 20 m above, 17 m from 60 m, 149 m from 500 m. Before, it was up to 1,698 m (#1510).
- **A room with hardly any light.** The volume keeps small differences of large numbers in half floats. At middle grey, a wall needs 1.3 % of the light of the sky outside for the rounding to stay below 2 of 255 in fog of 0.04 per metre, and 0.6 % in fog of 0.01. What is left below that moves with the camera (#1514).
- The light around the air comes evenly from all sides: the fog does not turn light from a window forward.
- A beam that a ray crosses for less than one part can fall between two looks. In the test of the flicker above, 53 pixels of 921,600 still change by more than 2 of 255 in a frame, all of them in the beam of the nearest window (#1389).
- Fog in other modes and unlit fog are as they were. Without probes the fog keeps the light of the open sky; the shadow of the sun in it changes there too.
