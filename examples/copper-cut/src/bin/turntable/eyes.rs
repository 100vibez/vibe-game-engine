//! The views that a number key gives, and the list of eyes of the frames that are written
//! without a window.

use vibe_engine::prelude::*;

use super::orbit::Orbit;
#[cfg(test)]
use super::stage::Light;
use super::stage::{half_of_the_row, Shown};

/// The middle of the car, where the picture comes back to.
pub const HOME: Vec3 = Vec3::new(0.0, 0.55, 0.2);

/// A view with its name.
pub type Eye = (&'static str, Orbit);

/// The views of the keys 1 to 6.
pub const VIEWS: [Eye; 6] = [
    ("whole", Orbit::new(HOME, 40.0, 10.0, 5.6)),
    ("side", Orbit::new(HOME, 90.0, 3.0, 5.8)),
    ("tail", Orbit::new(HOME, 155.0, 10.0, 5.6)),
    (
        "wheel",
        Orbit::new(Vec3::new(0.92, 0.39, 1.35), 75.0, 5.0, 1.8),
    ),
    (
        "door-joint",
        Orbit::new(Vec3::new(1.0, 0.62, -0.42), 80.0, 8.0, 1.0),
    ),
    (
        "tail-lamp",
        Orbit::new(Vec3::new(0.74, 0.64, -1.88), 155.0, 6.0, 1.0),
    ),
];

/// More eyes of the frames: from above, from the ground, and as near as the eye goes.
const MORE: [Eye; 11] = [
    ("above", Orbit::new(HOME, 90.0, 85.0, 6.5)),
    ("low", Orbit::new(HOME, 30.0, -10.0, 5.6)),
    (
        "wheel-nut",
        Orbit::new(Vec3::new(0.95, 0.39, 1.35), 80.0, 2.0, 0.3),
    ),
    (
        "flank",
        Orbit::new(Vec3::new(1.0, 0.5, -0.1), 90.0, 4.0, 2.6),
    ),
    (
        "deck",
        Orbit::new(Vec3::new(0.3, 0.85, -1.5), 165.0, 40.0, 2.4),
    ),
    (
        "nose",
        Orbit::new(Vec3::new(0.5, 0.6, 2.0), 20.0, 12.0, 1.6),
    ),
    (
        "paint-near",
        Orbit::new(Vec3::new(0.95, 0.75, -1.2), 110.0, 20.0, 0.5),
    ),
    (
        "window",
        Orbit::new(Vec3::new(0.6, 0.95, -0.4), 120.0, 25.0, 1.7),
    ),
    (
        "wing",
        Orbit::new(Vec3::new(0.7, 0.75, 1.4), 50.0, 30.0, 1.7),
    ),
    (
        "shoulder",
        Orbit::new(Vec3::new(0.7, 0.85, -1.3), 140.0, 30.0, 1.6),
    ),
    (
        "rear-arch",
        Orbit::new(Vec3::new(0.95, 0.6, -1.35), 100.0, 12.0, 1.6),
    ),
];

/// A frame to write: its name, what it shows and where the eye is.
pub struct Frame {
    pub name: String,
    pub shown: Shown,
    pub view: Orbit,
}

/// The frames: eight eyes round the first car and the near ones in both lights, what the
/// other keys do, and every further car from behind and from near.
pub fn frames(cars: usize) -> Vec<Frame> {
    let island = Shown::START;
    let lights = [("island", island), ("bars", island.in_the_other_light())];
    let mut frames = Vec::new();
    for (light, shown) in lights {
        for step in 0..8 {
            frames.push(round(light, shown, step * 45));
        }
        for (name, view) in VIEWS[3..].iter().chain(&MORE) {
            frames.push(Frame {
                name: format!("{light}-{name}"),
                shown,
                view: *view,
            });
        }
    }
    frames.extend(keys());
    for car in 1..cars {
        for (light, shown) in lights {
            let (name, shown) = (format!("car{}-{light}", car + 1), Shown { car, ..shown });
            frames.extend([45, 135, 180, 225].map(|degrees| round(&name, shown, degrees)));
            for (part, view) in [VIEWS[3], VIEWS[5]] {
                frames.push(Frame {
                    name: format!("{name}-{part}"),
                    shown,
                    view,
                });
            }
        }
    }
    if cars > 1 {
        let row = half_of_the_row(cars);
        let far = |round: f32| Orbit::new(HOME, round, 12.0, 1.0).with_room_for(row, 16.0 / 9.0);
        for (light, shown) in lights {
            for (name, view) in [("front", far(25.0)), ("tail", far(180.0))] {
                frames.push(Frame {
                    name: format!("beside-{light}-{name}"),
                    shown: Shown {
                        beside: true,
                        ..shown
                    },
                    view,
                });
            }
        }
    }
    frames
}

/// The whole car from so many degrees round it.
fn round(name: &str, shown: Shown, degrees: u16) -> Frame {
    Frame {
        name: format!("{name}-round-{degrees:03}"),
        shown,
        view: Orbit::new(HOME, f32::from(degrees), 10.0, 5.6),
    }
}

/// What the keys for the sun, the paint and the lamps do.
fn keys() -> Vec<Frame> {
    let island = Shown::START;
    let bars = island.in_the_other_light();
    let turned = |turned: f32, shown: Shown| Shown { turned, ..shown };
    let plain = |plain: bool, shown: Shown| Shown { plain, ..shown };
    let dark = Shown {
        lamps: false,
        ..island
    };
    let (whole, tail) = (VIEWS[0].1, VIEWS[2].1);
    let chase = Orbit::new(HOME, 180.0, 12.0, 7.35);
    let frames = [
        ("key-sun-turned-120", turned(120.0, island), whole),
        ("key-bars-turned-90", turned(90.0, bars), whole),
        ("key-bars-on-copper", plain(false, bars), whole),
        ("key-plain-on-the-island", plain(true, island), whole),
        ("key-lamps-off", dark, tail),
        // The camera of the drive, with the sun behind it: it looks along the deck.
        ("chase-sun-behind", turned(145.0, island), chase),
        (
            "chase-plain-sun-behind",
            turned(145.0, plain(true, island)),
            chase,
        ),
        ("chase-bars", bars, chase),
    ];
    let frame = |(name, shown, view): (&str, Shown, Orbit)| Frame {
        name: name.to_owned(),
        shown,
        view,
    };
    frames.map(frame).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frames_go_all_round_in_both_lights_and_have_names_of_their_own() {
        let frames = frames(3);
        for light in [Light::Island, Light::Bars] {
            let round = frames
                .iter()
                .filter(|frame| frame.shown.light == light && frame.shown.car == 0)
                .filter(|frame| frame.name.contains("-round-"));
            assert_eq!(round.count(), 8);
        }
        let mut names: Vec<_> = frames.iter().map(|frame| &frame.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), frames.len());
    }
}
