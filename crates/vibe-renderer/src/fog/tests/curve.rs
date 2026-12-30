//! The fog by a curve of optical depth by distance, as the shader reads it (REQ-RND-159).
use super::*;

fn fog(knots: Vec<FogKnot>, away: Option<FogAway>) -> FogSettings {
    FogSettings {
        enabled: true,
        mode: FogMode::Curve,
        curve: FogCurve { knots, away },
        ..FogSettings::default()
    }
}

// Criterion 8
#[test]
fn req_rnd_159_the_knots_reach_the_shader_in_the_order_of_their_distances() {
    let far = FogKnot::new(100.0, [0.3, 0.2, -0.1]).with_away([0.1, 0.1, 0.1]);
    let near = FogKnot::new(8.0, [0.01, 0.02, 0.03]);
    let sent = FogUniform::from(&fog(vec![far, near], None));
    assert_eq!(sent.mode_enabled[0], 3.0);
    assert_eq!(sent.mode_enabled[1], 1.0);
    assert_eq!(sent.away[3], 3.0, "the knots, with the one at the camera");
    assert_eq!(sent.knots[0], [0.0; 4]);
    assert_eq!(sent.knots[1], [0.01, 0.02, 0.03, 8.0]);
    assert_eq!(sent.knots[2], [0.3, 0.2, 0.0, 100.0], "no depth below 0");
    let as_towards = [0.01, 0.02, 0.03, 0.0];
    assert_eq!(sent.knots_away[1], as_towards, "as towards the sun");
    assert_eq!(sent.knots_away[2], [0.1, 0.1, 0.1, 0.0]);
    assert_eq!(sent.ambient[3], 0.0, "the clear distance plays no part");
}

// Criterion 3
#[test]
fn req_rnd_159_the_curve_begins_at_the_camera_without_depth() {
    let one = FogUniform::from(&fog(vec![FogKnot::new(50.0, [0.5, 0.4, 0.3])], None));
    assert_eq!(one.away[3], 2.0);
    assert_eq!(one.knots[0], [0.0; 4]);
    assert_eq!(one.knots[1], [0.5, 0.4, 0.3, 50.0]);
    // A knot at the camera, or behind it, says nothing: the depth there is 0.
    let at_camera = vec![
        FogKnot::new(0.0, [0.9; 3]),
        FogKnot::new(-4.0, [0.9; 3]),
        FogKnot::new(50.0, [0.5, 0.4, 0.3]),
    ];
    let sent = FogUniform::from(&fog(at_camera, None));
    assert_eq!(sent.away[3], 2.0);
    assert_eq!(sent.knots[0], [0.0; 4]);
    for knots in [Vec::new(), vec![FogKnot::new(0.0, [0.9; 3])]] {
        let none = FogUniform::from(&fog(knots, None));
        assert_eq!(none.mode_enabled[1], 0.0, "no knot away from the camera");
    }
    let off = FogSettings {
        enabled: false,
        ..fog(vec![FogKnot::new(50.0, [0.5; 3])], None)
    };
    assert_eq!(FogUniform::from(&off).mode_enabled[1], 0.0);
}

// Criterion 8: the knot at the camera is one of those that the shader reads.
#[test]
fn req_rnd_159_of_more_knots_than_the_shader_reads_the_nearest_are_kept() {
    let knots = (0..MAX_FOG_KNOTS + 3).rev();
    let knots = knots.map(|i| FogKnot::new(i as f32 * 10.0, [i as f32; 3]));
    let sent = FogUniform::from(&fog(knots.collect(), None));
    assert_eq!(sent.away[3], MAX_FOG_KNOTS as f32);
    assert_eq!(sent.knots[0][3], 0.0);
    let last = (MAX_FOG_KNOTS - 1) as f32;
    assert_eq!(
        sent.knots[MAX_FOG_KNOTS - 1],
        [last, last, last, last * 10.0]
    );
}

// Criterion 8: the message about knots that are left out is for a curve, not for each of the
// frames that read it.
#[test]
fn req_rnd_159_knots_that_are_left_out_are_said_once_for_a_curve() {
    let noted = std::sync::atomic::AtomicUsize::new(0);
    let news = |left_out| crate::fog::curve::left_out_is_news(left_out, &noted);
    assert!(
        news(3),
        "the first read of a curve with three knots too many"
    );
    assert!(!news(3) && !news(3), "not when it is read again");
    assert!(news(5), "a curve that grew");
    assert!(!news(0), "a curve that has room has no message");
    assert!(
        news(5),
        "and the one before it is said again when it comes back"
    );
}

