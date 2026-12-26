# ADR-0181: Probes look at glowing surfaces, and a lamp and its bulb are one light

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1414 on 2026-12-26 |
| Date | 2026-12-26 |
| Serves | [REQ-RND-102](../requirements/rendering/REQ-RND-102.md), issue #1330, tracker #1353 |

## Context

- A probe sends 96 rays in all directions. A bulb with a radius of 2 cm, 2 m away, covers one part in 40,000 of them. A ray that hits it brings back 40,000 / 96 times too much light for that round, and all other rounds bring back nothing.
- In the first frames of a street at night, the whole picture stepped by 21.6 of 255 through this, and one part of it by 240. With bulbs that give the rays nothing, the picture stepped by 7.3.
- Every lamp of that street also has a glowing body. The probes counted both. The mean of the picture was 108.8 with the bodies and 78.6 without them.

## What others write

- [Physically Based Rendering, 4th edition](https://pbr-book.org/4ed/Light_Sources/Light_Sampling), "Light Sampling", chooses one of many lights by a tree. A node counts by its power, the angle and one over the squared distance, and the distance is never less than half the size of the node.
- The same book, ["Improving Efficiency"](https://pbr-book.org/4ed/Monte_Carlo_Integration/Improving_Efficiency), gives the weights for a light that two ways of choosing rays can find. With the balance heuristic, the weights of both add up to one, so nothing counts twice.
- [Conty Estevez and Kulla (2018)](https://fpsunflower.github.io/ckulla/data/many-lights-hpg2018.pdf) go down such a tree with one random number. They write that a choice of one light is weak close to large groups of lights, and split the group there.

## Options considered

Measured in a closed grey room lit by one body of 60 cd and in the street of the stability tool, on an RTX 2080 SUPER.

| Way | Result |
|---|---|
| **Limit the light of one ray** to 4, 16 or 64 times the mean of the others | The street is as steady as with dark bulbs, but the light is gone: the room goes from .26 to .053, the value without the body. Rejected |
| **Bulbs give the rays nothing** | Steady. A candle, a screen or a neon sign lights nothing, and the author has to mark each one |
| **Look at every body and weigh it** | Right and steady. The cost grows with the number of bodies |
| **Look at bodies through a tree** | Chosen |

## Decision

### Looking at glowing surfaces

**Eight more rays.** In each measurement, a probe sends 8 rays to points on glowing surfaces, beside its 96. The tree over all glowing triangles chooses the triangle, by its light over the squared distance. The angle is left out: the point that is chosen decides it. The point on it is chosen evenly by area.

**Nothing counts twice.** A ray of the 96 can still hit a body. Both ways share the light with the weights of the balance heuristic. A large surface is found by chance rays, a small one by the 8, and there is no size at which one rule ends and another begins.

**The tree is split into compact halves.** Two simpler trees were worse than no tree:

| How the triangle is chosen | Jumps in the first frames | Largest step of the whole picture |
|---|---|---|
| Every body weighed | 164 | .28 |
| Tree, halves by number, largest distance inside a node | 226 | .76 |
| Tree, halves by number, mean distance | 197 | .54 |
| **Tree, compact halves, mean distance** | 172 | .19 |

In the simple trees a node held parts of lamps far from each other, so a near lamp was chosen too seldom.

**An object has one glow**, the mean of its picture.

### A lamp and its body

The probes count the lamp and leave out its body while the lamp is lit. The rule:

1. What the author says with `GlowOfLamp`.
2. The scene tree: the body is above or below one lamp, or beside it below a parent with no other lamp. The lamp is within 0.3 m of the body, or within the body's own length.
3. Nearness: the body is at most 0.6 m long, and the lamp is within 0.3 m of its surface. A lamp takes one body, the nearest.

**The two distances are a choice from the scenes that we have.** In the demo, lamps are 5 to 29.5 cm from the middle of their body. In a second street, no lamp and body are related in the tree at all, so nearness has to decide there:

| Scene | Body below its lamp | One parent with one lamp | Not related |
|---|---|---|---|
| Archive | 14 | 4 | 1, a lever that glows, 2.4 m from a lamp: right |
| Courtyard | 0 | 5 | 0 |
| Room | 0 | 4 | 0 |
| Second street | 0 | 0 | 14 of 14 |

**Which lamp a body belongs to is decided once**, when the body or the lamp appears, so a torch that is carried past a glowing button does not take its light. While a scene is edited, it is decided again. **Whether the body is left out follows the lamp**: a body whose lamp is off gives its light.

**Steadiness does not hang on this rule.** Only the brightness does. The light is steady also where an author forgets a mark, because the probes look at every glowing surface.

## Consequences

**Every size gives the same light.** The room with balls of 2, 5, 10, 20 and 40 cm: the mean of the picture is 157.9 to 159.2 of 255, and it changes by less than 0.06 between two frames.

**It is close to the light that can be computed.** For a closed room of matt walls, the light on each of 3,456 patches follows from the body and from what the patches give each other. The sum over four places against that:

| | Probes 0.5 m apart, by the grid | 0.25 m apart |
|---|---|---|
| Ball, radius 5 cm | +11 % | +5 % |
| Tube, 1 m × 4 cm | +10 % | +6 % |
| Panel, 1 × 1.5 m | +9 % | +4 % |

Half of the rest or more comes from where a surface reads the probes: 0.225 of their distance in front of it, and so nearer to the body. With a volume of probes 0.25 m apart the difference is about half as large. It is the same for shapes that chance rays find and for those that they do not, so it is no light that counts twice.

**Time** of the pass that measures, 2560 × 1440, RTX 2080 SUPER, median, all probes measuring:

| Glowing bodies | Before | Now | More |
|---|---|---|---|
| 0 | .454 ms | .459 ms | .005 |
| 1 | .461 ms | .481 ms | .020 |
| 10 | .479 ms | .494 ms | .015 |
| 100 | .519 ms | .545 ms | .026 |
| 1,000 | .653 ms | .709 ms | .056 |

**With the real brightness of its bulbs the street is as steady.** The public street holds its bulbs at 8,000 cd/m². With the 45,300 cd/m² that the light of their lamps asks for: camera still, 0 jumps, largest step .5, flicker .003; first frames 0, .8, .006. With 140,000 and 240,000 cd/m² on an Apple M5, with ADR-0184: camera still, 0 jumps, .5, .004; a start, 0, .6, .005. While the camera turns, the flicker of the parts is .046 with the brightest bulbs, and .029 with those of 8,000 (ADR-0184 has the table and the time on an Apple M5).

## New public items

`GlowOfLamp`, a component. For the editor: `render::Why`, `render::GlowingEntity`, `SceneRenderer::glowing_entities` and `SceneRenderer::set_edited`. Between the crates: `ObjectTable::leave_out_glow` and `TraceTriangle::glow`.

## Limits

- **The whole glow of a body is left out, whatever the power of its lamp.** A lamp of 1 cd in a body of 60 cd takes 60 cd from the room.
- **A body has one lamp.** With three lamps along one tube, the tube counts again when its own lamp is off and the others are lit.
- A lamp that moves away from its body keeps it, and the body stays dark for the probes.
- **A change of the glow of a material builds the scene of the rays again**, about 40 ms on another thread in the public street. A lamp that is switched builds nothing (#1425).
- **A candle beside a lamp that has no body of its own** is taken for its bulb and loses its bounced light. `GlowOfLamp` with no lamp sets it right.
- **A lamp with two bulbs** leaves out one, and the other counts beside the lamp. `GlowOfLamp` on both sets it right.
- A triangle glows on its front side only, for the probes as in the picture, and as bright from every direction.
- A texture with one bright spot lights the room from the whole surface.
- Very close to a large group of small bodies the choice of one of them is noisy, as Conty Estevez and Kulla describe. Splitting the group is not built.
