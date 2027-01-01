# Shadows

Two settings have to be on: shadows in the renderer's configuration, and `with_shadows(true)` on each light that should cast shadows. The configuration has one setting for the shadows of the sun, `sun_shadows`, and one for those of point and spot lights, `lamp_shadows`. If a directional light casts shadows but `sun_shadows` is `None`, the engine logs a warning.

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::renderer::{
    ContactShadowSettings, ContactShadows, LampShadows, QualityTier, SunShadows,
};

let mut cascades = QualityTier::Ultra.csm_config();
cascades.shadow_distance = 120.0;
let mut config = RenderConfig::default();
config.sun_shadows = SunShadows::Cascades(cascades);
config.lamp_shadows = LampShadows::of(QualityTier::Ultra);
config.contact_shadows = ContactShadows::ScreenSpace(ContactShadowSettings::default());

let sun = DirectionalLight::new(Vec3::new(-0.5, -1.0, -0.3), Vec3::ONE)
    .with_shadows(true)
    .with_shadow_distance(80.0);
```

## Directional lights

Only the first directional light with shadows enabled casts them. Its shadows use cascaded shadow maps: the view is split by distance, and each part gets its own map, so nearby shadows are sharper.

| Tier | Cascades | Map size | Distance | Edge filter |
|---|---|---|---|---|
| `Low` | 1 | 1024 | 50 | 3 × 3 |
| `Medium` | 2 | 2048 | 100 | As wide as the sun makes it, 12 reads |
| `High` | 4 | 2048 | 200 | As wide as the sun makes it, 24 reads |
| `Ultra` | 4 | 4096 | 500 | As wide as the sun makes it, 32 reads |

From `Medium` on, the edge of a shadow is as wide as the half degree of the sun makes it: sharp where a thing touches the ground, and about 1 cm wider for each metre between the two, but never finer than the map can show. `CsmConfig::edge_taps` is the number of reads in a picture with smoothing over time. Without that smoothing there are twice as many, and at most 64 in any case. With 0, the edge has the width of `pcf_kernel_size` everywhere (REQ-RND-173, ADR-0236). A place near the border of a map takes the next map earlier than with the old edge, since a wide edge needs what lies around it.

Shadows end at the tier's distance or at the light's `shadow_distance`, whichever is shorter. The light's default is 50, so raise it with `with_shadow_distance` for larger scenes. `shadow_resolution` and `shadow_bias` on the light have no effect yet.

A camera far from every object, such as a view of the editor from high above, would waste the maps on the air around it. Once the nearest object is further away than the first map reaches, all maps reach that many times further, so that the first one reaches the nearest object and the shadows cover what the view shows, as sharp for its pixels as near the ground. An orthographic view's maps reach at least to the corners of its picture. Neither reaches beyond the camera's far plane (REQ-RND-072, ADR-0117).

The maps lie around the camera, so turning it does not change them. They are kept from frame to frame. A map is drawn again when the camera has moved far enough, when the light turns, or when something in the map changes. If the camera has moved far enough for several maps at once, a frame draws one of them and the others follow in the next frames ([REQ-RND-176](../requirements/rendering/REQ-RND-176.md)). Objects that move are drawn on top of the still ones in every frame, until they stop. Many moving objects therefore cost more than many still ones.

An object throws its shadow from any height. On a GPU without the feature `DEPTH_CLIP_CONTROL`, an object that is more than 100 m closer to the light than the area of a map throws none into it.

## Point and spot lights

A spot light uses one shadow map and a point light uses six, one for each direction. At most 24 maps exist at once, which is enough for four point lights or 24 spot lights. They go to the lights nearest to the camera. The other lights still shine, but without shadows.

Each map is 512 pixels wide on `Low`, 1024 on `Medium` and `High`, and 2048 on `Ultra`.

The renderer keeps each point-light face and spot-light map between submitted frames. A caster that moves, appears, disappears or changes coverage redraws the faces intersecting its old or new bounds. Each affected face draws all its visible casters, including still ones. Moving an excluded object costs its lamp no map draws. A changed projection, exclusion list or slot assignment also redraws the affected layers (REQ-RND-092).

A lamp with zero emitting radius keeps its five-centimetre near plane. For a sized lamp, the near distance is the greater of two values (REQ-RND-091).

- The emitting radius plus a margin, capped at five centimetres. The margin is the greater of 0.1% of the radius and four single-precision steps at the lamp’s largest absolute world coordinate. This clips a matching bulb up to the cap, accounting for rounding of its transformed vertices and clip depths.
- The depth precision bound, `range * 2^-24 * resolution / tan(half map field of view)`. With the forward-Z 32-bit floating-point depth map, the farthest depth step is at most half a texel wide at the far plane. The near plane is kept below the far plane.

For example, at 115 m with a 1024-pixel point map, one texel at the far plane is about 23.4 cm wide. With a 5 cm near plane the far depth step is about 1.6 cm, and with a fixed 1 mm near plane it would be about 78 cm. The precision bound brings the near distance to about 6.7 mm for a very small source at that range. A 0.25 mm radius ember with a 6 m range instead uses a near distance of about 0.35 mm.

A point map clips at the axial depth of each cube face, so blockers between the emitting radius and about √3 times the near distance towards a cube corner can still be missed. A bulb larger than the cap can shadow its own lamp. Use its per-lamp exclusion when appropriate.

## Sized-lamp ray shadows

For one lamp in a deferred scene, `ray_shadows` uses ray queries to cast soft shadows from an emitting sphere of the lamp's radius. The setting is off by default. Choose it in the rendering configuration before creating the device, request shadows on the lamp, and set its radius in metres.

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::renderer::rays::{RayPreference, RayShadowDenoiser};

let mut config = RenderConfig::default();
config.ray_shadows = Some(RayPreference::Auto);
let lamp = PointLight::new(Vec3::ONE, 20.0)
    .with_shadows(true)
    .with_radius(0.05);
```

