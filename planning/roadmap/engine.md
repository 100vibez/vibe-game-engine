# Engine Roadmap

Future development phases for the Vibe Game Engine.

---

## Rendering - COMPLETED ✅

### Phase R.1-R.3: PBR, Lighting, Shadows ✅
Completed December 2025. See [completed/renderer-pbr.md](../completed/renderer-pbr.md).

### Phase R.4: Environment & IBL ✅
Completed January 2026. See [completed/ibl-gpu-migration.md](../completed/ibl-gpu-migration.md).

| Task | Status |
|------|--------|
| Skybox rendering | ✅ Complete |
| HDR environment loading | ✅ Complete |
| Irradiance convolution (GPU) | ✅ Complete |
| Pre-filtered environment maps (GPU) | ✅ Complete |
| BRDF LUT generation (GPU) | ✅ Complete |

### Phase R.5: Post-Processing ✅
Completed January 2026. See [completed/post-processing-integration.md](../completed/post-processing-integration.md).

| Task | Status |
|------|--------|
| HDR framebuffer (RGBA16Float) | ✅ Complete |
| Bloom effect | ✅ Complete |
| Tone mapping (ACES, Reinhard, etc.) | ✅ Complete |
| FXAA anti-aliasing | ✅ Complete |
| SSAO | ✅ Complete |

### Future Rendering

See [rendering.md](rendering.md) for comprehensive AAA rendering roadmap including:
- TAA (Temporal Anti-Aliasing)
- SSR (Screen-Space Reflections)
- Volumetric Lighting
- Clustered Lighting (1000+ lights)
- Global Illumination
- Advanced Materials (Clearcoat, SSS)
- GPU-Driven Rendering
- Ray Tracing

---

## Audio (Phase 5)

| Task | Description | Status |
|------|-------------|--------|
| Audio backend | rodio (native), Web Audio (wasm) | Not started |
| Sound playback | Play/pause/stop/volume | Not started |
| Spatial audio | 3D positioned sounds | Not started |
| Music streaming | Background music with crossfade | Not started |
| Audio bus/mixer | Channel mixing and effects | Not started |

---

## Scripting (Phase 6)

| Task | Description | Status |
|------|-------------|--------|
| Scripting language | Lua or WASM-based | Not started |
| Hot reload | Reload scripts without restart | Not started |
| API bindings | ECS, input, physics access | Not started |
| Editor integration | Script component in inspector | Not started |

---

## Networking (Phase 7)

| Task | Description | Status |
|------|-------------|--------|
| Transport layer | WebSocket + WebRTC | Not started |
| State synchronization | Entity replication | Not started |
| Client prediction | Input prediction + rollback | Not started |
| Lobby system | Room creation/joining | Not started |

---

## Platform Support (Phase 8)

| Platform | Status |
|----------|--------|
| Windows | ✅ Supported (wgpu) |
| macOS | ✅ Supported (wgpu/Metal) |
| Linux | ✅ Supported (wgpu/Vulkan) |
| Web (WASM) | Planned |
| iOS | Future |
| Android | Future |

### WASM Support Tasks

| Task | Description | Status |
|------|-------------|--------|
| wasm-bindgen setup | JS interop | Not started |
| Async asset loading | Fetch API | Not started |
| Input mapping | Touch/keyboard events | Not started |
| Audio backend | Web Audio API | Not started |
| WebGPU target | Browser WebGPU | Not started |

---

## Performance (Phase 9)

| Task | Description | Status |
|------|-------------|--------|
| Profiling integration | Tracy or custom | Not started |
| Memory tracking | Allocation monitoring | Not started |
| GPU profiling | Frame timing | Not started |
| LOD system | Level of detail | Not started |
| Occlusion culling | Visibility determination | Not started |
| Async asset streaming | Background loading | Not started |

---

## Polish (Phase 10)

| Task | Description | Status |
|------|-------------|--------|
| Error recovery | Graceful failure handling | Not started |
| Logging improvements | Structured logging | Not started |
| Configuration system | Runtime settings | Not started |
| Localization | Multi-language support | Not started |
| Accessibility | Screen reader, colorblind modes | Not started |

---

*Last Updated: January 2026*
