# ADR-0188: Noise before the picture is rounded to the steps of its target

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1524 on 2026-12-26 |
| Date | 2026-12-26 |
| Serves | [REQ-RND-108](../requirements/rendering/REQ-RND-108.md), issue #1350 |
| Supersedes | Nothing |

## Context

- Tone mapping is the first pass that writes the picture into a target of whole numbers, 8 bits for each colour on every display that we draw to today. It rounded each colour to the nearest step.
- Dark and plain parts showed bands. Measured before any change, at 2560 × 1440 on an RTX 2080 SUPER, on the night street of the stability tool: what is left of the rounding in the mean of 13 × 13 pixels, in steps of 255, as the root of the mean square.

| Place | Left of the rounding |
|---|---|
| A dark house wall, values 5 to 33 | 0.171, and 0.50 at the worst place |
| The glow of a lamp on a wall | 0.066 |
| A lit room of the demo, with textures | 0.03 to 0.04: no bands |

- Film grain ([ADR-0180](ADR-0180-film-grain-and-vignette.md)) is a look that a scene chooses, and at a strength of 0.25 it left 0.130 on the dark wall. It is not an answer to the rounding.
- The budget was set before the work: 0.02 ms at 2560 × 1440 on the RTX 2080 SUPER. No form that we could take meets it; the time, its parts and the reason are under Consequences.

## Sources

- Gjøl, "Banding in Games", the slides, read in full: noise before the rounding, in the values that are rounded; triangular noise of one step to each side, so that the spread of the error does not follow the colour; even noise near black and white; a new pattern in every frame; noise whose neighbours differ is seen less.
- Ulichney, "The void-and-cluster method for dither array generation", Proc. SPIE 1913 (1993), read in full: the tile.

## Options considered

**The shape of the noise.** Even noise of half a step to each side keeps the mean, but a colour on a whole step gets none and a colour between two steps the most, so a slow change shows as stripes of more and less noise. Triangular noise of one step to each side gives every colour the same spread. Chosen, as the first source advises.

**Where the numbers come from.** Measured on the dark wall, with the same shape of noise:

| Numbers | Left of the rounding |
|---|---|
| None | 0.171 |
| Random for each pixel, made in the shader | 0.038 |
| The same, less the number of a neighbour | 0.025 |
| A kept tile, made as the second source describes | 0.012 |

The tile is chosen: it leaves the least. The rows above it are from the street. The number of the tile is from the test of the requirement, a wall of the same kind drawn by the tone mapping pass alone, which leaves 0.253 without noise. With noise, what is left is a property of the numbers and not of the picture: a model of the same mean on plain greys gave 0.038 and 0.025 for the two rows above, as the street did, and 0.012 for the tile.

The tile is not the cheapest. The plan of this work said that reading one texel is cheaper than making numbers in the shader. The measurement says the opposite: the read of the texel is 0.02 to 0.027 ms of the 0.045 ms that the change adds, and numbers computed from the place of the pixel take about 0.01 ms in its place. That is why the two forms below were built and measured.

**A lattice in place of the tile: measured and rejected.** The number of a pixel is the part after the point of `x · 773/1024 + y · 1167/2048`, plus a shift for the frame. Every product and sum is exact in floats of 32 bits, so the picture is the same on every machine, and there is no texture. It was built as the whole change, passed the tests of the tone mapping pass, and was compared with the tile on pictures of the tone mapping pass alone, 512 × 256, which have the same bytes on the software driver and on the RTX 2080 SUPER. The error is what is stored less what was wanted, in steps of 8 bits.

| | The tile | The lattice |
|---|---|---|
| The largest single wave of the error, on the dark wall | 0.046 | 0.374 |
| On a grey that changes by half a step across the picture | 0.049 | 0.459 |
| By one step | 0.049 | 0.403 |
| By two steps | 0.044 | 0.348 |
| Left of the rounding in the mean of 2 × 2 pixels, dark wall | 0.167 | 0.169 |
| Of 4 × 4 pixels | 0.061 | 0.048 |
| Of 13 × 13 pixels | 0.0115 | 0.0140 |
| The part of the error below an eighth of a cycle for each pixel | 0.2 % | 0.2 to 0.4 % |
| Time added to tone mapping | 0.045 ms | 0.028 ms |

