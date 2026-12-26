# ADR-0187: Bloom draws what glows just beside the picture

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-26 |
| Serves | [REQ-RND-106](../requirements/rendering/REQ-RND-106.md), issue #1362, tracker #1353 |
| Extended by | [ADR-0193](ADR-0193-glow-of-what-is-seen-through-beside-the-picture.md): sprites, transparent bodies and the sun |
| Supersedes | In [ADR-0126](ADR-0126-bloom-without-a-threshold-that-adds-no-light.md): bloom takes its light from the picture alone |

## Context

- Bloom spreads the light of the picture. A lamp that passes the edge of the picture takes its whole glow with it, within the frames in which its last pixels leave. In the street of the tool `vibe-benchmark stability`, a part of 24 × 24 pixels beside the edge then jumped by up to 149 of 255 in one frame.
- The goal was set before the work: no jump above 2 of 255 at the edge, on the way out and on the way in, by the tool's measure of what stands out. The plain step of the glow of a near and bright lamp that moves by many pixels in a frame is a motion of the picture. It is reported here and not limited.
- The limit for the time was 0.1 ms at 2560 × 1440 on an RTX 2080 SUPER.

## Options considered

All were built as a trial and measured with the tool and the timers of the GPU, on an RTX 2080 SUPER, on 26 December 2026. The times are what each adds to bloom at 2560 × 1440, which takes 0.135 ms.

1. **Only a fade.** Light above white fades out of the glow on the last pixels inside the edge. 0.017 ms. No jump, but a bulb near the edge stands there as a bare dot without a glow. Not chosen.
2. **A true border.** The whole picture is drawn wider and cut. It covers every kind of light. 0.78 ms with 5 % of the height on each side, and 1.65 ms with 10 %. Not chosen, for its time.
3. **A small picture of what glows just beside the edge**, at half or a quarter of the size. At a quarter it is 0.03 ms cheaper, but a small lamp lies between the samples of some frames: small distant lamps still jumped by about 3. Half the size is chosen.

## Decision

**The canvas.** Bloom is computed on a canvas that is wider than the picture by a border on each side: `edge` percent of the height, rounded so that the levels of bloom fit. At the default of 6 % it is 32, 64, 96 and 128 pixels at 540, 1080, 1440 and 2160 lines.

**The small picture.** It has half the pixels across and down, and 4 samples. One pass draws the depth of the bodies that may hide others, and a second one the glowing bodies that reach out of the picture, with their light above white. They shade nothing. When nothing glows in the band they are not drawn.

