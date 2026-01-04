Below is what I’d treat as the **2026 “AAA baseline”** for a **real-time renderer** that’s both **state-of-the-art** _and_ **portable across platforms/hardware**. Think of it as a checklist you can turn into an engine roadmap.

---

## 1) Modern rendering architecture (non-negotiable in 2026)

**GPU-driven + render-graph-based core**

- **Render Graph / Frame Graph** with transient resources, aliasing, async compute scheduling, automatic barrier generation.
- **GPU-driven rendering** (indirect draws, GPU culling, GPU LOD selection, instance compaction).
- **Bindless / descriptor indexing** style pipeline (where supported) to reduce CPU binding overhead and enable large material/texture sets.

**High-performance frame pacing**

- Separate **simulation / render** pacing, jitter control, stable delta-time, VRR awareness.
- Deterministic-ish behavior for replays (as far as practical in a modern renderer).

**Shader & PSO systems**

- Offline shader pipeline + runtime permutation management, pipeline cache/warmup, PSO compilation strategy (stutter is a “ship-stopper” in AAA).

---

## 2) Geometry & world scalability

**Virtualized geometry (Nanite-class capability)**

- Cluster/meshlet-style data, hierarchical culling, streaming, material-range batching.
- Works with “insane” poly counts without author LODs in most cases (still allowing authored LODs when needed).
- This is essentially the direction mainstream AAA has normalized (e.g., Nanite in UE). ([Epic Games Developers][1])

**Streaming everything**

- Texture streaming with feedback mechanisms (where available).
- World partition / cell streaming, background uploads, residency management.

---

## 3) Lighting & shadows (AAA expectations)

**Hybrid real-time Global Illumination**

- A **hybrid GI system** (software + hardware RT paths) with temporal reuse, aggressive caching, and scalable quality tiers.
- In practice, most AAA engines are converging on “Lumen-like / hybrid” approaches for dynamic GI on modern platforms. ([Epic Games Developers][1])
- Keep an internal **path tracer** (or PT mode) for validation, look-dev, marketing shots, and ground-truth comparisons (UE has one; many studios do similarly). ([Epic Games Developers][1])

**Modern shadowing**

- Virtual shadow map–class solution (fine-grained, large worlds, stable filtering) + fallback cascaded/atlas shadows.
- Optional ray-traced shadows where available. ([Epic Games Developers][1])

**Reflections**

- Tiered reflections: SSR/SSGI → probe/reflection captures → RT reflections (when available) with denoising/temporal reuse.

---

## 4) Temporal rendering is “the renderer” now

**Best-in-class temporal AA + reconstruction**

- Robust motion vectors (per-object + skinned + camera-relative), disocclusion handling, reactive masks.
- Modern temporal upscaling path (TSR-class) is table stakes in high-end engines. ([Epic Games Developers][1])

**Upscaling + frame generation ecosystem**

- Support vendor stacks as _pluggable modules_:

  - **DLSS** (Super Resolution + Ray Reconstruction; newer stacks also include multi-frame generation on supported GPUs). ([NVIDIA][2])
  - **FSR** upscaling + **Frame Generation**, and emerging “ray reconstruction/regeneration”-style features depending on title/platform. ([GPUOpen][3])

- Architect your renderer so temporal history is stable and “first-class” (most of your image quality depends on it now).

---

## 5) Post, atmospherics, and “cinematic” features

**HDR-first pipeline**

- Linear-light throughout, HDR output, tone mapping, exposure, gamut mapping, UI composition in HDR.
- Filmic bloom, DOF, motion blur (camera + per-object), lens effects.

**Volumetrics**

- Volumetric fog, atmosphere, clouds (at least a scalable solution), volumetric lighting integration.

**Materials**

- Modern PBR: layered materials, clearcoat, anisotropy, subsurface scattering, transmission, hair/cloth shading models.

---

## 6) Performance features that matter in shipping games

**Variable Rate Shading / shading rate control**

- For performance scaling on supported platforms (esp. 4K+). DX12 Ultimate explicitly calls this out. ([NVIDIA][4])

**Sampler feedback / texture feedback (where available)**

- Helps texture streaming + massive worlds (also part of DX12 Ultimate). ([NVIDIA][4])

**Mesh shaders / meshlets**

- Not required everywhere, but critical to have a design that can exploit them on platforms that support them (again, in the DX12 Ultimate feature set). ([NVIDIA][4])

**Deep profiling & capture**

- Built-in GPU markers, timing queries, renderdoc-like capture integration, frame debugger views (passes, resources, barriers).

---

## 7) Cross-platform reality: define “feature levels” up front

To be both **AAA** and **portable**, you almost always end up with **feature tiers**:

### Tier A — “Next-gen / Ultra”

