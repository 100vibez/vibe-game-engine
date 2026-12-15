//! The shader of lit surfaces, joined from the versions of the slots that reach into it.
//!
//! Seven slots are asked something inside the shader of a surface: how much of the sun and of
//! a lamp arrives, what the depth of the picture lets through, how open a pixel is to its
//! surroundings, what light comes from around, what reflection probes show, and what the air
//! between the surface and the camera does to its light. Each version is one file that answers
//! with a function of a fixed name (`sun_reaches`, `lamp_reaches`, `contact_reaches`,
//! `screen_occlusion_at`, `light_around`, `light_from_reflection_probes`, `air_between`) and
//! declares the bindings it reads. The shader
//! contains the files of the chosen versions only, and its layouts their bindings only
//! (REQ-RND-029, criterion 9). Binding numbers are fixed, so a layout may leave some out.

use wgpu::{BindGroupLayoutEntry, BindingType, ShaderStages};

const SHARED: &str = include_str!("../shaders/surface/shared.wgsl");
const FOG: &str = include_str!("../shaders/fog.wgsl");
const OCTAHEDRAL: &str = include_str!("../shaders/octahedral.wgsl");
const FORWARD: &str = include_str!("../shaders/surface/forward.wgsl");
const DEFERRED: &str = include_str!("../shaders/surface/deferred.wgsl");
const TEXT: &str = include_str!("../shaders/surface/text.wgsl");

const SUN_CASCADES: &str = include_str!("../shaders/surface/sun_cascades.wgsl");
const SUN_NONE: &str = include_str!("../shaders/surface/sun_none.wgsl");
const LAMPS_SHARED_MAPS: &str = include_str!("../shaders/surface/lamps_shared_maps.wgsl");
const LAMPS_NONE: &str = include_str!("../shaders/surface/lamps_none.wgsl");
const CONTACT_SCREEN_SPACE: &str = include_str!("../shaders/surface/contact_screen_space.wgsl");
const CONTACT_NONE: &str = include_str!("../shaders/surface/contact_none.wgsl");
const OCCLUSION_SCREEN_SPACE: &str = include_str!("../shaders/surface/occlusion_screen_space.wgsl");
const OCCLUSION_NONE: &str = include_str!("../shaders/surface/occlusion_none.wgsl");
const INDIRECT_PROBES: &str = include_str!("../shaders/surface/indirect_probes.wgsl");
const INDIRECT_SKY_ONLY: &str = include_str!("../shaders/surface/indirect_sky_only.wgsl");
const AIR_VOLUME: &str = include_str!("../shaders/surface/air_volume.wgsl");
const AIR_NONE: &str = include_str!("../shaders/surface/air_none.wgsl");
const AIR_RANGE: &str = include_str!("../shaders/air_range.wgsl");
const PROBES: &str = include_str!("../shaders/probes.wgsl");
const PROBES_GRID: &str = include_str!("../shaders/probes_grid.wgsl");
const PROBES_VOLUMES: &str = include_str!("../shaders/probes_volumes.wgsl");
const INDIRECT_PROBE_VOLUMES: &str = include_str!("../shaders/surface/indirect_probe_volumes.wgsl");
const PROBE_COMMON: &str = include_str!("../shaders/probe_common.wgsl");
const REFLECTIONS_PROBES: &str = include_str!("../shaders/surface/reflections_probes.wgsl");
const REFLECTIONS_NONE: &str = include_str!("../shaders/surface/reflections_none.wgsl");
/// What reflection probes show, which the version with probes and the resolve pass of the
/// reflections on the screen read.
pub(crate) const REFLECTION_PROBES: &str = include_str!("../shaders/reflection_probes.wgsl");

/// Which version of each slot the shader of a surface contains. `false` is the version
/// "none", or "sky only" for indirect light.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct SurfaceShader {
    /// Shadow maps of the sun, in cascades.
    pub sun_shadows: bool,
    /// Shadow maps that point and spot lights share.
    pub lamp_shadows: bool,
    /// Rays through the depth pyramid towards the sun.
    pub contact_shadows: bool,
    /// Ambient occlusion measured on the picture.
    pub occlusion: bool,
    /// Probes of indirect light.
    pub probes: bool,
    /// Volumes of probes, read before the grid (ADR-0119). Only with `probes`.
    pub probe_volumes: bool,
    /// The volume of the air between the camera and the surfaces.
    pub air: bool,
    /// Reflection probes, which cover the mirrored sky inside their boxes (ADR-0095).
    pub reflection_probes: bool,
}

/// The entry points that a shader of surfaces is made for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SurfaceEntry {
    /// `vs_main` with `fs_solid` and `fs_main`: objects are drawn one by one.
    Forward,
    /// `vs_deferred` and `fs_deferred`: the pictures of the G-buffer are lit at once.
    Deferred,
    /// `vs_text` with `fs_lit` and `fs_shining`: texts in the world.
    Text,
}

