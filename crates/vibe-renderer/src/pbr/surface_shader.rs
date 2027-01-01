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

use crate::sky_openness::Detail;
use crate::slots::{ClearCoat, LightThrough};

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
    /// The part of the sky that each place sees, from a volume whose cells have this detail
    /// (ADR-0227). Without `probes`.
    pub open_sky: Option<Detail>,
    /// The volume of the air between the camera and the surfaces.
    pub air: bool,
    /// The light in the air, in one texture with that volume (ADR-0174).
    pub lit_air: bool,
    /// Reflection probes, which cover the mirrored sky inside their boxes (ADR-0095).
    pub reflection_probes: bool,
    /// Looks of surfaces: light in bands and a colour for shadows (ADR-0218).
    pub looks: bool,
    /// The clear layer over materials (ADR-0223).
    pub clear_coat: ClearCoat,
    /// Light that passes through thin surfaces to their far side (REQ-RND-154).
    pub light_through: LightThrough,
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
    /// `water_vertex` and `water_pixel`: level water, which mirrors a picture of its own
    /// (ADR-0173).
    LevelWater,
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

    /// The file with the entry points.
    fn file(self) -> Cow<'static, str> {
        match self {
            Self::Forward | Self::ForwardHidingRepeats => shader_file!("surface/forward.wgsl"),
            Self::Deferred => shader_file!("surface/deferred.wgsl"),
            Self::Text => shader_file!("surface/text.wgsl"),
            Self::LevelWater => shader_file!("surface/level_water.wgsl"),
        }
    }

    /// What counts places from the camera, and the files of water that do.
    fn parts_of_places(self) -> Vec<Cow<'static, str>> {
        let mut parts = vec![shader_file!("clip_of_place.wgsl")];
        if matches!(self, Self::Deferred | Self::LevelWater) {
            parts.push(shader_file!("place_of_depth.wgsl"));
        }
        if self == Self::LevelWater {
            parts.push(shader_file!("surface/water_depth.wgsl"));
            parts.push(shader_file!("surface/water_wind.wgsl"));
        }
        parts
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
        parts.extend(self.look_parts(entry));
        parts.extend(self.coat_parts(entry));
        parts.extend(self.through_parts());
        let hides_repeats = entry == SurfaceEntry::ForwardHidingRepeats;
        if hides_repeats || entry == SurfaceEntry::Forward {
            parts.extend([
                crate::shader::material_reads(hides_repeats),
                shader_file!("texture_mapping.wgsl"),
                shader_file!("curvature.wgsl"),
                shader_file!("coat_row.wgsl"),
                shader_file!("level_change.wgsl"),
            ]);
        }
        parts.push(entry.file());
        parts.extend(entry.parts_of_places());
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
    /// the volumes and the grid, from the grid alone, the part of the sky that is open, or
    /// the sky alone.
    fn probe_parts(self) -> Vec<Cow<'static, str>> {
        if let Some(detail) = self.open_sky.filter(|_| !self.probes) {
            // A constant, so that cells with few bits do not pay for the others at each pixel.
            let pairs = format!("const OPEN_PAIRS: u32 = {}u;\n", detail.words() / 2);
            return vec![
                Cow::Owned(pairs),
                shader_file!("surface/indirect_sky_open.wgsl"),
            ];
        }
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

    /// Whether the volume of the openness of the sky is read. The probes know it themselves.
    pub(crate) fn reads_open_sky(self) -> bool {
        self.open_sky.is_some() && !self.probes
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

    /// The files of the looks. The pass that lights all pixels at once reads the look of a
    /// pixel from the G-buffer; the others have it from the material.
    fn look_parts(self, entry: SurfaceEntry) -> Vec<Cow<'static, str>> {
        if !self.looks {
            return vec![shader_file!("surface/look_none.wgsl")];
        }
        let mut parts = vec![shader_file!("surface/look_bands.wgsl")];
        if entry == SurfaceEntry::Deferred {
            parts.push(shader_file!("surface/look_deferred.wgsl"));
        }
        parts
    }

    /// The files of the clear coat. The reflections on the screen serve it with deferred
    /// lighting alone, whose G-buffer has room for it.
    fn coat_parts(self, entry: SurfaceEntry) -> Vec<Cow<'static, str>> {
        if self.clear_coat == ClearCoat::None {
            return vec![shader_file!("surface/coat_none.wgsl")];
        }
        let by_lamps = self.clear_coat == ClearCoat::Layer;
        let on_screen = by_lamps && entry == SurfaceEntry::Deferred;
        let says = format!(
            "const COAT_BY_LAMPS: bool = {by_lamps};\nconst COAT_ON_SCREEN: bool = {on_screen};\n"
        );
        vec![says.into(), shader_file!("surface/coat_layer.wgsl")]
    }

    /// The files of the light that passes through thin surfaces.
    fn through_parts(self) -> Vec<Cow<'static, str>> {
        let sun = shader_file!("surface/through_sun.wgsl");
        match self.light_through {
            LightThrough::None => vec![shader_file!("surface/through_none.wgsl")],
            LightThrough::Directional => {
                vec![sun, shader_file!("surface/through_sun_only.wgsl")]
            }
            LightThrough::All => vec![sun, shader_file!("surface/through_all.wgsl")],
        }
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
    /// `volume_light` (16), the volume of the air (10, 11), the reflection probes (12 to 14),
    /// the table of the looks (19) and the openness of the sky (20 to 23).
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
        if self.reads_open_sky() {
            entries.push(entry(20, texture(FILTERED, D3)));
            entries.push(entry(21, FILTERING));
            entries.push(entry(22, UNIFORM));
            entries.push(entry(23, STORAGE));
        }
        entries.extend(self.air_entries());
        if self.reflection_probes {
            entries.push(entry(12, UNIFORM));
            entries.push(entry(13, texture(FILTERED, CUBE_ARRAY)));
            entries.push(entry(14, FILTERING));
        }
        if self.looks {
            entries.push(entry(19, UNIFORM));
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
mod tests;
