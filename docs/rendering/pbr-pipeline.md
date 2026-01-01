# Vibe Engine Rendering Pipeline

## Current Implementation Status

### Architecture Overview

The renderer uses a **forward rendering pipeline** with WebGPU (wgpu) as the graphics backend.

```
┌─────────────────────────────────────────────────────────────────┐
│                        Current Pipeline                          │
├─────────────────────────────────────────────────────────────────┤
│                                                                   │
│  Scene Graph ──► Collect Renderables ──► Single Forward Pass     │
│                                              │                    │
│                                              ▼                    │
│                                    ┌─────────────────┐           │
│                                    │  Unlit Shader   │           │
│                                    │  (color only)   │           │
│                                    └─────────────────┘           │
│                                              │                    │
│                                              ▼                    │
│                                        Framebuffer               │
│                                                                   │
└─────────────────────────────────────────────────────────────────┘
```

### Current Features

| Feature | Status | Notes |
|---------|--------|-------|
| Basic Rendering | ✅ Complete | Unlit colored meshes |
| Depth Testing | ✅ Complete | Z-buffer support |
| Back-face Culling | ✅ Complete | CCW front face |
| Primitive Meshes | ✅ Complete | Cube, Sphere, Plane |
| Camera System | ✅ Complete | Perspective & Orthographic |
| Texture Pipeline | ⚠️ Partial | Shader exists, loader missing |
| Material System | ⚠️ Partial | Properties defined, unused |
| Lighting | ❌ None | No lights or shading |
| Shadows | ❌ None | No shadow mapping |
| PBR | ❌ None | Metallic/roughness unused |
| Post-Processing | ❌ None | No effects pipeline |
| Anti-aliasing | ❌ Disabled | MSAA=1 |

### Current Shader Capabilities

**unlit.wgsl** - Basic unlit rendering:
```wgsl
// Vertex: transforms position by model * view_proj
// Fragment: outputs solid color from uniform
```

**textured.wgsl** - Diffuse texture (not integrated):
```wgsl
// Vertex: passes UV coordinates
// Fragment: samples diffuse texture * vertex color
```

### Bind Group Layout

| Group | Binding | Type | Stage | Purpose |
|-------|---------|------|-------|---------|
| 0 | 0 | Uniform Buffer | Vertex | Camera (view_proj matrix) |
| 1 | 0 | Uniform Buffer | Vertex+Fragment | Model (transform + color) |
| 2 | 0 | Texture | Fragment | Diffuse texture |
| 2 | 1 | Sampler | Fragment | Texture sampler |

---

## AAA Rendering Feature Requirements

### Phase 1: Foundation (Essential)

These features are fundamental for any modern 3D engine:

#### 1.1 Lighting System
- **Directional Lights** - Sun/moon, infinite distance
- **Point Lights** - Omni-directional, attenuation
- **Spot Lights** - Cone-shaped, with angle/falloff
- **Light Culling** - Tile-based or clustered for many lights

#### 1.2 Shadow Mapping
- **Cascaded Shadow Maps (CSM)** - For directional lights
- **Cube Shadow Maps** - For point lights (omni-shadows)
- **Spot Light Shadows** - Standard shadow map
- **PCF Filtering** - Soft shadow edges
- **Shadow Bias** - Prevent shadow acne

#### 1.3 Basic PBR (Physically-Based Rendering)
- **Metallic-Roughness Workflow** - Industry standard (glTF)
- **Fresnel Effect** - Schlick approximation
- **Normal Mapping** - Surface detail without geometry
- **Ambient Occlusion** - Baked or SSAO

#### 1.4 Texture System
- **Texture Loading** - PNG, JPG, HDR, KTX2
- **Mipmapping** - Auto-generated mip levels
- **Texture Arrays** - Batched rendering
- **Sampler States** - Linear, nearest, anisotropic

### Phase 2: Visual Quality (Important)

#### 2.1 Advanced PBR
- **Image-Based Lighting (IBL)** - Environment reflections
- **Irradiance Maps** - Diffuse environment lighting
- **Pre-filtered Environment Maps** - Specular reflections
- **BRDF LUT** - Pre-computed lookup table