In the means the two are even. But nearly all the error of the lattice is one wave, at 0.246 and 0.430 cycles for each pixel, in every picture, eight to nine times the largest wave of the tile. A wave that fine is hard to see at full size; a picture that is scaled, in a window of another size or in a film, turns one strong wave into slow bands, and the error of the tile has no wave to turn. And a new pattern of a lattice can only be the old one moved by a few pixels: in each of 15 pairs of frames, 97 to 100 % of the pixels were those of the frame before, moved by at most 8 pixels, so a new pattern in every frame is one pattern that jumps about, or streams where the shifts are even. The tile is read from a place chosen by chance among its 4096. The lattice was rejected for the wave; it was not measured in motion.

**The tile as data of the pass, without a texture: measured and not taken.** The 4096 numbers as an array in a uniform buffer give the same bytes as the texture in all 72 pictures, and added 0.041 ms where the texture added 0.047 to 0.050 ms in the same hour. As an array of constants in the shader they added the same as the texture. A gain of less than 0.01 ms does not pay for a second way to hold a table that no other pass uses, and whose cost on other GPUs we do not know.

**A pattern that stays, or a new one in every frame.** The first source changes the pattern in every frame: the eye then takes the mean of the frames too. Measured with the stability tool on three walks along the street: the mean change of a pixel from one frame to the next, in steps of 255, and the same for the mean of a part of 24 × 24 pixels. The change of a pixel is the largest of the changes of its three colours.

| | Standing still | Walking | Turning |
|---|---|---|---|
| No noise, pixels | 0.014 | 0.296 | 0.180 |
| A pattern that stays | 0.014 | 0.752 | 0.577 |
| A new pattern in every frame | 0.818 | 0.815 | 0.771 |
| No noise, parts | 0.007 | 0.113 | 0.035 |
| A pattern that stays | 0.006 | 0.121 | 0.041 |
| A new pattern in every frame | 0.025 to 0.038 | 0.121 to 0.131 | 0.048 to 0.060 |

No form adds a jump, and the parts above the tool's limit for flicker stay the same. In motion both read alike. Standing still, the pattern that stays changes nothing from frame to frame, and the new pattern changes a pixel by 0.82 of a step on average in every frame. Both are values of the setting. **The default is the pattern that stays**, because a picture that stands still then stays the same from frame to frame, which the project asks of every part of the renderer. Whether the new pattern looks better in motion is a judgement by eye on films; the default is one line of code (`Dithering`, the variant marked as the default).

**Where the rounding happens.** A target that encodes on write rounds after its own conversion, and the conversion of the RTX 2080 SUPER rounds about 5 % of the pixels otherwise than the formula of the standard. The shader therefore rounds itself and writes a whole step, which every target stores as that step. The picture is then the same on every kind of target. On the drivers that we tried it was the same too, by measurement and not by construction: only the tile is exact. The shader uses `pow` and `sqrt`, and a pixel whose sum lies within their error of a whole number can differ between two drivers, so no test should compare the bytes of real pictures across drivers.

**Fast smoothing and other passes after tone mapping** read the rounded picture and write 8 bits again. Fast smoothing changes only pixels at an edge that is many steps high, and leaves the noise as it is. Keeping the picture as floats until the last pass would cost memory and time for no measured gain, and was not built. (The gain was measured later, with film grain, and it was built: see the amendment of 2026-12-26 below.)

## Decision

The noise is called dithering, and the settings have that name. `Dithering` has three values: `Off`, `Still` and `NewEachFrame`. A project chooses with `dithering` of its render settings (`RenderChoices`, `OutputSettings` of the configuration). The default is `Still`, and it is the one variant of `Dithering` that carries the mark of the default: to change it, move the mark.

