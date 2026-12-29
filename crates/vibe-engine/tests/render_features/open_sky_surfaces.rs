//! REQ-RND-156: the openness of the sky for rough mirrors, for clear coats and under cards with a
//! mask.

use vibe_engine::advanced::math::camera::rh::view::look_at_mat4;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::renderer::{Material, Mesh, QualityTier, SkyOpenness};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::split_texture;
use crate::open_sky::{at_rest, light, matt, reference, room, scene, v, Block};
use crate::surface_looks::SIZE;

const TIERS: [QualityTier; 3] = [QualityTier::Low, QualityTier::Medium, QualityTier::High];

/// A picture of one colour.
fn plain(name: &str, colour: [u8; 4]) -> String {
    split_texture(name, colour, colour)
}

// REQ-RND-156, criterion 2
#[test]
fn req_rnd_156_a_rough_floor_mirrors_no_sky_in_a_closed_room() {
    let rough = Material {
        roughness: 0.6,
        metallic: 1.0,
        ..Default::default()
    };
    let (eye, place) = (v(0.5, 2.0, 2.6), v(0.3, 0.0, 0.2));
    let span = vec![[v(-40.0, 5.0, -4.0), v(40.0, 6.0, 4.0)]];
    // Its walls hide what the camera mirrors, which is 40 degrees above the ground.
    let cut = vec![
        [v(-60.0, 0.0, -9.0), v(60.0, 14.0, -3.3)],
        [v(-60.0, 0.0, 3.3), v(60.0, 14.0, 9.0)],
    ];
    let sees = |boxes: &[Block], openness| {
        let scene = scene(eye, place, boxes, &rough);
        light(&scene, place, openness)
    };
    let Some(whole) = sees(&[], SkyOpenness::None).map(reference) else {
        return;
    };
    for tier in TIERS {
        let sees = |boxes: &[Block]| sees(boxes, SkyOpenness::Cells(tier)).expect("a GPU") / whole;
        let (open, under, closed) = (sees(&[]), sees(&span), sees(&room()));
        let cut = sees(&cut);
        println!("{tier:?}: open ground {open:.3}, under a span {under:.3}, a room {closed:.3}");
        println!("{tier:?}: in a cut {cut:.3}");
        assert!(cut < open - 0.2, "{tier:?}: {cut} in a cut");
        assert!(open > 0.7, "{tier:?}: {open} on open ground");
        assert!(under < open - 0.2, "{tier:?}: {under} under a span");
        assert!(closed < 0.05, "{tier:?}: {closed} in a closed room");
    }
}

/// How open the sky is to the coat of a floor whose normal map leans the surface below it.
///
/// The light of the surface below is known from the same floor without a coat, and the part that
/// the coat reflects from both floors under the whole sky.
fn seen_by_coat(boxes: &[Block], normals: &str, tier: QualityTier) -> Option<f32> {
    let (eye, place) = (v(0.0, 3.0, 3.0), Vec3::ZERO);
    let floor = |coat: f32| Material {
        base_color: v(0.0, 0.0, 0.0).extend(1.0),
        roughness: 0.9,
        clearcoat: coat,
        clearcoat_roughness: 0.05,
        ..Default::default()
    };
    let sees = |coat: f32, openness| {
        let floor = floor(coat).with_normal_texture(normals.to_owned());
        light(&scene(eye, place, boxes, &floor), place, openness)
    };
    let (bare, coated) = (sees(0.0, SkyOpenness::None)?, sees(1.0, SkyOpenness::None)?);
    // The even sky has a brightness of 1. Without room above the bare floor, or with a coat that
    // adds nothing, the share would be of anything.
    let part = reference(coated - bare) / reference(1.0 - bare);
    println!(
        "the coat adds {:.4} to {bare:.4}, a share of {part:.4}",
        coated - bare
    );
    assert!((0.02..1.0).contains(&part), "the coat reflects {part}");
    let openness = SkyOpenness::Cells(tier);
    let (bare, coated) = (sees(0.0, openness)?, sees(1.0, openness)?);
    Some((coated - (1.0 - part) * bare) / part)
}