- The light is that of the material: the `emissive` colour and its texture, the holes of a masked material, and the fog between the body and the camera. A wall between the lamp and the camera hides it.
- A body is drawn at least 12 pixels of the picture wide across the line of sight, with the same light in all. A narrower one lies between the samples of some frames. At a least width of 8 pixels, small lamps still jumped by 2.6.
- **A long thin body**, such as a tube or the line of a sign, is drawn wider only across its narrow side, as the camera sees its box. The first form went by the ball around the body, so a thin one stayed as thin as it was: a bar 1.3 pixels thick changed its glow by 20 % at once when it moved by 0.1 pixels, and by 29 % when it lay level at the upper edge. Now it is 11 and 7 %, the same as for a bar of 12 pixels, which nothing makes wider.
- **What hides such a body is decided where it is, and not where it is drawn.** Each point of the wider body asks the depth at the place of the same point of the true one. The first form tested the wider body itself against the depth. Then a wall that gets farther away towards the picture, as a house along the way of the camera does, let a hidden lamp through: a lamp 3 pixels wide with a wall 0.1 m before it had 33 % of its glow at a slant of 20 degrees, 77 % at 45 and 81 % at 60. And a lamp on a wall that is slanted the other way lost up to 72 % of its glow, as its wider body went into the wall. Now nothing comes through, and a lamp on a wall has all of its glow, at slants from 0 to 60 degrees to both sides. Steeper walls were not measured (see Limits).
- A wall is flat, so its depth at a point follows from the four samples of the pixel there. A sample alone would have the depth of another place of the wall, and a lamp on a slanted wall would be partly behind it. Where the samples step from one body to another, each counts for itself, by how near it is, over 2 pixels of the picture.
- **Small glowing bodies have a depth of their own**, where they are and as wide as they are. A lamp asks both depths. A widened one is in the second itself, so there only what is nearer than its own nearest point hides it. The first form left the small glowing bodies out of the depth. Then a body with any `emissive` colour, however dark, stopped hiding what is behind it when it became smaller than 12 pixels: a lamp behind it appeared at once, with up to 122 of 255 in a part. Now the same way has no step above 0.7, which is the step without a lamp behind it, and a lamp of 0.3 to 11.5 pixels keeps all of its own light.
- **A larger lamp asks the second depth as well** when a widened body is before it. Without that, a ball or a bar stopped hiding a lamp of 24 pixels when it became narrower than 12: parts of the picture changed at once by up to 64 of 255. Now the same way has no step above 1.5.
- **A long thin lamp** may run away from the camera, and then something can be before its far half and behind its near end. So each of its points asks with its own depth, less the most by which another point of its box can be nearer within the pixel to each side that is read. No body hides itself this way, whatever its form in the box: strips of 5 to 30 cm by 10 m along a ceiling and a floor, 20 to 60 m away, keep all of their light.
- The processor finds the lamps that have a small body before them, and only these ask twice, and the long thin ones, which ask in every frame. In an earlier form those asked only when some small body was nearer than the ball around them. Then a third body that came near, and hid nothing, made a part of a tube go dark at once: 6 % of its glow. When no lamp asks, the second depth is not drawn.

**The way over the edge.** On the last half border inside the picture, the light above white of these bodies is handed over from the picture to the small picture. Outside, it fades to nothing over the border. So a lamp that leaves loses its glow over a distance, and one that comes gains it over the same. White is what the automatic exposure shows as white. The fixed exposure of the project, in stops, does not count.

**Only what comes back is taken out.** The small picture also holds, in its alpha, how much brighter than white its body is where the picture shows it. The hand-over takes out of the picture at most that. All other light stays: that of a bright sky, of a sunlit wall, of a sprite, and that of the sun on a body that glows as well.

**All other light beside the picture** is not known. It is taken as in a mirror at the edge. Without that, the picture would get darker towards its edge. The mirror shows only the last half border inside the edge, once there and once back, because only there the small picture knows which light is that of a lamp. A plain mirror that shows a whole border was tried: it needs the bodies of twice the band, and nothing jumped less.

**Only at the sides that have a lamp.** The processor knows which bodies it draws into the small picture. For each it tests the four planes that lie half a border inside the edge: a lamp is at a side when its sphere, as wide as it is drawn and 6 pixels more, reaches over that plane. The shader looks into the small picture only near those sides. It is the test that chooses the bodies, with more reach, so a lamp that is drawn has a side, and a side too many costs only time. A lamp that is not drawn has no glow at any side: its body is past the border, where the glow has faded to nothing, or whole in the inner part, where the picture has all of it.

- In 800 frames of four walks through the street, no pixel near a side without a lamp had any light in the small picture. The same check finds it when one side is left out on purpose.
- The 60 pictures of five scenes are the same byte for byte as when the shader looks along all four sides. Of the 800 frames, 799 are, and in one two pixels differ by 1 of 255. The filter is there twice in the shader, once for each kind of side, and the two are rounded differently. With one filter for both, bloom takes 0.1 ms more.

**The setting.** `edge` in `SceneBloom` and `BloomSettings`, 6 by default. So every scene with bloom that sets nothing has the border. At `0` the canvas is the picture, the pass is not there, and picture and time are those of before: 60 pictures of five scenes, with and without temporal smoothing, are the same byte for byte as before the change.

