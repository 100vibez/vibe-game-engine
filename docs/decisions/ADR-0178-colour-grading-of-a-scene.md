# ADR-0178: A scene grades its colours in light, before the tone curve

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1352 on 2026-12-25 |
| Date | 2026-12-24 |
| Serves | [REQ-RND-098](../requirements/rendering/REQ-RND-098.md), issue #1340 |
| Supersedes | Nothing |

## Context

- A scene could not change the colours of its picture. The tone curve is a choice of the project.
- Which tone curve is the default is an open question (#1336), so grading must not depend on one.

## Options considered

**White balance.** Four ways to make the light of a lamp white. The table has the turn of the hue, in degrees of Oklab, against the exact matrix of Bradford at 2700 K. It is arithmetic, not a picture. Colours that leave sRGB are held as described below:

| Colour | Gains on red, green and blue | Gains in Rec. 2020 | Bradford (chosen) | CAT16 |
|---|---|---|---|---|
| Lamp | 15.3 | 1.9 | 0 | 0.1 |
| Deep orange | 25.3 | 4.5 | 0 | 1.0 |
| Skin | 8.5 | 0.9 | 0 | 1.1 |
| Aurora, green | 12.6 | 5.0 | 2.2 | 3.3 |
| Aurora, violet | 1.5 | 4.4 | 0 | 6.9 |
| Blue neon | 9.6 | 8.3 | 8.8 | 9.1 |

- Gains cannot give a channel below 0, but they turn the hue of a lamp, the light that a night scene balances for.
- The last three ways are one matrix each, so they cost the same. All three take saturated greens and blues out of sRGB: the aurora's red goes to -35 % of its green with Bradford. This is known of such matrices. [Burns (2019)](https://arxiv.org/abs/1902.10160) shows it for several, CAT16 too.
- Bradford is what [colour profiles use](https://colorjs.io/docs/adaptation). [Finlayson and Süsstrunk (2000)](https://infoscience.epfl.ch/record/34077/files/FinlaysonS00.pdf) describe why its narrowed cones work well. The matrices were taken from the code of the colour-science library.

**Contrast.** A power of each channel, as in the linear style of [OpenColorIO](https://github.com/AcademySoftwareFoundation/OpenColorIO), turns the hue of a lamp by 10 degrees at 1.5. A power of the brightness, with the same factor for each channel, turns none.

**Shadows, middle, highlights.** Lift, gamma and gain ([Hable 2017](http://filmicworlds.com/blog/minimal-color-grading-tools/)) work after the curve, and lift moves black. Offset, slope and power (the [ASC CDL](https://en.wikipedia.org/wiki/ASC_CDL)) have the same trouble with the offset. Tints by zones in stops around middle grey, as in the tone controls of OpenColorIO, only multiply. Black stays black.

**A second pipeline** for graded pictures would save the test of one number in each pixel, but the first change in the editor would have to build it. No cost of the test could be measured (below).

## Decision

`SceneGrade` is a setting that an entity carries, as `FogSettings` is. The project needs no switch. It works after exposure, local exposure and bloom, directly before the tone curve, in this order:

1. **White balance.** `temperature` is the light that becomes white, as on a camera: 6500 changes nothing and lower is cooler. The light is that of a [black body](https://en.wikipedia.org/wiki/Planckian_locus) below 4000 K and [daylight](https://en.wikipedia.org/wiki/Standard_illuminant) above 5000 K, with a smooth passage between. `tint` makes that light up to a stop greener (magenta picture) or less green. One matrix of Bradford does both and keeps the brightness of white.
2. **Tints** for `shadows`, `midtones` and `highlights`. The zones meet at middle grey and are whole 4 stops away from it. How bright the colour is does not count, so any grey is no tint.
3. **Contrast**, a power of the brightness around 0.18. It stops growing 16 stops below and 8 stops above.
4. **Saturation**, away from or towards the grey of the same brightness.

**The hold.** After the matrix and after the saturation, a colour whose lowest channel fell below 3 % of its brightness is drawn towards grey, softly, so that the channel does not go below 0. Its brightness stays. For a colour that was below 3 % before the step, the hold begins where the colour was. Without that, the first touch of any value would lift the empty channels of a pure red, green or blue lamp, by up to 19 of 255.

**Values.** The sliders of the editor go from 2000 to 15,000 K, -100 to 100, 0.5 to 1.5 and 0 to 2. A file may go beyond them. The renderer takes the nearest value that it can use: 1667 to 25,000 K, and at most 4 for contrast and saturation.

## Consequences

- **Old pictures stay.** Without the setting, and with its defaults, a night street and a garden in the sun have the same bytes as before at 2560 × 1440.
- **Time** of the pass `tonemap` at 2560 × 1440 (RTX 2080 SUPER, GPU timestamps, median of 80 frames, development build, the middle of three runs):

| | Street | Garden |
|---|---|---|
| Before this change | 0.066 ms | 0.066 ms |
| No setting | 0.067 ms | 0.066 ms |
| Mild settings | 0.080 ms | 0.082 ms |
| Every setting strong | 0.089 ms | 0.088 ms |

- The Apple M5 is not measured.
- A change of a value makes no pipeline.
- Automatic exposure measures the light before the grading, so the two cannot chase each other.
- Debug views are not graded.

## Limits

- **3000 K in a scene with lamps and moonlight makes the moonlit part strongly blue.** That is what a camera does, and it is a strong look.
- **Contrast makes glints less steady.** At 1.5, the difference between two frames of a slow pan grew by 21 % on glints and by 9 % in the night street, at the worst thousandth of the pixels. A limit nearer to middle grey does not help, because the growth is below white.
- **Contrast darkens the dark.** At 1.5, a quarter of the pixels of the dark snow in the night street fell below 3 of 255. To the eye, dark colours then also look greyer, though their numbers have the same saturation.
- **Deep colours near the edge of sRGB turn or fade.** At 2700 K the hue of a blue neon turns by 9 degrees, and the aurora keeps 59 % of its chroma. Saturation hardly makes such colours stronger.
- The tone curve comes after. It turns bright colours by itself: at a saturation of 1.5 the default curve makes a lamp-lit snow plain yellow. A graded scene must be looked at again under another curve.
- **Not read:** the paper of CAT16 (Li et al. 2017), the text of the ASC on the CDL (only its description on Wikipedia), and the pages of Lindbloom on adaptation, which could not be opened. Burns (2019) and Finlayson and Süsstrunk (2000) were read in parts.
- Not in this: tables from files, curves, grading by region, HDR displays.
