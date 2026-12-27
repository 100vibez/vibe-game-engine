//! How often the probes of a scene are measured before they rest.

use super::TraceTriangle;

/// Rounds of a scene without very white walls.
const LEAST: u32 = 140;
/// The most, for walls that give back 95 % of the light and more.
const MOST: u32 = 400;
/// The rounds of a wall that swallows all light. One that swallows a part needs as many times
/// more as that part is smaller: after them, a twenty thousandth of the light before is left
/// (`tests::old_light_leaves_the_probes_and_the_noise_stays_low`).
const FOR_ALL: f32 = 20.0;
/// The part of the rounds after which what a probe measures is close to its light at rest.
const PART_TO_ARRIVE: f32 = 0.36;
/// The part of the area of a scene that has to be white for its probes to be measured longer.
const PART: f32 = 0.01;
/// Slices of the light that a surface gives back.
const SLICES: usize = 200;

/// How often each probe is measured before the grid rests. Probes give each other light that
/// bounced before, and in a room with white walls it stays for long after its lamp went off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Rounds(pub u32);

impl Default for Rounds {
    fn default() -> Self {
        Self(super::vx("VX_ROUNDS", LEAST))
    }
}

impl Rounds {
    /// The rounds for the surfaces of a scene.
    pub fn of(triangles: &[TraceTriangle]) -> Self {
        let mut areas = [0.0_f32; SLICES + 1];
        for triangle in triangles {
            let [u, v] = [triangle.edge1, triangle.edge2].map(glam::Vec3::from);
            let [r, g, b, _] = triangle.albedo.to_le_bytes();
            let gives = f32::from(r.max(g).max(b)) / 255.0;
            areas[(gives * SLICES as f32).round() as usize] += u.cross(v).length();
        }
        let enough = PART * areas.iter().sum::<f32>();
        let mut white = 0.0;
        let whitest = areas.iter().rposition(|area| {
            white += area;
            white > enough
        });
        let gives = whitest.unwrap_or(0) as f32 / SLICES as f32;
        Self::for_walls(gives)
    }

    /// The rounds after which what the probes measure is close to their light at rest.
    pub fn to_arrive(self) -> u32 {
        (self.0 as f32 * PART_TO_ARRIVE) as u32
    }

    /// The rounds after that in which the average until then gives way to that of the later
    /// measurements. In half of those that are left, a dark room is dark sooner, and as many
    /// measurements count then as in the average before.
    pub fn of_passage(self) -> u32 {
        (self.0 - self.to_arrive()) / 2
    }

    fn for_walls(gives: f32) -> Self {
        let rounds = FOR_ALL / (1.0 - gives).max(1e-3);
        let least = super::vx("VX_ROUNDS", LEAST);
        Self((rounds.ceil() as u32).clamp(least, MOST.max(least)))
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;

    /// What is left of the light of before, and of the noise of one measurement, in the average
    /// of a probe once it rests, where the probes get back `back` of their light from each
    /// other. The rays read what was measured last if `last`, and the average otherwise.
    fn left_at_rest(back: f32, last: bool) -> (f32, f32) {
        // `SAMPLES_AFTER_CHANGE` and `new_light_part` in the shaders.
        let (mut samples, mut read) = (4.0_f32, 1.0_f32);
        let (mut average, mut variance) = (1.0_f32, 0.0_f32);
        let rounds = Rounds::for_walls(back);
        let passage = rounds.of_passage() as f32;
        let (mut before, mut noise_before) = (0.0, 0.0);
        for round in 0..rounds.0 {
            let measured = back * read;
            // `averaged` in the shader.
            let since = round as f32 - rounds.to_arrive() as f32;
            if since == 0.0 {
                (before, noise_before) = (average, variance);
            }
            if since < 0.0 {
                let part = 4.0 / (samples + 8.0);
                average += part * (measured - average);
                variance = (1.0 - part) * (1.0 - part) * variance + part * part;
            } else if since < passage {
                average += (measured - before) / passage;
                let (new, old) = ((since + 1.0) / passage, 1.0 - (since + 1.0) / passage);
                variance = old * old * noise_before + new / passage;
            } else {
                let part = 1.0 / (since + 1.0);
                average += part * (measured - average);
                variance = (1.0 - part) * (1.0 - part) * variance + part * part;
            }
            read = if last { measured } else { average };
            samples += 1.0;
        }
        (average, variance.sqrt())
    }

    // Issue #1322: probes that read each other's average keep old light for good.
    #[test]
    fn old_light_leaves_the_probes_and_the_noise_stays_low() {
        let (kept, _) = left_at_rest(0.8, false);
        assert!(kept > 0.05, "{kept}");
        // Of light that is white in the picture, one step of 255 is 0.0003.
        assert!(left_at_rest(0.5, true).0 < 1e-7);
        for back in [0.2, 0.5, 0.8, 0.9, 0.95] {
            let (left, noise) = left_at_rest(back, true);
            println!("walls of {back}: {left} left, noise {noise}");
            assert!(left < 5e-5 && noise < 0.11, "{back}: {left}, {noise}");
        }
    }

    #[test]
    fn a_scene_with_white_walls_is_measured_longer() {
        let wall = |area: f32, gives: f32| {
            let corners = [Vec3::ZERO, Vec3::X * area, Vec3::Y];
            TraceTriangle::new(corners, Vec3::new(gives, 0.0, 0.0), Vec3::ZERO)
        };
        assert_eq!(Rounds::of(&[]), Rounds(LEAST));
        assert_eq!(Rounds::of(&[wall(10.0, 0.5)]), Rounds(LEAST));
        let white = Rounds::of(&[wall(10.0, 0.5), wall(1.0, 0.9)]);
        assert!((195..205).contains(&white.0), "{white:?}");
        // A sheet of paper does not count, and nothing makes the probes measure for good.
        assert_eq!(
            Rounds::of(&[wall(200.0, 0.5), wall(1.0, 1.0)]),
            Rounds(LEAST)
        );
        assert_eq!(Rounds::of(&[wall(1.0, 1.0)]), Rounds(MOST));
    }
}