- HW ray tracing GI/reflections/shadows
- Neural reconstruction stack (DLSS/FSR class), higher-quality denoising
- GPU-driven everything, aggressive caching

(Vulkan RT is standardized via KHR extensions like acceleration structures + ray tracing pipelines / ray queries.) ([Vulkan Docs][5])

### Tier B — “Modern baseline”

- Raster-first with selective ray queries (if available) or software RT equivalents
- Temporal upscaling, VSM-class shadows, strong SSR+probes

### Tier C — “Fallback / wide compatibility”

- No RT, simplified GI (probes/lightmaps + SSGI), traditional shadows, simpler transparency/volumetrics

### API coverage you’ll realistically want

- **DirectX 12** on Windows (and aligned console ecosystems) for full feature access (DXR, mesh shaders, VRS, sampler feedback). ([Microsoft for Developers][6])
- **Vulkan** for Windows/Linux (and often Android), including optional RT via KHR extensions. ([Vulkan Docs][5])
- **Metal** for Apple platforms; ray tracing support is device/family dependent (queried at runtime), so you must plan for graceful fallbacks. ([Apple Developer][7])

---

## 8) “State-of-the-art” also means you track the research/production frontier

A practical way to keep your renderer current is to treat the **SIGGRAPH “Advances in Real-Time Rendering in Games”** course as an annual input to your roadmap (it’s explicitly about production-proven techniques). ([Realtime Rendering Advances][8])
For example, recent course material includes modern real-time GI approaches from major engines (e.g., idTech 8’s GI talk). ([Realtime Rendering Advances][9])

---

## A concrete “definition of done” checklist

If you want a crisp target for “feature-complete AAA renderer (2026)”:

- ✅ Render graph + async compute + GPU-driven draws
- ✅ Virtualized geometry + streaming + world partition
- ✅ Hybrid GI + modern shadows + tiered reflections
- ✅ Temporal AA + temporal upscaling + vendor upscalers as plugins
- ✅ HDR pipeline + cinematic post + volumetrics
- ✅ Performance toolbelt: VRS, sampler feedback where possible, deep profiling
- ✅ Multi-backend: DX12 + Vulkan + Metal with explicit feature tiers/fallbacks

---

- [tomshardware.com](https://www.tomshardware.com/pc-components/gpus/amd-ditches-fidelityfx-in-favor-of-apparently-meaningless-fsr-branding-fluid-motion-frames-also-renamed-to-fmf?utm_source=chatgpt.com)
- [tomshardware.com](https://www.tomshardware.com/video-games/pc-gaming/community-mod-forces-amds-new-redstone-ml-frame-generation-into-older-fsr-games?utm_source=chatgpt.com)
- [pcgamer.com](https://www.pcgamer.com/hardware/microsoft-celebrates-10-years-of-directx-12-a-decade-of-updates-to-the-low-level-graphics-api-but-its-still-not-the-master-of-all-things-rendering/?utm_source=chatgpt.com)

[1]: https://dev.epicgames.com/documentation/en-us/unreal-engine/supported-features-by-rendering-path-for-desktop-with-unreal-engine?utm_source=chatgpt.com "Supported Features by Rendering Path for Desktop with ..."
[2]: https://www.nvidia.com/en-eu/geforce/news/nvidia-dlss-3-5-ray-reconstruction/?utm_source=chatgpt.com "NVIDIA DLSS 3.5: Enhancing Ray Tracing With AI; Coming ..."
[3]: https://gpuopen.com/fidelityfx-super-resolution-3/?utm_source=chatgpt.com "AMD FidelityFX™ Super Resolution 3 (FSR 3)"
[4]: https://www.nvidia.com/en-eu/geforce/technologies/directx-12-ultimate/?utm_source=chatgpt.com "DirectX 12 (DX12) Ultimate API | NVIDIA GeForce"
[5]: https://docs.vulkan.org/refpages/latest/refpages/source/VK_KHR_ray_tracing_pipeline.html?utm_source=chatgpt.com "VK_KHR_ray_tracing_pipeline(3) - Vulkan Documentation"
[6]: https://devblogs.microsoft.com/directx/announcing-directx-12-ultimate/?utm_source=chatgpt.com "Announcing DirectX 12 Ultimate"
[7]: https://developer.apple.com/metal/Metal-Feature-Set-Tables.pdf?utm_source=chatgpt.com "Metal Feature Set Tables"
[8]: https://advances.realtimerendering.com/s2025/index.html?utm_source=chatgpt.com "Tuesday, 12 August 2025 9:00 am - 12:15 pm PST"
[9]: https://advances.realtimerendering.com/s2025/content/SOUSA_SIGGRAPH_2025_Final.pdf?utm_source=chatgpt.com "FAST AS HELL"
