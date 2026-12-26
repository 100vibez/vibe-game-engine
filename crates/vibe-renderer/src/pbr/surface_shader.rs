//! The shader of lit surfaces, joined from the versions of the slots that reach into it.
//!
//! Eight slots are asked something inside the shader of a surface: how much of the sun and of
//! a lamp arrives, what the depth of the picture lets through, how open a pixel is to its
//! surroundings, what light comes from around, what reflection probes show, what the air
//! between the surface and the camera does to its light, and what light lamps and the shadows
//! of the sun add to the fog there. Each version is one file that answers
//! with a function of a fixed name (`sun_reaches`, `lamp_reaches`, `contact_reaches`,
//! `screen_occlusion_at`, `light_around`, `light_from_reflection_probes`, `air_between`,
//! `light_in_air`) and declares the bindings it reads. The shader contains the files of the chosen versions only, and its layouts their bindings only
//! (REQ-RND-029, criterion 9). Binding numbers are fixed, so a layout may leave some out.

use std::borrow::Cow;

use wgpu::{BindGroupLayoutEntry, BindingType, ShaderStages};

/// What reflection probes show, which the version with probes and the resolve pass of the
/// reflections on the screen read.
#[cfg(test)]
pub(crate) const REFLECTION_PROBES: &str = include_str!("../shaders/reflection_probes.wgsl");

/// Which version of each slot the shader of a surface contains. `false` is the version
/// "none", or "sky only" for indirect light.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct SurfaceShader {
    /// Shadow maps of the sun, in cascades.
    pub sun_shadows: bool,
    /// Shadow maps that point and spot lights share.
    pub lamp_shadows: bool,
    /// Sized-lamp visibility from rays; deferred only, with ordinary maps for fallback.
    pub ray_shadows: bool,
    /// Rays through the depth pyramid towards the sun.
    pub contact_shadows: bool,
    /// Ambient occlusion measured on the picture.
    pub occlusion: bool,
    /// Probes of indirect light.
    pub probes: bool,
    /// Volumes of probes, read before the grid (ADR-0119). Only with `probes`.
    pub probe_volumes: bool,
    /// The light of the probes, volumes and grid, from the pass `volume_light`, which finds
    /// it for each pixel of the G-buffer (ADR-0119). For deferred lighting only, and only with
    /// `probes`; it replaces the reading of probes.
    pub volume_light: bool,
    /// The volume of the air between the camera and the surfaces.
    pub air: bool,
    /// The light in the air, in one texture with that volume (ADR-0174).
    pub lit_air: bool,
    /// Reflection probes, which cover the mirrored sky inside their boxes (ADR-0095).
    pub reflection_probes: bool,
}

/// The entry points that a shader of surfaces is made for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SurfaceEntry {
    /// `vs_main` with `fs_solid` and `fs_main`: objects are drawn one by one.
    Forward,
    /// The same for materials that hide the repeats of their maps (REQ-RND-085).
    ForwardHidingRepeats,
    /// `vs_deferred` and `fs_deferred`: the pictures of the G-buffer are lit at once.
    Deferred,
    /// `vs_text` with `fs_lit` and `fs_shining`: texts in the world.
    Text,
}

impl SurfaceEntry {
    /// The entry that draws objects one by one, some of which hide the repeats of their maps.
    pub(crate) fn objects(hides_repeats: bool) -> Self {
        if hides_repeats {
            Self::ForwardHidingRepeats
        } else {
            Self::Forward
        }
    }
}

