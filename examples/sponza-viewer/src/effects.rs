//! The effects that a key switches on and off.

use vibe_engine::prelude::KeyCode;
use vibe_engine::renderer::{
    Bloom, ContactShadows, Exposure, IndirectLight, Occlusion, Reflections, RenderConfig,
    Smoothing, SunShadows,
};

/// An effect, named by the slot of the configuration that it fills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    SunShadows,
    ContactShadows,
    Occlusion,
    IndirectLight,
    Reflections,
    Bloom,
    Exposure,
    Smoothing,
}

/// The effects with their keys and names.
pub const EFFECTS: [(KeyCode, &str, Effect); 8] = [
    (KeyCode::F1, "F1 sun shadows", Effect::SunShadows),
    (KeyCode::F2, "F2 contact shadows", Effect::ContactShadows),
    (KeyCode::F3, "F3 ambient occlusion", Effect::Occlusion),
    (KeyCode::F4, "F4 indirect light", Effect::IndirectLight),
    (KeyCode::F5, "F5 reflections", Effect::Reflections),
    (KeyCode::F6, "F6 bloom", Effect::Bloom),
    (KeyCode::F7, "F7 automatic exposure", Effect::Exposure),
    (KeyCode::F8, "F8 TAA", Effect::Smoothing),
];

impl Effect {
    pub fn is_on(self, config: &RenderConfig) -> bool {
        match self {
            Self::SunShadows => config.sun_shadows != SunShadows::None,
            Self::ContactShadows => config.contact_shadows != ContactShadows::None,
            Self::Occlusion => config.occlusion != Occlusion::None,
            Self::IndirectLight => config.indirect_light != IndirectLight::SkyOnly,
            Self::Reflections => config.reflections != Reflections::SkyOnly,
            Self::Bloom => config.bloom != Bloom::None,
            Self::Exposure => config.exposure != Exposure::Fixed,
            Self::Smoothing => config.smoothing != Smoothing::None,
        }
    }

    /// Switches the effect off, or on with the settings of the scene.
    pub fn toggle(self, config: &mut RenderConfig) {
        let from = if self.is_on(config) {
            without_effects()
        } else {
            sponza_viewer::config()
        };
        match self {
            Self::SunShadows => config.sun_shadows = from.sun_shadows,
            Self::ContactShadows => config.contact_shadows = from.contact_shadows,
            Self::Occlusion => config.occlusion = from.occlusion,
            Self::IndirectLight => config.indirect_light = from.indirect_light,
            Self::Reflections => config.reflections = from.reflections,
            Self::Bloom => config.bloom = from.bloom,
            Self::Exposure => config.exposure = from.exposure,
            Self::Smoothing => config.smoothing = from.smoothing,
        }
    }
}

fn without_effects() -> RenderConfig {
    RenderConfig {
        sun_shadows: SunShadows::None,
        contact_shadows: ContactShadows::None,
        occlusion: Occlusion::None,
        indirect_light: IndirectLight::SkyOnly,
        reflections: Reflections::SkyOnly,
        bloom: Bloom::None,
        exposure: Exposure::Fixed,
        smoothing: Smoothing::None,
        ..sponza_viewer::config()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_rnd_016_each_key_switches_one_effect_off_and_on_again() {
        let start = sponza_viewer::config();
        for (_, name, effect) in EFFECTS {
            let mut config = start.clone();
            assert!(effect.is_on(&config), "{name} is off at first");
            effect.toggle(&mut config);
            for (_, other, checked) in EFFECTS {
                assert_eq!(checked.is_on(&config), checked != effect, "{name}, {other}");
            }
            effect.toggle(&mut config);
            assert_eq!(config, start, "{name} comes back with other settings");
        }
    }
}