The default adaptive filter uses one ray per covered receiver and up to four rays in moving penumbrae. On a slower machine, set `config.ray_shadow_denoiser = RayShadowDenoiser::Adaptive` for the one-ray filter. Update the lamp's transform or `radius` while the game runs to move the light or change its size. Both values are read in the current frame, as is the lamp range. An opaque visible ember mesh must fit inside the emitting sphere: a closed mesh that encloses the sphere blocks every ray. Shadow maps clip a matching bulb up to the five-centimetre cap, as described above.

The first sized lamp that receives ordinary shadow maps uses rays for opaque and cut-out deferred surfaces. Other lamps, forward surfaces and transparent surfaces keep their ordinary maps. `Auto` uses ordinary shadow maps if ray queries cannot be selected and logs the reason. When ray shadows are requested with no lamp maps configured, the renderer enables `High` lamp maps for fallback. `RayPreference::Hardware` requires a device whose startup check passes. The ray interval can see blockers much closer to the source than the lamp maps' near plane.

The renderer caches mesh acceleration structures and texture coverage across changes to the object list. A known mesh can be spawned, moved or despawned while the lamp moves. A new mesh appears in the raster picture as soon as its raster asset is ready and joins the ray shadows after its acceleration structure completes asynchronously. During that interval, the new piece throws no shadow from an established traced lamp. During the initial eight-frame transition to rays, the ordinary shadow map can still contribute its shadow. In the 1,000-arrival RTX fixture, each admitted mesh joined the rays in its first raster frame or the next. If a cache limit refuses geometry, its ray shadow stays absent until space becomes available and admission succeeds. An invalid mesh or one that exceeds the limit by itself remains omitted until replaced. The renderer logs a warning identifying the refused entity and piece. The setting stays off by default, and the proposed M5 timing budget remains unmet.

## Contact shadows

Contact shadows add small, dark lines where objects touch, which shadow maps are too coarse to show. The shader follows a short ray from each pixel towards the directional light that casts shadows, and checks whether something visible on screen blocks it.

They only know about objects that are on screen, and only apply to that one directional light.

## Debug views

