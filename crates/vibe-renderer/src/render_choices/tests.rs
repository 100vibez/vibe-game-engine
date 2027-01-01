use super::*;
use crate::ssao::SsaoSettings;

// REQ-RND-052, criterion 2
#[test]
fn req_rnd_052_the_default_choices_are_the_default_frame() {
    assert_eq!(RenderChoices::default().config(), RenderConfig::default());
    let empty: RenderChoices = serde_json::from_str("{}").expect("an empty file is read");
    assert_eq!(empty, RenderChoices::default());
}

// REQ-RND-052, criterion 2
#[test]
fn req_rnd_052_a_choice_gives_the_ready_set_of_its_tier() {
    let config = RenderChoices::for_new_project().config();
    let expected = RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        lamp_shadows: LampShadows::of(QualityTier::High),
        indirect_light: IndirectLight::Probes,
        occlusion: Occlusion::ScreenSpace(QualityTier::Medium.ssao_settings()),
        contact_shadows: ContactShadows::ScreenSpace(ContactShadowSettings::default()),
        reflections: Reflections::ScreenSpace(QualityTier::Medium.ssr_settings()),
        light_through: LightThrough::All,
        local_exposure: LocalExposure::BilateralGrid(LocalExposureSettings::default()),
        bloom: Bloom::Glow(BloomSettings::default()),
        smoothing: Smoothing::Temporal,
        ..Default::default()
    };
    assert_eq!(config, expected);
}

