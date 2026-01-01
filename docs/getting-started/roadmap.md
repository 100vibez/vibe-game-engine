# Vibe Game Engine - Development Roadmap

This document outlines the development phases and future work for the Vibe game engine.

For current implementation status, see [../PROGRESS.md](../PROGRESS.md).

---

## Completed Phases

| Phase | Description | Status |
|-------|-------------|--------|
| 0 | Project Setup | ✅ Complete |
| 1 | Core Foundation (ECS, game loop) | ✅ Complete |
| 2 | Basic Rendering (WebGPU, meshes) | ✅ Complete |
| 3 | Input System (keyboard, mouse, touch) | ✅ Complete |
| 4 | Asset Pipeline (GLTF, textures) | ✅ Complete |
| E | Editor Foundation (serialization, scenes) | ✅ Complete |
| P | Physics Integration (Rapier 3D) | ✅ Complete |
| U | UI Framework (vibe-ui core widgets) | ✅ Core Complete |
| 11 | Visual Editor (basic functionality) | ✅ Basic Complete |
| R.1 | PBR Lighting (multi-light support) | ✅ Complete |

---

## Current Work

### Phase R: AAA Rendering Pipeline

**Status:** In Progress

| Task | Status |
|------|--------|
| PBR materials (metallic, roughness) | ✅ Complete |
| Multi-light support (dir/point/spot) | ✅ Complete |
| Shadow map infrastructure | ✅ Complete |
| Shadow pass integration | 🟡 In Progress |
| Cascaded shadow maps | ⚪ Not Started |
| Normal mapping | ⚪ Not Started |

### Phase 11: Editor Improvements

**Status:** In Progress

| Task | Status |
|------|--------|
| Undo/redo integration | ⚪ Not Started |
| Asset browser (file scanning) | 🟡 In Progress |
| Drag-drop assets to scene | ⚪ Not Started |
| Context menus | ⚪ Not Started |
| DockPanel widget | ⚪ Not Started |

---

## Future Phases

### Phase R.4: Environment & IBL
- Skybox rendering
- HDR environment loading
- Irradiance convolution (diffuse IBL)
- Pre-filtered environment maps (specular IBL)
- BRDF LUT generation

### Phase R.5: Post-Processing
- HDR framebuffer (RGBA16F)
- Bloom effect
- Tone mapping (ACES)
- FXAA anti-aliasing
- SSAO (screen-space ambient occlusion)

### Phase 6: Audio System
- Native backend (rodio)
- Web Audio backend
- 3D spatial audio
- Sound effects and music playback

### Phase 7-8: Sample Game
- Endless runner gameplay
- Procedural level generation
- Game UI and polish

### Phase 9: Platform Deployment
- WASM optimization
- WebGL2 fallback
- Mobile wrapper (Capacitor)
- Performance optimization

### Phase 10: Documentation & Release
- API documentation
- Tutorials and guides
- crates.io publishing

---

## Phase Dependencies

```
Completed Phases:
  0 → 1 → 2 → 3 → 4 → E → P
                  ↓
              U → 11 (editor)
                  ↓
              R (rendering)

Future Work:
  R.2-R.5 (rendering improvements)
  ↓
  6 (audio) → 7-8 (sample game)
  ↓
  9 (deployment) → 10 (release)
```

**Critical Path (Game):** R → 6 → 7 → 8 → 9

**Critical Path (Editor):** 11 improvements (undo/redo, asset browser)

---

## Risk Mitigation

| Risk | Mitigation |
|------|------------|
| WebGPU browser support | WebGL2 fallback planned for Phase 9 |
| Mobile performance | Profile early, adjust quality settings |
| WASM size | Enable LTO, wasm-opt, lazy-load assets |
| Shadow quality | Cascaded shadow maps, PCF filtering |
| Audio on iOS | Web Audio API workarounds |
| Editor complexity | Iterative development, core features first |

---

## Milestones

### v0.1.0 - Engine Foundation
- [x] Core ECS and game loop
- [x] WebGPU rendering
- [x] Physics integration
- [x] Scene serialization
- [ ] Shadow mapping (in progress)

### v0.2.0 - Editor Ready
- [ ] Complete undo/redo
- [ ] Asset browser with thumbnails
- [ ] Dockable panel layout
- [ ] Play mode

### v0.3.0 - Sample Game
- [ ] Endless runner demo
- [ ] Audio integration
- [ ] Polish and game feel

### v1.0.0 - Public Release
- [ ] Full documentation
- [ ] All platforms tested
- [ ] Published to crates.io

---

*Last Updated: January 2026*
