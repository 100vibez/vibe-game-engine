# Image-Based Lighting

The sky lights every object. Rough surfaces receive a soft, even light, and smooth ones reflect the sky. For indoor lighting, compare [indirect light](https://github.com/100vibez/vibe-game-engine/blob/develop/docs/rendering/feature-matrix.md#ambient-and-indirect-light) and [reflections](https://github.com/100vibez/vibe-game-engine/blob/develop/docs/rendering/feature-matrix.md#reflections) in the Feature Matrix.

## How it works

The GPU draws the sky into cube maps when the game starts, and again when the sky changes:

| Texture | Size | Used for |
|---|---|---|
| Sky | 256 × 256 per face, or up to 1024 × 1024 for a picture | The background of a picture, and the maps below |
| Sky seen from the ground | 192 × 108, by latitude and longitude, more rows near the horizon | The background of the sky without a picture ([ADR-0074](../decisions/ADR-0074-a-table-of-the-sky-seen-from-the-ground.md)) |
| Light on matt surfaces | 32 × 32 per face | Diffuse light from all directions |
| Mirrored sky | 256 × 256 per face, 5 levels | Reflections. Higher levels are blurrier, for rougher surfaces |
| BRDF lookup table | 256 × 256 | How much of the reflection reaches the camera |

This is the split-sum approximation. The map for matt surfaces stores the average incoming light weighted by angle, so a white matte surface is about as bright as the sky that lights it.

Occlusion maps and SSAO dim this light. Shadow maps do not.

## Indirect light

With `IndirectLight::SkyOnly`, the sky lights every surface as if it stood in the open, also inside of buildings. Set `indirect_light` to `IndirectLight::Probes` to change that:

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::renderer::IndirectLight;

let mut config = RenderConfig::default();
config.indirect_light = IndirectLight::Probes;
```

The engine then places a grid of probes in the scene. Each measures with rays how much light arrives at its place: from the sky, and from surfaces that lamps or the sun light. Closed rooms are dark without lamps, light comes in through windows, and a red wall colours the floor next to it.

A surface takes its light from the eight probes around it, each as far as it is close and sees the surface (DDGI, Majercik et al. 2019; [ADR-0097](../decisions/ADR-0097-every-probe-of-the-cell-counts.md)). A probe that sees the surface outweighs every one that does not, so the light from the far side of a wall or a floor does not come through where a probe on this side sees the surface.

- When a lamp changes, the indirect light follows [evenly, in small steps](#how-fast-bounced-light-changes). When nothing changes, the probes rest and cost almost nothing.
- When still objects appear, disappear or change, for example while the models of a level are still loading, every probe begins anew at its next measurement: it is moved out of walls in the scene as it is now and measures its light again, with the same rays as if the scene had been there from the first frame. The light of a scene at rest is therefore the same however fast and in whatever order its content arrived ([ADR-0138](../decisions/ADR-0138-probes-begin-anew-when-the-scene-changes.md)). A change of the light alone keeps what the probes measured.
- Objects that move receive this light, but do not block or reflect it.
- Walls need a thickness. Light can pass through single sheets and through walls that are much thinner than the distance between probes.
- A probe inside a wall is moved out through the nearest face it sees from inside, as in DDGI (Majercik et al. 2021), or not used when that is too far. Layers of probes lie at whole multiples of their distance, so one lies at height 0, where most floors have their top: a probe that lies on a face is moved out along its normal, to the side the face shows ([ADR-0107](../decisions/ADR-0107-a-probe-on-a-face-is-moved-out-through-it.md)). The thin floor of a new scene of the editor, with nothing under it, is therefore as even as under the sky alone.
- A floor much thinner than the distance between probes, with open space under it, whose top lies between two layers, lets a little of the dark below through at the foot of walls: with its top 0.3 m above a layer, the foot of a wall gets about 14 % less light than under the sky alone, 1.25 m above a layer about 4 %. Make such floors thicker.
- `AmbientLight` is added on top. Set its intensity to 0 when rooms should be dark.

A scene that needs more than 4096 probes 2.5 m apart gets a grid of 22 × 8 × 22 probes, 52.5 m wide and 17.5 m high, that moves with the view ([ADR-0100](../decisions/ADR-0100-a-probe-grid-follows-the-view-into-the-scene.md)):

- While the camera is in the scene, the grid stays around it, whichever way it looks, as in DDGI (Majercik et al. 2021).
- A camera high above the scene, or an orthographic camera, which can stand far behind what it shows, gets the grid where its view comes down into the scene. Orbiting around a point keeps the grid still.
- The grid always covers as much of the scene as it can: all of its height when the scene is flatter than the grid, as the floor of a new scene of the editor is, so the ground keeps its light from the probes from any height.
- The grid moves in whole cells, once the view is more than a cell away. Only the probes of the cells that come in are measured anew; the others keep what they measured.

Such a scene also has probes at the surfaces around the camera, so that a room is lit by the light of its place at every distance ([REQ-RND-110](../requirements/rendering/REQ-RND-110.md), [ADR-0191](../decisions/ADR-0191-probes-at-the-surfaces-around-the-camera.md)):

- They are about 1 m apart near the camera and farther apart with the distance, but in a room not farther than about a third of its width, or 1 m. There is nothing to set.
- They share 7,744 probes with the volumes placed by hand, which count first. A scene that needs more, such as a town of covered streets, gets wider cells in its far rooms.
- When the camera comes to a new place, most of it has its light at once. The probes rest after about 1,000 to 1,500 frames.
- They take 54 MB of the memory of the GPU, and 0.3 to 0.5 ms of a frame at 2560 × 1440 on an Apple M5.

### How fast bounced light changes

What the probes know can change at once, for example when a lamp is switched. The picture goes towards it in small steps, so that no part of it jumps ([REQ-RND-105](../requirements/rendering/REQ-RND-105.md), [ADR-0184](../decisions/ADR-0184-bounced-light-changes-in-small-steps.md)). `SceneBouncedLight` on an entity of the scene sets the largest step:

```json
"SceneBouncedLight": { "largest_step": 2.0, "rounds_before_picture": 40 }
```

`largest_step` is the most that bounced light may change a part of the picture in one frame, in steps of the 255 between black and white. **Smaller steps are seen less, and the light arrives later.** Set it higher where a lamp that a player switches should light the room faster. With 0, the picture shows at once what was measured. By default, 90 % of the light of a lamp has arrived after 1.2 to 2 seconds at 60 frames a second or more, and later at fewer.

Light that falls straight from a lamp is not part of this: it changes at once.

The first scene of a program, and one that a game changes to with `Scenes::change_to_in_background`, is shown when its light has been measured, so its first picture already has it. `Scenes::change_to` and `Scenes::load` do not wait, and the first pictures after them can step. `rounds_before_picture` says how often each probe measures it before that, for at most 2 seconds. With fewer rounds the scene is shown sooner, and its light is less exact in the first pictures. Until then the player sees the last picture of the old scene with the menus over it, or an empty picture when the game starts. The Viewport of the editor does not wait.

### Surfaces that glow

A surface with an `emissive` colour lights its surroundings through the probes with the light that it gives off, whatever its size ([REQ-RND-102](../requirements/rendering/REQ-RND-102.md), [ADR-0181](../decisions/ADR-0181-probes-look-at-glowing-surfaces.md)). An object counts with one colour, the mean of its picture.

**A lamp and its bulb are one light.** Most scenes have a lamp and a small glowing body where it is. The probes count the lamp and leave out the body while the lamp is lit. Which body belongs to which lamp is decided in this order:

1. What the author says: `GlowOfLamp` on the glowing entity.
2. The scene tree: the body is above or below one lamp, or both have the same parent, which holds no other lamp. The lamp has to be within 0.3 m of the body, or within the body's own length.
3. Nearness: the body is at most 0.6 m long and the lamp is within 0.3 m of its surface. A lamp takes one body, the nearest one.

A lamp with a larger `radius` may be farther away, and its body may be larger. The Inspector says for each glowing body whose light it is and why, and the Environment pane lists the bodies of all lamps.

The rule can be wrong in two ways:

| What is wrong | What is seen | How to set it right |
|---|---|---|
| A candle stands beside a lamp that has no body of its own, and is taken for its bulb | The light of the candle is missing from the walls | `"GlowOfLamp": { "lamp": null }` on the candle: it is a light of its own |
| A lamp has two bulbs, and only one is left out | The room is too bright | `"GlowOfLamp": { "lamp": "<id of the lamp>" }` on both bulbs |

Only the brightness depends on this rule. The light is steady either way.

### Volumes of probes

The grid of a scene has at most 4096 probes. A room gets the spacing of the whole scene: in a scene 40 m long, about 2 m. Light through a window then fills about one cell instead of falling off from the window, and a ceiling thinner than the spacing lets some of the sky above it through along its edges. A `ProbeVolume` gives the room probes of its own, closer together:

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::renderer::ProbeVolume;

let mut scene = SceneDocument::new("Room");
// A room of 10 × 3.5 × 10 m, with its floor at y = 0, and a probe every 0.75 m.
let room = ProbeVolume::new(10.0, 3.5, 10.0).with_spacing(0.75);
scene
    .spawn("Room Probes")
    .position(0.0, 1.75, 0.0)
    .component("ProbeVolume", &room)
    .build();
```

- **Make the box the inside of the room.** Its middle is the entity's position. The entity's scale multiplies its size; its rotation is not used. Inside the box, the volume's light counts fully, also on the floor, the walls and the ceiling, which lie on its faces. Outside, it fades into the grid's light over one spacing ([ADR-0119](../decisions/ADR-0119-volumes-of-probes.md)).
- **Where volumes overlap**, the densest counts first, then the smallest, and the grid takes what they leave (Majercik et al. 2021).
- **Spacing** from 0.25 m to 2.5 m. A volume has one layer of probes more than its box on each side: 10 × 3.5 × 10 m at 0.75 m takes 17 × 8 × 17 = 2312 probes. One that would need more than 4096 gets a larger spacing.
- **Cost.** A probe takes 10 KB, with the copy that the picture passes from and the shown light: the Room's volume takes 31 MB, in steps of 1024 probes. A pixel inside a volume reads eight probes, as with the grid alone; one in the band at its border reads sixteen. With deferred lighting, a pass before it reads the probes, volumes and grid, at every second pixel in each direction, and brings their light to each pixel. In the demo's Room at 2560 × 1440 on an Apple M5, a frame is 0.3 to 0.5 ms faster with the volume than without it. A scene without a volume costs nothing more. With forward lighting, and for transparent objects, the volumes are read in the surface shader, which costs more. Measuring takes 1024 probes in a frame, those of the volumes first, nearest the camera first, then those of the grid. A scene with volumes therefore rests later: the Room after 840 frames, not 560.
- **At most 8 volumes and 4096 of their probes** are read: the volumes nearest the camera. A change of a volume makes every probe begin anew.
- **Walls still need a thickness**, now relative to the volume's spacing. A box that reaches through a thin wall into the next room brings that room's light into the band at its border.

## Reflection probes

Smooth surfaces mirror the sky, also indoors, where the light probes only make it darker. A `ReflectionProbe` makes the smooth surfaces in its box mirror what is seen from the middle of the box instead: the walls, the furniture and the lamps of a room.

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::renderer::ReflectionProbe;

let mut scene = SceneDocument::new("Room");
// A room of 10 × 3.5 × 10 m, with its floor at y = 0.
let room = ReflectionProbe::new(10.0, 3.5, 10.0).with_border(0.5);
scene
    .spawn("Room Reflections")
    .position(0.0, 1.75, 0.0)
    .component("ReflectionProbe", &room)
    .build();
```

- **Make the box the inside of the room.** Its middle is the entity's position; the entity's scale multiplies its size, its rotation is not used. A reflection is placed as if what it shows stood on the faces of the box (Lagarde and Zanuttini 2012), so walls, floor and ceiling are mirrored where they are, and things in the middle of the room are mirrored as if they stood on a wall.
- **The border** is the width around the box over which its reflections fade into the next box or the sky. Where boxes overlap, the smaller one counts first.
- **When it is drawn.** A probe is drawn from its middle, side by side over six frames, and read in the seventh. It is drawn again when still objects, the colour of a surface, a light or the sky change, and with light probes on once more two seconds later, when their light has settled. While nothing changes it costs one more texture read for each lit pixel. A new probe is drawn twice, so that mirrors in it show the room.
- **What it shows:** still objects that are solid or have holes, lit as the picture is, and the sky behind them. Moving and transparent objects are not in it.
- **Size.** 128 × 128 texels per side, with five levels for the roughness of the mirror: 1 MB for each probe, and 1.1 MB for drawing them. At most 16 are read at once, those nearest the camera.
- **Reflections on the screen** replace the probe where their rays hit something in the picture.

A scene without a probe is drawn exactly as before ([ADR-0095](../decisions/ADR-0095-reflection-probes.md)).

## The sky

Without a `Skybox`, or with one without a picture, the sky is that of a clear day, lit by the sun of the scene: the first directional light ([Light Units and Exposure](light-units.md#the-sky)). An HDR picture of all directions (equirectangular, `.hdr`) gives a real one, and lights the scene with it:

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::renderer::Skybox;

let mut scene = SceneDocument::new("Sky");
let sky = Skybox::from_picture("assets/skies/evening.hdr")
    .with_rotation(90.0)  // degrees, to the left
    .with_intensity(0.5);
scene.spawn("Sky").component("Skybox", &sky).build();
```

The middle of the picture is in the direction of -Z. See [sky calibration](light-units.md#the-sky) for how `intensity` and `illuminance` affect the picture and its light.

The path is read against the [asset root](basics.md#where-files-are-read-from). In a game, frames continue while the [picture loads in the background](basics.md#whether-an-asset-is-loaded). If the picture cannot be loaded, the log says so and the sky of a clear day is used.

## The colour of the ground

The picture of the sky has no ground of the scene in its lower half: it is sky again, or the dark that a photograph has below its horizon. A matt face that looks down takes all of its sky light from that half, and a wall half of it. So the underside of a rock or a ledge can be near black beside ground that lies in full light.

`AmbientGround` on an entity of the scene states the colour of the ground: the share of the light that it sends back, in linear RGB, each part from 0 to 1.

```json
"AmbientGround": { "color": [0.25, 0.2, 0.15] }
```

A matt face then receives, in the place of the lower half of the sky, this colour times the light that falls on level ground in the open: the light of the sky from above, the ambient light and the directional lights. A face that looks straight down gets all of it, a wall half, and a face that looks straight up none, so floors and level water keep their light ([REQ-RND-168](../requirements/rendering/REQ-RND-168.md) has the rule). The light follows the sun and the sky of each frame.

In code it is a resource, as the other settings of a scene are:

```rust,no_run
use vibe_engine::prelude::*;

let mut scene = SceneDocument::new("Gorge");
let dry_earth = AmbientGround::new(Vec3::new(0.25, 0.2, 0.15));
scene
    .spawn("Environment")
    .component("AmbientGround", &dry_earth)
    .build();
```

- **It is off unless a scene states it.** A scene without it is lit exactly as before.
- **One colour for the whole ground.** It is not light that bounces between surfaces: a red wall does not colour the floor beside it, and a terrain does not send up its own colours.
- **No shadow falls on this ground.** It is lit as level ground in the open, also under a roof or in a gorge. Choose a darker colour for a scene that lies in shade.
- **Not with `IndirectLight::Probes`.** There the probes measure the light, and the setting is not read.
- Reflections, the fog and the picture of the sky do not change.

## Limits

- A sun in the picture lights surfaces, but casts no shadow. Add a `DirectionalLight` in the same direction if it should, and use a picture without its sun.
- Only `.hdr` files are tested. Cube maps in six files cannot be used.
- A reflection probe's box is aligned with the axes of the world. A box that reaches through a wall shows the next room. The editor does not draw the boxes yet.
- A reflection probe far from the camera gets no shadows of the sun: they are drawn around the camera.
- A volume of probes is aligned with the axes of the world, and the editor does not draw its box yet.
- The probes at the surfaces of a large scene are found from where the camera is. A small bright window far away leaves the walls of its room a little blotchy.