A scene chooses with `dithering` of its `SceneFilm`, where the film grain lives too. It is a `SceneDithering`: the three values and `AsProject`, which a scene without a film has and a film that does not name it. A value of its own for "as the project" lets the editor show the choice as one list, and a file says what it means.

The editor has both: the row Dithering among the post-processing rows of the Project Settings, and the row Dithering of the film in the Environment pane.

**The tile** has 64 × 64 texels with one number each, 4 KB. It was made with whole numbers only, so that the method gives the same tile on every machine, and is kept in the code as its 4096 bytes:

1. A tenth of the places is taken at random, and then, one at a time, the place in the tightest group moves into the emptiest gap, until the place that was given back is itself the emptiest gap.
2. These places get the lowest numbers: the tightest of them the highest of these, then the tightest of the rest, down to 0.
3. Every later number goes to the emptiest gap that is left. The source looks for the tightest group of free places in the second half; with a weight that adds up, that is the same place.

"Tight" and "empty" are the sum of a bell with a spread of 1.5 texels over the taken places, across the edges of the tile, as the source found best.

**One number for the three colours of a pixel.** Red, green and blue get the same noise, so a grey is grey in every pixel. The first form of this change gave each colour a number of its own, from three places of the tile: the brightness of a pixel then has less noise, but a grey between two steps has pixels whose colours differ by a step, which is colour where the picture has none. The test of the soft edge of a white sprite (REQ-RND-044) found it. What is left of the rounding in the mean of a colour is the same in both forms.

**The noise.** The colour is taken to the values that the target stores, in steps. The number of the pixel, even from −1 to 1, becomes triangular by `sign(x) · (1 − √(1 − |x|))`, which is the even number put through the inverse of the sum of a triangle. Within half a step of black and of white the noise is even and half a step to each side, so that it never leaves the range: black stays black, white stays white, and the mean stays in both zones. The sum is rounded to a whole step in the shader.

**The steps** are those of the target: 255 for 8 bits, 1023 for 10 bits. A target of floats gets no noise, because it is not rounded to steps that an eye can see.

**A new pattern** is the same tile read from another place, chosen by chance from the number of the frame.

**Off** is a branch on one number of the uniform buffer. Without the noise the shader does what it did.

## What follows from it

| Case | What happens |
|---|---|
| A debug view | No noise: its colours are values to be read |
| The ready configuration for 2D games | No noise. Triangular noise moves a colour that is exactly on a step in a quarter of the pixels, and the pictures of a 2D game hold only such colours: they must reach the screen with the bytes of their files ([REQ-RND-043](../requirements/rendering/REQ-RND-043.md)). A 2D game with lights or bloom can turn it on |
| Menus, texts and the editor's own drawing | They are drawn later and have none |
| Film grain | It is added before the noise, by the pass that writes the display: tone mapping, or the pass after it (amendment of 2026-12-26) |
| A vignette on a plain dark sky | The rings that [ADR-0180](ADR-0180-film-grain-and-vignette.md) named as a limit are gone with the noise |
| A picture that is stored and compared | With `Still` it is the same in every run. A test whose subject is an exact colour turns the noise off |
| Pictures sent as video | Fine noise costs data or is lost, as the grain |

## Consequences

**Time.** On a machine that does no other work, the change adds **0.045 ms** to tone mapping at 2560 × 1440 on the RTX 2080 SUPER where temporal smoothing is on, and 0.055 ms where no smoothing is, with either pattern. That is four fifths of the time of tone mapping with dithering off. The budget of 0.02 ms is not met, and the requirement states the measured numbers as its limit (criterion 13). The parts, with temporal smoothing:

| Part | Time |
|---|---|
| Tone mapping with dithering off | 0.057 ms |
| The rounding in the shader, with no noise: the colour as the target stores it, and back | 0.014 ms |
| The read of the texel | 0.02 to 0.027 ms |
| The shape of the noise and its two zones | the rest, about 0.005 ms |
| The whole change | 0.045 ms (0.043 to 0.047 between the turns of one run) |

