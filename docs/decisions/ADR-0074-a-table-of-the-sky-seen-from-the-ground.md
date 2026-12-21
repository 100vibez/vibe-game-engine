# ADR-0074: The background shows the sky without a picture from a table with more rows near the horizon; the cube map keeps lighting the surfaces

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#786) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-RND-056, REQ-RND-054. Issue #769, found in #746 (pull request #754) and #756 (pull request #768) |

## Context

Checked on `develop` at f864ba05:

- The sky without a picture is drawn from the model of Hillaire (2020), seen from 10 m above the ground (REQ-RND-054), into a cube map of 256 texels per side, once for each sun, exposure and intensity (`sky/maps.rs`, `sky_maps.wgsl`, `atmosphere.wgsl`). Smaller levels of it are filtered into the light on matt surfaces (32 per side) and into the mirrored sky (256 per side, five levels) for image-based light and reflections.
- The background (`skybox_pass.rs`, `skybox.wgsl`) reads the level 0 of that cube map in each pixel, and adds the disc of the sun on top.
- At the middle of a side face, a texel of the cube map spans 0.45 degrees (0.32 at its edges). The change from the haze of the horizon to the ground below it happens within about half a degree: from 10 m the horizon of the ground lies 0.1 degrees below the horizontal, the ground at the horizon keeps about half its light, the ground half a degree below nine tenths (REQ-RND-054). The texel above the horizontal and the one below are blended over the whole band.
- Since #768 a floor that reaches the horizon fades into the haze of the air (REQ-RND-055). A flat floor ends at the horizontal. There the background shows a blend of the bright haze just above the horizon and the darker ground of the sky below it: a thin darker line between the floor and the sky (screenshots in #768).

## Research

Sources read: Hillaire 2020, "A Scalable and Production Ready Sky and Atmosphere Rendering Technique" (EGSR 2020), sections 5.1, 5.3 and 7 and table 2, and the code its author published with it (`RenderSkyCommon.hlsl`, `RenderSkyRayMarching.hlsl`).

- **Section 5.3, the sky-view table.** "For a given point of view, we propose to render the distant sky into a latitude/longitude texture, oriented with respect to the camera local up vector on the planet's ground for the horizon to always be a horizontal line within it." The upper half holds the sky, the lower half the ground, the horizon in the middle. The latitude *l* is mapped non-linearly, "to compress more texels near the horizon": v = 0.5 + 0.5 sign(*l*) √(|*l*| / (π/2)).
- **The sun's disc** "is not rendered as part of that texture because of the low resolution and the non linear mapping. It is composited after applying the Sky-View LUT."
- **Size and cost** (table 2): 200 × 100 texels and 30 steps, 0.05 ms on a GTX 1080; 96 × 50 and 8 steps, 0.27 ms on an iPhone 6s. The table is drawn in every frame, from the camera's place.
- **The published code** uses 192 × 108 texels and 30 steps, with a variable number of steps. Its longitude is the angle between the view and the sun, both projected on the horizontal plane, from 0 to 180 degrees: the sky is symmetric about the vertical plane through the sun. It is mapped as u = √(0.5 − 0.5 cos φ), more texels towards the sun, where the light scattered by aerosols changes fastest. The latitude is split at the horizon of the ground seen from the viewer's height, not at the horizontal: above it the angle from the zenith to that horizon, below it the angle from there to the nadir, each mapped by the square root of its part. Rows are placed at the middles of the texels, so that the zenith and the nadir are not blended across the edge of the texture. The ground is left out of this table (`ground = false`): the ray stops at the ground, but the ground adds no light of its own.
- **Viewed from space** (section 7) the table wastes texels on empty space, and the code marches each pixel instead.
- **Reflections and the image-based light** are not drawn from this table in the paper: it is a table of the view. Section 5.5 names "reflection cube maps captured in real time" as a separate consumer of the tables of the air.

With 108 rows, the middles of the rows nearest the horizon lie 0.008, 0.07, 0.20, 0.39 and 0.64 degrees from it, on either side. The band of half a degree below the horizon is drawn over four rows, the brightening of the haze above it over as many.

## Options considered

### 1. How the background gets the sky

1. **A table of the sky seen from the ground**, as section 5.3: latitude and longitude around the viewer, the longitude measured from the sun, rows closer together near the horizon. Read with one filtered sample per pixel of the background, as the cube map is.
2. **A larger cube map.** A cube map of 1024 per side has 0.11 degrees per texel at the horizon, still wider than the 0.03 degrees needed to put the horizon of the ground between rows, at sixteen times the texels to draw and keep, most of them for the smooth sky away from the horizon.
3. **A march for each pixel of the background.** Exact, and 40 steps in each pixel of the sky in every frame: at 2560 × 1440 about four million samples of the tables per frame, against 21,000 texels for the table each time the sun changes.
4. **A table in world directions** (longitude around the vertical axis, 360 degrees) with the same rows. The background would not need the sun, but the table needs twice the columns for the same detail near the sun.