impl SurfaceShader {
    /// The text of the shader: the shared part, the file of each chosen version and the
    /// entry points.
    #[must_use]
    pub fn source(self, entry: SurfaceEntry) -> String {
        let pick = |chosen: bool, version, none| if chosen { version } else { none };
        let mut parts = vec![
            SHARED,
            FOG,
            OCTAHEDRAL,
            pick(self.sun_shadows, SUN_CASCADES, SUN_NONE),
            pick(self.lamp_shadows, LAMPS_SHARED_MAPS, LAMPS_NONE),
            pick(self.contact_shadows, CONTACT_SCREEN_SPACE, CONTACT_NONE),
            pick(self.occlusion, OCCLUSION_SCREEN_SPACE, OCCLUSION_NONE),
        ];
        if self.probes {
            parts.push(INDIRECT_PROBES);
            if self.probe_volumes {
                parts.extend([INDIRECT_PROBE_VOLUMES, PROBES_VOLUMES]);
            } else {
                parts.push(PROBES_GRID);
            }
            parts.extend([PROBES, PROBE_COMMON]);
        } else {
            parts.push(INDIRECT_SKY_ONLY);
        }
        if self.reflection_probes {
            parts.extend([REFLECTIONS_PROBES, REFLECTION_PROBES]);
        } else {
            parts.push(REFLECTIONS_NONE);
        }
        if self.air {
            parts.extend([AIR_VOLUME, AIR_RANGE]);
        } else {
            parts.push(AIR_NONE);
        }
        if entry == SurfaceEntry::Forward {
            parts.extend([crate::shader::TEXTURE_MAPPING, crate::shader::CURVATURE]);
        }
        parts.push(match entry {
            SurfaceEntry::Forward => FORWARD,
            SurfaceEntry::Deferred => DEFERRED,
            SurfaceEntry::Text => TEXT,
        });
        parts.concat()
    }

    /// The bindings of group 3: contact shadows (3, 4) and the shadows of the sun (6 to 8).
    #[must_use]
    pub fn shadow_entries(self) -> Vec<BindGroupLayoutEntry> {
        let mut entries = Vec::new();
        if self.contact_shadows {
            entries.push(entry(3, UNIFORM));
            entries.push(entry(4, texture(UNFILTERED, D2)));
        }
        if self.sun_shadows {
            entries.push(entry(6, texture(DEPTH, D2_ARRAY)));
            entries.push(entry(7, COMPARISON));
            entries.push(entry(8, UNIFORM));
        }
        entries
    }

    /// The bindings of group 6: fog (0), ambient occlusion (1), the shadows of lamps (2, 3
    /// and 9), the probes (4 to 8) and their volumes (15), the volume of the air (10, 11) and
    /// the reflection probes (12 to 14).
    #[must_use]
    pub fn effect_entries(self) -> Vec<BindGroupLayoutEntry> {
        let mut entries = vec![entry(0, UNIFORM)];
        if self.occlusion {
            entries.push(entry(1, texture(FILTERED, D2)));
        }
        if self.lamp_shadows {
            entries.push(entry(2, texture(DEPTH, D2_ARRAY)));
            entries.push(entry(3, UNIFORM));
            entries.push(entry(9, COMPARISON));
        }
        if self.probes {
            entries.push(entry(4, UNIFORM));
            entries.push(entry(5, STORAGE));
            entries.push(entry(6, texture(FILTERED, D2)));
            entries.push(entry(7, texture(FILTERED, D2)));
            entries.push(entry(8, FILTERING));
        }
        if self.probes && self.probe_volumes {
            entries.push(entry(15, STORAGE));
        }
        if self.air {
            entries.push(entry(10, texture(FILTERED, D3)));
            entries.push(entry(11, FILTERING));
        }
        if self.reflection_probes {
            entries.push(entry(12, UNIFORM));
            entries.push(entry(13, texture(FILTERED, CUBE_ARRAY)));
            entries.push(entry(14, FILTERING));
        }
        entries
    }
}

const UNIFORM: BindingType = buffer(wgpu::BufferBindingType::Uniform);
const STORAGE: BindingType = buffer(wgpu::BufferBindingType::Storage { read_only: true });
const COMPARISON: BindingType = BindingType::Sampler(wgpu::SamplerBindingType::Comparison);
const FILTERING: BindingType = BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
const FILTERED: wgpu::TextureSampleType = wgpu::TextureSampleType::Float { filterable: true };
const UNFILTERED: wgpu::TextureSampleType = wgpu::TextureSampleType::Float { filterable: false };
const DEPTH: wgpu::TextureSampleType = wgpu::TextureSampleType::Depth;
const D2: wgpu::TextureViewDimension = wgpu::TextureViewDimension::D2;
const D2_ARRAY: wgpu::TextureViewDimension = wgpu::TextureViewDimension::D2Array;
const D3: wgpu::TextureViewDimension = wgpu::TextureViewDimension::D3;
const CUBE_ARRAY: wgpu::TextureViewDimension = wgpu::TextureViewDimension::CubeArray;

