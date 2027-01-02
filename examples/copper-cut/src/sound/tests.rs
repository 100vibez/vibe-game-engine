//! The numbers of the sound sheet, measured on the samples. How it sounds is for an ear.

use super::*;

const RATE: u32 = 48_000;

/// What the car does at the turns `rpm`, on a dry road without a rock beside it.
fn at(rpm: f32, torque: f32) -> Now {
    let now = Now::default();
    now.rpm.set(rpm);
    now.torque.set(torque);
    now.rock_delay.set(0.036);
    now
}

/// The frames of `seconds`, after half a second in which everything has settled.
fn settled(now: &Now, seconds: f32) -> Vec<[f32; 2]> {
    let mut mixer = Mixer::new(now, RATE);
    render(&mut mixer, now, 0.5);
    render(&mut mixer, now, seconds)
}

fn render(mixer: &mut Mixer, now: &Now, seconds: f32) -> Vec<[f32; 2]> {
    let frames = (seconds * RATE as f32) as usize;
    (0..frames).map(|_| mixer.frame(now)).collect()
}

/// The level in decibels.
fn level(frames: &[[f32; 2]]) -> f32 {
    let power: f32 = frames.iter().flatten().map(|x| x * x).sum();
    10.0 * (power / (2 * frames.len()) as f32).log10()
}

/// How much of the pitch is in both sides together.
fn tone(frames: &[[f32; 2]], pitch: f32) -> f32 {
    let turn = std::f32::consts::TAU * pitch / RATE as f32;
    let (mut a, mut b) = (0.0, 0.0);
    for (index, [left, right]) in frames.iter().enumerate() {
        let (sin, cos) = (turn * index as f32).sin_cos();
        a += (left + right) * cos;
        b += (left + right) * sin;
    }
    a.hypot(b) / frames.len() as f32
}

#[test]
fn the_engine_fires_four_times_for_each_turn_of_the_dial() {
    for (rpm, fires) in [(950.0, 63.3), (4200.0, 280.0), (7500.0, 500.0)] {
        let mut motor = motor::Cylinders::new(rpm, RATE as f32);
        for _ in 0..RATE * 3 {
            motor.next(rpm, 1.0, false);
        }
        let found = motor.fired() as f32 / 3.0;
        assert!((found - fires).abs() < 0.5, "{rpm}: {found}");
    }
}

#[test]
fn the_note_and_its_double_are_heard_on_one_speaker() {
    let frames = settled(&at(4200.0, 1.0), 1.0);
    let beside = tone(&frames, 317.0);
    for pitch in [280.0, 560.0] {
        let found = tone(&frames, pitch);
        assert!(found > 5.0 * beside, "{pitch}: {found} {beside}");
    }
}

#[test]
fn a_lift_is_heard_while_the_turns_are_still_the_same() {
    let now = at(6000.0, 1.0);
    let mut mixer = Mixer::new(&now, RATE);
    render(&mut mixer, &now, 0.5);
    let pull = level(&render(&mut mixer, &now, 0.2));
    now.torque.set(0.0);
    render(&mut mixer, &now, 0.15);
    let lift = level(&render(&mut mixer, &now, 0.2));
    assert!(pull - lift > 6.0, "{pull} {lift}");
    // The compression growls on.
    assert!(lift > -40.0, "{lift}");
}

#[test]
fn the_cut_of_a_shift_takes_16_decibels_and_gives_them_back() {
    let now = at(6000.0, 1.0);
    let mut mixer = Mixer::new(&now, RATE);
    render(&mut mixer, &now, 0.5);
    let before = level(&render(&mut mixer, &now, 0.2));
    now.cut.store(true, Ordering::Relaxed);
    render(&mut mixer, &now, 0.03);
    let cut = level(&render(&mut mixer, &now, 0.05));
    now.cut.store(false, Ordering::Relaxed);
    render(&mut mixer, &now, 0.05);
    let after = level(&render(&mut mixer, &now, 0.2));
    assert!((before - cut - 16.0).abs() < 2.0, "{before} {cut}");
    assert!((before - after).abs() < 1.0, "{before} {after}");
}