impl SurfaceShader {
    /// The text of the shader: the shared part, the file of each chosen version and the
    /// entry points.
    #[must_use]
    pub fn source(self, entry: SurfaceEntry) -> String {
        let mut parts = vec![
            shader_file!("surface/shared.wgsl"),
            shader_file!("lights.wgsl"),
            shader_file!("air_light.wgsl"),
            shader_file!("fog.wgsl"),
            shader_file!("octahedral.wgsl"),
            if self.sun_shadows {
                shader_file!("surface/sun_cascades.wgsl")
            } else {
                shader_file!("surface/sun_none.wgsl")
            },
            if self.lamp_shadows {
                shader_file!("surface/lamps_shared_maps.wgsl")
            } else {
                shader_file!("surface/lamps_none.wgsl")
            },
            if self.contact_shadows {
                shader_file!("surface/contact_screen_space.wgsl")
            } else {
                shader_file!("surface/contact_none.wgsl")
            },
            if self.occlusion {
                shader_file!("surface/occlusion_screen_space.wgsl")
            } else {
                shader_file!("surface/occlusion_none.wgsl")
            },
        ];
        parts.extend(self.map_parts());
        parts.extend(self.optional_parts());
        let hides_repeats = entry == SurfaceEntry::ForwardHidingRepeats;
        if hides_repeats || entry == SurfaceEntry::Forward {
            parts.extend([
                crate::shader::material_reads(hides_repeats),
                shader_file!("texture_mapping.wgsl"),
                shader_file!("curvature.wgsl"),
            ]);
        }
        parts.push(match entry {
            SurfaceEntry::Forward | SurfaceEntry::ForwardHidingRepeats => {
                shader_file!("surface/forward.wgsl")
            }
            SurfaceEntry::Deferred => shader_file!("surface/deferred.wgsl"),
            SurfaceEntry::Text => shader_file!("surface/text.wgsl"),
        });
        parts.concat()
    }