### 2. When the table is drawn, and from where

1. **With the cube map, from the viewer of the sky at 10 m**: each time the sun, the exposure or the intensity changes. The sky stays the same model as now (REQ-RND-054), and a still sun costs nothing per frame.
2. **In every frame, from the camera's height**, as the paper does. The sky would then be seen from the height of the camera, as the air in front of the surfaces already is (ADR-0072). It costs a drawing of the table in every frame, also on the software driver of the tests, and the cube map for the light would still be drawn from 10 m.

### 3. The size

1. **192 × 108, as the published code.** Each row of the latitude is a quarter of a degree or less within one degree of the horizon. Near the zenith a row spans 3.4 degrees, where the sky changes slowly.
2. **Larger.** The table is drawn only when the sun changes, so a larger one costs little; but the test of REQ-RND-056 decides whether the size suffices, and a larger table is only taken if it does not.

### 4. The ground in the table

1. **Kept**, lit by the sun and the sky as REQ-RND-054 has it. The background shows it where nothing of the scene covers it.
2. **Left out**, as the published code. The background below the horizon would show only the air in front of the ground, darker than any floor.

### 5. What lights the surfaces and what they mirror

1. **The cube map, unchanged**, drawn from the model directly. The table is for the view only, as in the paper. A mirror that reflects the horizon shows it at 0.45 degrees per texel, as it does now; rough mirrors and matt surfaces read filtered levels, much coarser than that.
2. **The cube map drawn from the table.** Each texel a lookup in place of a march: the change of a sun would cost less. The light on every surface would change a little, and the horizon in a smooth mirror would be no sharper.

### 6. The sun's disc

The disc stays analytic in the background, after the table, as section 5.3 says and as the background already does.

## Decision

Option 1 for each.

- **The table** (`SkyMaps`, `sky_table.wgsl`): 192 × 108 texels of half floats, drawn by `fs_table` of `sky_maps.wgsl` with the same `sky_light` as the cube map, after it, when the sky is the sky without a picture and has a sun. Its longitude is measured from the sun's direction, u = √(0.5 − 0.5 cos φ). Its latitude is split at the horizon of the ground seen from 10 m, 0.1016 degrees below the horizontal, and each half is mapped by the square root of the angle from the horizon. Rows and columns lie at the middles of the texels.
- **The background** reads the table when its sky is the sky of the air (it has a sun), and the cube map otherwise: a picture, the same light everywhere, a sky without a sun. `PassResources::sky_table` gives it the table.
- **The cube map** and the maps filtered from it are drawn and used as before.

## Consequences

- The background has rows of 0.008 to 0.4 degrees within half a degree of the horizon, in place of one texel of 0.45 degrees. The floor of a scene meets the sky above the horizon of the ground, where the table holds the haze and no ground: the darker line is gone.
- No picture of a surface changes: the light and the reflections come from the same cube map as before.
- The sky that a smooth mirror reflects is still the cube map's: its horizon is softer than that of the background.
- The sky on screen is still seen from 10 m, while the air in front of the surfaces is seen from the camera (ADR-0072). Next to a floor the difference does not show: the floor covers everything below the horizontal, and the sky just above it is nearly the same from 2 m and from 10 m.
- A camera high above the ground sees the horizon of the ground lower than the table puts it. That was so with the cube map too, which is also drawn from 10 m.
- Counts of the benchmark: one texture, one pipeline and one draw more in the first frame where the sky without a picture is drawn, and one binding more in the background; nothing more per frame after it.
- Measured against the model (REQ-RND-056): within a degree of the horizontal every row of the sky within 0.5 % in luminance and 0.003 in colour, where the cube map was off by up to 5.6 % and 0.11; a floor that reaches 200 km meets the sky with a dip of 0.15 % at most, where the cube map drew a line 1.0 % darker. Away from the horizon the background changes by 0.03 to 0.07 % on average against the cube map, at most 1.3 % around the zenith.
- **Cost**, on the M5, a floor of 400 km under the sky at 2560 × 1440, whole frames by the clock, the median of 300 frames, seven runs of each alternating with `develop`: with a still sun 1.54 ms against 1.52 ms, no difference that runs of the same code (1.37 to 2.23 ms) can show; with a sun that moves in every frame, so that all maps of the sky are drawn again in each, 10.03 ms against 9.51 ms, about 0.5 ms more for the table, within runs that vary by 2 ms. The maps of the sky, not the table, are what a moving sun costs.