#### 2.2 Post-Processing Stack
- **HDR Rendering** - RGBA16F framebuffers
- **Tone Mapping** - ACES, Reinhard, etc.
- **Bloom** - Bright area glow
- **Color Grading** - LUT-based color correction
- **Vignette** - Edge darkening
- **Chromatic Aberration** - Lens effect

#### 2.3 Anti-Aliasing
- **MSAA** - Multi-sample (4x, 8x)
- **FXAA** - Fast approximate AA
- **TAA** - Temporal anti-aliasing
- **SMAA** - Subpixel morphological AA

#### 2.4 Ambient Occlusion
- **SSAO** - Screen-space ambient occlusion
- **HBAO+** - Horizon-based AO
- **GTAO** - Ground-truth AO

### Phase 3: Advanced Features (Nice to Have)

#### 3.1 Global Illumination
- **Screen-Space GI** - SSGI, RTGI
- **Light Probes** - Baked indirect lighting
- **Reflection Probes** - Local reflections
- **Voxel GI** - Real-time GI (VXGI)

#### 3.2 Advanced Shadows
- **Ray-Traced Shadows** - If hardware supports
- **Contact Shadows** - Screen-space shadows
- **Volumetric Shadows** - God rays
- **Area Light Shadows** - Soft shadows from area lights

#### 3.3 Volumetrics
- **Volumetric Fog** - 3D fog with light scattering
- **God Rays** - Light shafts
- **Atmospheric Scattering** - Sky rendering

#### 3.4 Screen-Space Effects
- **SSR** - Screen-space reflections
- **Screen-Space Shadows** - Contact shadows
- **Motion Blur** - Per-object or camera
- **Depth of Field** - Bokeh blur

#### 3.5 Transparency & Particles
- **Order-Independent Transparency (OIT)** - Weighted blended
- **Particle System** - GPU-based particles
- **Soft Particles** - Depth-faded particles
- **Billboard Rendering** - Always face camera

### Phase 4: Performance (Optimization)

#### 4.1 Culling
- **Frustum Culling** - CPU-side visibility
- **Occlusion Culling** - HiZ or software rasterization
- **GPU-Driven Culling** - Compute shader culling

#### 4.2 Batching & Instancing
- **Draw Call Batching** - Merge similar objects
- **GPU Instancing** - Single draw, many objects
- **Indirect Drawing** - GPU-generated draw calls
- **Mesh Merging** - Static geometry combining

#### 4.3 Level of Detail (LOD)
- **Discrete LODs** - Mesh swapping by distance
- **Continuous LODs** - Tessellation-based
- **HLOD** - Hierarchical LOD for large scenes
- **Impostor Billboards** - Distant object billboards

#### 4.4 Memory Management
- **Streaming** - Load/unload on demand
- **Texture Streaming** - Progressive resolution
- **Virtual Texturing** - Mega-textures
- **Buffer Pooling** - Reuse GPU buffers

---

## Proposed Architecture

### Render Graph System

Replace the current fixed pipeline with a render graph:

```
┌─────────────────────────────────────────────────────────────────┐
│                      Render Graph Pipeline                       │
├─────────────────────────────────────────────────────────────────┤
│                                                                   │
│  ┌─────────┐   ┌─────────┐   ┌─────────┐   ┌─────────────────┐  │
│  │ Shadow  │──►│ G-Buffer│──►│ Lighting│──►│ Post-Processing │  │
│  │  Pass   │   │  Pass   │   │  Pass   │   │     Stack       │  │
│  └─────────┘   └─────────┘   └─────────┘   └─────────────────┘  │
│       │             │             │               │              │
│       ▼             ▼             ▼               ▼              │
│  Shadow Maps   Position    HDR Color      Final Output          │
│                Normal                                            │
│                Albedo                                            │
│                Material                                          │
│                                                                   │
└─────────────────────────────────────────────────────────────────┘
```

### Deferred vs Forward+

