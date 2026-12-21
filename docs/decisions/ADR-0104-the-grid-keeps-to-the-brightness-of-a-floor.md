# ADR-0104: On a floor at its height, the grid keeps to the floor's brightness

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#876) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-EDITOR-180 (criterion 8), REQ-EDITOR-071. Issue #853 |

## Context

Checked on `develop` at edbcc238:

- The grid (`crates/vibe-editor/src/grid.rs`, `shaders/grid.wgsl`, ADR-0071) is one full-screen pass over the engine's finished picture. It writes the depth of the point it shows and is tested against a depth of the scene that the editor draws for it (`SceneRenderer::draw_depth`). Its lines are a light grey of linear 0.8 laid over the picture with an opacity of 0.24 (a line of every metre) and 0.42 (every ten metres), premultiplied.
- Since #817 (pull request #829) the grid counts as a little nearer than it is, 0.2 % of the distance in perspective and 2 millimetres in orthographic projection, so that a floor whose top lies in its plane does not hide it.
- The floor of a new scene (#823, REQ-EDITOR-097) is a slab 0.1 m thick with its top at 0, of a matte grey of albedo 0.3. The demo's floors have their tops at 0 too: the Courtyard's ground and the Room's floorboards exactly, the paving of the passage 4 millimetres above.

Measured with `req_editor_180_lines_on_a_floor_keep_to_its_brightness` before this change (the largest change of a pixel near a line as a share of its brightness, summed over red, green and blue): 0.14 on the floor of a new scene, 0.49 on a floor of albedo 0.12 (about as bright in the picture as the Courtyard's cobbles in the sun), 2.3 in the start view and 3.0 in the Top view on one of albedo 0.02 (about as dark as the Room's floorboards). In the real editor the grid drew bright lines across the Room's floor and the Courtyard, and a checkerboard on the paving in the Top view (issue #853).

## Research

How shipped editors treat a grid that lies in a floor, read in the sources of two open editors and in the reports of users of the commercial ones:

- **A plain depth test.** The open source editor of one engine draws its grid as a mesh with an unshaded material that is depth tested like any other: a floor at its height hides it or fights with it. It fades the grid with the distance from the camera (`smoothstep(0.02, 0.3, 1 - distance / size)`) and with a grazing view (`smoothstep(0.05, 0.2, |cos|)` of the angle between the view and the plane's normal). Users of the commercial editors report the same fight between the grid and a mesh at the origin, and the advice is to move the floor a little below the grid.
- **Faint layers with growing depth offsets.** An open source modelling suite draws its grid several times, each with a slightly larger negative depth offset and a lower opacity (1, 0.5, 0.25, 0.125 of the first): "the slight negative z-offset makes the grid 'ghost' over geometry on the same plane, while the offset range determines how much fade-in there is" (its overlay grid shader). Over empty space all layers add up; on a floor in the plane only the nearest, faintest layers pass.
- **Switches.** All have a toolbar switch for the grid, and some a setting of its opacity (the suite's developers point to it when the grid is "too intrusive"). This editor has the switch (REQ-EDITOR-071, criterion 8).
- **Perception.** A line is seen by its contrast with what lies under it, and the contrast that is seen is a ratio, nearly constant over a wide range of brightness (Weber's law; the luminance contrast of a line on a background). A fixed amount of light added is a weak contrast on a light floor and a strong one on a dark floor, which is what #853 shows.
- **Fading where a drawing meets the scene.** Soft particles read the depth of the scene and fade with the distance between the particle and the surface behind it (Lorach, "Soft Particles", NVIDIA, 2007).

## Options considered

### 1. Hide the grid behind a floor at its height

Take the lift of #817 back, or test against the floor without it.

- What one open editor does, and the grid no longer stands on the level.
- The grid is lost on the plain floor of a new scene, where it is the guide; with no margin it fights with the floor and breaks into dashes.

### 2. A much lower opacity on any surface at its height

Draw the grid faintly where the scene has a surface in its plane, as the layered offsets of the modelling suite do.

- The rule of the suite, and simple: one weight from the depth.
- It is as faint on the plain floor of a new scene, where it has to stay as visible as before (issue #853), and still adds the same light to a dark floor and a light one, only less of it.

### 3. Keep the lines' contrast relative to the surface's brightness, with a floor of visibility

On a surface at the grid's height, the lines multiply the surface's light by most of what they do to a surface as bright as the floor of a new scene in the sun, and a fifth of their opacity is laid over it as over empty space; the axes are laid over it in their colours at 85 % of their opacity. Over empty space the grid is laid over the picture as before. The weight between the two goes with how far below the plane the surface lies, as for soft particles.

- On the floor of a new scene the lines are as before, and on any other surface they have much the same contrast: faint on dark floors, never bright lines across a level, and still readable as a thin guide, with axes that read as X, Y and Z on any floor.
- No mesh has to be known as the new scene's floor: the depth and the brightness decide.
- Two passes of the grid: one only where there is a surface, which discards the other pixels before the lines are worked out, and one everywhere; the depth is read in the shader as well as tested, so the pass has it read-only. A line on a surface brighter than the new scene's floor is a little stronger than over empty space.
- The first version multiplied alone, lines and axes. The maintainer found the lines on the Room's floorboards almost invisible and the blue Z axis a dark line there: hence the laid fifth and the axes in their colours, chosen by looking at the Room and the Courtyard's Top view at 1x.

### 4. Lower the contrast by the texture under the line

Fade the lines where the surface's picture varies, so that they give way to cobbles and boards, as a pattern masks another.

- Would treat a light textured floor as a dark one.
- Needs a copy of the picture to read, and a measure of the texture around each pixel that is a guess; it does not explain the dark floor of the Room, whose lines are bright because it is dark.

## Decision

**Option 3.** In `grid.wgsl` the pass `fs_multiply` multiplies the picture by `((1 - a) + 0.8 c / 0.33) / (1 - 0.2 a)` (with `c` the premultiplied colour of the lines where no axis covers them and `a` their opacity) through a blending that doubles the shader's colour. Then `fs_over` lays over it the axes at 85 % and the lines at 20 % of their opacity on a surface, and the whole grid over empty space, as before. The two together do to a surface of brightness 0.33 what the grid laid over empty space does. A surface up to 5 centimetres below the plane counts as lying in it, one 25 centimetres or more below as empty space, with a smooth step between. The reference brightness 0.33 is that of the floor of a new scene in the sun: there the lines change the picture as much as before (64 levels at most and 26 at the faintest line measured; before, 66 and 24). On a floor of albedo 0.02 they change a pixel by 96 levels at most (before 260) and by 39 at the faintest line; in the real editor, the 99th percentile of their change over the Room's floorboards went from 221 levels to 84, and over the Courtyard's cobbles in the start view from 126 and 78 to 44 and 36. The fade with the distance and a grazing view is the grid's turning into its average colour near the horizon (ADR-0071), which stays.

## Consequences

- REQ-EDITOR-180 has criterion 8; its tests measure the floor of a new scene, floors as dark as the demo's, a floor below the plane, empty space and the colours of the axes on red-brown boards, in the start view and the Top view.
- `GridRenderer` has two pipelines and binds the depth of the scene; `ViewportTarget` gives it the depth when it makes the textures, and the grid's pass has the depth read-only.
- A setting of the grid's opacity, which some shipped editors have, is not part of this change.
