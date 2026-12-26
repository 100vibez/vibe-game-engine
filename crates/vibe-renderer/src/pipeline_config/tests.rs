use super::*;

#[test]
fn validate_rejects_zero_scale() {
    let mut config = RenderConfig::default();
    config.output.scale = 0.0;

    assert_eq!(config.validate(), Err(ConfigError::InvalidOutputScale));
}

// REQ-RND-064, criterion 1
#[test]
fn req_rnd_064_a_fixed_view_is_drawn_at_its_own_size_and_needs_one() {
    let fixed = |width, height| RenderConfig {
        smoothing: Smoothing::FixedView(crate::FixedView::new(width, height)),
        ..RenderConfig::for_2d()
    };
    for window in [(1, 1), (319, 179), (1920, 1080), (5000, 300)] {
        assert_eq!(fixed(320, 180).render_size(window), (320, 180));
        assert_eq!(RenderConfig::for_2d().render_size(window), window);
    }
    assert_eq!(fixed(320, 180).validate(), Ok(()));
    for (width, height) in [(0, 180), (320, 0)] {
        let error = fixed(width, height).validate();
        assert_eq!(error, Err(ConfigError::EmptyFixedView));
    }
    let mut scaled = fixed(320, 180);
    scaled.output.scale = 0.5;
    assert_eq!(scaled.validate(), Err(ConfigError::ScaleWithFixedView));
    assert_eq!(fixed(320, 180).anti_aliasing(), AntiAliasingMode::Off);
}

#[test]
fn validate_accepts_default() {
    let config = RenderConfig::default();
    assert_eq!(config.validate(), Ok(()));
}

// REQ-RND-043, criterion 5
#[test]
fn req_rnd_043_what_needs_a_surface_is_refused_by_its_name() {
    type Change = fn(&mut RenderConfig);
    let settings: [(&str, Change); 3] = [
        ("occlusion", |c| {
            c.occlusion = Occlusion::ScreenSpace(SsaoSettings::default());
        }),
        ("contact_shadows", |c| {
            c.contact_shadows = ContactShadows::ScreenSpace(Default::default());
        }),
        ("reflections", |c| {
            c.reflections = Reflections::ScreenSpace(SsrSettings::default());
        }),
    ];
    assert_eq!(RenderConfig::for_2d().validate(), Ok(()));
    for (name, choose) in settings {
        let mut config = RenderConfig::for_2d();
        choose(&mut config);
        let error = config.validate().expect_err(name).to_string();
        assert!(error.contains(&format!("`{name}`")), "{error}");
        assert!(error.contains("`Surface::None`"), "{error}");
        config.surface = Surface::Deferred;
        assert_eq!(config.validate(), Ok(()), "{name} with a surface");
    }
}