| Approach | Pros | Cons | Use Case |
|----------|------|------|----------|
| **Forward** | Simple, transparency | Limited lights | Mobile, simple scenes |
| **Forward+** | Many lights, transparency | More complex | Our target |
| **Deferred** | Many lights, decals | Memory, transparency | PC AAA |

**Recommendation**: Forward+ (Clustered Forward) for best balance.

---

### What is Forward+ Rendering?

**Forward+ (Clustered Forward)** is a technique that solves the "many lights" problem in forward rendering.

#### The Problem with Traditional Forward Rendering

```
For each object:
    For each light:        // O(objects × lights) - expensive!
        Calculate lighting
```

With 100 objects and 100 lights = 10,000 light calculations per frame. Most lights don't even affect most objects!

#### The Forward+ Solution

Split the screen into a 3D grid of "clusters" and pre-compute which lights affect each cluster:

```
┌─────────────────────────────────────┐
│  Screen divided into tiles/clusters │
├─────┬─────┬─────┬─────┬─────┬─────┤
│  2  │  0  │  1  │  0  │  3  │  1  │  ← lights per tile
├─────┼─────┼─────┼─────┼─────┼─────┤
│  1  │  5  │  3  │  2  │  0  │  0  │
├─────┼─────┼─────┼─────┼─────┼─────┤
│  0  │  2  │ 12  │  8  │  1  │  0  │  ← cluster with 12 lights
├─────┼─────┼─────┼─────┼─────┼─────┤
│  0  │  1  │  4  │  3  │  0  │  0  │
└─────┴─────┴─────┴─────┴─────┴─────┘
```

**Two passes:**
1. **Light Culling (GPU Compute):** Build a list of which lights affect each cluster
2. **Shading:** Each pixel only loops through lights in its cluster

#### Visual Comparison

```
Traditional Forward:          Forward+:

  ●───────────────●          ●─────┐
  │               │          │ ○ ○ │ ← Only 2 lights
  │   ○ ○ ○ ○ ○   │          └─────┘   checked here
  │   ○ ○ ○ ○ ○   │
  │   ○ ○ ○ ○ ○   │          ┌─────┐
  │               │          │○○○○○│ ← 5 lights here
  ●───────────────●          └─────┘

  All 15 lights checked      Only nearby lights checked
  for every pixel            per cluster
```

The key insight: **Most pixels are only affected by a few nearby lights**, so why check all of them?

#### Why Forward+ for Vibe Engine?

1. **Transparency works naturally** - No G-Buffer limitations
2. **Lower memory** - No fat G-Buffer (position, normal, albedo, roughness, etc.)
3. **MSAA works** - Deferred rendering struggles with hardware anti-aliasing
4. **Good for WebGPU** - Less memory bandwidth than deferred
5. **Scales well** - Efficiently handles hundreds of lights

#### Forward+ Pipeline Overview

```
┌─────────────────────────────────────────────────────────────────┐
│                    Forward+ Pipeline                             │
├─────────────────────────────────────────────────────────────────┤
│                                                                   │
│  1. Depth Pre-Pass (optional)                                    │
│     └─► Depth Buffer                                             │
│                                                                   │
│  2. Light Culling (Compute Shader)                               │
│     └─► Per-cluster light lists                                  │
│                                                                   │
│  3. Shadow Pass                                                  │
│     └─► Shadow Maps (for each shadow-casting light)              │
│                                                                   │
│  4. Forward Shading Pass                                         │
│     ├─► Sample cluster to get light list                         │
│     ├─► For each light in cluster: accumulate lighting           │
│     └─► Output: HDR Color Buffer                                 │
│                                                                   │
│  5. Transparent Pass (same as step 4, but sorted back-to-front)  │
│                                                                   │
│  6. Post-Processing                                              │
│     └─► Bloom, Tone Mapping, AA → Final Output                   │
│                                                                   │
└─────────────────────────────────────────────────────────────────┘
```

### New Module Structure