// REQ-RND-156, criterion 2
#[test]
fn req_rnd_156_a_clear_coat_has_its_own_view_of_the_sky() {
    // A slit of sky along x, into which the coat mirrors, and a roof with a slit behind it.
    let slit = |low: f32, high: f32| {
        [
            [v(-60.0, 4.0, -40.0), v(60.0, 5.0, low)],
            [v(-60.0, 4.0, high), v(60.0, 5.0, 40.0)],
        ]
    };
    // The coat mirrors straight to z = -4 at that height.
    let (open, closed) = (slit(-6.5, -2.0), slit(2.0, 6.5));
    let flat = plain("coat_flat", [128, 128, 255, 255]);
    let leaning = [
        plain("coat_leans_x", [218, 128, 218, 255]),
        plain("coat_leans_y", [128, 218, 218, 255]),
        plain("coat_leans_back", [128, 38, 218, 255]),
    ];
    let mut wrong = Vec::new();
    for tier in TIERS {
        for (name, boxes, is_open) in [("open", &open, true), ("closed", &closed, false)] {
            let Some(own) = seen_by_coat(boxes, &flat, tier) else {
                return;
            };
            let others = leaning
                .each_ref()
                .map(|normals| seen_by_coat(boxes, normals, tier).expect("a GPU"));
            println!("{tier:?}, {name}: {own:.3}, with a leaning surface below {others:.3?}");
            let is_right = if is_open { own > 0.7 } else { own < 0.4 };
            let keeps = others.iter().all(|other| (other - own).abs() < 0.05);
            if !is_right || !keeps {
                wrong.push(format!("{tier:?}, {name}: {own:.3}, {others:.3?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// REQ-RND-156, criterion 7
#[test]
fn req_rnd_156_a_card_holds_back_what_its_mask_draws() {
    // A card 1 m above the floor, seen from beside it.
    let (eye, place) = (v(0.0, 0.5, 6.0), Vec3::ZERO);
    let card = |alpha: u8, material_alpha: f32, cutoff: f32| {
        let mut scene = scene(eye, place, &[], &matt());
        let picture = plain(&format!("card_{alpha}"), [255, 255, 255, alpha]);
        let mut card = matt()
            .with_base_color_texture(picture)
            .with_alpha_cutoff(cutoff);
        card.base_color.w = material_alpha;
        scene.cube(v(0.0, 1.0, 0.0), v(8.0, 0.02, 8.0), card);
        light(&scene, place, SkyOpenness::Cells(QualityTier::Medium))
    };
    let Some(solid) = card(255, 1.0, 0.5) else {
        return;
    };
    let none = scene(eye, place, &[], &matt());
    let none = light(&none, place, SkyOpenness::Cells(QualityTier::Medium)).expect("a GPU");
    assert!(
        solid < 0.5 * none,
        "a solid card gives no shade: {solid}, {none}"
    );
    // The mask draws what is at least at the cutoff.
    let cases = [
        ("102 of 255 at 0.5", (102, 1.0, 0.5), none),
        ("153 of 255 at 0.5", (153, 1.0, 0.5), solid),
        ("153 of 255 at 0.7", (153, 1.0, 0.7), none),
        (
            "153 of 255, half of it by the material",
            (153, 0.5, 0.5),
            none,
        ),
    ];
    let mut wrong = Vec::new();
    for (name, (alpha, material_alpha, cutoff), expected) in cases {
        let light = card(alpha, material_alpha, cutoff).expect("a GPU");
        println!("{name}: {light:.3}, expected {expected:.3}");
        if (light - expected).abs() > 0.02 * none {
            wrong.push(format!("{name}: {light:.3}, expected {expected:.3}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Sixteen places of a floor. The share of a card is in the bits of 2 x 2 cells beside one another,
/// and again in the next 2 x 2, so they lie on an even grid over just these, for each level by its
/// narrowest cells.
fn over_the_pattern(tier: QualityTier) -> impl Iterator<Item = Vec3> {
    let cell = match tier {
        QualityTier::Low => 1.0,
        QualityTier::Medium => 0.5,
        _ => 0.25,
    };
    let along = move |step: usize| (step as f32 + 0.5) / 4.0 * 2.0 * cell;
    (0..16).map(move |number| v(along(number % 4), 0.0, along(number / 4)))
}

/// What a smooth floor mirrors at these places under a wide card. With `is_closed` a small roof
/// under the card hides what the floor mirrors there, 7.8 m away: the light that is left is what the
/// hidden sky sends back under the same card.
fn mirrored(card: Option<&Material>, is_closed: bool, tier: QualityTier) -> Option<Vec<f32>> {
    let smooth = Material {
        roughness: 0.1,
        metallic: 1.0,
        ..Default::default()
    };
    let from = v(0.2, 2.0, 2.6);
    let turn = Quat::from_mat4(&look_at_mat4(from, Vec3::ZERO, Vec3::Y).inverse());
    let mut scene = scene(from, Vec3::ZERO, &[], &smooth);
    if let Some(card) = card {
        let card = scene.doc.spawn("Card").material(card.clone());
        let card = card.position(0.0, 6.0, 0.0).scale(80.0, 1.0, 80.0);
        card.component("Mesh", &Mesh::plane()).build();
    }
    if is_closed {
        scene.cube(v(0.4, 5.9, -6.8), v(9.0, 0.1, 9.0), matt());
    }
    let mut renderer = at_rest(1.0, &scene, SkyOpenness::Cells(tier))?;
    let light = |place: Vec3| {
        renderer.move_camera(place + from, turn);
        let picture = renderer.render_hdr(20).expect("a frame should render");
        picture.get_pixel(SIZE.0 / 2, SIZE.1 / 2).0[1]
    };
    Some(over_the_pattern(tier).map(light).collect())
}

/// A card of whose picture so many quarters are drawn.
fn partly_drawn(tier: QualityTier, quarters: u32) -> Material {
    let image = image::RgbaImage::from_fn(64, 64, |x, _| {
        let alpha = if x < 16 * quarters { 255 } else { 0 };
        image::Rgba([255, 255, 255, alpha])
    });
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    let path = folder.join(format!("card_of_{quarters}_quarters_{tier:?}.png"));
    image.save(&path).expect("save texture");
    matt()
        .with_base_color_texture(path.to_string_lossy().into_owned())
        .with_alpha_cutoff(0.5)
}

/// The mean of these places is what the card lets through. One place alone can be farther off.
fn check_the_share_in_a_mirror(tier: QualityTier) {
    let Some(open) = mirrored(None, false, tier) else {
        return;
    };
    let mut wrong = Vec::new();
    for quarters in [1, 2, 3] {
        let (card, through) = (partly_drawn(tier, quarters), 1.0 - quarters as f32 / 4.0);
        let under = mirrored(Some(&card), false, tier).expect("a GPU");
        let closed = mirrored(Some(&card), true, tier).expect("a GPU");
        let all = under.iter().zip(&closed).zip(&open);
        let shares = all.map(|((under, closed), open)| {
            // A place that the roof takes no light from tells nothing of the card.
            let gap = reference(open - closed);
            assert!(gap > 0.5 * open, "{tier:?}, {through}: {closed} of {open}");
            (under - closed) / gap
        });
        let shares: Vec<f32> = shares.collect();
        assert_eq!(shares.len(), 16);
        assert!(shares.iter().all(|share| share.is_finite()), "{shares:?}");
        let mean = shares.iter().sum::<f32>() / shares.len() as f32;
        let line = format!("{tier:?}, {through}: {mean:.3} on average, {shares:.2?}");
        println!("{line}");
        if (mean - through).abs() > 0.1 {
            wrong.push(line);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// REQ-RND-156, criterion 7
#[test]
fn req_rnd_156_a_smooth_floor_mirrors_the_share_of_a_card_at_low() {
    check_the_share_in_a_mirror(QualityTier::Low);
}

// REQ-RND-156, criterion 7
#[test]
fn req_rnd_156_a_smooth_floor_mirrors_the_share_of_a_card_at_medium() {
    check_the_share_in_a_mirror(QualityTier::Medium);
}

// REQ-RND-156, criterion 7
#[test]
fn req_rnd_156_a_smooth_floor_mirrors_the_share_of_a_card_at_high() {
    check_the_share_in_a_mirror(QualityTier::High);
}

// REQ-RND-156, criterion 12
#[test]
fn req_rnd_156_what_is_seen_hides_the_sky_and_what_only_casts_a_shadow_does_not() {
    let (eye, place) = (v(0.5, 2.0, 2.6), v(0.3, 0.0, 0.2));
    let under = |mesh: Option<Mesh>, openness| {
        let mut scene = scene(eye, place, &[], &matt());
        if let Some(mesh) = mesh {
            let roof = scene.doc.spawn("Roof").position(0.0, 5.5, 0.0);
            let roof = roof.scale(80.0, 1.0, 8.0).material(matt());
            roof.component("Mesh", &mesh).build();
        }
        light(&scene, place, openness)
    };
    if under(None, SkyOpenness::None).is_none() {
        return;
    }
    for tier in TIERS {
        let under = |mesh| under(mesh, SkyOpenness::Cells(tier)).expect("a GPU");
        let (open, roof) = (under(None), under(Some(Mesh::cube())));
        let none = under(Some(Mesh::cube().without_shadow()));
        let only = under(Some(Mesh::cube().shadow_only()));
        println!("{tier:?}: open {open:.3}, roof {roof:.3}, no shadow {none:.3}, only {only:.3}");
        assert!(roof < 0.8 * open, "{tier:?}: {roof} of {open}");
        assert!(
            (none - roof).abs() < 0.01 * open,
            "{tier:?}: {none}, {roof}"
        );
        assert!(
            (only - open).abs() < 0.01 * open,
            "{tier:?}: {only}, {open}"
        );
    }
}