/// The frames at which something louder than `floor` begins, after 60 ms of quiet.
fn begins(frames: &[f32], floor: f32) -> Vec<usize> {
    let mut found: Vec<usize> = Vec::new();
    let mut last = None;
    for (index, sample) in frames.iter().enumerate() {
        if sample.abs() > floor {
            if last.is_none_or(|last| index - last > 2_880) {
                found.push(index);
            }
            last = Some(index);
        }
    }
    found
}

#[test]
fn two_axles_at_12_metres_a_second_are_10800_frames_apart_whenever_their_news_comes() {
    // The news of the first axle comes 3 ms late and that of the second 14 ms.
    let now = at(950.0, 0.0);
    let quiet = at(950.0, 0.0);
    let (mut mixer, mut without) = (Mixer::new(&now, RATE), Mixer::new(&quiet, RATE));
    let mut heard = Vec::new();
    for frame in 0..RATE {
        if frame == 9_600 + 144 {
            strike(&now, 0, 0.2);
        }
        if frame == 9_600 + 10_800 + 672 {
            strike(&now, 1, 0.425);
        }
        // What the engine gives is the same in both, so that the iron is left.
        heard.push(mixer.frame(&now)[0] - without.frame(&quiet)[0]);
    }
    let found = begins(&heard, 0.004);
    assert_eq!(found.len(), 2, "{found:?}");
    let apart = found[1] - found[0];
    assert!(apart.abs_diff(10_800) <= 24, "{apart} frames apart");
}

#[test]
fn a_reset_forgets_a_hit_that_is_still_to_come() {
    let now = at(950.0, 0.0);
    let quiet = at(950.0, 0.0);
    let (mut mixer, mut without) = (Mixer::new(&now, RATE), Mixer::new(&quiet, RATE));
    let mut loudest = 0.0_f32;
    for frame in 0..RATE / 2 {
        match frame {
            4_800 => strike(&now, 0, 0.1),
            5_300 => drop(now.resets.fetch_add(1, Ordering::Relaxed)),
            _ => {}
        }
        loudest = loudest.max((mixer.frame(&now)[0] - without.frame(&quiet)[0]).abs());
    }
    assert!(loudest < 1.0e-4, "{loudest}");
}

#[test]
fn the_slate_gives_the_engine_back_at_the_left_and_not_between_the_cuts() {
    let sides = |rock: f32| {
        let now = at(4200.0, 1.0);
        now.rock.set(rock);
        let frames = settled(&now, 1.0);
        let side = |index: usize| frames.iter().map(|f| f[index] * f[index]).sum::<f32>();
        (side(0), side(1))
    };
    let ((left, right), (open_left, open_right)) = (sides(1.0), sides(0.0));
    assert!(left / open_left > 1.02 * right / open_right);
    for (station, share) in [
        (0.0, 1.0),
        (118.0, 1.0),
        (140.0, 0.0),
        (200.0, 1.0),
        (330.0, 0.0),
    ] {
        assert!((slate_at(station) - share).abs() < 1.0e-6, "{station}");
    }
    // At station 40 the road is 3.3 m wide on each side of its middle, and the car is 1.65 m
    // to the right: 6.13 m to the slate, 35.7 ms there and back.
    assert!((slate_delay(slate_foot(40.0, 3.3), 1.65) - 0.0357).abs() < 2.0e-4);
}

#[test]
fn the_echo_follows_the_slate_that_goes_back_from_the_road_after_290_m() {
    let delay = |station: f64| slate_delay(slate_foot(station, 3.33), 1.65);
    // Along the cut nothing changes.
    assert!((delay(200.0) - delay(290.0)).abs() < 1.0e-6);
    // At 310 m the foot is 6.6 m from the middle of the road: 8.53 m, there and back.
    assert!((delay(310.0) - 0.0497).abs() < 2.0e-4, "{}", delay(310.0));
    // It goes back without a jump, so the echo has none.
    let steps = (2900..3300).map(|tenth| f64::from(tenth) / 10.0);
    for station in steps {
        let more = delay(station + 0.1) - delay(station);
        assert!((0.0..0.000_35).contains(&more), "{station}: {more}");
    }
    assert!((slate_foot(400.0, 3.3) - 12.0).abs() < 1.0e-9);
}