```
crates/vibe-renderer/
├── src/
│   ├── lib.rs
│   ├── context.rs          # wgpu setup
│   ├── graph/              # NEW: Render graph
│   │   ├── mod.rs
│   │   ├── node.rs         # Render pass nodes
│   │   ├── graph.rs        # Graph builder
│   │   └── resource.rs     # Transient resources
│   ├── passes/             # NEW: Render passes
│   │   ├── mod.rs
│   │   ├── shadow.rs       # Shadow mapping
│   │   ├── forward.rs      # Main scene pass
│   │   ├── skybox.rs       # Environment
│   │   └── post/           # Post-processing
│   │       ├── mod.rs
│   │       ├── bloom.rs
│   │       ├── tonemap.rs
│   │       └── fxaa.rs
│   ├── lighting/           # NEW: Light system
│   │   ├── mod.rs
│   │   ├── lights.rs       # Light components
│   │   ├── clusters.rs     # Light clustering
│   │   └── shadows.rs      # Shadow resources
│   ├── materials/          # EXPANDED
│   │   ├── mod.rs
│   │   ├── pbr.rs          # PBR material
│   │   ├── unlit.rs        # Unlit material
│   │   └── shader.rs       # Shader variants
│   ├── mesh.rs
│   ├── camera.rs
│   └── texture.rs          # NEW: Texture loading
└── shaders/
    ├── common/
    │   ├── math.wgsl
    │   ├── lighting.wgsl
    │   └── pbr.wgsl
    ├── passes/
    │   ├── shadow.wgsl
    │   ├── forward_pbr.wgsl
    │   ├── skybox.wgsl
    │   └── post/
    │       ├── bloom.wgsl
    │       ├── tonemap.wgsl
    │       └── fxaa.wgsl
    └── legacy/
        ├── unlit.wgsl
        └── textured.wgsl
```

---

## Implementation Roadmap

### Sprint 1: Lighting Foundation (2-3 weeks equivalent work)
1. [ ] Light components (Directional, Point, Spot)
2. [ ] Light uniform buffers and bind groups
3. [ ] Blinn-Phong shading in forward pass
4. [ ] Multiple light support (max 8 initially)

### Sprint 2: Basic Shadows (2-3 weeks)
1. [ ] Shadow map render target
2. [ ] Directional light shadow pass
3. [ ] Shadow sampling in main pass
4. [ ] PCF soft shadows
5. [ ] Shadow bias configuration

### Sprint 3: PBR Materials (2-3 weeks)
1. [ ] PBR shader (metallic-roughness)
2. [ ] Normal mapping support
3. [ ] Texture loading integration
4. [ ] Material property binding

### Sprint 4: Environment & IBL (2 weeks)
1. [ ] Skybox rendering
2. [ ] HDR environment loading
3. [ ] Irradiance convolution
4. [ ] Pre-filtered environment maps
5. [ ] BRDF LUT generation

### Sprint 5: Post-Processing (2 weeks)
1. [ ] HDR framebuffer (RGBA16F)
2. [ ] Bloom effect
3. [ ] Tone mapping (ACES)
4. [ ] FXAA anti-aliasing

### Sprint 6: Advanced Shadows (2 weeks)
1. [ ] Cascaded Shadow Maps (CSM)
2. [ ] Point light shadows (cube maps)
3. [ ] Shadow quality settings

### Sprint 7: Performance (2 weeks)
1. [ ] Frustum culling
2. [ ] GPU instancing
3. [ ] Draw call batching
4. [ ] Basic LOD system

### Sprint 8: Polish (1-2 weeks)
1. [ ] SSAO
2. [ ] Screen-space reflections
3. [ ] Debug visualization modes
4. [ ] Performance profiling

---

## GPU Uniform Buffer Layout (Proposed)

### Global Uniforms (Bind Group 0)
```rust
#[repr(C)]
struct GlobalUniforms {
    view: Mat4,           // Camera view matrix
    projection: Mat4,     // Camera projection matrix
    view_proj: Mat4,      // Combined for efficiency
    inv_view_proj: Mat4,  // For screen-space effects
    camera_position: Vec4,// World space camera pos
    time: Vec4,           // x=time, y=delta, z=sin(time), w=cos(time)
    screen_size: Vec4,    // x=width, y=height, z=1/width, w=1/height
}
```