**The public interface.** `BloomSettings::edge` and `SceneBloom::edge`. The constant `GLOW_LISTS` says how many draw lists bloom may need in a frame, for a program that makes its own table of objects.

## Result

The largest jump beside the edge by the tool's measure, in steps of 255, as the mean of eight starting places, at 1920 × 1080. "Beside the edge" is up to 240 pixels from the left and right edge and 216 from the upper and lower one. "None" is none above 2.

| Walk | Before | Now |
|---|---|---|
| Along the street, lamps go out | 147.0 | 3.1, a lit wall |
| The same backwards, lamps come in | 124.4 | 3.6, a lit wall |
| Turn | 20.0 | none |
| Turn backwards | 44.8 | none |
| Small distant lamps go out, 3 degrees a second | 100.1 | none in six places, 2.1 and 2.2 in two, see below |
| Small distant lamps come in, 3 degrees a second | 73.8 | none in seven places, 2.2 in one, see below |
| Still camera, small distant lamps in the band | none | none |

- **The wall** is a lit house wall that passes the right edge. It is no lamp, and it jumped as much before: 2.7 to 4.2 along the street and 3.4 to 4.4 backwards. Now it is 2.7 to 4.1 and 3.4 to 4.3.
- **What is not met: three jumps of 2.1 and 2.2 with the small distant lamps**, in 3 of 16 walks. The goal is none above 2. They are not from the edge. Develop has two of them in the same frame and place, where the jump of 100 hides them in the table. For the third, the same walk was drawn 2400 pixels wide, so that the edge of the picture became a line inside it: without a border, the jump is there as well. These are lamps of about a pixel that get darker for a frame under temporal smoothing. Which starting place shows one depends on the order of the sample places. The memory for thin things has no part in it. Issue #1383 has them.
- **The plain step**, reported and not limited: 26 along the street, before 236; at most 3.7 in the turns, before 87; 5.7 with the small lamps, before 195.
- **Flicker with a still camera** did not grow: 0.0010, before 0.0020.

## A still picture changes at the rim

This is a repair as well, and it is on by default. Without a border every level of bloom repeated its last pixel outwards, so the glow of a bright place near the edge piled up at the rim, and a round glow was not round there. The border gives the glow room, and it goes on evenly. The picture gets darker at the rim beside a bright place that lies inside it. Measured at 1080 lines with a still camera, dark ground, the default strength and tone curve, in steps of 255:

| Light, and its distance from the edge in percent of the height | Pixel at the rim, `edge` 0 and 6 | Mean of the part of 24 × 24 there | Most that a part changes |
|---|---|---|---|
| Lamp of 12 pixels, 100 times white, 2.2 % | 232, 214 | 245, 241 | 27 |
| The same, 4.4 % | 136, 97 | 162, 147 | 18 |
| The same, 5.9 % | 74, 47 | 92, 79 | 13 |
| The same, 7.4 % | 35, 22 | 45, 39 | 6 |
| The same, 9.0 % | 11, 6 | 17, 16 | 2 |
| The same, 12 % and more | 0, 0 | 1, 1 | 0.3 |
| Lamp of 40 pixels, 3 times white, 5.9 % | 45, 31 | 68, 61 | 7 |
| A sunlit wall, 3.65 times white, that ends at 4.4 % | 39, 23 | 50, 42 | 8 |
| The same, 9.0 % | 1, 1 | 2, 2 | 0 |

An even bright place that goes on over the edge has the same glow as before, within 1.3 %.

Pictures that change with the default, `edge` 0 against 6:

