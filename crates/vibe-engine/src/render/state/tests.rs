//! The settings that the frame is drawn with.

mod sun_edge;

use super::*;
use vibe_renderer::{AntiAliasingMode, QualityTier};

#[test]
fn frame_settings_smooth_edges_as_the_configuration_says() {
    let mut config = RenderConfig::default();
    config.smoothing = Smoothing::Fast(vibe_renderer::FxaaSettings::default());
    assert_eq!(
        frame_settings(&config).anti_aliasing,
        AntiAliasingMode::FXAA
    );
    config.smoothing = Smoothing::Temporal;
    assert_eq!(frame_settings(&config).anti_aliasing, AntiAliasingMode::TAA);
}

#[test]
fn frame_settings_take_the_cascades_of_the_shadows_of_the_sun() {
    let mut config = RenderConfig::default();
    let cascades = QualityTier::Low.csm_config();
    config.sun_shadows = SunShadows::Cascades(cascades);

    assert_eq!(frame_settings(&config).cascades, cascades);
}