### Light Uniforms (Bind Group 1)
```rust
#[repr(C)]
struct LightUniforms {
    directional_lights: [DirectionalLight; 4],
    point_lights: [PointLight; 64],
    spot_lights: [SpotLight; 32],
    num_directional: u32,
    num_point: u32,
    num_spot: u32,
    ambient_color: Vec3,
}

#[repr(C)]
struct DirectionalLight {
    direction: Vec4,      // xyz=direction, w=unused
    color: Vec4,          // xyz=color, w=intensity
    shadow_matrix: Mat4,  // View-projection for shadow map
}

#[repr(C)]
struct PointLight {
    position: Vec4,       // xyz=position, w=radius
    color: Vec4,          // xyz=color, w=intensity
    // 6 shadow matrices for cube map (optional)
}

#[repr(C)]
struct SpotLight {
    position: Vec4,       // xyz=position, w=range
    direction: Vec4,      // xyz=direction, w=unused
    color: Vec4,          // xyz=color, w=intensity
    params: Vec4,         // x=inner_angle, y=outer_angle, z=unused, w=unused
    shadow_matrix: Mat4,
}
```

### Material Uniforms (Bind Group 2)
```rust
#[repr(C)]
struct PBRMaterial {
    base_color: Vec4,     // xyz=color, w=alpha
    emissive: Vec4,       // xyz=emissive, w=unused
    metallic: f32,
    roughness: f32,
    ao: f32,              // Ambient occlusion factor
    normal_scale: f32,
    // Texture flags
    flags: u32,           // Bit flags for which textures are bound
}
```

### Instance Uniforms (Bind Group 3, per-draw)
```rust
#[repr(C)]
struct InstanceData {
    model: Mat4,
    normal_matrix: Mat4,  // Transpose inverse of model
    entity_id: u32,       // For picking
    _padding: [u32; 3],
}
```

---

## Render Pipeline Configuration System