**Without smoothing**, which is what a project has until it chooses, every part takes about a fifth more, and so does tone mapping with dithering off (0.072 ms in place of 0.057): the rounding with no noise 0.016 ms in place of 0.014, the lattice 0.035 in place of 0.028, the whole change 0.055 in place of 0.045. No single part grows: the pass as a whole is slower there, with the same shader and the same picture size. We did not find why. Two causes that we did not test: the card runs at a lower clock when a frame gives it less work, and after temporal smoothing the picture that tone mapping reads was just written and read.

What of it can go:

- The rounding in the shader cannot: without it a target that encodes on write rounds otherwise than one that does not (above).
- The read cannot without the lattice, which was rejected, and holding the tile otherwise gained less than 0.01 ms.
- Most of the rounding in the shader, 0.010 ms, is the way back from the stored value to light, which a target that encodes on write needs. A view of the target that does not encode would save it: the lattice without the way back added 0.018 ms in place of 0.028 with temporal smoothing, and 0.021 in place of 0.035 without smoothing. That changes how every pass after tone mapping sees the target. It is not built: the amendment of 2026-12-27 has the reasons.

How it was measured: three renderers, with no noise, the pattern that stays and a new pattern, draw the night street of the stability tool in turns in one program, 300 frames, with GPU timestamps of the tone mapping pass; the number is the median over the frames of the difference to the renderer with no noise in the same turn. One renderer after the other, as we measured first, gave numbers that moved by 0.01 to 0.04 ms with the load of the machine.

Every number is against the renderer with dithering off in the same program, not against the shader from before the change. Off, the shader runs the lines from before behind one test of a number of the pass, and the tile is bound and not read. Whether that costs anything was tried with programs of both kinds in turns, four of each, on a machine that other work loaded: at rest tone mapping took 0.0550, 0.0571, 0.0592 and 0.0755 ms before the change and 0.0556, 0.0573, 0.0594 and 0.1044 ms with dithering off. The least of each differ by 0.0006 ms; the load moved the same pass by far more than that from one program to the next. No cost of off is shown, and one under about 0.001 ms would not be seen this way.

**On a machine that other work loads**, tone mapping takes longer and the change with it, by the same part. On a second day, with other programs building and drawing on the same machine, eight runs gave 0.047 to 0.065 ms with temporal smoothing (tone mapping with dithering off 0.060 to 0.082) and 0.055 to 0.070 ms without smoothing (0.072 to 0.090). In every run, loaded or not, the change was 0.76 to 0.80 of the time of tone mapping with dithering off. The limits of the requirement are those of the machine without other work.

**The tile** is kept as its bytes and not made when a program starts: making it takes about 50 ms at the optimisation of our test builds on an Intel Core i7-9700K and half a second without optimisation, as the checks of a pull request build, and each test file is a program of its own. A test makes it again and compares every byte.

**The tests.** With the noise on by default, seven tests turn it off, each with its reason: four of the editor's viewport and two of temporal smoothing, which compare colours or the mean of many samples to less than a step, and the test of the glow of still lamps ([REQ-RND-103](../requirements/rendering/REQ-RND-103.md)).

