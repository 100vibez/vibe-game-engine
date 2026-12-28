# ADR-0218: Looks of surfaces: light in bands, inside the shader of surfaces

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-28 |
| Serves | [REQ-RND-144](../requirements/rendering/REQ-RND-144.md), [REQ-RND-147](../requirements/rendering/REQ-RND-147.md), issue #1606 |
| Rests on | — |

## Context

A cartoon game (#1590) shows its things in a few flat values of light, with coloured shadows, and later with a rim of light and an outline. The engine lit every surface by one physically based model. A second way to light must not become a second renderer: the same scene has banded karts on a road with fog, lamps, shadows and bounced light.

The game has to look the same on every level of hardware (#1585). The lowest device is a phone of some years ago. What a look needs may therefore not be a picture or a pass that only stronger devices have.

## Options considered

1. **Bands painted into the textures.** No cost. The bands do not follow the sun, a lamp or a shadow.
2. **A pass after the light** that rounds the brightness of the picture to steps. It cannot tell light from colour, bands a texture and breaks in fog.
3. **Steps on the cosine inside the shader of surfaces** (Lake et al., *Stylized rendering techniques for scalable real-time 3D animation*, NPAR 2000), with a colour for each band (Gooch et al., *A non-photorealistic lighting model for automatic technical illustration*, SIGGRAPH 1998). The rest of the frame stays as it is.

For the pass that lights all pixels at once, a pixel has to say which look it has:

- a. **A fifth picture of the G-buffer**, one byte a pixel. The four pictures of the G-buffer take 32 bytes a pixel, which is all that every device gives to the targets of one pass. A fifth is refused unless the device offers more.
- b. **The look above the occlusion of the material**, in the same channel. No picture, no memory, the same on every device.
- c. **Banded things lit as they are drawn, after the others.** Two ways to light a solid thing in one frame.

## Decision

Option 3, with b.

- A scene holds `SurfaceLooks`: at most 15 looks with names, and the name of the look of materials that name none. A material names a look in `Material::look`.
- The shader of surfaces has a slot `looks` with the versions "none" and "bands". A scene without a look gets "none": the same arithmetic as before, no table, no read.
- The settings of all looks are one table of 16 rows of 128 bytes. Row 0 is the look of materials that name none. A name keeps its row as long as the renderer lives. An object carries the row of its material above its texture flags.
- When surfaces are lit as they are drawn, the shader has the row from the object. For the pass that lights all pixels at once, the G-buffer writes `row + occlusion` into the channel of the occlusion, and the pass takes the whole part as the row. A material without a look writes its occlusion unchanged.

The rules of the light:

1. For each light, the cosine between the surface and the light goes through one or two soft steps. Diffuse light = base colour ÷ π × light × the level and colour of the band. The reflected highlight is not changed.
2. A border is never thinner than one pixel: its width is the larger of `soft` and the change of the cosine to the next pixel. A change of the normal by more than 0.7 to the next pixel is an outline or a crease and counts as none.
3. What a cast shadow lets through goes through one step at one half, of width `cast_soft`, and blends the lowest band with the band from rule 1. The shadow cannot make a surface brighter than its lowest band.
4. Lamps are banded by the same steps on their own cosine. Their fall with distance stays smooth.
5. Bounced and ambient light stay smooth. They are multiplied by `shade` where the band of the sun is the lowest, by `cast` where only a shadow keeps the sun away, and by neither in the sun. Without a sun they are not coloured.
6. A look with `highlight` (REQ-RND-148, #1609) gives the highlight of each light an edge. The highlight of the material, as wide as its roughness × `size` makes it, is divided by its peak; where that share is above `at` the surface gets `level` × `tint` × light ÷ π, which is `level` times what the light gives a white matt surface that faces it, and a metal multiplies it by its colour. Outside the edge it gets nothing: the edge takes the place of the highlight of the material. `stretch` scales the distance between the normal and the half vector along the horizon of the picture, laid into the surface, and across it. A surface as rough as `upto` or rougher has no highlight, and it fades over the 0.15 of roughness below: the highlight of a rough surface would be as wide as the surface, at full brightness. The highlight ends with the lowest band of a cast shadow. Its border is `soft` wide and never thinner than 1.5 times the turn of the normal to the next pixel: wider than the border of a band, because a highlight is many times brighter than the surface around it and a thinner border does not stay at rest when the picture is smoothed over time.

## Levels

The scene is the same on every level (#1585). A level only leaves parts out.

| Level | The look there |
|---|---|
| Lowest: a phone of some years ago, a television | Surfaces lit as they are drawn. Bands for the sun and lamps, colours of bands, `shade` and `cast`: all of this step, with no picture read and no pass |
| Middle | The same in the pass that lights all pixels at once. Later the rim by a step in depth and the outline |
| Top | The same. Later outlines wider than 3 pixels |

The target that the designer of the first cartoon game gives for the lowest level is one sun with two broad bands and a cool shadow, one hard glint, a modest rim of the sun, a studio from numbers on gold, an oval shadow under each racer in place of shadow maps, and a line of 1 to 2 pixels on chosen things, at 1280 × 720 and 30 pictures a second. Of that, the engine cannot give today:

- **The oval shadow under a thing.** Without shadow maps nothing darkens the ground under a racer, and `cast` has no shadow to colour. `shade` does not need a shadow map and holds.
- **The hard glint.** The highlight is the smooth one of the material. A setting for it is proposed with the rim.
- **The rim, the studio on gold, the line:** the next steps of #1606 and #1609. The line on the lowest level is not decided before a device is measured.
- **The device itself.** No phone is in the tests, the engine has no texture format that a phone reads (ADR-0008 names it as later), and the time of this step is measured on a desktop card only.

## Consequences

- **How many looks.** Fifteen with names and one for materials that name none. The channel is a half float: with rows up to 15 it keeps 128 steps of occlusion or more.
- **What a material with a look loses.** Its occlusion had about 2,000 steps. In row 1 it keeps 1,024, in rows 2 and 3 512, in rows 4 to 7 256, in rows 8 to 15 128. Rows are given in the order in which names are first used. The occlusion only dims bounced and ambient light, so one step of 128 is 0.8 % of that light: less than one step of the screen unless the ambient light alone fills the picture. An occlusion of 0 becomes 1/128. A material without an occlusion texture loses nothing, and a material without a look keeps every bit (tested).
- **Cost**, RTX 2080 SUPER at 2560 × 1440: the light of the surfaces takes 0.05 to 0.08 ms more under the sun alone, and 0.06 to 0.09 ms with a highlight with an edge. With eight lamps that each reach every pixel it takes 0.37 ms more, and 0.53 ms with the highlight: about 0.04 and 0.06 ms a lamp. The G-buffer takes the same time. No new picture and no new pass.
- **A scene with looks pays for the slot on every pixel**, also where a surface names no look: 0.06 ms. It was 0.10 ms while the shader copied the row of the look for each pixel; it now reads a setting from the table where it uses it, which is cheaper under the sun and dearer for each lamp.
- **The rim and the outline** (REQ-RND-146, REQ-RND-145) come after this. The outline group of a thing has no room in the G-buffer either. It gets a mask of one byte a pixel, drawn in a pass of its own for outlined things only and made only while a thing is outlined: about 3.7 MB at 2560 × 1440. Expected on the middle and top levels: under 0.1 ms for eight racers with their karts, beside the pass that draws the line. The lowest level draws no outline until a device is measured; a hull drawn larger remains possible there without this mask.
- **A rough surface keeps its faint highlight in a dark band** unless its look has `highlight`: on a matte grey ball the band between the cosines 0 and 0.5 rises by 4 % towards the light. With `highlight` the edge takes the place of that highlight, and a `level` of 0 leaves the band flat.
- **A highlight with an edge is round or stretched along the horizon.** A square or split one, and a direction of the stretch that follows the surface, need a direction on the surface, which the pass that lights all pixels at once does not have.
- **The outline of a banded thing is lighter on its dark side**, as without a look: the mirrored sky rises by up to a third at a grazing angle.
- **A name is not given back.** A renderer that sees more than 15 names in its life, as an editor may, leaves the later ones out with a message in the log.
- `flat_bounce` of the design is not built yet. Lit text has the look of materials that name none.