// REQ-RND-162, criterion 1
#[test]
fn req_rnd_162_each_level_of_the_ground_has_its_cells_and_its_reach() {
    let detail = |terrain: Quality| {
        let choices = RenderChoices {
            terrain,
            ..Default::default()
        };
        let detail = choices.config().terrain;
        detail.map(|detail| (detail.grid, detail.reach))
    };
    assert_eq!(detail(Quality::Off), None);
    assert_eq!(detail(Quality::Low), Some((16, 0.0)));
    assert_eq!(detail(Quality::Medium), Some((32, 0.0)));
    assert_eq!(detail(Quality::High), Some((64, 0.0)));
    assert_eq!(detail(Quality::Ultra), Some((64, 3.0)));
    assert_eq!(RenderChoices::default().terrain, Quality::High);
    let low: RenderChoices = serde_json::from_str(r#"{ "terrain": "Low" }"#).expect("read");
    assert_eq!(low.terrain, Quality::Low);
}

// REQ-RND-052, criterion 1
#[test]
fn req_rnd_052_the_choices_are_written_and_read_by_their_names() {
    let choices = RenderChoices::for_new_project();
    let text = serde_json::to_string_pretty(&choices).expect("written");
    assert!(text.contains(r#""sun_shadows": "High""#), "{text}");
    assert!(text.contains(r#""indirect_light": "Probes""#), "{text}");
    assert!(text.contains(r#""smoothing": "Temporal""#), "{text}");
    let read: RenderChoices = serde_json::from_str(&text).expect("read");
    assert_eq!(read, choices);
}

// REQ-RND-052, criterion 1
#[test]
fn req_rnd_052_a_field_or_a_word_that_is_not_known_is_refused() {
    let field = serde_json::from_str::<RenderChoices>(r#"{ "sun_shadow": "High" }"#);
    assert!(field
        .expect_err("unknown")
        .to_string()
        .contains("sun_shadow"));
    let word = serde_json::from_str::<RenderChoices>(r#"{ "sun_shadows": "Highest" }"#);
    assert!(word.expect_err("unknown").to_string().contains("Highest"));
}

// REQ-RND-152, criterion 7
#[test]
fn req_rnd_163_a_project_chooses_the_mirror_and_the_bed_of_its_water_apart() {
    let file = r#"{ "water_reflection": "MirroredView", "water_bed": "Blended" }"#;
    let choices: RenderChoices = serde_json::from_str(file).expect("a file is read");
    let config = choices.config();
    assert_eq!(config.water_reflection, WaterReflection::MirroredView);
    assert_eq!(config.water_bed, WaterBed::Blended);
    let file = r#"{ "water_reflection": "SkyAndProbes" }"#;
    let choices: RenderChoices = serde_json::from_str(file).expect("a file is read");
    let config = choices.config();
    assert_eq!(config.water_reflection, WaterReflection::SkyAndProbes);
    assert_eq!(config.water_bed, WaterBed::FromPicture);
}

#[test]
fn req_rnd_163_the_levels_of_quality_of_water() {
    let of = |tier| (WaterBed::of(tier), WaterReflection::of(tier));
    let sky = WaterReflection::SkyAndProbes;
    let mirror = WaterReflection::MirroredView;
    assert_eq!(of(QualityTier::Low), (WaterBed::Blended, sky));
    assert_eq!(of(QualityTier::Medium), (WaterBed::FromPicture, sky));
    assert_eq!(of(QualityTier::High), (WaterBed::FromPicture, sky));
    assert_eq!(of(QualityTier::Ultra), (WaterBed::FromPicture, mirror));
}

#[test]
fn req_rnd_164_a_project_chooses_how_many_waves_its_water_has() {
    let read = |file: &str| -> WaterWaves {
        let choices: RenderChoices = serde_json::from_str(file).expect("a file is read");
        choices.config().water_waves
    };
    assert_eq!(read("{}"), WaterWaves::Twelve);
    assert_eq!(read(r#"{ "water_waves": "Four" }"#), WaterWaves::Four);
    let count = |tier| WaterWaves::of(tier).count();
    assert_eq!((count(QualityTier::Low), count(QualityTier::High)), (4, 12));
}

#[test]
fn req_rnd_152_the_clear_coat_is_a_choice_with_two_forms() {
    let read =
        |text: &str| -> RenderChoices { serde_json::from_str(text).expect("the choice is read") };
    let form = |text: &str| read(text).config().clear_coat;
    // A file from before the choice was there.
    assert_eq!(form("{}"), ClearCoat::Layer);
    assert_eq!(form(r#"{ "clear_coat": "High" }"#), ClearCoat::Layer);
    assert_eq!(form(r#"{ "clear_coat": "Medium" }"#), ClearCoat::Layer);
    assert_eq!(form(r#"{ "clear_coat": "Low" }"#), ClearCoat::SunAndSky);
    assert_eq!(form(r#"{ "clear_coat": "Off" }"#), ClearCoat::None);
}

// REQ-RND-154, criterion 7
#[test]
fn req_rnd_154_light_through_thin_surfaces_is_a_choice_with_two_forms() {
    let read =
        |text: &str| -> RenderChoices { serde_json::from_str(text).expect("the choice is read") };
    let form = |text: &str| read(text).config().light_through;
    // A file from before the choice was there.
    assert_eq!(form("{}"), LightThrough::All);
    assert_eq!(form(r#"{ "light_through": "Ultra" }"#), LightThrough::All);
    assert_eq!(form(r#"{ "light_through": "Medium" }"#), LightThrough::All);
    assert_eq!(
        form(r#"{ "light_through": "Low" }"#),
        LightThrough::Directional
    );
    assert_eq!(form(r#"{ "light_through": "Off" }"#), LightThrough::None);
}

// REQ-RND-055, criterion 4
#[test]
fn req_rnd_055_the_air_is_a_choice_that_is_on_by_default() {
    let on = RenderChoices::default().config();
    assert_eq!(on.aerial_perspective, AerialPerspective::default());
    assert!(matches!(
        on.aerial_perspective,
        AerialPerspective::Volume(_)
    ));
    let off: RenderChoices =
        serde_json::from_str(r#"{ "aerial_perspective": false }"#).expect("the choice is read");
    assert_eq!(off.config().aerial_perspective, AerialPerspective::None);
}

// REQ-RND-021, criterion 12
#[test]
fn req_rnd_021_a_project_can_let_go_of_thin_things() {
    // A file from before the choice was there.
    let old: RenderChoices =
        serde_json::from_str(r#"{ "smoothing": "Temporal" }"#).expect("the file is read");
    assert!(old.config().keep_thin_things);
    let off: RenderChoices =
        serde_json::from_str(r#"{ "keep_thin_things": false }"#).expect("the choice is read");
    assert!(!off.config().keep_thin_things);
}

// REQ-RND-075, criterion 5
#[test]
fn req_rnd_075_local_exposure_is_a_choice_of_new_projects() {
    assert_eq!(RenderConfig::default().local_exposure, LocalExposure::None);
    let read: RenderChoices =
        serde_json::from_str(r#"{ "local_exposure": true }"#).expect("the choice is read");
    assert_eq!(
        read.config().local_exposure,
        LocalExposure::BilateralGrid(LocalExposureSettings::default())
    );
    assert!(RenderChoices::for_new_project().local_exposure);
}

// REQ-RND-052, criterion 3
#[test]
fn req_rnd_052_what_the_choices_do_not_describe_stays() {
    let mut config = RenderConfig::default();
    config.output.exposure = 1.5;
    config.debug.hiz_mip = 2;
    config.occlusion = Occlusion::ScreenSpace(SsaoSettings::default());
    RenderChoices::default().apply_to(&mut config);
    assert_eq!(config.output.exposure, 1.5);
    assert_eq!(config.debug.hiz_mip, 2);
    assert_eq!(config.occlusion, Occlusion::None);
}
