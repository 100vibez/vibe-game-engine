# REQ-RND-093: Level water reflects the scene above it

| Field | Value |
|---|---|
| ID | REQ-RND-093 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issues #1323 and #1374 |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-scene` |

## Requirement

An opaque horizontal water surface marked in a scene SHALL mirror the sky and the solid scene above its level, including moving objects whose direct image is outside the camera view.

## Rationale

A screen search loses the image of the shore when a player looks down. One view from a fixed reflection probe cannot place the image of both a nearby lamp and a distant building correctly as the player walks.

## Acceptance criteria

1. A game or scene can mark one opaque horizontal water mesh and set the strength of gentle ripples. Of a mesh with more parts the water is what is level and at the height of the first level part. That is the same for every view, whatever it sees of the mesh, and it is decided again when the mesh is turned. Everything else of it is an ordinary surface. Zero strength gives a flat mirror. The ripples are at the time of the world in the picture (REQ-CORE-035, criterion 5), not at the time of the program. With unchanged settings, the same time gives the same phase of the ripples. When the clock of the world is stopped, the picture goes on to the time of that clock, which it reaches within one fixed step, and the ripples stand from then on. In a world without that clock, or without the fixed step, the ripples stand.
2. Reflections follow camera and object motion and the water height. A submerged object does not hide a source above water in its reflected image. A solid surface in front of the water retains its ordinary picture.
3. The reflection shows a bright source and distant architecture under a night sky, and white walls with the shadows of the sun under a daylight sky. A source may be outside the direct view. The mirror works with screen-space reflections disabled.
4. A scene without marked water, or with the water wholly outside the viewing frustum, records no reflected draws. Neither does one where solid things have hidden the water, and the room of 3 m over it and beside it, for four frames. A thing that hides the water alone saves nothing. When such water comes into the picture, its mirrored view is there at most four frames later, and until then it mirrors the sky and the reflection probes. After a jump of the camera the view is there at once, also when a second jump goes back. In a view with perspective where only a part of the picture has water, only what this part can show is drawn, and no pixel of the picture changes by that. An orthographic view draws all that stands over the whole picture. So does a view with a very wide lens, from where the angle of its corner and twice the tilt of the steepest ripple reach 1.5 radians together: at 16:9 from a vertical angle of 150° with ripples of 2, 156° with 1 and 163° with none. There the mirror draws more than it has to. The main view retains ownership of its temporal history and shadow maps.
5. The water's own colour, the base colour of its material, is lit by the light that reaches the water: the sun and lamps with their shadows, the sky and the light that bounces, with the look that the material names (REQ-RND-144). The shadow of a wide lamp is as soft on the water as on the ground beside it, also where rays find it. It passes through the exposure as every other surface does. Seen from above, it is within a tenth of what the same material adds to matt ground. Without light it adds nothing.
6. The water is lit once. A shiny surface beside it that takes its reflections from the picture mirrors the finished water, with what the water itself mirrors. What is blended over the picture, as glass, sprites and smoke are, takes as much light from the water behind it as from a wall there ([ADR-0231](../../decisions/ADR-0231-level-water-is-lit-once-before-the-reflections.md)). A camera below the surface sees the scene as it is without the mark, and no broken pixels. A look under water is not part of this requirement.
7. The mirrored view has less in it than the view of the camera, since its picture has half the height. With `WaterReflection::MirroredView` each thing is one level of detail coarser (REQ-RND-155) than the camera shows it, and with `CoarseMirroredView` two, but never past the last level that has a mesh. What fills fewer than 2 pixels of the mirrored picture from side to side, or 4 with the coarse one, is left out, unless it sends out light. What the camera does not draw for its size is not mirrored. Where the project draws the finest level of everything, the mirror does so, too.

## Verification

Run the `req_rnd_093` cases in the engine's `render_features` tests. Compare shore and chasm images with the full-size mirrored-geometry reference, and report completed-frame cost with the mirror on and off at 1440p. [ADR-0173](../../decisions/ADR-0173-level-water-mirror.md) records the trial and the rendering limits.