Use the [debug views](post-processing.md#debug-views) to inspect cascade boundaries and shadow maps. Compare [shadow limits](https://github.com/100vibez/vibe-game-engine/blob/develop/docs/rendering/feature-matrix.md#shadows) for sun and lamp lights.

## Leave an object out of one lamp’s shadow map

Add `ExcludeFromLampShadow` to the root of the object in the Inspector and choose a point or spot light in its **lamp** field. For example, put the component on the bowl and on the pedestal and choose the ember. Both still receive the ember’s light and cast shadows from other lamps and the directional sun. The ember itself can be a child of the bowl.

Each mark names one lamp and covers all model pieces of the entity and its current descendants. Nested marks add up. Moving the bowl under a hand carries its exclusion with it. An empty field has no effect. In a scene the field holds the lamp’s scene UUID:

```json
"ExcludeFromLampShadow": { "lamp": "08db91bb-f428-473f-811e-da9cadb24df9" }
```

In game code, insert `ExcludeFromLampShadow { lamp: Some(reference) }` on the root, using an `EntityRef` for the lamp. Remove the component to restore casting on the next frame, for example when the lid closes. The sized-lamp ray shadow honours the same exclusions, including changes while the game runs. So does the [light that bounces](ibl.md) from what the lamp lights; it still meets the bowl itself.

## What casts a shadow and what is seen

Every mesh is seen and casts a shadow. `shadow` of the `Mesh` changes one of the two:

| `shadow` | Seen | Casts a shadow |
|---|---|---|
| `casts`, or nothing | yes | yes |
| `none` | yes | no |
| `only` | no | yes |

```json
"Mesh": { "source": { "Asset": "kits/wood_backing.glb" }, "shadow": "none" }
```

In game code they are `Mesh::asset("kits/wood_backing.glb").without_shadow()` and `.shadow_only()`. A scene file that does not have the field casts and is seen, and the field is not written when it is `casts`. A scene with another value is not read.

**`none`** is for things that are seen and must not shade: the far backing of a wood under a low sun, or a sheet of water. Nothing of the entity is drawn into a shadow map of the sun or of a lamp, and the ray shadow of a sized lamp does not find it. It is drawn and lit as before, and the shadows of other things fall on it.

![A cube under a lamp, casting its shadow on the left and told to cast none on the right](images/object-that-casts-no-shadow.jpg)

Something that casts no shadow costs the shadow maps nothing when it moves: the kept maps of lamps and of the sun are not drawn again for it. [Contact shadows](#contact-shadows), ambient occlusion, bounced light and reflections still see it, because it is there. To keep something out of the map of one lamp alone, use the mark above.

**`only`** is for a simple shape that stands in the light for something else: a far tree that is drawn as two crossed planes cannot cast the outline of its crown, and one square that faces the sun can. It casts wherever it would cast, in the maps of the sun and of every lamp and in the ray shadow of a lamp. No view shows it: not the camera or its depth, not the glow of a body beside the picture, not a reflection probe or the mirror of water, and bounced light does not meet it. Effects that work on the picture cannot see what is not in it, so it has no contact shadow and no ambient occlusion of its own.

![A red cube with its shadow on the left; on the right the same cube only casts](images/object-that-only-casts-a-shadow.jpg)

In the viewport of the editor, while a scene is edited, what only casts is drawn in one blue colour, whatever its material is, so that it can be found, and a click selects it. In play, and in a game, it is never drawn, and a click goes through it to what is behind it.

An object that casts no shadow still takes the shadows of others, so the shadow maps of the sun are placed with it in mind as with every object. It has no map drawn again when it moves, comes or goes, unless it changes where the maps of the sun are placed: the first thing that comes near a camera that was far from everything does.

A model can say the same for a part of itself, so that a kit carries it. A node with this property casts no shadow, with everything that hangs on it:

```json
{ "name": "backing", "mesh": 3, "extras": { "shadow": "none" } }
```

Modelling programs write the properties that an author gives an object into `extras`. A value that is not one of the three is reported when the model is read, and the node casts and is seen. Where the entity, a node and the nodes above it say different things, a part is seen if all of them let it be seen, and casts if all of them let it cast: `none` below `only` is neither. Parts that differ in this are drawn with calls of their own, also where they share a material.

The field is not one of the render choices, and it is the same on every level of hardware (REQ-RND-157).
