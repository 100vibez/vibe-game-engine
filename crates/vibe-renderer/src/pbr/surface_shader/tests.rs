//! Without a GPU: every shader of a surface is valid and holds what was chosen.

use std::collections::BTreeSet;

use super::*;
use wgpu::naga;

const ENTRIES: [SurfaceEntry; 5] = [
    SurfaceEntry::Forward,
    SurfaceEntry::ForwardHidingRepeats,
    SurfaceEntry::Deferred,
    SurfaceEntry::Text,
    SurfaceEntry::LevelWater,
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
        open_sky: None,
        looks: false,
        clear_coat: ClearCoat::None,
        light_through: LightThrough::None,
    })
}

/// With the part of the sky that is open, beside all else that has no probes, once with fewer
/// bits for each cell, and with the light that passes through thin surfaces.
fn open_sky_cases() -> impl Iterator<Item = (SurfaceShader, SurfaceEntry)> {
    let open = |detail, key| SurfaceShader {
        open_sky: Some(detail),
        ..key
    };
    every_key()
        .filter(|key| !key.probes && !key.probe_volumes && !key.volume_light)
        .map(move |key| open(Detail::Fine, key))
        .chain([open(Detail::Coarse, SurfaceShader::default())])
        .chain(
            [LightThrough::All, LightThrough::Directional].map(|light_through| {
                let key = SurfaceShader::default();
                open(
                    Detail::Fine,
                    SurfaceShader {
                        light_through,
                        ..key
                    },
                )
            }),
        )
        .flat_map(|key| ENTRIES.map(|entry| (key, entry)))
}

/// Every choice with every entry.
fn cases() -> impl Iterator<Item = (SurfaceShader, SurfaceEntry)> {
    every_key()
        .flat_map(|key| ENTRIES.map(|entry| (key, entry)))
        .chain(every_key().filter(|key| key.lamp_shadows).flat_map(|key| {
            let rays = SurfaceShader {
                ray_shadows: true,
                ..key
            };
            [SurfaceEntry::Deferred, SurfaceEntry::LevelWater].map(|entry| (rays, entry))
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
        .chain(open_sky_cases())
        // With looks, beside every way to light a surface that reads no volumes.
        .chain(
            every_key()
                .filter(|key| !key.probe_volumes && !key.volume_light)
                .flat_map(|key| {
                    let looks = SurfaceShader { looks: true, ..key };
                    ENTRIES.map(|entry| (looks, entry))
                }),
        )
        // With clear coats, beside every way to find the light that is mirrored.
        .chain(
            every_key()
                .filter(|key| !key.probe_volumes && !key.contact_shadows)
                .flat_map(|key| [ClearCoat::Layer, ClearCoat::SunAndSky].map(|coat| (key, coat)))
                .flat_map(|(key, clear_coat)| {
                    let coated = SurfaceShader { clear_coat, ..key };
                    ENTRIES.map(|entry| (coated, entry))
                }),
        )
        .chain(thin_cases())
}

/// With light through thin surfaces, beside every shadow and every light of the surroundings,
/// and under a clear coat.
fn thin_cases() -> impl Iterator<Item = (SurfaceShader, SurfaceEntry)> {
    every_key()
        .filter(|key| !key.probe_volumes && !key.contact_shadows && !key.volume_light)
        .flat_map(|key| {
            let thin = |light_through| SurfaceShader {
                light_through,
                ..key
            };
            let coated = SurfaceShader {
                clear_coat: ClearCoat::Layer,
                ..thin(LightThrough::All)
            };
            [
                thin(LightThrough::All),
                thin(LightThrough::Directional),
                coated,
            ]
        })
        .flat_map(|key| ENTRIES.map(|entry| (key, entry)))
}

/// A binding that only the file of one version declares, and whether it is chosen.
type Owner = (&'static str, fn(SurfaceShader) -> bool);
const OWNERS: [Owner; 11] = [
    ("looks", |key| key.looks),
    ("sun_shadow_maps", |key| key.sun_shadows),
    ("local_shadow_maps", |key| key.lamp_shadows),
    ("lamp_visibility", |key| key.ray_shadows && key.lamp_shadows),
    ("contact_shadow", |key| key.contact_shadows),
    ("screen_occlusion", |key| key.occlusion),
    ("probe_grids", |key| key.probes && !key.volume_light),
    ("open_sky_cells", |key| {
        key.open_sky.is_some() && !key.probes
    }),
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

/// Thousands of shaders take one test up to half a minute without optimisation, so they are
/// shared out: a test for each entry, and one more for what is special in it.
mod every_shader_of_a_surface_is_valid_and_its_layouts_hold_exactly_its_bindings {
    use std::collections::HashSet;

    use super::*;

    /// Whether the shader has a part that few scenes choose: lit air, looks, a clear coat or
    /// light through thin surfaces.
    fn is_special(key: SurfaceShader) -> bool {
        let thin = key.light_through != LightThrough::None;
        key.lit_air || key.looks || key.clear_coat != ClearCoat::None || thin
    }

    fn share(entry: SurfaceEntry, special: bool) -> impl Iterator<Item = SurfaceShader> {
        let own = cases().filter(move |(key, e)| *e == entry && is_special(*key) == special);
        own.map(|(key, _)| key)
    }

    fn check(entry: SurfaceEntry, special: bool) {
        for key in share(entry, special) {
            let [declared, used] = bindings(key, entry);
            assert_eq!(declared, used, "declared and not used: {key:?} {entry:?}");
            assert_eq!(used, layout(key), "{key:?} {entry:?}");
        }
    }

    /// Makes a test of each share, and `SHARES` of the same list, so that the last test counts
    /// what the others check.
    macro_rules! shares {
        ($($name:ident: $entry:ident, $special:literal;)*) => {
            const SHARES: &[(SurfaceEntry, bool)] = &[$((SurfaceEntry::$entry, $special)),*];

            $(
                #[test]
                fn $name() {
                    check(SurfaceEntry::$entry, $special);
                }
            )*
        };
    }

    shares! {
        forward_plain: Forward, false;
        forward_special: Forward, true;
        forward_hiding_repeats_plain: ForwardHidingRepeats, false;
        forward_hiding_repeats_special: ForwardHidingRepeats, true;
        deferred_plain: Deferred, false;
        deferred_special: Deferred, true;
        text_plain: Text, false;
        text_special: Text, true;
        level_water_plain: LevelWater, false;
        level_water_special: LevelWater, true;
    }

    #[test]
    fn the_shares_have_every_shader_once() {
        let mut seen = HashSet::new();
        for &(entry, special) in SHARES {
            for key in share(entry, special) {
                assert!(seen.insert((key, entry)), "twice: {key:?} {entry:?}");
            }
        }
        assert_eq!(seen, cases().collect());
        assert_eq!(seen.len(), 7567);
    }
}