**Between frames.** With the pattern that stays, nothing of the noise changes from one frame to the next. Where the picture itself changes a little, as the glow of small still lamps under temporal smoothing, the mean of 8 × 8 pixels then changes as much as without noise in the mean over the picture (0.00094 and 0.00095 of a step), and its largest change over 64 frames is 0.547 against 0.547 on the software driver and 0.531 against 0.484 on the RTX 2080 SUPER. The mean is the same because the noise keeps the mean of a colour. The largest is a little higher because the 64 numbers of a part of 8 × 8 pixels are not exactly even: such a part reads a change of its light by half a step as 0.41 to 0.59 of a step where the light is flat, and as 0.27 to 0.73 where it falls by three steps across the part (computed from the tile for 8000 parts; with plain rounding a sloped part reads exactly the change, and a flat one all of a step or nothing). Measured before the rounding, that glow changes by 0.42 to 0.47 of a step in its worst part, under the limit of 0.5 of its own test (#1516).

## Limits

- The mean of a colour is right within 0.011 of a step, not exactly: the numbers of the tile have 256 values.
- With one number for the three colours, the brightness of a pixel has the whole noise of a step, where numbers of their own would give it three quarters of that (the root of the sum of the squares of the weights 0.2126, 0.7152 and 0.0722 of the brightness is 0.75). We chose a grey that stays grey.
- A render settings file of a project stands over the configuration of the code ([REQ-RND-052](../requirements/rendering/REQ-RND-052.md)), and a file that does not name the dithering has `Still`. A 2D game on a project therefore says `"dithering": "Off"` in that file, as it says there that it has no tone mapping.
- The tile repeats every 64 pixels. We have not seen the repeat in a picture, and have not looked for it on a display with a strong gain.
- No pass of the engine rounds a second time since the amendment of 2026-12-26. A feature of a game after tone mapping that draws into a texture of 8 bits of its own, and not into one made from `FrameBuilder::tone_mapped_desc`, rounds there without noise.
- Not measured: a picture that is scaled after it was drawn, and a display of 10 bits (the engine draws to none today; the steps are tested in a target of 10 bits).
- Not in this: noise in other targets of whole numbers (the textures of the surface, the maps of shadows), and noise that follows what the eye sees over time beyond a new place of the tile.

## Amendment of 2026-12-26 (issue #1452): one rounding, by the pass that writes the display

**What was wrong.** With fast smoothing, or with a feature of a game after tone mapping, tone mapping rounded the picture with the noise into 8 bits. The pass after it added the film grain to the rounded picture and wrote 8 bits again, which the target rounded without noise. The grain sat on the steps and not on the colour. Without grain nothing was lost, because a picture of whole steps is written back as it is.

**The rule.** The picture is rounded to the steps of the display once, by the pass that writes the display, after the grain and with the noise of this record.

- Where tone mapping is that pass, nothing changes: every picture keeps its bytes.
- Where a pass follows it, the picture between the two is light after the tone curve, from 0 to 1, in floats of 16 bits (`Rgba16Float`, as the picture before tone mapping). Tone mapping adds no grain and no noise to it, and does not round.
- The last pass, which is fast smoothing or the copy to the display after a feature of a game, adds the grain and the noise and rounds. It uses the piece of shader that tone mapping uses (`rounding.wgsl`) and the same tile, so the two write the same picture.

**Measured.** The dark wall of criterion 1 with grain 0.25, the pattern that stays and fast smoothing; what is left of the rounding in the mean of 13 × 13 pixels, in steps, against the grained picture before any rounding:

| Form | RTX 2080 SUPER | Software driver |
|---|---|---|
| Tone mapping alone, with no pass after it | 0.0247 | 0.0247 |
| **One rounding, after the grain (built)** | 0.0247 | 0.0247 |
| Rounded with the noise, then the grain, then rounded without noise (as before) | 0.082 | 0.218 |
| The same with a second noise in the last pass | 0.049 | 0.257 |

The two forms that round twice were drawn with the last pass of this change, fed by a picture of 8 bits. The software driver loses more there than the card; we did not look for the reason. Through the whole engine as it was, on the software driver, 10,107 of 129,600 pixels of a wall of grey 2.3 with grain 0.25 differed between fast smoothing and none, and 68,615 between a feature of a game that changes nothing and no feature. Now none differs in either case.

**Options not taken.**

- **A second noise in the last pass**, over the picture of 8 bits. It rounds twice, the grain still sits on steps, and it costs the read of the tile and the rounding a second time (0.045 ms, what they cost in tone mapping above), with no more memory. Measured in the table: two to ten times what one rounding leaves.
- **The grain in tone mapping also when a pass follows.** Fast smoothing would then read the grain as part of the picture, a feature of a game would draw over it, and the picture would still be rounded twice.
- **A picture of 10 bits between the passes.** The memory of 8 bits, but a rounding of its own without noise, a quarter of a step coarse. Not built and not measured.

**What it costs.**

- Memory: the picture between the passes takes 8 bytes a pixel in place of 4, which is 29.5 MB in place of 14.7 MB at 2560 × 1440. It exists only in a frame with fast smoothing or with a feature of a game after tone mapping.
- Time at 2560 × 1440 on the RTX 2080 SUPER, the night street of the stability tool with fast smoothing, GPU timestamps, the median of 300 frames, a program with the code before and one with the change in turns, three turns. **The machine did other work during the run** (load 3 to 17), which moves these numbers by as much as their difference:

| Tone mapping and the last pass together | Before | With the change | Difference in the three turns |
|---|---|---|---|
| No grain | 0.240, 0.266, 0.282 ms | 0.303, 0.338, 0.311 ms | +0.063, +0.072, +0.029 ms |
| Grain 0.25 | 0.279, 0.305, 0.326 ms | 0.312, 0.347, 0.319 ms | +0.033, +0.042, −0.006 ms |

  Tone mapping got 0.01 to 0.03 ms shorter, because the noise and the rounding left it, and the last pass 0.03 to 0.08 ms longer: it has them now, and it reads floats of 8 bytes. The amendment of 2026-12-27 has a run on a machine at rest, and the Apple M5.
- Floats of 16 bits do not hold every value that a tone curve writes. Two of their values are 0.08 of a step apart just above half of white, 0.055 of a step at white, and less than 0.01 below 20 of 255. Measured with the ACES curve on a picture from black to white: 2.1 % of the pixels take the neighbouring step (3.7 % in the part of the picture with the most), none moves by more, and the mean of a plain colour moves by 0.055 of a step at most. Without a tone curve the values are held exactly and no pixel differs. The requirement states limits above these numbers (criterion 8).

**What changes for a game.**

- A project without fast smoothing and without a feature after tone mapping: nothing.
- With fast smoothing and no grain: the picture is the one from before but for the pixels above. With grain it is the picture that the same grain gives without fast smoothing.
- Fast smoothing now finds its edges in light on every target. Before, it read light on a target that encodes on write, which is what a desktop has, and encoded values on one that does not, as the surface of a browser.
- A feature at `Point::AfterToneMapping` reads and writes light in floats, on every target, and what it draws is under the grain. One that makes its texture from `FrameBuilder::tone_mapped_desc` needs no change; one that named a format of 8 bits itself has to take the format from there.

**Limits.** A display of 10 bits and an HDR display are not drawn to today; the picture between the passes would serve both as it is.

## Amendment of 2026-12-27 (issue #1517): what was left open, decided or measured

**A view of the target that does not encode is not built.** It would save the way back from the stored value to light: 0.010 ms of tone mapping with temporal smoothing and 0.014 ms without smoothing, as measured with the lattice (above). Against it:

- Every pass that blends into the target of the display, as menus, texts and the drawing of the editor do, would have to draw through the view that encodes, while tone mapping draws through the other. A pass that takes the wrong one blends stored values where it should blend light, and the picture is wrong without any error.
- A target that does not encode on write, as the surface of a browser, gains nothing.
- Since the amendment of 2026-12-26 tone mapping does not round at all where a pass follows it, so there the way back is already gone: it then takes 0.110 ms in place of 0.133 (below).

**A render settings file that leaves `dithering` out has the pattern that stays, also in a 2D project.** A file that leaves a value out has the default of a new project for every value, also for the surface and the tone curve that a 2D project has to name there. A rule that reads two other values to choose a third would be the only one of its kind. `RenderConfig::for_2d()` keeps `Off`. A 2D game with pixel art and a render settings file writes `"dithering": "Off"`; the guide says so, and [ADR-0039](ADR-0039-a-frame-without-3d-objects.md) no longer says that there is no dither. The repository has no 2D project with such a file: its 2D examples set their configuration in code.

**The fifth more without smoothing does not show in another scene.** Tone mapping was timed at 2560 × 1440 on the RTX 2080 SUPER, on a machine at rest (load 1.5 to 3), in a scene of a floor and a box in the sun, with the pattern that stays: GPU timestamps, the median of 300 frames, three turns that agree within 0.001 ms. The clock of the card was read in the middle of each run:

| What comes before tone mapping | Tone mapping | Clock |
|---|---|---|
| No smoothing | 0.133 ms | 1980 MHz |
| Temporal smoothing | 0.133 ms | 1965 to 1980 MHz |
| No smoothing, and a pass that copies the picture just before | 0.133 to 0.134 ms | 1965 to 1980 MHz |
| No smoothing, and a heavier frame (shadows of the sun, ambient occlusion and reflections at their highest) | 0.131 to 0.132 ms | 1965 to 1980 MHz |
| The settings of the night street, temporal smoothing | 0.135 ms | 1965 MHz |
| The same without smoothing | 0.135 ms | 1965 MHz |

Neither of the two causes that were named does anything of that size here: the clock is the same in every run, and a picture that was just written and read makes tone mapping 0.001 ms slower, not faster. With and without smoothing the pass takes the same time. So the fifth is not a property of tone mapping without smoothing. It belongs to that measurement of the street; the street was not timed again, so what made the difference there is not known.

**The times of the amendment of 2026-12-26, on a machine at rest.** The same scene, card and method:

| | Before that change | With it |
|---|---|---|
| No pass after tone mapping: tone mapping | 0.133 ms | 0.133 ms |
| Fast smoothing: tone mapping and the last pass | 0.133 + 0.070 = 0.203 ms | 0.110 + 0.115 = 0.225 ms |
| A pass of the game after tone mapping: tone mapping and the copy to the display | 0.133 + 0.039 = 0.172 ms | 0.110 + 0.069 = 0.179 ms |
| The pass of the game itself, which only copies the picture | 0.039 ms | 0.066 ms |

- With fast smoothing the change costs 0.022 ms, not the 0.03 to 0.07 ms that were read on a machine under load. Tone mapping is 0.023 ms shorter, because it does not round, and the last pass 0.045 ms longer.
- After a pass of the game the two passes of the engine cost 0.008 ms more. The copy to the display, which now adds the noise and rounds, takes 0.030 ms more than the plain copy of before.
- A pass of the game after tone mapping now reads and writes floats of 16 bits in place of 8 bits. One that only copies the picture takes 0.027 ms more for that.
- "Before" is commit 1efaec8a, the one before the change, built and timed on the same day with the same test.

**Sentences made exact.** "The same on every driver" is by measurement (above, in place). The largest single wave of what the tile leaves is 0.044 to 0.049 of a step for the wall and the three gradients of the table; for flat greys that lie exactly on a step or on half a step it is 0.050 to 0.052, computed from the tile in the review of #1524.

**On an Apple M5**, at 2560 × 1440 on a quiet machine, the same kind of scene, the median of 200 frames drawn in turns, three turns within 0.003 ms. The times of passes can overlap on that GPU, so whole frames were timed too:

| | Without | With | More | More in a whole frame |
|---|---|---|---|---|
| Dithering, temporal smoothing: tone mapping | 0.286 ms | 0.358 ms | 0.072 ms | 0.06 to 0.08 ms |
| Dithering, no smoothing: tone mapping | 0.200 ms | 0.271 ms | 0.071 ms | 0.06 to 0.07 ms |
| One rounding, fast smoothing: tone mapping and the last pass | 0.254 + 0.147 = 0.401 ms | 0.176 + 0.249 = 0.425 ms | 0.024 ms | 0.01 to 0.04 ms |

A new pattern in every frame takes as long as the pattern that stays. The limits of criterion 13 are for the RTX 2080 SUPER. The test of criterion 12, the change between frames, passes on the M5. The copy to the display after a pass of the game was not timed there.

**Still open**, on the list of #1517: on an Apple M5 that copy, a display of 10 bits, a scaled picture, a tile of 32 × 32, whether fast smoothing should find its edges in encoded values, and the tile that is made twice where a pass follows tone mapping (4 KB each; one tile for both passes would change the public constructors of the two passes).