// Criterion 8: two knots at one distance leave the curve without a slope between them, so
// the later one of the list is read alone, with both of its depths.
#[test]
fn req_rnd_159_of_knots_at_one_distance_the_later_one_is_read() {
    let knots = vec![
        FogKnot::new(20.0, [0.4; 3]),
        FogKnot::new(10.0, [0.1; 3]).with_away([0.3; 3]),
        FogKnot::new(10.0, [0.2; 3]),
    ];
    let sent = FogUniform::from(&fog(knots, None));
    assert_eq!(sent.away[3], 3.0, "the camera and two distances");
    assert_eq!(sent.knots[1], [0.2, 0.2, 0.2, 10.0]);
    assert_eq!(sent.knots_away[1], [0.2, 0.2, 0.2, 0.0], "as its own depth");
    assert_eq!(sent.knots[2], [0.4, 0.4, 0.4, 20.0]);
    // Also where they are the last: no slope goes on from two depths at one distance.
    let last = vec![FogKnot::new(10.0, [0.1; 3]), FogKnot::new(10.0, [0.2; 3])];
    let sent = FogUniform::from(&fog(last, None));
    assert_eq!(sent.away[3], 2.0);
    assert_eq!(sent.knots[1], [0.2, 0.2, 0.2, 10.0]);
}

// Criterion 8: knots at one distance count as one before the farthest are left out.
#[test]
fn req_rnd_159_knots_at_one_distance_take_one_place_of_those_that_the_shader_reads() {
    let twice = (1..MAX_FOG_KNOTS).flat_map(|i| [i, i]);
    let knots = twice.map(|i| FogKnot::new(i as f32 * 10.0, [i as f32; 3]));
    let sent = FogUniform::from(&fog(knots.collect(), None));
    assert_eq!(sent.away[3], MAX_FOG_KNOTS as f32);
    let last = (MAX_FOG_KNOTS - 1) as f32;
    assert_eq!(
        sent.knots[MAX_FOG_KNOTS - 1],
        [last, last, last, last * 10.0]
    );
}

// Criterion 4
#[test]
fn req_rnd_159_the_second_colour_and_its_angles_reach_the_shader() {
    let knots = vec![FogKnot::new(0.0, [0.0; 3]), FogKnot::new(100.0, [1.0; 3])];
    let one = FogUniform::from(&fog(knots.clone(), None));
    assert_eq!(one.turn[2], 0.0, "one colour in every direction");
    let away = FogAway {
        color: [0.6, 0.8, 1.0],
        ..FogAway::default()
    };
    let two = FogUniform::from(&fog(knots, Some(away)));
    assert_eq!(&two.away[..3], &[0.6, 0.8, 1.0]);
    assert!((two.turn[0] - 30.0_f32.to_radians().cos()).abs() < 1e-6);
    assert!((two.turn[1] - 130.0_f32.to_radians().cos()).abs() < 1e-6);
    assert_eq!(two.turn[2], 1.0);
    let sun = Some((Vec3::X, Vec3::ONE));
    assert_eq!(two.lit_by(sun, Vec3::ZERO).turn[2], 1.0);
    assert_eq!(
        two.lit_by(None, Vec3::ZERO).turn[2],
        0.0,
        "no sun to turn from"
    );
}

// Criterion 4: angles the wrong way round still give the shader a rising step.
#[test]
fn req_rnd_159_angles_that_are_the_wrong_way_round_keep_the_step_rising() {
    let away = FogAway {
        towards_until: 120.0,
        away_from: 40.0,
        ..FogAway::default()
    };
    let sent = FogUniform::from(&fog(vec![FogKnot::new(10.0, [1.0; 3])], Some(away)));
    assert!(sent.turn[1] < sent.turn[0], "{:?}", sent.turn);
}

// Criterion 7
#[test]
fn req_rnd_159_whether_the_sky_is_seen_through_the_fog_reaches_the_shader() {
    assert_eq!(FogUniform::new().turn[3], 1.0, "as before by default");
    let alone = FogSettings {
        over_sky: false,
        ..FogSettings::default()
    };
    assert_eq!(FogUniform::from(&alone).turn[3], 0.0);
}

// Criterion 8
#[test]
fn req_rnd_159_a_scene_file_names_the_curve_and_an_older_file_reads_as_before() {
    let text = r#"{"enabled":true,"mode":"Curve","color":[0.9,0.7,0.5],"lit":false,
        "over_sky":false,"curve":{"knots":[{"distance":8,"depth":[0,0,0]},
        {"distance":100,"depth":[0.07,0.1,0.11],"away":[0.06,0.06,0.05]}],
        "away":{"color":[0.66,0.82,0.98]}}}"#;
    let read: FogSettings = serde_json::from_str(text).expect("the fog is read");
    assert_eq!(read.mode, FogMode::Curve);
    assert!(!read.over_sky);
    assert_eq!(read.curve.knots.len(), 2);
    assert_eq!(read.curve.knots[1].away, Some([0.06, 0.06, 0.05]));
    let away = read.curve.away.expect("the second colour is read");
    assert_eq!((away.towards_until, away.away_from), (30.0, 130.0));
    let again: FogSettings =
        serde_json::from_str(&serde_json::to_string(&read).expect("written")).expect("read");
    assert_eq!(again.curve, read.curve);
    let older: FogSettings =
        serde_json::from_str(r#"{"enabled":true,"mode":"Exponential"}"#).expect("read");
    assert!(older.over_sky);
    assert!(older.curve.knots.is_empty());
}
