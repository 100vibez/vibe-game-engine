# ADR-0197: A scene chooses its tone curve, and AgX is the one that keeps the hue

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1563 on 2026-12-26 |
| Date | 2026-12-27 |
| Serves | [REQ-RND-119](../requirements/rendering/REQ-RND-119.md), issue #1336 |
| Supersedes | Nothing |

## Context

- The tone curve was a choice of the project. A new project has `ACES`, a fit that bends red, green and blue each by itself ([the record](../rendering/record-display.md#tone-mapping)).
- Under it, bright warm light turns towards yellow. By its formula the hue of an orange lamp (1, 0.37, 0.08) turns by 27 degrees of Oklab at its own light and by 38 at four times that. The pool of a street lamp on snow becomes yellow.
- A game has scenes of different kinds: a night street lit by lamps and a garden in the sun. Choices of the look are settings of a scene ([ADR-0178](ADR-0178-colour-grading-of-a-scene.md) for the colours, [ADR-0180](ADR-0180-film-grain-and-vignette.md) for the film).
- The issue excludes another default: old scenes keep their picture in every byte.

## Options considered

Five curves were tried on the same scenes on 24 and 25 December 2026: today's default, two that keep the hue by construction (whole and in part), `AgX`, and PBR Neutral. The scenes were a street lamp on snow, fire, skin tones and a colour chart by lamp and by day, a clear sky with a low sun, and red, green and blue lamps on white. The rule was fixed before the names of the pictures were opened: a curve that draws a hard line or a ring is out, and of the others the one that turns warm lamps least is the one that keeps the hue.

**Lines.** The largest second difference over 8 pixels, in steps of 255, where pure red, green and blue lamps meet on white at four times their light (2560 × 1440; the place that 99.9 % of the pixels stay under, and the largest):

| Curve | 99.9 % | Largest |
|---|---|---|
| `ACES` | 10.75 | 11.5 |
| `AgX` | 8.5 | 9.75 |
| PBR Neutral | 12.75 | 15.25 |
| Hue kept by construction, the version kept as a control | 25.75 | 44.5 |

The last two showed as a line to the eye in these pictures too. Both versions that keep the hue by construction also made fire pink and took 0.5 ms. These three are out. `ACES` and `AgX` had no line in any scene.

**Turn of the hue**, the mean in degrees of Oklab at the light of the scene and at four times that, by formula:

| What the scene shows | `ACES` | `AgX` |
|---|---|---|
| Warm lamps: street lamp, orange lamp, fire | 24.5 and 38.4 | 4.4 and 9.8 |
| Five skin tones under a street lamp | 12.2 and 29.1 | 3.1 and 7.0 |
| Five skin tones in the sun | 9.2 and 20.9 | 1.2 and 4.3 |
| 18 patches of a colour chart under a street lamp | 4.4 and 15.0 | 2.5 and 4.5 |
| 18 patches of a colour chart in the sun | 5.1 and 12.3 | 3.4 and 4.3 |

**Contrast of the mid tones and strength of colour**, by formula. The slope is that of the light shown against the light given, both in stops, at a grey of 0.18. The strength is the mean chroma in Oklab, as a part of that under `ACES`:

| | `ACES` | `AgX` |
|---|---|---|
| Slope at middle grey | 1.13 | 0.80 |
| Strength of colour: patches in the sun, at 1 and 4 times | 1 | 0.62 and 0.66 |
| Strength of colour: warm lamps, at 1 and 4 times | 1 | 0.64 and 0.59 |
| Strength of colour: skin in the sun, at 1 and 4 times | 1 | 0.75 and 0.83 |

**`AgX` with its contrast and colour given back.** Two ways were measured, to see whether one curve could have the hue of `AgX` and the strength of `ACES`:

- *With the grading of the scene, before the curve* (contrast 1.41, saturation 1.25). The slope reaches 1.13. The colour of lamps stays at 0.59, whatever the saturation up to 50: ten of fifteen lamps already have a channel at 0, and the curve makes them paler whatever comes in. The turn of warm lamps grows to 9.7 and 20.4 degrees. Where pure lamps meet, a corner of 15 steps appears where `ACES` has 4.5 and `AgX` 5.0.
- *With code after the curve*, in three forms. Each pushes strong colours out of the range of the display by 0.95 to 1.7, where they are cut. The cut draws a line (a second difference of 3.3 to 6.2 where two lamps meet, against 0.02 and 0.11) and gives the turn of `ACES` back at four times the light (19 to 42 degrees for the street lamp).

So the strength of `ACES` and the clean steps of `AgX` exclude each other in curves of this kind. Neither way is taken. An author can still use the grading of a scene with `AgX`, and sees what it does.

**Newer curves.** ACES 2 maps the tone on lightness alone and then compresses chroma and the gamut ([ASWF 2025](../rendering/record-sources.md#aswf2025)); a 48³ table keeps the hue but for a deliberate shift and has no settings ([Stachowiak 2023](../rendering/record-sources-m-z.md#stachowiak2023-tony-mc-mapface)). Both need a table in three dimensions or a colour appearance model in the shader. They are a step of their own, which [the record](../rendering/record-display.md#tone-mapping) names as a direction; this decision adds no curve.

**Where the choice lives.** A component of its own would be one more section of the Environment pane for one value. The film of a scene is about what is added to the finished picture. The grading is the light that goes into the curve, and its guide already tells an author to look at the picture again when the curve changes. So the choice is a value of the grading.

## Decision

`SceneGrade` gets `tone_curve`, a `SceneToneCurve`: `AsProject`, `None`, `Reinhard`, `ACES`, `Filmic` or `AgX`. `AsProject` is the default, and it is what a scene file has that does not name the value. The project keeps its setting and its default, `ACES`. A grading that sets only the curve does no grading: its numbers for the shader are those of no grading.

`AgX` is the curve that keeps the hue. No curve is added to the engine.

**Which curve for which scene, by the numbers above:**

- **Light from warm or coloured lamps that is brighter than white on the display** (a street at night, fire, neon, skin under lamps): `AgX`. Warm lamps turn by 4 to 10 degrees where `ACES` turns them by 25 to 38, and skin under a street lamp by 3 to 7 where `ACES` gives 12 to 29.
- **Daylight on surfaces, at the right exposure**: `ACES`. Both curves turn the patches of a chart by about 5 degrees or less, and `ACES` has the steeper mid tones (1.13 against 0.80) and the stronger colours (`AgX` has 0.62 of them). Skin is the exception: in the sun it turns by 9 degrees with `ACES` and by 1 with `AgX`, so a scene of faces in bright sun is a case for `AgX` too.
- **What a scene gives up with `AgX`**: three tenths of its contrast in the mid tones, which a contrast of 1.41 in the grading gives back, and 25 to 40 % of the strength of its colours. A saturation of 1.25 gives a part back for surfaces (0.62 becomes 0.72 for the patches in the sun) and nothing for lamps.

## Consequences

- **Old pictures stay.** A scene without the value has the same bytes as before, with and without a grading.
- **No pass and no pipeline is added.** The curve is a number that the shader of tone mapping already reads, so a change in a running game or in the editor is in the next frame.
- **Time** of the pass `tonemap` at 2560 × 1440 (RTX 2080 SUPER, GPU timestamps, median of 60 frames, three runs within 0.001 ms, 25 December 2026):

| | `ACES` | `AgX` |
|---|---|---|
| Street at night | 0.075 ms | 0.078 ms |
| Colour chart by day | 0.055 ms | 0.070 ms |

- **On an Apple M5** the pass takes 0.27 ms with `ACES` and 0.37 ms with `AgX`, in a street and in a room by day, three turns within 0.003 ms. Whole frames show the same difference, 0.10 ms. So `AgX` costs far more there than on the other card.
- A debug view keeps the curve of the project, as it has no grading.
- In a game, the resource `SceneGrade` carries the value; while a scene has the setting, what is written goes with that scene.

## Limits

- **`AgX` still turns very bright fire.** In the picture, fire (1, 0.25, 0.02) turns by 18 degrees at eight times its light, and an orange lamp by 13; `ACES` gives 50 and 40.
- **`AgX` is paler.** Warm lamps keep 0.59 to 0.64 of the strength of their colour, and in the pictures a flame was nearly white where it is brightest. That is how the curve brings light to white, and no setting before the curve changes it.
- **Both curves work on each channel alone.** Where pure red, green and blue lamps meet at their own light, `AgX` has a largest second difference of 5.0 steps at the 99.9 % place and `ACES` 4.5.
- **The pictures of the comparison are not in the repository.** The street scene is private. The numbers of the tables are by formula, on the curves as the shader has them, or from pictures drawn by the engine at commit 08752115; the curves have not changed since.
- **Not read:** the slides and the code on tone mapping of the 2025 course on shading. Of ACES 2, the documentation was read, not the code.
