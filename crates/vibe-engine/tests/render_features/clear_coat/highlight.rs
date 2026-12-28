//! The highlight of the coat over the one of the surface.

use std::f32::consts::PI;

use vibe_engine::renderer::Surface;

use super::*;

/// The light that a full coat reflects at a pixel of the plate, and the part of the light that
/// it lets through, from the formulas of ADR-0223. `lamp` is the place of the lamp, or `None`
/// for the sun.
fn of_coat(rays: &Rays, lamp: Option<Vec3>, pixel: (u32, u32)) -> (f32, f32) {
    let to_eye = -rays.direction(pixel);
    let place = EYE - to_eye * (EYE.z / to_eye.z);
    let (to_light, strength) = lamp.map_or((to_light(), LIGHT), |lamp| {
        let away = lamp - place;
        let strength = LIGHT * AWAY * AWAY / away.length_squared();
        (away.normalize(), strength)
    });
    let normal = Vec3::Z;
    let half = (to_light + to_eye).normalize();
    let a2 = SMOOTH.powi(4);
    let facing = normal.dot(half);
    // Written with the sine, which keeps its digits where the cosine is almost 1.
    let sine2 = normal.cross(half).length_squared();
    let spread = a2 / (PI * (sine2 + a2 * facing * facing).powi(2));
    let (light, eye) = (normal.dot(to_light), normal.dot(to_eye));
    let hidden = light * (eye * eye * (1.0 - a2) + a2).sqrt()
        + eye * (light * light * (1.0 - a2) + a2).sqrt();
    let fresnel = 0.04 + 0.96 * (1.0 - to_eye.dot(half)).powi(5);
    let lobe = spread * 0.5 / hidden * fresnel * light * strength;
    (lobe, 1.0 - fresnel)
}

/// What the coat adds to the light of a pixel, once the light it takes from the surface is
/// given back.
fn added([with, bare]: &[Rgba32FImage; 2], through: f32, pixel: (u32, u32)) -> Vec3 {
    at(with, pixel) - at(bare, pixel) * through
}

/// Criterion 3: two highlights. The narrow one has the colour of the light and the strength of
/// the formulas; the wide one under it is that of the bare metal, less what the coat reflects.
#[test]
fn req_rnd_152_a_coat_adds_a_narrow_highlight_without_a_colour() {
    let lamp = Some(MIDDLE + to_light() * AWAY);
    for (surface, lamp) in [
        (Surface::Deferred, None),
        (Surface::Forward, None),
        (Surface::Deferred, lamp),
        (Surface::Forward, lamp),
    ] {
        let scene_of = if lamp.is_some() {
            under_lamp
        } else {
            under_sun
        };
        let config = RenderConfig {
            surface,
            ..Default::default()
        };
        let scene = scene_of(coated(1.0));
        let drawn = [
            require_gpu!(light(&scene, &config, 0.0)),
            light(&scene_of(coated(0.0)), &config, 0.0).expect("there is a GPU"),
        ];
        let rays = Rays::of(&scene);
        let coat = |pixel| of_coat(&rays, lamp, pixel);

        // Added up over the highlight, since a normal of the G-buffer is stored in steps.
        let near = around(&scene, MIDDLE, 40);
        let found: Vec3 = near.iter().map(|p| added(&drawn, coat(*p).1, *p)).sum();
        let given: f32 = near.iter().map(|p| coat(*p).0).sum();
        assert!(
            (found / given - Vec3::ONE).abs().max_element() < 0.03,
            "{surface:?}: the highlight gives {found}, and {given} is right"
        );

        // It is narrow: 30 centimetres beside its middle only the wide one is left.
        let shown = |place| {
            let pixel = scene.pixel(place, SIZE.0, SIZE.1);
            (
                added(&drawn, coat(pixel).1, pixel).y,
                at(&drawn[1], pixel).y,
            )
        };
        let ((peak, wide_peak), (rest, wide)) = (shown(MIDDLE), shown(MIDDLE + Vec3::X * 0.3));
        assert!(
            rest < 0.01 * peak && wide > 0.5 * wide_peak,
            "{surface:?}: the coat falls from {peak} to {rest}, and the metal from {wide_peak} to {wide}"
        );
    }
}

/// Criterion 4: a strong normal map breaks up the wide highlight, and leaves the narrow one of
/// the coat as it is.
#[test]
fn req_rnd_152_a_normal_map_does_not_reach_the_coat() {
    let map = bumps("clear_coat_bumps");
    let bumpy = |coat| Material {
        normal_texture: Some(map.clone()),
        ..coated(coat)
    };
    let config = RenderConfig::default();
    let scene = under_sun(coated(1.0));
    let rays = Rays::of(&scene);
    let draw = |material| light(&under_sun(material), &config, 0.0);
    let flat = [
        require_gpu!(draw(coated(1.0))),
        draw(coated(0.0)).expect("there is a GPU"),
    ];
    let rough = [bumpy(1.0), bumpy(0.0)].map(|material| draw(material).expect("there is a GPU"));

    let near = around(&scene, MIDDLE, 40);
    let sum = |drawn: &[Rgba32FImage; 2]| -> f32 {
        let of_pixel = |p: &(u32, u32)| added(drawn, of_coat(&rays, None, *p).1, *p).y;
        near.iter().map(of_pixel).sum()
    };
    let (on_flat, on_rough) = (sum(&flat), sum(&rough));
    assert!(
        (on_rough / on_flat - 1.0).abs() < 0.02,
        "the narrow highlight gives {on_rough} over the bumps and {on_flat} without them"
    );
    let changed = |p: &(u32, u32)| (at(&rough[1], *p).x / at(&flat[1], *p).x - 1.0).abs();
    let wide = near.iter().map(changed).sum::<f32>() / near.len() as f32;
    assert!(wide > 0.2, "the bumps change the wide highlight by {wide}");
}

/// Writes a normal map of steep bumps and returns its path.
fn bumps(name: &str) -> String {
    let image = image::RgbaImage::from_fn(64, 64, |x, y| {
        let lean = |along: u32| (along as f32 / 8.0 * PI).sin() * 0.6;
        let normal = Vec3::new(lean(x), lean(y), 1.0).normalize();
        let byte = |part: f32| ((part * 0.5 + 0.5) * 255.0).round() as u8;
        image::Rgba([byte(normal.x), byte(normal.y), byte(normal.z), 255])
    });
    let path = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.png"));
    image.save(&path).expect("save texture");
    path.to_string_lossy().into_owned()
}