#[test]
fn the_wet_road_is_silent_at_rest_and_without_load_and_under_the_engine_at_speed() {
    let wash = |speed: f32, load: f32| {
        let now = at(950.0, 0.0);
        now.speed.set(speed);
        now.wet_load.set(load);
        let quiet = at(950.0, 0.0);
        let (with, without) = (settled(&now, 1.0), settled(&quiet, 1.0));
        let apart = with.iter().zip(&without);
        let apart: Vec<[f32; 2]> = apart.map(|(a, b)| [a[0] - b[0], a[1] - b[1]]).collect();
        level(&apart)
    };
    assert!(wash(0.0, 1.0) < -90.0 && wash(7.0, 0.0) < -90.0);
    let pull = level(&settled(&at(5750.0, 1.0), 1.0));
    let under = pull - wash(16.0, 1.0);
    assert!((under - 18.0).abs() < 2.5, "{under}");
    assert!(wash(25.0, 1.0) > wash(8.0, 1.0));
}

#[test]
fn the_wind_begins_at_8_metres_a_second_and_stays_under_the_tyres_and_the_engine() {
    // The wheels carry nothing, so that the tyres are silent and only the wind is left.
    let wind = |speed: f32, inside: bool| {
        let calm = at(950.0, 0.0);
        calm.inside.store(inside, Ordering::Relaxed);
        let now = at(950.0, 0.0);
        now.inside.store(inside, Ordering::Relaxed);
        now.speed.set(speed);
        let (with, without) = (settled(&now, 1.0), settled(&calm, 1.0));
        let apart = with.iter().zip(&without);
        let apart: Vec<[f32; 2]> = apart.map(|(a, b)| [a[0] - b[0], a[1] - b[1]]).collect();
        level(&apart)
    };
    assert!(wind(8.0, false) < -90.0);
    let (drive, fast) = (wind(19.0, false), wind(38.0, false));
    println!("wind {drive} {fast} {}", wind(38.0, true));
    // The tyres are about -30 dB at this speed.
    assert!((-40.0..-31.0).contains(&drive), "{drive}");
    assert!((fast - drive - 8.7).abs() < 1.5, "{fast}");
    assert!(
        fast < level(&settled(&at(5750.0, 1.0), 1.0)) - 8.0,
        "{fast}"
    );
    // In the car it is lower, and still there.
    let within = fast - wind(38.0, true);
    assert!((3.0..9.5).contains(&within), "{within}");
}

#[test]
fn an_axle_crosses_the_grate_once_within_the_step() {
    assert_eq!(
        crossing(117.9, 118.1).map(|part| (part * 100.0).round()),
        Some(50.0)
    );
    assert_eq!(crossing(118.0, 118.2), None);
    assert_eq!(crossing(117.0, 117.9), None);
    assert!(crossing(118.1, 117.9).is_some());
}

#[test]
fn nothing_is_louder_than_3_decibels_under_the_top() {
    let now = at(8400.0, 1.0);
    now.rock.set(1.0);
    now.speed.set(25.0);
    now.wet_load.set(1.4);
    let mut mixer = Mixer::new(&now, RATE);
    strike(&now, 0, 1.0);
    strike(&now, 1, 1.05);
    let frames = render(&mut mixer, &now, 1.0);
    assert!(frames.iter().flatten().all(|x| x.abs() <= 0.708));
}

/// What the game says of a car that drives past `station` at 16 m/s with its wheels in the
/// gutter, a step before it and a step after it.
fn past(station: f64) -> [Said; 2] {
    [-0.14, 0.14].map(|along| {
        let rolls = Rolls {
            station: station + along,
            inward: 0.2,
            load: 1.0,
        };
        Said {
            step: 1.0 / 60.0,
            engine: EngineNow::default(),
            speed: 16.0,
            station: station + along,
            axles: [station + along; 2],
            right: 1.65,
            half: 3.3,
            wet_load: 1.0,
            slide: 0.0,
            ear: Transform::IDENTITY,
            wheels: [Some(rolls); 4],
            inside: false,
        }
    })
}

