//! What is in the area of a shadow map of the sun (REQ-RND-018, criterion 5).

use super::Cascade;
use crate::objects::Bounds;

impl Cascade {
    /// Whether a thing can throw a shadow into this map. The ball around it and its box both
    /// have to touch the area, seen along the light: the ball of a long, flat thing reaches far
    /// beyond the thing, and the box of a turned one beyond its ball.
    #[must_use]
    pub fn sees(&self, thing: &Bounds) -> bool {
        let place = self.view_proj.project_point3(thing.center);
        let ball = thing.radius / self.reach;
        // One texel more, so that no rounding at the edge leaves a thing out.
        let edge = 1.0 + self.texel / self.reach;
        (0..2).all(|axis| {
            let across = self.view_proj.row(axis).truncate().abs();
            place[axis].abs() <= edge + ball.min(across.dot(thing.half_size))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    /// A map of 20 m around the origin, with texels of 2 cm.
    fn map(to_light: Vec3) -> Cascade {
        Cascade::new(Vec3::ZERO, 10.0, to_light.normalize(), 1024)
    }

    fn slab(center: Vec3, half_size: Vec3) -> Bounds {
        Bounds {
            center,
            radius: half_size.length(),
            half_size,
        }
    }

    fn ball(center: Vec3) -> Bounds {
        Bounds {
            center,
            radius: 1.0,
            half_size: Vec3::ONE,
        }
    }

    #[test]
    fn objects_beside_the_map_throw_no_shadow_into_it() {
        let map = map(Vec3::Y);
        assert!(map.sees(&ball(Vec3::new(0.0, 50.0, 0.0))));
        assert!(map.sees(&ball(Vec3::new(10.5, 0.0, 0.0))));
        assert!(!map.sees(&ball(Vec3::new(11.5, 0.0, 0.0))));
    }

    #[test]
    fn req_rnd_018_a_wide_thing_is_in_the_map_that_its_box_touches() {
        let map = map(Vec3::Y);
        for (edge, is_in) in [(9.0, true), (10.01, true), (10.05, false), (12.0, false)] {
            let along_x = slab(
                Vec3::new(edge + 45.0, 0.0, 0.0),
                Vec3::new(45.0, 1.0, 100.0),
            );
            let along_z = slab(
                Vec3::new(0.0, 0.0, -edge - 45.0),
                Vec3::new(100.0, 1.0, 45.0),
            );
            for thing in [along_x, along_z] {
                assert!(thing.radius > thing.center.length(), "its ball touches");
                assert_eq!(map.sees(&thing), is_in, "{thing:?}");
            }
        }
    }

    #[test]
    fn req_rnd_018_a_wall_is_in_the_map_that_its_shadow_reaches() {
        // The sun is 45° high on the left, and the wall 30 m away on that side.
        let map = map(Vec3::new(-1.0, 1.0, 0.0));
        for (height, is_in) in [(10.0, false), (18.0, true)] {
            let middle = Vec3::new(-30.0, height / 2.0, 0.0);
            let wall = slab(middle, Vec3::new(0.5, height / 2.0, 50.0));
            assert_eq!(map.sees(&wall), is_in, "{height} m high");
        }
    }

    #[test]
    fn req_rnd_018_the_box_of_a_turned_thing_takes_it_into_no_map() {
        // The box of a ball that is turned by 45° is 1.41 m wide on each side.
        let turned = |x: f32| Bounds {
            half_size: Vec3::new(1.41, 1.0, 1.41),
            ..ball(Vec3::X * x)
        };
        assert!(map(Vec3::Y).sees(&turned(10.9)));
        assert!(!map(Vec3::Y).sees(&turned(11.2)));
    }
}