const fn buffer(ty: wgpu::BufferBindingType) -> BindingType {
    BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

const fn texture(
    sample_type: wgpu::TextureSampleType,
    view_dimension: wgpu::TextureViewDimension,
) -> BindingType {
    BindingType::Texture {
        sample_type,
        view_dimension,
        multisampled: false,
    }
}

const fn entry(binding: u32, ty: BindingType) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        ty,
        count: None,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use wgpu::naga;

    const ENTRIES: [SurfaceEntry; 3] = [
        SurfaceEntry::Forward,
        SurfaceEntry::Deferred,
        SurfaceEntry::Text,
    ];

    /// All 256 choices.
    fn every_key() -> impl Iterator<Item = SurfaceShader> {
        (0..=255_u8).map(|bits| SurfaceShader {
            sun_shadows: bits & 1 != 0,
            lamp_shadows: bits & 2 != 0,
            contact_shadows: bits & 4 != 0,
            occlusion: bits & 8 != 0,
            probes: bits & 16 != 0,
            air: bits & 32 != 0,
            reflection_probes: bits & 64 != 0,
            probe_volumes: bits & 128 != 0,
        })
    }

    /// Every choice with every entry.
    fn cases() -> impl Iterator<Item = (SurfaceShader, SurfaceEntry)> {
        every_key().flat_map(|key| ENTRIES.map(|entry| (key, entry)))
    }

    /// A binding that only the file of one version declares, and whether it is chosen.
    type Owner = (&'static str, fn(SurfaceShader) -> bool);
    const OWNERS: [Owner; 7] = [
        ("sun_shadow_maps", |key| key.sun_shadows),
        ("local_shadow_maps", |key| key.lamp_shadows),
        ("contact_shadow", |key| key.contact_shadows),
        ("screen_occlusion", |key| key.occlusion),
        ("probe_grid", |key| key.probes),
        ("air_volume", |key| key.air),
        ("reflection_maps", |key| key.reflection_probes),
    ];

    fn parse(key: SurfaceShader, entry: SurfaceEntry) -> (naga::Module, naga::valid::ModuleInfo) {
        let source = key.source(entry);
        let module = naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|error| panic!("{key:?} {entry:?}: {}", error.emit_to_string(&source)));
        let flags = naga::valid::ValidationFlags::all();
        let info = naga::valid::Validator::new(flags, naga::valid::Capabilities::all())
            .validate(&module)
            .unwrap_or_else(|error| panic!("{key:?} {entry:?}: {error:?}"));
        (module, info)
    }

    /// Bindings of groups 3 and 6 that the shader declares, and those its entry points use.
    fn bindings(key: SurfaceShader, entry: SurfaceEntry) -> [BTreeSet<(u32, u32)>; 2] {
        let (module, info) = parse(key, entry);
        let used_by_any = |handle: naga::Handle<naga::GlobalVariable>| {
            (0..module.entry_points.len()).any(|i| !info.get_entry_point(i)[handle].is_empty())
        };
        let mut declared = BTreeSet::new();
        let mut used = BTreeSet::new();
        for (handle, global) in module.global_variables.iter() {
            let Some(binding) = global
                .binding
                .as_ref()
                .filter(|b| [3, 6].contains(&b.group))
            else {
                continue;
            };
            declared.insert((binding.group, binding.binding));
            if used_by_any(handle) {
                used.insert((binding.group, binding.binding));
            }
        }
        [declared, used]
    }

    fn layout(key: SurfaceShader) -> BTreeSet<(u32, u32)> {
        let shadows = key.shadow_entries().into_iter().map(|e| (3, e.binding));
        let effects = key.effect_entries().into_iter().map(|e| (6, e.binding));
        shadows.chain(effects).collect()
    }

    #[test]
    fn the_shader_of_a_surface_contains_the_chosen_versions_only() {
        for (key, entry) in cases() {
            let source = key.source(entry);
            for (name, chosen) in OWNERS {
                let declared = source.contains(&format!(" {name}:"));
                assert_eq!(declared, chosen(key), "{name} in {key:?} {entry:?}");
            }
        }
    }

    // REQ-RND-024, criterion 3: solid and transparent objects are drawn with these shaders.
    #[test]
    fn req_rnd_024_every_shader_of_a_surface_reads_lamps_only_through_the_lists() {
        for (key, entry) in cases() {
            let source = key.source(entry);
            let reads: Vec<&str> = source.split(" lamps[").skip(1).collect();
            assert_eq!(reads.len(), 1, "{key:?} {entry:?}");
            assert!(reads[0].starts_with("lamp_lists["), "{key:?} {entry:?}");
        }
    }

    #[test]
    fn every_shader_of_a_surface_is_valid_and_its_layouts_hold_exactly_its_bindings() {
        for (key, entry) in cases() {
            let [declared, used] = bindings(key, entry);
            assert_eq!(declared, used, "declared and not used: {key:?} {entry:?}");
            assert_eq!(used, layout(key), "{key:?} {entry:?}");
        }
    }
}