#[test]
fn a_route_is_driven_without_the_grate_the_slate_and_the_pools_of_the_first_road() {
    // Whether the iron was struck, the slate gives the engine back, and a pool was met.
    let heard = |beside: Beside| {
        let mut heard = Heard {
            beside,
            ..Default::default()
        };
        let mut rock = 0.0_f32;
        // Each metre of the first drive, so that the grate and all pools are among them.
        for metre in 0..420 {
            for said in past(f64::from(metre)) {
                heard.tell(&said);
                rock = rock.max(heard.now.rock.get());
            }
        }
        let is_told = |moments: &[AtomicU64; 2]| {
            (moments.iter()).any(|moment| moment.load(Ordering::Relaxed) > 0)
        };
        (is_told(&heard.now.hits), rock, is_told(&heard.now.pools))
    };
    assert_eq!(heard(Beside::FirstRoad), (true, 1.0, true));
    // A pack without the file of its sounds.
    let pack = Beside::of_pack(std::path::Path::new("no such pack"));
    assert_eq!(heard(pack), (false, 0.0, false));
}

#[test]
fn a_fall_of_the_pack_is_louder_and_brighter_the_nearer_it_is_and_comes_from_its_side() {
    let text = r#"{"version": 1, "falls": [{"at": [0.0, 0.0, -100.0], "level": 1.0}]}"#;
    let read = |text| beside::read(text, std::path::Path::new("no such pack"));
    let beside = Beside::Route(read(text).expect("one fall"));
    // The level of each side at a place, with the nose of the car along -Z, and how much of
    // it is hiss: what is left when neighbours are taken from one another.
    let at = |place: Vec3| {
        let (quiet, now) = (at(950.0, 0.0), at(950.0, 0.0));
        let fall = beside.fall(place, Vec3::X);
        now.fall.set(fall.level);
        now.fall_away.set(fall.away);
        now.fall_side.set(fall.side);
        let (with, without) = (settled(&now, 2.0), settled(&quiet, 2.0));
        let apart = with.iter().zip(&without);
        let apart: Vec<[f32; 2]> = apart.map(|(a, b)| [a[0] - b[0], a[1] - b[1]]).collect();
        let side = |side: usize| level(&apart.iter().map(|f| [f[side]; 2]).collect::<Vec<_>>());
        let steps = apart
            .windows(2)
            .map(|w| [w[1][0] - w[0][0], w[1][1] - w[0][1]]);
        (
            side(0),
            side(1),
            level(&steps.collect::<Vec<_>>()) - level(&apart),
        )
    };
    let (near, middle, far) = (
        at(Vec3::new(0.0, 0.0, -53.0)),
        at(Vec3::new(0.0, 0.0, 50.0)),
        at(Vec3::new(0.0, 0.0, 250.0)),
    );
    println!("fall {near:?} {middle:?} {far:?}");
    assert!(near.0 > middle.0 + 6.0 && near.2 > middle.2 + 3.0);
    assert!(far.0 < -90.0, "{far:?}");
    // The engine at idle is louder than the fall at the end of the drive.
    let idle = level(&settled(&self::at(950.0, 0.0), 1.0));
    assert!((3.0..16.0).contains(&(idle - near.0)), "{idle} {near:?}");
    // The fall is at the left of a car that is to the right of it.
    let aside = at(Vec3::new(40.0, 0.0, -100.0));
    assert!(aside.0 > aside.1 + 3.0, "{aside:?}");
}

