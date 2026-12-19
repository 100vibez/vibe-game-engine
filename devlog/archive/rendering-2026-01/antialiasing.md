# Anti-aliasing notes

> **Historical record.** These January 2026 notes collect suggestions from a chat without sources.
> See the [anti-aliasing study](../../research/study-anti-aliasing.md) and [current settings](../../../docs/rendering/post-processing.md#anti-aliasing). [January 2026 collection](README.md)

Here’s a practical, engine-ready way to think about **anti-aliasing (AA)** and a “proper” **TAA** implementation that won’t immediately devolve into ghosting, blur, and shimmer.

## Quick map of AA techniques (so you can pick the right tool)

- **MSAA (geometry AA)**: Great for polygon edges, weak for shader/specular/alpha-tested aliasing. Expensive with deferred unless you do special handling.
- **FXAA**: Very cheap post-process, softens edges, doesn’t stabilize shimmer well.
- **SMAA**: Better edge quality than FXAA, still not true temporal stability.
- **TAA**: Best general-purpose stability for subpixel detail + specular shimmer, but can ghost/blur without careful heuristics.
- **TAAU (temporal upsampling)**: TAA + reconstruction to a higher resolution (or render lower res and upscale). Harder, but modern default in many engines.
- **Vendor AI (DLSS/FSR/XeSS)**: Great results, but integration + dependency + platform constraints (still you can design your pipeline so it can be swapped in).

If you’re building a “serious” engine, you typically want:

- **A solid TAA core** (for stability)
- Optional **TAAU** later
- Optional **MSAA** for forward paths/VR
- Optional **SMAA/FXAA fallback** for UI-only or very low-end

---

# How to implement TAA correctly (the core recipe)

TAA is basically:

1. **Jitter** the camera projection each frame (subpixel offset).
2. Render the frame normally (color + depth, plus some extra buffers).
3. **Reproject** last frame’s history into the current frame using motion vectors (or previous matrices).
4. **Blend** current vs history with _smart clamping_ and _disocclusion handling_.

The “proper” part is all the engineering around steps 3–4.

---

## 1) What you must output from your renderer

At minimum:

- **Current color** (HDR if you do tonemapping later)
- **Depth** (linear or device depth, but be consistent)
- **Motion vectors** (per pixel) in _screen space_ (prev UV - curr UV) or (curr - prev). Pick one and stick to it.

Strongly recommended:

- **Normals** (world or view space) for disocclusion/edge tests
- **Material flags / reactive mask** (where history should be trusted less)

  - alpha-tested foliage, particles, emissive flicker, UI composited in 3D, etc.

- Optional **roughness** (helps specular handling / anti-ghost heuristics)

### Motion vectors: do them right

For each pixel, you want where this pixel came from in the previous frame.

Two common approaches:

- **Per-vertex velocity**: output prev clip pos and curr clip pos, interpolate in raster, compute velocity in fragment.
- **Per-pixel reprojection** using depth + matrices:

  - reconstruct world position from current depth
  - project into previous view-projection to get prev UV
  - velocity = prevUV - currUV

Per-vertex is faster but can be wrong for skinned meshes unless you compute previous skinning. Per-pixel is robust if you have accurate depth and matrices.

Also: handle **camera cuts / teleport** → reset history.

---

## 2) Jittered projection (critical)

Use a low-discrepancy sequence (Halton 2,3 is common).

For frame index `i`:

- `j = halton(i) - 0.5`
- jitter in pixels: `jitterPx = j * jitterScale` (usually 1.0)
- convert to NDC offset:

  - `jitterNdc.x = (2 * jitterPx.x) / renderWidth`
  - `jitterNdc.y = (2 * jitterPx.y) / renderHeight`

- add to your projection matrix (typically to `P[2][0]` and `P[2][1]` in a standard perspective matrix layout, depending on convention)

**Important:** If you have temporal AA, your _rasterization_ is jittered, but any screen-space effects that assume stable sampling (SSR, SSAO, TAA itself) must be aware of jitter.

---

## 3) History reprojection

In the TAA pass, for each pixel at `uv`:

- read **velocity** `v`
- compute `historyUv = uv + v` (or `uv - v`, depending on your sign)
- sample history color at `historyUv` (use bilinear, sometimes bicubic/catmull-rom for TAAU)

If `historyUv` is out of bounds → treat as invalid history.

---

## 4) Disocclusion detection (don’t blend garbage)

The biggest TAA killer is blending history from a different surface.

Typical tests:

- **Depth test**: compare current depth vs reprojected depth

  - You can:

    - store previous depth buffer
    - sample previous depth at `historyUv`
    - if `abs(prevDepth - currDepthProjectedToPrevSpace)` is too large → history invalid

- **Normal test**: if dot(currNormal, prevNormalSampled) < threshold → reduce history weight
- **Velocity magnitude**: very high velocity → reduce history weight

If invalid → use mostly current color.

---

## 5) The secret sauce: neighborhood clamping (prevents ghost trails)

Even with disocclusion checks, history can contain stale highlights/specular that “smears.”

Classic solution: **clamp history into a bounding box of the current neighborhood**.

Procedure:

1. sample current color in a small neighborhood (3x3 or cross pattern) around `uv`
2. compute `minC` and `maxC` (optionally in YCoCg or perceptual space)
3. clamp history:

   - `historyClamped = clamp(history, minC, maxC)`

Better: **variance clipping**

- compute mean + variance of neighborhood
- clamp history to `mean ± k * stddev`

This preserves detail better than min/max in many cases.

---

## 6) Blend weights (adaptive, not constant)

Basic:

- `out = lerp(curr, historyClamped, alpha)` where alpha is history weight.

But alpha should change based on confidence:

- high confidence (stable, low velocity, no disocclusion): alpha ~ 0.9–0.98
- low confidence (fast motion, disocclusion, reactive material): alpha ~ 0.0–0.5

Heuristic example:

- start `alpha = baseAlpha` (e.g. 0.9)
- reduce alpha with:

  - `velocityLen`
  - depth/normal mismatch
  - reactive mask
  - luminance difference between curr and history

---

## 7) Sharpening (because TAA blurs)

Even good TAA slightly blurs. Common to add a mild sharpening after:

- CAS-like sharpen (simple unsharp mask)
- or a small contrast-adaptive sharpen

Don’t sharpen before TAA. Do it after TAA (and often after tonemap, depending on pipeline).

---

# Recommended pipeline placement

A robust ordering (common in modern engines):

1. Render opaque (HDR) + depth + motion vectors (+ normals)
2. Screen-space effects that need jitter awareness (SSAO/SSR) either:

   - run in jittered space and let TAA stabilize, or
   - compensate jitter inside those passes

3. Transparent/particles:

   - either after TAA (so they don’t contaminate history), **or**
   - write reactive mask / separate TAA for transparents (more complex)

4. **TAA resolve**
5. Tonemap (if not already)
6. Sharpen (optional)
7. UI (usually after everything, no TAA)

---

# Practical gotchas (the stuff that bites)

- **History in the wrong color space**: store history in **linear HDR** (pre-tonemap) if possible. TAA in LDR can cause weird trails around highlights.
- **Auto exposure**: if exposure changes, you must compensate history (scale by exposure ratio) or reset history.
- **Particles / alpha blending**: they ghost horribly unless handled (draw after TAA, or reactive mask + reduced history).
- **Animated textures / emissive flicker**: mark reactive, reduce history.
- **Specular aliasing**: TAA helps, but best is also **specular AA** (Toksvig / normal filtering / roughness boost based on normal variance).
- **Camera cuts**: reset history immediately.
- **Dynamic resolution**: history buffers must match reprojection math; for TAAU this becomes a full reconstruction problem.

---

# A solid “TAA v1” algorithm (good first target)

Implement these, in this order:

1. Halton jittered projection
2. Motion vectors for opaque (camera + object)
3. Reproject history
4. Disocclusion test with prev depth
5. Neighborhood clamp (min/max or variance)
6. Adaptive alpha (velocity + disocclusion + reactive)
7. Optional mild sharpening

That gets you to “shippable TAA” fast.

---

## Minimal pseudocode (shader-ish)

```cpp
curr = CurrColor(uv);
vel  = Motion(uv);               // in UV units
huv  = uv + vel;

if (!inBounds(huv)) return curr;

hist = HistoryColor(huv);

// Neighborhood clamp (3x3)
minC, maxC = neighborhoodMinMax(CurrColor, uv);
hist = clamp(hist, minC, maxC);

// Disocclusion (depth)
d0 = CurrDepth(uv);
d1 = PrevDepth(huv);
valid = depthCompatible(d0, d1) && normalCompatible(...);

alpha = valid ? baseAlpha : 0.0;
alpha *= velocityWeight(vel);
alpha *= reactiveWeight(ReactiveMask(uv));

out = lerp(curr, hist, alpha);
return out;
```

---

# If you want, I can tailor this to your engine stack

If you tell me:

- deferred vs forward (or both),
- whether you’re on **wgpu** (likely) and how you store motion vectors,
- HDR pipeline (pre/post tonemap history),

…I can propose concrete buffer formats, pass graph wiring, and a set of “default constants” that behave well out of the box.