- **The tool `vibe-benchmark pictures`**, 640 × 360: 23 of its 31 pictures change, by a mean of 0.0009 to 0.0022 %. The largest change of a pixel is 1 in six of them, 2 in fifteen, 3 in `no-auto-exposure` and 5 in `fxaa`. All changes above 1 lie within 32 pixels of the edge. The eight that stay are `default`, `game-2d`, `no-bloom` and the five `debug` pictures, which have no bloom.
- **The ten kept views of the demo**, 640 × 360: the mean changes by 0.007 % at most, and a part of 24 × 24 by 1.5 at most, beside the window of the Room. The largest change of a pixel is 7 there, 6 in `archive_lever_before`, 5 in the menu, 4 in `tower_start`, and 1 or 2 in the others. `archive_rooms_after` and `archive_lever_after` change as much from one run to the next, so they say nothing.
- No kept picture of the repository had to be replaced.

## The time and the memory

Bloom at 2560 × 1440, the median of 200 frames, two runs on a quiet machine, with the clock of the GPU at about 1980 MHz.

| Scene | `edge` 0 | `edge` 6 | More |
|---|---|---|---|
| Nothing glows beside the edge | 0.133 ms | 0.157 ms | 0.024 |
| The street, small lamps in the band at one side | 0.135 ms | 0.228 ms | 0.093 |
| 1,000 bodies in the band that hide, one that glows | 0.135 ms | 0.272 ms | **0.137** |
| 1,000 glowing bodies in the band that overlap for the camera | 0.135 ms | 0.460 ms | **0.325** |

**The bold ones are over the limit of 0.1 ms.** This is a known excess: the small picture must be drawn when a lamp is near the edge, and half its size is what keeps small lamps even. The processor needs 0.05 to 0.07 ms more in the street, 0.1 ms with 1,000 bodies that hide, and with 1,000 glowing ones that overlap 0.29 to 0.32 ms in all, where it was 0.15 before the small ones had a depth of their own. A long tube among them adds 0.03 ms.

The test `time_of_the_glow_beside_the_picture` holds the times of REQ-RND-106, criterion 7, with scenes of its own. Its lamps are 5 pixels wide, have 384 triangles and stand in the band at three sides. At one depth, none has another before it. At seven depths, 470 of 1,000 and about 8,500 of 10,000 have, and ask a second time whether they are seen. "Before" is the form in which small glowing bodies did not hide each other. More than without a border:

| Lamps | Before | Now | Clock of the GPU |
|---|---|---|---|
| 1,000 at one depth | 0.416 ms | 0.416 to 0.420 ms | 1650 MHz |
| 1,000 at seven depths | 0.408 ms | 0.590 to 0.620 ms | 1650 MHz |
| 10,000 at one depth | 2.45 ms | 2.45 to 2.55 ms | 1995 MHz |
| 10,000 at one depth | not measured | 3.00 ms | 1650 MHz |
| 10,000 at seven depths | 2.48 ms | 4.84 to 4.89 ms | 1995 MHz |
| 10,000 at seven depths | not measured | about 5.9 ms, from the ratio of the clocks | 1650 MHz |

**The clock decides at 10,000 lamps.** On a quiet machine the GPU goes up to 1995 MHz there. When the processor is busy it stays at 1650, and the same work takes a fifth longer. The limits are for the lower clock. When the test fails, look at the clock first.

Of the 0.60 ms with 1,000 lamps at seven depths, 0.25 are for clearing, drawing and reading the small picture, 0.16 for the question whether a wall or a large body hides a lamp, 0.10 for drawing all of them once more into the second depth, and 0.09 for the second question. Each question reads 36 samples at each point of a lamp. The excess needs hundreds of small lamps beside the picture that overlap for the camera. In the street none asks twice, and it takes 0.093 ms as before.

**On an Apple M5** the many small lamps cost far more. The same test there, two runs beside other programs:

| Scene | More than without a border |
|---|---|
| Nothing glows beside the edge | 0.032 and 0.042 ms |
| 30 lamps at one side | 0.189 and 0.193 ms |
| 1,000 bodies, one is a lamp | 0.202 and 0.221 ms |
| 1,000 lamps at one depth | 1.08 and 1.12 ms |
| 1,000 at seven depths | 1.45 and 1.55 ms |
| 10,000 at one depth | 12.9 ms |
| 10,000 at seven depths | 22.5 and 22.7 ms |