#[test]
fn a_file_of_sounds_with_a_fault_names_no_fall() {
    let read = |text| beside::read(text, std::path::Path::new("no such pack"));
    for text in [
        "",
        r#"{"version": 1, "falls": [], "bed": {"file": "none.wav", "level": 1}}"#,
        r#"{"version": 2, "falls": []}"#,
        r#"{"version": 1}"#,
        r#"{"version": 1, "falls": [{"at": [0, 0], "level": 1}]}"#,
        r#"{"version": 1, "falls": [{"at": [0, 0, 0], "level": 9}]}"#,
    ] {
        assert!(read(text).is_err(), "{text}");
    }
    let nothing = Ok(beside::OnRoute::default());
    assert_eq!(read(r#"{"version": 1, "falls": []}"#), nothing);
}

#[test]
fn a_tyre_is_heard_sliding_when_its_grip_is_used_up_and_it_goes_aside() {
    use vibe_engine::physics::{SurfaceKind, WheelState};
    let mut world = World::new();
    let ground = Some(world.spawn(()));
    let slide = |grip_used: f32, slip: f32, kind: u8| {
        let wheel = WheelState {
            ground,
            surface: SurfaceKind(kind),
            load: MASS * EARTH / 4.0,
            speed: 20.0,
            grip_used,
            slip,
            ..Default::default()
        };
        car_slide(&VehicleState {
            wheels: vec![wheel],
        })
    };
    assert_eq!(slide(0.9, 0.1, surface::ASPHALT), 0.0);
    assert!((0.4..0.6).contains(&slide(1.0, 0.1, surface::ASPHALT)));
    assert_eq!(slide(1.0, 0.0, surface::ASPHALT), 0.0);
    assert_eq!(slide(1.0, 0.1, surface::GRAVEL), 0.0);
    // It is heard over the tyres that roll, and under the engine that pulls.
    let heard = |slide: f32| {
        let now = at(5750.0, 1.0);
        now.speed.set(20.0);
        now.wet_load.set(1.0);
        now.slide.set(slide);
        settled(&now, 1.0)
    };
    let (with, without) = (heard(1.0), heard(0.0));
    let apart = with.iter().zip(&without);
    let apart: Vec<[f32; 2]> = apart.map(|(a, b)| [a[0] - b[0], a[1] - b[1]]).collect();
    let under = level(&without) - level(&apart);
    println!("slide {under} under the engine");
    assert!((6.0..16.0).contains(&under), "{under}");
}

#[test]
fn a_pause_silences_the_car_and_not_the_weir_and_goes_on_where_it_was() {
    let now = at(6000.0, 1.0);
    now.speed.set(25.0);
    now.wet_load.set(1.0);
    let mut mixer = Mixer::new(&now, RATE);
    let drives = level(&render(&mut mixer, &now, 1.0));
    now.paused.store(true, Ordering::Relaxed);
    render(&mut mixer, &now, 1.0);
    assert!(level(&render(&mut mixer, &now, 0.5)) < -80.0);
    now.fall.set(1.0);
    now.fall_away.set(20.0);
    render(&mut mixer, &now, 1.0);
    assert!(level(&render(&mut mixer, &now, 0.5)) > -40.0);
    now.fall.set(0.0);
    now.paused.store(false, Ordering::Relaxed);
    render(&mut mixer, &now, 2.0);
    let again = level(&render(&mut mixer, &now, 1.0));
    assert!((again - drives).abs() < 1.0, "{drives} {again}");
}

#[test]
fn the_flow_of_the_drive_tells_the_sound_of_a_pause() {
    let mut app = App::new();
    app.insert_resource(Heard::default());
    app.insert_resource(Flow::default());
    app.add_system(hush);
    for is_paused in [true, false] {
        app.world_mut().resource_mut::<Flow>().is_paused = is_paused;
        app.update();
        let now = &app.world().resource::<Heard>().now;
        assert_eq!(now.paused.load(Ordering::Relaxed), is_paused);
    }
}

#[test]
fn the_car_goes_with_the_picture_when_it_is_put_back_and_comes_back_as_it_was() {
    let now = at(6000.0, 1.0);
    let mut mixer = Mixer::new(&now, RATE);
    let drives = level(&render(&mut mixer, &now, 1.0));
    now.dark.set(1.0);
    // A hit that comes with it is not heard either.
    now.hit_speed.set(8.0);
    now.met.fetch_add(1, Ordering::Release);
    render(&mut mixer, &now, 0.4);
    assert!(level(&render(&mut mixer, &now, 0.1)) < drives - 40.0);
    now.dark.set(0.0);
    render(&mut mixer, &now, 2.0);
    let again = level(&render(&mut mixer, &now, 1.0));
    assert!((again - drives).abs() < 1.0, "{drives} {again}");
}

#[test]
fn the_blink_of_the_picture_tells_the_sound_how_dark_it_is() {
    let mut app = App::new();
    app.insert_resource(Heard::default());
    app.insert_resource(Dip::default());
    app.add_system(hush);
    let mut blinks = |asked: bool| {
        app.world_mut().resource_mut::<Dip>().step(asked, 0.02);
        app.update();
        app.world().resource::<Heard>().now.dark.get()
    };
    assert_eq!(blinks(false), 0.0);
    assert!(blinks(true) > 0.0);
    assert_eq!(blinks(false), 1.0);
}