    /// What the versions with shadow maps read, and which visibility of lamps they use.
    fn map_parts(self) -> Vec<Cow<'static, str>> {
        let mut parts = Vec::new();
        if self.lamp_shadows {
            parts.push(if self.ray_shadows {
                shader_file!("surface/lamps_ray.wgsl")
            } else {
                shader_file!("surface/lamps_map_only.wgsl")
            });
            parts.push(shader_file!("lamp_maps.wgsl"));
        }
        if self.sun_shadows {
            parts.push(shader_file!("sun_maps.wgsl"));
        }
        parts
    }

    /// The files of the light of the probes: read from the pass `volume_light`, read from
    /// the volumes and the grid, from the grid alone, or the sky alone.
    fn probe_parts(self) -> Vec<Cow<'static, str>> {
        if !self.probes {
            return vec![shader_file!("surface/indirect_sky_only.wgsl")];
        }
        if self.volume_light {
            return vec![
                shader_file!("surface/indirect_probes.wgsl"),
                shader_file!("surface/probes_screen.wgsl"),
                shader_file!("rgb9e5.wgsl"),
            ];
        }
        // The bindings come first, as they did before the version of the pass `volume_light`,
        // so that the shader of a scene without volumes is the same.
        let mut parts = vec![
            shader_file!("surface/probe_bindings.wgsl"),
            shader_file!("surface/indirect_probes.wgsl"),
        ];
        if self.probe_volumes {
            parts.extend([
                shader_file!("surface/indirect_probe_volumes.wgsl"),
                shader_file!("probes_volumes.wgsl"),
                shader_file!("probes_surfaces.wgsl"),
                shader_file!("probe_volume_list.wgsl"),
                shader_file!("probe_tables.wgsl"),
                shader_file!("probe_cells.wgsl"),
            ]);
        } else {
            parts.push(shader_file!("probes_grid.wgsl"));
        }
        parts.extend([
            shader_file!("probes.wgsl"),
            shader_file!("probe_common.wgsl"),
        ]);
        parts
    }

    /// The files of the probes, the reflection probes and the air, or of their versions
    /// "none".
    fn optional_parts(self) -> Vec<Cow<'static, str>> {
        let mut parts = self.probe_parts();
        if self.reflection_probes {
            parts.extend([
                shader_file!("surface/reflections_probes.wgsl"),
                shader_file!("reflection_probes.wgsl"),
            ]);
        } else {
            parts.push(shader_file!("surface/reflections_none.wgsl"));
        }
        parts.extend(self.air_parts());
        parts
    }

    /// The files of the air of the sky and of the light in the air.
    fn air_parts(self) -> Vec<Cow<'static, str>> {
        let mut parts = Vec::new();
        if self.air {
            parts.extend([
                shader_file!("surface/air_volume.wgsl"),
                shader_file!("air_lookup.wgsl"),
                shader_file!("air_range.wgsl"),
            ]);
        } else {
            parts.push(shader_file!("surface/air_none.wgsl"));
        }
        if self.lit_air {
            parts.extend([
                shader_file!("surface/lit_air.wgsl"),
                shader_file!("lit_air_lookup.wgsl"),
                shader_file!("lit_air_places.wgsl"),
            ]);
        } else {
            parts.push(shader_file!("lit_air_none.wgsl"));
            if self.air {
                parts.push(shader_file!("surface/lit_air_none.wgsl"));
            }
        }
        parts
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
    /// and 9), the probes (4 to 8) and their volumes (15) or the light of the pass
    /// `volume_light` (16), the volume of the air (10, 11) and the reflection probes (12 to 14).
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
        if self.lamp_shadows && self.ray_shadows {
            entries.push(entry(17, STORAGE));
        }
        let read_probes = self.probes && !self.volume_light;
        if read_probes {
            entries.push(entry(4, UNIFORM));
            entries.push(entry(5, STORAGE));
            // Layer 0: the probes being measured; 1: the copy that the picture passes from
            // (ADR-0140).
            entries.push(entry(6, texture(FILTERED, D2_ARRAY)));
            entries.push(entry(7, texture(FILTERED, D2_ARRAY)));
            entries.push(entry(8, FILTERING));
        }
        if read_probes && self.probe_volumes {
            entries.push(entry(15, STORAGE));
        }
        if self.probes && self.volume_light {
            entries.push(entry(16, STORAGE));
        }
        entries.extend(self.air_entries());
        if self.reflection_probes {
            entries.push(entry(12, UNIFORM));
            entries.push(entry(13, texture(FILTERED, CUBE_ARRAY)));
            entries.push(entry(14, FILTERING));
        }
        entries
    }

    /// The texture of the air of the sky and of the light in the air (10, 11), and where each
    /// is in it (18).
    fn air_entries(self) -> Vec<BindGroupLayoutEntry> {
        let mut entries = Vec::new();
        if self.air || self.lit_air {
            entries.push(entry(10, texture(FILTERED, D3)));
            entries.push(entry(11, FILTERING));
        }
        if self.lit_air {
            entries.push(entry(18, UNIFORM));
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

    const ENTRIES: [SurfaceEntry; 4] = [
        SurfaceEntry::Forward,
        SurfaceEntry::ForwardHidingRepeats,
        SurfaceEntry::Deferred,
        SurfaceEntry::Text,
    ];

    /// All 512 choices.
    fn every_key() -> impl Iterator<Item = SurfaceShader> {
        (0..512_u16).map(|bits| SurfaceShader {
            sun_shadows: bits & 1 != 0,
            lamp_shadows: bits & 2 != 0,
            ray_shadows: false,
            contact_shadows: bits & 4 != 0,
            occlusion: bits & 8 != 0,
            probes: bits & 16 != 0,
            air: bits & 32 != 0,
            reflection_probes: bits & 64 != 0,
            probe_volumes: bits & 128 != 0,
            volume_light: bits & 256 != 0,
            lit_air: false,
        })
    }

    /// Every choice with every entry.
    fn cases() -> impl Iterator<Item = (SurfaceShader, SurfaceEntry)> {
        every_key()
            .flat_map(|key| ENTRIES.map(|entry| (key, entry)))
            .chain(every_key().filter(|key| key.lamp_shadows).map(|key| {
                (
                    SurfaceShader {
                        ray_shadows: true,
                        ..key
                    },
                    SurfaceEntry::Deferred,
                )
            }))
            // With and without the air of the sky beside it, and all else that has textures.
            .chain(
                every_key()
                    .filter(|key| !key.probe_volumes)
                    .flat_map(|key| {
                        let lit = SurfaceShader {
                            lit_air: true,
                            ..key
                        };
                        ENTRIES.map(|entry| (lit, entry))
                    }),
            )
    }

    /// A binding that only the file of one version declares, and whether it is chosen.
    type Owner = (&'static str, fn(SurfaceShader) -> bool);
    const OWNERS: [Owner; 9] = [
        ("sun_shadow_maps", |key| key.sun_shadows),
        ("local_shadow_maps", |key| key.lamp_shadows),
        ("lamp_visibility", |key| key.ray_shadows && key.lamp_shadows),
        ("contact_shadow", |key| key.contact_shadows),
        ("screen_occlusion", |key| key.occlusion),
        ("probe_grids", |key| key.probes && !key.volume_light),
        ("air_volume", |key| key.air || key.lit_air),
        ("lit_air", |key| key.lit_air),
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
            // The same immutable list entry is also the identity used to select the ray mask.
            assert!(reads[0].starts_with("lamp_index]"), "{key:?} {entry:?}");
            assert_eq!(
                source.matches("let lamp_index =").count(),
                1,
                "{key:?} {entry:?}"
            );
            assert!(
                source.contains("let lamp_index = lamp_lists[list.x + i];"),
                "{key:?} {entry:?}"
            );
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