These are the times of the passes of bloom. They can overlap on that GPU, so they are not the cost of a whole frame. Bloom without a border takes 0.36 ms there. The limits of criterion 7 are for the RTX 2080 SUPER. Against them, the M5 takes 1.5 times as long with 30 lamps, twice with 1,000 and 3.5 times with 10,000. Issue #1492 is about a cheaper way.

**The time has no upper limit.** It grows with the lamps in the band, and with their triangles. More than without a border, in milliseconds, with lamps of 5 pixels at three sides and at one depth, 5,000 and more at the higher clock:

| Lamps in the band | Round, 384 triangles each | Box, 12 triangles each |
|---|---|---|
| 100 | 0.17 | 0.15 |
| 300 | 0.23 | 0.15 |
| 1,000 | 0.40 | 0.18 |
| 2,000 | 0.71 | 0.21 |
| 5,000 | 1.28 | 0.31 |
| 10,000 | 2.46 | 0.45 |

So each further thousand takes 0.19 to 0.31 ms with round lamps and about 0.03 with boxes. 10,000 is the most that was measured. Half of the time of the round ones is the test whether they are seen (#1492). 5,000 bodies that hide one lamp take 0.64 ms. A scene with thousands of lamps can set a smaller `edge`, or 0. There is no switch to a cheaper way at a number of lamps, as the picture would change at once when one more comes.

- The filter of the first level reads the picture at 13 places. Near the edge it goes into the mirror once, with its middle, and it reads the small picture at 4 places, which give each of its pixels the weight that 13 would.
- To look for lamps only at the sides that have one saves 0.047 ms in the street, 0.03 with 1,000 bodies that hide and 0.013 with 1,000 lamps.
- To draw the small picture takes 0.048 ms in the street, also when nothing reads it. To clear, draw and resolve only the band would save a part of that, 0.035 ms at most, and three quarters of the memory. Issue #1491 has it.

By the sizes of the textures, the border takes 43 MiB at 1080 lines, 79 MiB at 1440 and 174 MiB at 2160. 38, 69 and 151 MiB of it are the 4 samples of the small picture and their two depths. The small picture with its samples and depths is made in the first frame that has a light beside the edge, and stays until the size of the picture changes (#1459). Until then the border takes only the wider textures of bloom, 1 MiB at 1080 lines, 2 at 1440 and 4 at 2160.

The frame in which the first lamp comes takes 1.05 ms longer than the next one, where it took 0.42 ms longer when the textures were there from the start. That is at 2560 × 1440 on an RTX 2080 SUPER, for the whole frame with reading it back, as the median of seven. The textures do not go again when the last lamp leaves: to make them anew at each lamp would cost that time each time.

## What is not drawn beside the picture

Covered are solid and masked bodies with an `emissive` material, with its texture, its holes and the fog. The disc of the sun, sprites, transparent bodies and bright reflections are not in the small picture, and leave and come as before. Each was measured in a turn of 3 degrees a second, on the way out and in, from four starting places that are a few tenths of a pixel apart. The largest jump, as the mean of the four and their range:

| Light | Out, before | Out, now | In, before | In, now |
|---|---|---|---|---|
| Disc of the sun | 4.5 (3.9 to 4.8) | 4.2 (3.8 to 4.6) | 3.5 (3.4 to 3.8) | 3.5 (3.3 to 3.9) |
| Bright reflection | 28.5 (25 to 37) | 25.7 (18 to 38) | 25.3 (18 to 40) | 23.9 (16 to 37) |
| Transparent body | 104 (85 to 113) | 101 (84 to 117) | 100 (83 to 111) | 99 (88 to 111) |
| Sprite | 129 (120 to 147) | 134 (130 to 142) | 122 (115 to 127) | 132 (122 to 141) |
| Solid body, one starting place | 111 | none | 92 | none |

The means of the sprite are 4 and 8 % above those of before, and all others are the same within their ranges.

- The sun, sprites and transparent bodies are work, and not limits: each can be drawn into the small picture as well. [ADR-0193](ADR-0193-glow-of-what-is-seen-through-beside-the-picture.md) has all three, and this table shows them before it.
- **The first form of this change** let all light above white fade out of the glow towards the edge, whatever it came from. Reflections and transparent bodies then had no jump. But a bright sky, a sunlit wall or a bright window lost its glow at the edge too, with a still camera: an even place 3.65 times white had 38 % of its glow at the rim, 66 % at 8 pixels and 98 % at 32, at 540 lines. That is why only the light that the small picture gives back is taken out.

## Limits

- **A bright spot in a mirror or on a shiny surface** beside the picture is not known, and nothing here can draw it. It jumps as before, by about 25.
- **The fixed exposure in stops** (`output.exposure`) is not known to bloom. With 2 stops more, a lamp between 0.25 and 1 is shown above white, has no light above white here, and leaves and comes as before.
- **Something as narrow as a small lamp.** A post of 6 pixels or more before a lamp of 3 pixels hides it. Past a post of 3 pixels comes 7 % of the glow, though it hides the whole lamp.
- **A small lamp that comes out from behind a wall** beside the picture grows faster than one in the picture, as nothing smooths the small picture in time. For a lamp of 3 pixels, the largest change in one frame is 14 %, 44 % and 84 % of its own glow when the wall uncovers it by 0.1, 1 and 4 pixels in a frame. In the picture it is 9, 29 and 30 %. The light that changes in the picture is less at each of these speeds, as only a part of the glow comes in from beside it: 26, 82 and 156, against 133, 210 and 204. That is the limit that the tests hold. Issue #1487 has the smoothing.
- **A very steep wall.** Past about 80 degrees between a wall and the plane of the picture, its depth counts as a step from one body to another. By a model of the shader, a lamp on such a wall keeps 0.6 to 1 of its glow, and a lamp of 0.3 pixels that lies on the floor changes by up to 0.20 of its glow in a frame, some 9 m ahead of a camera at the height of the eyes.
- **Stairs in the fading.** The glow falls with the distance of a body from the edge, and an exactly upright or level edge of a body crosses the samples of a pixel all at once, every half pixel of the picture. When it moves slower than that, its glow beside the picture falls in stairs of 7 to 11 %, where it changes by 1 to 2 % in the picture. Slanted edges have none. Without a border such a bar, 1.3 pixels thick, lost 32 to 48 % of its glow at once. Issue #1522 has it.
- **Small bodies that are close together and far away.** So that a small lamp does not hide itself, what hides it must be nearer by 0.00000024 of the depth. With a near plane at 0.1 m that is 2 cm at a distance of 100 m, and 2.4 m at 1 km. A small glowing body that is less than that before a small lamp does not hide it. The depth itself has steps of a quarter of that.
- **What hides a long thin lamp must be nearer than its neighbouring points.** For a tube of 4 m across the view, 20 m away, that is 0.1 m at 1080 lines, and 0.2 m when it runs away at 45 degrees. For a strip of 10 m along a ceiling 1 m above the eyes, it is 1 m at a distance of 10 m, 2.5 m at 20 and 4.5 m at 30. A small body that is less than that before it does not hide it.
- **A thin body that does not fill its box**, such as a bent tube or a thin frame, is as wide as its box, and is not drawn wider.
- The small picture knows the fog, and not the air between the camera and a distant body, nor the light that the air scatters. A lamp in thick lit air is a little too bright while it is beside the picture.
- The fog is taken at the middle of a body, so a long tube that reaches into the fog has one brightness.
- Without temporal smoothing, light is limited to 128 times white (ADR-0177). Beside the picture the limit sees the light of a small lamp after it is spread over 12 pixels. A narrower lamp that is brighter than the limit then glows more beside the picture than in it.
- A fixed view (`Smoothing::FixedView`) that does not fill the window has no border: its picture ends before the window does.
