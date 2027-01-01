//! The settings of a project, by category: their names, what each does, and how each is
//! drawn, read and put back to its default.

use egui::{Response, Ui};
use vibe_engine::renderer::{
    Dithering, ExposureChoice, IndirectLight, Quality, RenderChoices, SmoothingChoice, Surface,
    Tonemapping, Transparent, WaterBed, WaterReflection, WaterWaves,
};

use crate::shell::icons;
use crate::shell::theme;

/// The width of the control of a setting.
pub(super) const CONTROL_WIDTH: f32 = 200.0;

const QUALITIES: [(Quality, &str); 5] = [
    (Quality::Off, "Off"),
    (Quality::Low, "Low"),
    (Quality::Medium, "Medium"),
    (Quality::High, "High"),
    (Quality::Ultra, "Ultra"),
];

const SURFACES: [(Surface, &str); 3] = [
    (Surface::Deferred, "Deferred"),
    (Surface::Forward, "Forward"),
    (Surface::None, "None (2D)"),
];

const INDIRECT: [(IndirectLight, &str); 2] = [
    (IndirectLight::SkyOnly, "Sky only"),
    (IndirectLight::Probes, "Probes (bounced light)"),
];

const WATER_REFLECTIONS: [(WaterReflection, &str); 3] = [
    (WaterReflection::MirroredView, "Mirrored view"),
    (WaterReflection::CoarseMirroredView, "Coarse mirrored view"),
    (WaterReflection::SkyAndProbes, "Sky and probes"),
];

const WATER_BEDS: [(WaterBed, &str); 2] = [
    (WaterBed::FromPicture, "From the picture"),
    (WaterBed::Blended, "Blended"),
];

const WATER_WAVES: [(WaterWaves, &str); 4] = [
    (WaterWaves::Four, "4"),
    (WaterWaves::Eight, "8"),
    (WaterWaves::Twelve, "12"),
    (WaterWaves::Sixteen, "16"),
];

const SMOOTHING: [(SmoothingChoice, &str); 3] = [
    (SmoothingChoice::Off, "Off"),
    (SmoothingChoice::Fast, "Fast (FXAA)"),
    (SmoothingChoice::Temporal, "Temporal (TAA)"),
];

const EXPOSURE: [(ExposureChoice, &str); 2] = [
    (ExposureChoice::Fixed, "Fixed (camera)"),
    (ExposureChoice::Adapting, "Adapting"),
];

const CURVES: [(Tonemapping, &str); 5] = [
    (Tonemapping::None, "None"),
    (Tonemapping::Reinhard, "Reinhard"),
    (Tonemapping::ACES, "ACES"),
    (Tonemapping::Filmic, "Filmic"),
    (Tonemapping::AgX, "AgX"),
];

const DITHERING: [(Dithering, &str); 3] = [
    (Dithering::Off, "Off"),
    (Dithering::Still, "Still"),
    (Dithering::NewEachFrame, "New each frame"),
];

