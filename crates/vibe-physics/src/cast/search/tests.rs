use super::*;
use crate::rapier::parry::shape::Ball;

/// At ten billion kilometres the steps of an `f64` are 2 mm: a shape can be one step farther
/// than it is to stay, and no plane brings it nearer. The search says that it did not end.
#[test]
fn req_phys_018_a_search_that_its_numbers_cannot_end_is_left_to_the_library() {
    let ball = Ball::new(0.0);
    let keep = 1.0e13_f32;
    let mut unknown = 0;
    for index in 1..200_u8 {
        let to = DVec3::new(1.0, f64::from(index) / 100.0, 0.3).normalize();
        let mut pair = Pair::new(&ball, &ball, &Pose::IDENTITY).expect("convex shapes");
        pair.at = -to * (f64::from(keep) + 0.002);
        let found = pair.cast(to.as_vec3(), (keep, 10.0));
        unknown += usize::from(matches!(found, Found::Unknown));
    }
    assert!(unknown > 0, "no such place was found");
}