The rendering pipeline must be **configurable** so games/scenes can decide what features to use and at what quality level. This design is inspired by [Unreal Engine's Scalability System](https://dev.epicgames.com/documentation/en-us/unreal-engine/scalability-in-unreal-engine).

### Quality Tiers

Like Unreal, we use numeric quality levels (0-3):

| Level | Name | Target Hardware |
|-------|------|-----------------|
| 0 | Low | Integrated GPUs, older hardware, web |
| 1 | Medium | Mid-range hardware |
| 2 | High | Gaming hardware |
| 3 | Ultra | High-end GPUs |

### Scalability Groups

Each rendering feature category scales independently:

| Group | What It Controls |
|-------|------------------|
| **Shadows** | Shadow map resolution, cascade count, filtering |
| **Lighting** | Max lights, cluster size, GI quality |
| **Post Processing** | Bloom quality, AO samples, DoF |
| **Anti-Aliasing** | Off, FXAA, TAA, MSAA level |
| **Textures** | Mip bias, anisotropic filtering |
| **Effects** | Particle count, decal quality |
| **View Distance** | LOD distances, culling aggressiveness |

### Configuration Cascade

Settings flow from engine defaults down to runtime player choices:

```
┌─────────────────────────────────────────────────────────────────┐
│                    Configuration Cascade                         │
├─────────────────────────────────────────────────────────────────┤
│                                                                   │
│  1. Engine Defaults (built-in)                                   │
│     └─► Base settings for all features                           │
│                                                                   │
│  2. Project Settings (config/render_settings.toml)               │
│     └─► Game-specific overrides                                  │
│                                                                   │
│  3. Platform Profiles (config/platforms/*.toml)                  │
│     └─► Desktop, Web, Mobile defaults                            │
│                                                                   │
│  4. Quality Presets (config/quality_presets/*.toml)              │
│     └─► Low, Medium, High, Ultra definitions                     │
│                                                                   │
│  5. Auto-Detection (hardware benchmark on first launch)          │
│     └─► Selects appropriate preset for user's hardware           │
│                                                                   │
│  6. Player Settings (runtime graphics options menu)              │
│     └─► User overrides saved to player preferences               │
│                                                                   │
└─────────────────────────────────────────────────────────────────┘
```

### Rust API

```rust
/// Overall quality preset
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum QualityPreset {
    Low,
    Medium,
    High,
    Ultra,
    Custom,  // When individual settings differ from presets
}

/// Quality level for individual features (0-3)
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[repr(u8)]
pub enum QualityLevel {
    Low = 0,
    Medium = 1,
    High = 2,
    Ultra = 3,
}

/// Main render settings - configurable per-game
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RenderSettings {
    // Overall preset (selecting this sets all groups)
    pub preset: QualityPreset,

    // Individual scalability groups
    pub shadows: ShadowSettings,
    pub lighting: LightingSettings,
    pub post_processing: PostProcessSettings,
    pub anti_aliasing: AntiAliasingMode,
    pub textures: TextureSettings,
    pub effects: EffectSettings,

    // Performance settings
    pub resolution_scale: f32,        // 0.5 - 2.0 (affects internal resolution)
    pub target_framerate: Option<u32>, // For adaptive quality (None = unlimited)
    pub vsync: VsyncMode,

    // Debug
    pub debug_mode: Option<DebugVisualization>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShadowSettings {
    pub enabled: bool,
    pub quality: QualityLevel,
    pub max_distance: f32,
    pub cascade_count: u8,           // 1-4 for CSM
    pub resolution: u32,             // Shadow map size (512, 1024, 2048, 4096)
    pub soft_shadows: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LightingSettings {
    pub quality: QualityLevel,
    pub max_lights: u32,             // Max simultaneous lights
    pub clustered_forward: bool,     // Use Forward+ clustering
    pub cluster_size: (u8, u8, u8),  // Cluster grid dimensions
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PostProcessSettings {
    pub enabled: bool,
    pub hdr: bool,
    pub bloom: Option<BloomSettings>,
    pub ambient_occlusion: Option<AOSettings>,
    pub tonemapping: Tonemapping,
    pub color_grading: Option<ColorGradingSettings>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum AntiAliasingMode {
    Off,
    FXAA,
    TAA,
    MSAA { samples: u8 },  // 2, 4, or 8
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum VsyncMode {
    Off,
    On,
    Adaptive,  // VSync on when above target, off when below
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Tonemapping {
    None,
    Reinhard,
    ACES,
    Filmic,
}
```

### Platform Profiles

Different platforms get different defaults:

```rust
pub struct PlatformProfile {
    pub name: String,
    pub default_preset: QualityPreset,
    pub max_resolution: (u32, u32),
    pub features: PlatformFeatures,
}

pub struct PlatformFeatures {
    pub compute_shaders: bool,      // Required for Forward+
    pub depth_texture: bool,
    pub msaa_max_samples: u8,
    pub max_texture_size: u32,
    pub storage_buffers: bool,      // Required for GPU culling
}
```

**Default Platform Settings:**

| Platform | Default Preset | Max Resolution | Notes |
|----------|---------------|----------------|-------|
| Desktop (Windows/Mac/Linux) | High | 4K | Full features |
| Web (WebGPU) | Medium | 1080p | Conservative for browser |
| Mobile (iOS/Android) | Low | 1080p | Battery/thermal limits |

### Configuration Files

```
config/
├── render_settings.toml          # Project defaults
├── platforms/
│   ├── desktop.toml              # Windows/Mac/Linux
│   ├── web.toml                  # WebGPU browser
│   └── mobile.toml               # iOS/Android
└── quality_presets/
    ├── low.toml
    ├── medium.toml
    ├── high.toml
    └── ultra.toml
```

**Example: `config/quality_presets/high.toml`**
```toml
[shadows]
enabled = true
quality = "High"
max_distance = 100.0
cascade_count = 3
resolution = 2048
soft_shadows = true

[lighting]
quality = "High"
max_lights = 128
clustered_forward = true

[post_processing]
enabled = true
hdr = true
tonemapping = "ACES"

[post_processing.bloom]
enabled = true
intensity = 0.5
threshold = 1.0

[post_processing.ambient_occlusion]
enabled = true
method = "SSAO"
samples = 16

[anti_aliasing]
mode = "TAA"

[performance]
resolution_scale = 1.0
vsync = "Adaptive"
```

### Adaptive Quality (Dynamic Resolution)

The engine can automatically adjust settings to maintain target framerate:

```rust
pub struct AdaptiveQualitySettings {
    pub enabled: bool,
    pub target_fps: u32,           // e.g., 60
    pub min_resolution_scale: f32, // e.g., 0.5 (don't go below 50%)
    pub max_resolution_scale: f32, // e.g., 1.0 (don't supersample)
    pub adjustment_speed: f32,     // How fast to adapt
}
```

**How it works:**

```
┌─────────────────────────────────────────────────────────────────┐
│                  Adaptive Quality Loop                           │
├─────────────────────────────────────────────────────────────────┤
│                                                                   │
│  1. Measure frame time over last N frames                        │
│                                                                   │
│  2. Compare to target (e.g., 16.67ms for 60 FPS)                 │
│                                                                   │
│  3. If too slow:                                                 │
│     ├─► First: Lower resolution_scale (fastest impact)          │
│     ├─► Then: Reduce shadow quality                              │
│     └─► Finally: Reduce post-processing                          │
│                                                                   │
│  4. If headroom available:                                       │
│     ├─► Increase resolution_scale                                │
│     └─► Restore quality settings                                 │
│                                                                   │
│  5. Smooth changes to avoid jarring transitions                  │
│                                                                   │
└─────────────────────────────────────────────────────────────────┘
```

### Runtime API for Graphics Options Menu

```rust
impl RenderSettings {
    /// Apply a preset, updating all settings
    pub fn apply_preset(&mut self, preset: QualityPreset);

    /// Get current effective preset (may be Custom if modified)
    pub fn effective_preset(&self) -> QualityPreset;

    /// Validate settings for current platform
    pub fn validate(&self, platform: &PlatformProfile) -> Vec<SettingWarning>;

    /// Save to player preferences
    pub fn save_to_preferences(&self) -> Result<(), Error>;

    /// Load from player preferences (falls back to defaults)
    pub fn load_from_preferences() -> Self;
}

// Example: Graphics options menu
fn build_graphics_menu(settings: &mut RenderSettings) {
    // Overall quality dropdown
    if let Some(preset) = ui.dropdown("Quality", &[Low, Medium, High, Ultra]) {
        settings.apply_preset(preset);
    }

    // Individual settings (show current, allow override)
    settings.shadows.enabled = ui.checkbox("Shadows", settings.shadows.enabled);
    settings.anti_aliasing = ui.dropdown("Anti-Aliasing", &[Off, FXAA, TAA]);
    settings.resolution_scale = ui.slider("Resolution Scale", 0.5, 2.0);

    // Apply button
    if ui.button("Apply") {
        renderer.apply_settings(settings);
        settings.save_to_preferences();
    }
}
```

### Per-Scene Overrides (Optional)

Scenes can override specific settings for artistic/performance reasons:

```rust
/// Attached to a scene to override render settings
#[derive(Component, Serialize, Deserialize)]
pub struct SceneRenderOverrides {
    /// Override ambient lighting for this scene
    pub ambient_color: Option<Vec3>,
    pub ambient_intensity: Option<f32>,

    /// Force specific settings (ignores player preferences)
    pub force_settings: Option<PartialRenderSettings>,

    /// Clamp settings (player can't exceed these)
    pub max_settings: Option<PartialRenderSettings>,
}
```

This allows:
- Stylized scenes to disable certain effects
- Performance-critical scenes to cap quality
- Cutscenes to force high quality momentarily

---

## Reference Implementations

- **Bevy Engine** - Rust, similar ECS architecture
- **wgpu-rs examples** - Low-level wgpu patterns
- **LearnOpenGL** - PBR and shadow tutorials
- **Filament** - Google's mobile PBR renderer
- **Three.js** - WebGL reference for web compat
- **Unreal Engine Scalability** - [Scalability Reference](https://dev.epicgames.com/documentation/en-us/unreal-engine/scalability-reference-for-unreal-engine)

---

*Last Updated: January 2026*