/// One setting: its name, what it does, and how it is drawn and copied.
pub(super) struct Setting {
    /// The name of its row and of its control.
    pub(super) name: &'static str,
    /// What it does, in the tooltip of its name.
    pub(super) hint: &'static str,
    /// Draws its control for the choices.
    pub(super) draw: fn(&mut Ui, &'static str, &mut RenderChoices) -> Response,
    /// Copies its value from the first choices into the second.
    pub(super) copy: fn(&RenderChoices, &mut RenderChoices),
    /// Whether it is shown for the choices: the colour of the background only without a
    /// surface, and thin things only with temporal smoothing.
    pub(super) shown: fn(&RenderChoices) -> bool,
}

impl Setting {
    /// Whether the value of the setting in `choices` differs from that in `defaults`.
    pub(super) fn differs(&self, choices: &RenderChoices, defaults: &RenderChoices) -> bool {
        let mut probe = choices.clone();
        (self.copy)(defaults, &mut probe);
        probe != *choices
    }
}

/// A category of settings, which is a section of the page and an item of the list at the
/// left.
pub(super) struct Category {
    pub(super) name: &'static str,
    pub(super) icon: char,
    pub(super) settings: Vec<Setting>,
}

/// The categories of the settings of a project, in their order.
pub(super) fn categories() -> Vec<Category> {
    vec![
        Category {
            name: "Pipeline",
            icon: icons::VIEWPORT,
            settings: vec![surface(), background(), transparent(), mesh_levels()],
        },
        Category {
            name: "Shadows",
            icon: icons::DIRECTIONAL_LIGHT,
            settings: vec![sun_shadows(), lamp_shadows(), contact_shadows()],
        },
        Category {
            name: "Lighting",
            icon: icons::SKY,
            settings: vec![
                indirect_light(),
                sky_openness(),
                ambient_occlusion(),
                reflections(),
                clear_coat(),
                water_reflection(),
                water_bed(),
                ground_layers(),
                water_waves(),
                aerial_perspective(),
                lit_air(),
            ],
        },
        Category {
            name: "Post-processing",
            icon: icons::CAMERA,
            settings: vec![
                smoothing(),
                keep_thin_things(),
                exposure(),
                local_exposure(),
                bloom(),
                tonemapping(),
                sharpness(),
                dithering(),
            ],
        },
    ]
}

fn always(_: &RenderChoices) -> bool {
    true
}

fn pick<T: Copy + PartialEq>(
    ui: &mut Ui,
    name: &'static str,
    value: &mut T,
    options: &[(T, &str)],
) -> Response {
    theme::choose(ui, name, value, options, Some(CONTROL_WIDTH))
}

fn switch(ui: &mut Ui, name: &'static str, on: &mut bool) -> Response {
    theme::check_box(ui, on, name, false)
}

fn surface() -> Setting {
    Setting {
        name: "Surface",
        hint:
            "How solid objects are drawn and lit. None draws only sprites and text, for 2D games.",
        draw: |ui, name, choices| pick(ui, name, &mut choices.surface, &SURFACES),
        copy: |from, to| to.surface = from.surface,
        shown: always,
    }
}

fn background() -> Setting {
    Setting {
        name: "Background",
        hint: "The colour behind everything when there is no surface.",
        draw: |ui, name, choices| {
            let response = ui.color_edit_button_srgb(&mut choices.background);
            response.accessible_name(name)
        },
        copy: |from, to| to.background = from.background,
        shown: |choices| choices.surface == Surface::None,
    }
}

fn transparent() -> Setting {
    Setting {
        name: "Transparent objects",
        hint: "Objects that show what is behind them, sorted and blended.",
        draw: |ui, name, choices| {
            let mut on = choices.transparent == Transparent::SortedBlended;
            let response = switch(ui, name, &mut on);
            choices.transparent = if on {
                Transparent::SortedBlended
            } else {
                Transparent::None
            };
            response
        },
        copy: |from, to| to.transparent = from.transparent,
        shown: always,
    }
}

fn sun_shadows() -> Setting {
    Setting {
        name: "Sun shadows",
        hint: "The shadows of the sun, in cascades over the view.",
        draw: |ui, name, choices| pick(ui, name, &mut choices.sun_shadows, &QUALITIES),
        copy: |from, to| to.sun_shadows = from.sun_shadows,
        shown: always,
    }
}

fn lamp_shadows() -> Setting {
    Setting {
        name: "Lamp shadows",
        hint: "The shadows of point and spot lights.",
        draw: |ui, name, choices| pick(ui, name, &mut choices.lamp_shadows, &QUALITIES),
        copy: |from, to| to.lamp_shadows = from.lamp_shadows,
        shown: always,
    }
}

fn contact_shadows() -> Setting {
    Setting {
        name: "Contact shadows",
        hint: "Short shadows where objects touch, traced on the screen.",
        draw: |ui, name, choices| switch(ui, name, &mut choices.contact_shadows),
        copy: |from, to| to.contact_shadows = from.contact_shadows,
        shown: always,
    }
}

fn indirect_light() -> Setting {
    Setting {
        name: "Indirect light",
        hint: "Light that arrives from around a place: from the sky only, or bounced between \
               surfaces and kept in probes.",
        draw: |ui, name, choices| pick(ui, name, &mut choices.indirect_light, &INDIRECT),
        copy: |from, to| to.indirect_light = from.indirect_light,
        shown: always,
    }
}

fn sky_openness() -> Setting {
    Setting {
        name: "Openness of the sky",
        hint: "Lets the sky light each surface only as far as it sees it: less under a bridge, in \
               a wood or indoors. The probes know this themselves. Keep it off in a game with a \
               cabin that is driven: the inside of a thing that moves is not darkened yet. \
               From High on it is not for driving faster than 108 km/h.",
        draw: |ui, name, choices| pick(ui, name, &mut choices.sky_openness, &QUALITIES),
        copy: |from, to| to.sky_openness = from.sky_openness,
        shown: |choices| {
            choices.indirect_light == IndirectLight::SkyOnly && choices.surface != Surface::None
        },
    }
}

fn ambient_occlusion() -> Setting {
    Setting {
        name: "Ambient occlusion",
        hint: "Darkens creases and corners that light from around reaches less.",
        draw: |ui, name, choices| pick(ui, name, &mut choices.ambient_occlusion, &QUALITIES),
        copy: |from, to| to.ambient_occlusion = from.ambient_occlusion,
        shown: always,
    }
}

fn reflections() -> Setting {
    Setting {
        name: "Reflections",
        hint: "Reflections traced on the screen. Off leaves the reflections of the sky.",
        draw: |ui, name, choices| pick(ui, name, &mut choices.reflections, &QUALITIES),
        copy: |from, to| to.reflections = from.reflections,
        shown: always,
    }
}

fn mesh_levels() -> Setting {
    Setting {
        name: "Levels of detail",
        hint:
            "How soon models that have levels change to coarser ones. Off draws the finest always.",
        draw: |ui, name, choices| pick(ui, name, &mut choices.mesh_levels, &QUALITIES),
        copy: |from, to| to.mesh_levels = from.mesh_levels,
        shown: always,
    }
}

fn clear_coat() -> Setting {
    Setting {
        name: "Clear coat",
        hint: "The clear layer of materials such as the paint of a car. Low has the sun and the sky in it alone.",
        draw: |ui, name, choices| pick(ui, name, &mut choices.clear_coat, &QUALITIES),
        copy: |from, to| to.clear_coat = from.clear_coat,
        shown: always,
    }
}

fn water_reflection() -> Setting {
    Setting {
        name: "Water reflection",
        hint: "What level water mirrors. Mirrored view is for level Ultra: it draws the scene a second time. The coarse one draws less of it: simpler models, and no small things. Sky and probes draws it once: the bank and what stands in the water are not mirrored unless a reflection probe holds them.",
        draw: |ui, name, choices| {
            pick(ui, name, &mut choices.water_reflection, &WATER_REFLECTIONS)
        },
        copy: |from, to| to.water_reflection = from.water_reflection,
        shown: always,
    }
}

fn water_bed() -> Setting {
    Setting {
        name: "Water bed",
        hint: "How the bed is seen through level water with a depth. From the picture it moves with the ripples and loses its red first. Blended is for level Low: it stands still and fades evenly.",
        draw: |ui, name, choices| pick(ui, name, &mut choices.water_bed, &WATER_BEDS),
        copy: |from, to| to.water_bed = from.water_bed,
        shown: always,
    }
}

fn ground_layers() -> Setting {
    Setting {
        name: "Ground layers",
        hint: "Scanned ground near the camera, for materials that name layers of it. Medium mixes two layers on a pixel, up to 40 m. Low and Off show the baked maps alone.",
        draw: |ui, name, choices| pick(ui, name, &mut choices.ground_layers, &QUALITIES),
        copy: |from, to| to.ground_layers = from.ground_layers,
        shown: always,
    }
}

fn water_waves() -> Setting {
    Setting {
        name: "Water waves",
        hint: "How many waves are drawn on level water that has a wind. 4 is for level Low. The wind stays the same: what is not drawn makes the water rough.",
        draw: |ui, name, choices| pick(ui, name, &mut choices.water_waves, &WATER_WAVES),
        copy: |from, to| to.water_waves = from.water_waves,
        shown: always,
    }
}

fn aerial_perspective() -> Setting {
    Setting {
        name: "Aerial perspective",
        hint: "The air between the camera and far surfaces, which fades them into the sky.",
        draw: |ui, name, choices| switch(ui, name, &mut choices.aerial_perspective),
        copy: |from, to| to.aerial_perspective = from.aerial_perspective,
        shown: always,
    }
}

fn lit_air() -> Setting {
    Setting {
        name: "Light in the air",
        hint: "Lamps light the fog, and shadows of the sun are seen in it. Needs a fog that is lit and exponential.",
        draw: |ui, name, choices| switch(ui, name, &mut choices.lit_air),
        copy: |from, to| to.lit_air = from.lit_air,
        shown: always,
    }
}

fn smoothing() -> Setting {
    Setting {
        name: "Smoothing",
        hint: "How the edges of objects are smoothed.",
        draw: |ui, name, choices| pick(ui, name, &mut choices.smoothing, &SMOOTHING),
        copy: |from, to| to.smoothing = from.smoothing,
        shown: always,
    }
}

fn keep_thin_things() -> Setting {
    Setting {
        name: "Keep thin things",
        hint: "Temporal smoothing keeps things thinner than a pixel, such as wires far away, \
               calm. They follow changed light later: turn it off for strobes.",
        draw: |ui, name, choices| switch(ui, name, &mut choices.keep_thin_things),
        copy: |from, to| to.keep_thin_things = from.keep_thin_things,
        shown: |choices| choices.smoothing == SmoothingChoice::Temporal,
    }
}

fn exposure() -> Setting {
    Setting {
        name: "Exposure",
        hint: "How bright the picture is made: as the camera sets it, or adapting to the light.",
        draw: |ui, name, choices| pick(ui, name, &mut choices.exposure, &EXPOSURE),
        copy: |from, to| to.exposure = from.exposure,
        shown: always,
    }
}

fn local_exposure() -> Setting {
    Setting {
        name: "Local exposure",
        hint: "Parts far brighter than the rest, such as a daylit window seen from a room, \
               are made darker so that they keep their detail.",
        draw: |ui, name, choices| switch(ui, name, &mut choices.local_exposure),
        copy: |from, to| to.local_exposure = from.local_exposure,
        shown: always,
    }
}

fn bloom() -> Setting {
    Setting {
        name: "Bloom",
        hint: "A glow around the bright parts of the picture.",
        draw: |ui, name, choices| switch(ui, name, &mut choices.bloom),
        copy: |from, to| to.bloom = from.bloom,
        shown: always,
    }
}

fn tonemapping() -> Setting {
    Setting {
        name: "Tone mapping",
        hint: "The curve that turns the light of the picture into the colours of the display.",
        draw: |ui, name, choices| pick(ui, name, &mut choices.tonemapping, &CURVES),
        copy: |from, to| to.tonemapping = from.tonemapping,
        shown: always,
    }
}

fn sharpness() -> Setting {
    Setting {
        name: "Sharpness",
        hint: "Brings back fine detail that smoothing takes from the picture. 0 changes \
               nothing, 0.5 is a good value with temporal smoothing, and near 1 edges get \
               bright and dark rims. A scene can have its own.",
        draw: |ui, name, choices| {
            let slider = egui::Slider::new(&mut choices.sharpness, 0.0..=1.0).max_decimals(2);
            ui.add(slider).accessible_name(name)
        },
        copy: |from, to| to.sharpness = from.sharpness,
        shown: always,
    }
}

fn dithering() -> Setting {
    Setting {
        name: "Dithering",
        hint: "Noise of one step before the picture is rounded to the steps of the display, \
               so that a colour that changes slowly shows no bands. Still: the same pattern \
               in every frame. A scene can choose another. Turn it off for a 2D game whose \
               pictures must keep the colours of their files.",
        draw: |ui, name, choices| pick(ui, name, &mut choices.dithering, &DITHERING),
        copy: |from, to| to.dithering = from.dithering,
        shown: always,
    }
}
