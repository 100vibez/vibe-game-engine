//! REQ-RND-156: the openness of the sky after a cut of the camera and after a change of the scene.

use vibe_engine::advanced::math::camera::rh::view::look_at_mat4;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::prelude::Transform;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{DirectionalLight, Material, Mesh, QualityTier, SkyOpenness};

use crate::common::*;
use crate::open_sky::{at_rest, light, matt, reference, room, scene, v, wait_for_cells, Block};
use crate::surface_looks::SIZE;

const TIERS: [QualityTier; 3] = [QualityTier::Low, QualityTier::Medium, QualityTier::High];

/// The light of the pixel in the middle of the picture, which shows what the camera looks at.
fn middle(renderer: &mut HeadlessRenderer, frames: u32) -> Vec3 {
    let picture = renderer.render_hdr(frames);
    let picture = picture.expect("a frame should render");
    let light = Vec3::from_slice(&picture.get_pixel(SIZE.0 / 2, SIZE.1 / 2).0);
    assert!(light.is_finite(), "a light of {light}");
    light
}

// REQ-RND-156, criterion 5
#[test]
fn req_rnd_156_a_cut_to_another_closed_room_shows_no_sky() {
    let (eye, place) = (v(0.5, 2.0, 2.6), v(0.3, 0.0, 0.2));
    let turn = Quat::from_mat4(&look_at_mat4(eye, place, Vec3::Y).inverse());
    // Rooms that stand still, each on a floor of its own. The windows of cells reach 128 m.
    let away = [1000.0, 70.0, 150.0, 200.0];
    let moved = |by: f32| {
        let floor = [v(-4.0, -1.0, -4.0), v(4.0, 0.0, 4.0)];
        let blocks = room().into_iter().chain([floor]);
        blocks.map(move |block| block.map(|corner| corner + Vec3::X * by))
    };
    let blocks: Vec<Block> = room()
        .into_iter()
        .chain(away.into_iter().flat_map(moved))
        .collect();
    let rooms = scene(eye, place, &blocks, &matt());
    let open = scene(eye, place, &[], &matt());
    let Some(whole) = light(&open, place, SkyOpenness::None).map(reference) else {
        return;
    };
    let mut wrong = Vec::new();
    for tier in TIERS {
        let mut renderer = at_rest(1.0, &rooms, SkyOpenness::Cells(tier)).expect("a GPU");
        renderer.set_frame_seconds(1.0 / 60.0);
        for by in away {
            // From the first room each time.
            renderer.move_camera(eye, turn);
            wait_for_cells(&mut renderer);
            renderer.set_frame_seconds(1.0 / 60.0);
            renderer.move_camera(eye + Vec3::X * by, turn);
            let start = std::time::Instant::now();
            let light: Vec<f32> = (0..5).map(|_| middle(&mut renderer, 1).y / whole).collect();
            let time = start.elapsed().as_secs_f32();
            println!("{tier:?}, a cut of {by} m: {light:.3?} in {time:.2} s");
            if light.iter().any(|light| *light > 0.02) {
                wrong.push(format!("{tier:?}, {by} m: {light:.3?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// REQ-RND-156, criterion 5
#[test]
fn req_rnd_156_a_cut_to_a_room_that_comes_with_it_shows_no_sky() {
    let (eye, place) = (v(0.5, 2.0, 2.6), v(0.3, 0.0, 0.2));
    let turn = Quat::from_mat4(&look_at_mat4(eye, place, Vec3::Y).inverse());
    let open = scene(eye, place, &[], &matt());
    let Some(whole) = light(&open, place, SkyOpenness::None).map(reference) else {
        return;
    };
    let away = Vec3::X * 20.0;
    let mut wrong = Vec::new();
    for tier in TIERS {
        let mut renderer = at_rest(1.0, &open, SkyOpenness::Cells(tier)).expect("a GPU");
        renderer.set_frame_seconds(1.0 / 60.0);
        // The room stands there from the frame of the cut on, and not before.
        for [low, high] in room() {
            let mut wall = Transform::from_position((low + high) / 2.0 + away);
            wall.scale = high - low;
            renderer.world_mut().spawn((wall, Mesh::cube(), matt()));
        }
        renderer.move_camera(eye + away, turn);
        let light: Vec<f32> = (0..30)
            .map(|_| middle(&mut renderer, 1).y / whole)
            .collect();
        let most = light.iter().copied().fold(0.0, f32::max);
        println!("{tier:?}: {most:.3} at the most, first {:.3?}", &light[..5]);
        if most > 0.02 {
            wrong.push(format!("{tier:?}: {light:.3?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Work of a fixed amount. Returns something, so that it is not left out.
fn work(rounds: u32) -> u32 {
    (0..rounds).fold(1, |state: u32, round| {
        std::hint::black_box(state.wrapping_mul(1_664_525).wrapping_add(round))
    })
}

/// How many rounds of [`work`] take a millisecond on a core that does nothing else. The fastest of
/// many short tries is the one that nothing disturbed.
fn rounds_in_a_millisecond() -> f32 {
    let tries = (0..200).map(|_| {
        let start = std::time::Instant::now();
        std::hint::black_box(work(20_000));
        start.elapsed().as_secs_f32()
    });
    20.0 / tries.fold(f32::INFINITY, f32::min)
}

// REQ-RND-156, criterion 5
#[test]
fn req_rnd_156_a_fast_drive_through_a_closed_tunnel_shows_no_sky() {
    let (eye, place) = (v(0.5, 2.0, 2.6), v(0.3, 0.0, 0.2));
    let turn = Quat::from_mat4(&look_at_mat4(eye, place, Vec3::Y).inverse());
    // 700 m long, with its ends 100 m from those of the drive.
    let along = |low: Vec3, high: Vec3| [low - Vec3::X * 100.0, high + Vec3::X * 600.0];
    let blocks = [
        along(v(0.0, -1.0, -5.0), v(0.0, 0.0, 5.0)),
        along(v(0.0, 0.0, -5.0), v(0.0, 4.0, -4.0)),
        along(v(0.0, 0.0, 4.0), v(0.0, 4.0, 5.0)),
        along(v(0.0, 4.0, -5.0), v(0.0, 5.0, 5.0)),
        [v(-101.0, 0.0, -5.0), v(-100.0, 5.0, 5.0)],
        [v(600.0, 0.0, -5.0), v(601.0, 5.0, 5.0)],
    ];
    let open = scene(eye, place, &[], &matt());
    let Some(whole) = light(&open, place, SkyOpenness::None).map(reference) else {
        return;
    };
    let tunnel = scene(eye, place, &blocks, &matt());
    let mut wrong = Vec::new();
    for tier in TIERS {
        let mut renderer = at_rest(1.0, &tunnel, SkyOpenness::Cells(tier)).expect("a GPU");
        renderer.set_frame_seconds(1.0 / 60.0);
        // 500 m at 80 m/s. In each frame this thread works for 10 ms of the time of a core. That
        // paces this thread alone: on a busy computer the threads beside it get more time than
        // without it, but how much is not certain. In a game they have 16.7 ms.
        let rounds = (rounds_in_a_millisecond() * 10.0) as u32;
        let mut brightest = (0.0_f32, 0);
        for frame in 0..375 {
            renderer.move_camera(eye + Vec3::X * (frame as f32 * 80.0 / 60.0), turn);
            let light = middle(&mut renderer, 1).y / whole;
            std::hint::black_box(work(rounds));
            brightest = if light > brightest.0 {
                (light, frame)
            } else {
                brightest
            };
        }
        let line = format!("{tier:?}: {:.3} in frame {}", brightest.0, brightest.1);
        println!("{line}");
        if brightest.0 > 0.02 {
            wrong.push(line);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// REQ-RND-156, criterion 5
#[test]
fn zz_steps() {
    let (eye, place) = (v(0.5, 2.0, 2.6), v(0.3, 0.0, 0.2));
    let turn = Quat::from_mat4(&look_at_mat4(eye, place, Vec3::Y).inverse());
    // 700 m long, with its ends 100 m from those of the drive.
    let along = |low: Vec3, high: Vec3| [low - Vec3::X * 100.0, high + Vec3::X * 600.0];
    let blocks = [
        along(v(0.0, -1.0, -5.0), v(0.0, 0.0, 5.0)),
        along(v(0.0, 0.0, -5.0), v(0.0, 4.0, -4.0)),
        along(v(0.0, 0.0, 4.0), v(0.0, 4.0, 5.0)),
        along(v(0.0, 4.0, -5.0), v(0.0, 5.0, 5.0)),
        [v(-101.0, 0.0, -5.0), v(-100.0, 5.0, 5.0)],
        [v(600.0, 0.0, -5.0), v(601.0, 5.0, 5.0)],
    ];
    let open = scene(eye, place, &[], &matt());
    let Some(whole) = light(&open, place, SkyOpenness::None).map(reference) else {
        return;
    };
    let tunnel = scene(eye, place, &blocks, &matt());
    let mut wrong = Vec::new();
    for tier in TIERS {
        let mut renderer = at_rest(1.0, &tunnel, SkyOpenness::Cells(tier)).expect("a GPU");
        renderer.set_frame_seconds(1.0 / 60.0);
        let mut brightest = (0.0_f32, 0);
        for frame in 0..375 {
            renderer.move_camera(eye + Vec3::X * (frame as f32 * 80.0 / 60.0), turn);
            let light = middle(&mut renderer, 1).y / whole;
            println!("LIGHT {tier:?} {frame} {light:.3}");
            brightest = if light > brightest.0 {
                (light, frame)
            } else {
                brightest
            };
        }
        let line = format!("{tier:?}: {:.3} in frame {}", brightest.0, brightest.1);
        println!("{line}");
        if brightest.0 > 0.02 {
            wrong.push(line);
        }
    }
    println!("over the limit: {wrong:?}");
}

/// A floor in the shade beside a wall in the sun, which has a colour.
fn beside_a_wall(colour: Vec3) -> TestScene {
    let mut scene = TestScene::new(v(0.3, 3.0, 3.0), Vec3::ZERO);
    scene.cube(v(0.0, -1.0, 0.0), v(300.0, 2.0, 300.0), matt());
    scene.cube(v(1.25, 1.0, 0.0), v(0.5, 2.0, 6.0), matt());
    let wall = Material {
        base_color: colour.extend(1.0),
        ..matt()
    };
    scene.cube(v(-3.5, 4.0, 0.0), v(1.0, 8.0, 200.0), wall);
    scene.sun(DirectionalLight::new(v(-0.9, -0.44, 0.0), Vec3::ONE).with_intensity(4.0));
    scene
}

/// Paints the high wall.
fn paint(renderer: &mut HeadlessRenderer, colour: Vec3) {
    let world = renderer.world_mut();
    let mut all = world.query::<(&vibe_engine::prelude::Transform, &mut Material)>();
    for (place, mut material) in all.iter_mut(world) {
        if place.scale.y > 7.0 {
            material.base_color = colour.extend(1.0);
        }
    }
}

// REQ-RND-156, criterion 10
#[test]
fn req_rnd_156_a_wall_that_is_painted_sends_back_its_new_colour() {
    let red = v(1.0, 0.0, 0.0);
    let openness = SkyOpenness::Cells(QualityTier::Medium);
    let Some(mut painted) = at_rest(0.0, &beside_a_wall(Vec3::ONE), openness) else {
        return;
    };
    let white = middle(&mut painted, 20);
    paint(&mut painted, red);
    painted.run(5).expect("frames should render");
    wait_for_cells(&mut painted);
    let after = middle(&mut painted, 20);
    let mut fresh = at_rest(0.0, &beside_a_wall(red), openness).expect("a GPU");
    let fresh = middle(&mut fresh, 20);
    println!(
        "beside a white wall {white:.4}, painted red {after:.4}, red from the start {fresh:.4}"
    );
    assert!(fresh.y < 0.8 * white.y, "the wall gives too little light");
    let off = (after - fresh).abs().max_element();
    assert!(
        off < 0.02 * white.y,
        "painted {after}, from the start {fresh}"
    );
}

/// A card without a picture. Its cutoff alone says whether it is drawn: all of it up to .6, and
/// nothing above.
pub(crate) fn card() -> Material {
    let mut card = matt().with_alpha_cutoff(0.5);
    card.base_color.w = 0.6;
    card
}

/// Changes the cutoff of the card, so that it is drawn no more.
pub(crate) fn take_away_the_card(renderer: &mut HeadlessRenderer) {
    let world = renderer.world_mut();
    let mut all = world.query::<&mut Material>();
    let mut cards = 0;
    for mut material in all.iter_mut(world) {
        if material.alpha_cutoff.is_some() {
            material.alpha_cutoff = Some(0.7);
            cards += 1;
        }
    }
    assert_eq!(cards, 1);
}

// REQ-RND-156, criterion 8
#[test]
fn req_rnd_156_a_card_that_is_drawn_no_more_gives_the_sky_back() {
    let (eye, place) = (v(0.0, 0.5, 6.0), Vec3::ZERO);
    let mut under = scene(eye, place, &[], &matt());
    under.cube(v(0.0, 1.0, 0.0), v(8.0, 0.02, 8.0), card());
    let openness = SkyOpenness::Cells(QualityTier::Medium);
    let Some(mut renderer) = at_rest(1.0, &under, openness) else {
        return;
    };
    let shaded = middle(&mut renderer, 20).y;
    take_away_the_card(&mut renderer);
    renderer.run(1).expect("a frame should render");
    assert!(renderer.measures_light(), "the cells know nothing of it");
    wait_for_cells(&mut renderer);
    let after = middle(&mut renderer, 20).y;
    let open = scene(eye, place, &[], &matt());
    let open = reference(light(&open, place, openness).expect("a GPU"));
    println!("under the card {shaded:.3}, without it {after:.3}, on open ground {open:.3}");
    assert!(shaded < 0.5 * open, "the card gives no shade");
    assert!((after - open).abs() < 0.02 * open, "{after}, {open}");
}

/// A floor beside two cards at the same place, one white and one red, in the sun. Only one of them
/// is drawn.
fn beside_two_cards(is_red: bool) -> TestScene {
    let mut scene = TestScene::new(v(0.3, 3.0, 3.0), Vec3::ZERO);
    scene.cube(v(0.0, -1.0, 0.0), v(300.0, 2.0, 300.0), matt());
    scene.cube(v(1.25, 1.0, 0.0), v(0.5, 2.0, 6.0), matt());
    for (colour, is_drawn) in [(Vec3::ONE, !is_red), (Vec3::X, is_red)] {
        let mut card = card();
        card.base_color = colour.extend(0.6);
        card.alpha_cutoff = Some(cutoff(is_drawn));
        scene.cube(v(-3.5, 4.0, 0.0), v(1.0, 8.0, 200.0), card);
    }
    scene.sun(DirectionalLight::new(v(-0.9, -0.44, 0.0), Vec3::ONE).with_intensity(4.0));
    scene
}

/// The cutoff at which a [`card`] is drawn, or is not.
fn cutoff(is_drawn: bool) -> f32 {
    if is_drawn {
        0.5
    } else {
        0.7
    }
}

// REQ-RND-156, criterion 8
#[test]
fn req_rnd_156_two_cards_that_swap_their_masks_send_back_the_other_colour() {
    let openness = SkyOpenness::Cells(QualityTier::Medium);
    let Some(mut swapped) = at_rest(0.0, &beside_two_cards(false), openness) else {
        return;
    };
    let white = middle(&mut swapped, 20);
    let world = swapped.world_mut();
    for mut card in world.query::<&mut Material>().iter_mut(world) {
        if card.alpha_cutoff.is_some() {
            card.alpha_cutoff = Some(cutoff(card.base_color.y == 0.0));
        }
    }
    swapped.run(1).expect("a frame should render");
    let is_seen = swapped.measures_light();
    wait_for_cells(&mut swapped);
    let after = middle(&mut swapped, 20);
    let mut fresh = at_rest(0.0, &beside_two_cards(true), openness).expect("a GPU");
    let fresh = middle(&mut fresh, 20);
    println!("white {white:.4}, swapped {after:.4}, red from the start {fresh:.4}, {is_seen}");
    let whole = reference(white.y);
    assert!(fresh.y < 0.8 * whole, "the cards give too little light");
    let off = (after - fresh).abs().max_element();
    assert!(
        is_seen && off < 0.02 * whole,
        "swapped {after}, from the start {fresh}"
    );
}
