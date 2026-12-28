//! The rails of the track: their rule is read as the kit writes it, and the posts stand
//! where the design has them.

use glam::DVec3;
use vibe_engine::assets::road::SectionPoint;

use super::{along, rope_between, Measure, Rails, SIDES};
use crate::kit;
use crate::survey::Site;
use crate::track;

fn text(file: &str) -> String {
    let file = format!("{}/{file}", kit::OWN);
    std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{file}: {error}"))
}

fn rails(tier: &str) -> Rails {
    let list = text(&format!("rail-3/{tier}/parts.json"));
    Rails::read(&text("deck-5/rail-section.json"), &list, tier).expect("the rule of the rails")
}

#[test]
fn the_rule_is_read_as_the_kit_writes_it() {
    let rails = rails("mid");
    assert_eq!(rails.name, "rail-3/mid");
    assert_eq!(
        (rails.ledge, rails.axis, rails.pitch),
        ((0.6, 0.5), 0.85, 2.0)
    );
    assert_eq!(rails.at_start, Some((1.2, 7.6)));
    // The repeat of the table names parts, and the list gives the file of each.
    assert_eq!(
        rails.models,
        [
            "rail-3/mid/rail-mid-post0.glb",
            "rail-3/mid/rail-mid-tie1.glb",
            "rail-3/mid/rail-mid-span0.glb"
        ]
    );
    assert_eq!(
        self::rails("low").models[2],
        "rail-3/low/rail-low-span0.glb"
    );
}

#[test]
fn a_table_without_the_rule_and_a_part_that_is_not_listed_are_refused() {
    let list = text("rail-3/mid/parts.json");
    let table = text("deck-5/rail-section.json");
    let without = table.replace("axisOffsetFromEdge", "somethingElse");
    assert_eq!(
        Rails::read(&without, &list, "mid"),
        Err("no axisOffsetFromEdge".into())
    );
    let other = table.replace("\"span0\"]", "\"span9\"]");
    assert_eq!(
        Rails::read(&other, &list, "mid"),
        Err("the rail kit has no part span9".into())
    );
    let outside = table.replace("rail-3-shared.zip", "../rail-3");
    assert!(Rails::read(&outside, &list, "mid").is_err());
}

#[test]
fn the_posts_stand_two_metres_apart_outside_each_edge() {
    let (road, rails) = (track::road(), rails("mid"));
    for side in SIDES {
        let posts = rails.posts(&road, side, &[]);
        // 1,440 m of road, less the bay over the line, are 719 bays of the middle of the
        // road. The lap turns once to the right, so the left rail is the longer one.
        assert!((690..=750).contains(&posts.len()), "{}", posts.len());
        // Between the two posts beside the line, all are the same way apart.
        let inner = &posts[1..posts.len() - 1];
        let apart = |pair: &[_]| -> f64 { DVec3::distance(pair[0], pair[1]) };
        let centres: Vec<DVec3> = inner.iter().map(|post| post.centre).collect();
        let first = apart(&centres[0..2]);
        assert!((first - 2.0).abs() < 0.01, "{first}");
        for pair in centres.windows(2) {
            // Straight from post to post is shorter than along a bend: by 4 mm on the
            // inside of the tightest one, where the rail turns with a radius of 9 m.
            assert!((apart(pair) - first).abs() < 0.006, "{}", apart(pair));
        }
        // Each is 0.85 m outside the edge of the road, on its own side.
        let length = road.line.length();
        for (index, post) in inner.iter().enumerate().step_by(37) {
            let station = (0..4000)
                .map(|step| f64::from(step) * length / 4000.0)
                .min_by(|a, b| {
                    let off = |s: &f64| road.frame(*s).centre.distance(post.centre);
                    off(a).total_cmp(&off(b))
                })
                .expect("a station");
            let frame = road.frame(station);
            let out = (post.centre - frame.centre).dot(frame.right) * side;
            let edge = road.width.around(station, length) / 2.0;
            assert!(
                (out - edge - 0.85).abs() < 0.03,
                "post {index}: {out} of {edge}"
            );
        }
    }
}

#[test]
fn the_start_line_has_a_bay_of_its_own_and_no_post_on_it() {
    let (road, rails) = (track::road(), rails("mid"));
    let length = road.line.length();
    // The sheet of the start gives the stations of the four posts, from the line: the road
    // bends there, so the bay of 2.40 m along each rail is not the same stations on both.
    let sheet: [(f64, [f64; 2]); 2] = [(-1.0, [-1.17335, 1.02945]), (1.0, [-1.22958, 1.44594])];
    for (side, [before, after]) in sheet {
        let posts = rails.posts(&road, side, &[]);
        let found = [posts[posts.len() - 1], posts[0]];
        for (post, station) in found.iter().zip([before, after]) {
            // On the station of the sheet to 3 mm, and 7.60 m from the middle of the road.
            let frame = road.frame(station.rem_euclid(length));
            let from_the_middle = post.centre - frame.centre;
            let off = from_the_middle.dot(frame.forward);
            assert!(off.abs() < 0.003, "{off} at {station}");
            assert!((from_the_middle.dot(frame.right) - side * 7.6).abs() < 0.003);
        }
        // 2.40 m from the one to the other, on a plan.
        let bay = (found[1].centre - found[0].centre) * DVec3::new(1.0, 0.0, 1.0);
        assert!((bay.length() - 2.4).abs() < 0.003, "{}", bay.length());
        // Nothing stands nearer to the line than those two.
        let line = road.frame(0.0);
        let nearest = posts.iter().map(|post| post.centre.distance(line.centre));
        let nearest = nearest.fold(f64::INFINITY, f64::min);
        assert!(nearest > 7.6, "{nearest}");
    }
}

#[test]
fn the_left_rail_of_a_lap_to_the_right_has_more_posts() {
    let (road, rails) = (track::road(), rails("mid"));
    let [left, right] = SIDES.map(|side| rails.posts(&road, side, &[]).len());
    // One turn, with the rails 12.7 m apart where the road is 11 m wide and 15.7 m where
    // it is 14 m: 2 pi times that, between 40 and 49 bays of 2 m.
    assert!((40..=49).contains(&(left - right)), "{left} and {right}");
}

#[test]
fn a_rope_goes_from_its_post_to_the_next() {
    let (road, rails) = (track::road(), rails("mid"));
    let posts = rails.posts(&road, 1.0, &[]);
    for index in [0, 1, 200, posts.len() - 1] {
        let (here, next) = (&posts[index], &posts[(index + 1) % posts.len()]);
        let hangs = rope_between(here, next, rails.pitch).to_matrix();
        // The model of a rope is made from a post at its origin to one at 2 m along +Z.
        let ends = [
            hangs.transform_point3(glam::Vec3::ZERO),
            hangs.transform_point3(glam::Vec3::Z * 2.0),
        ];
        assert!(ends[0].as_dvec3().distance(here.centre) < 0.002);
        assert!(
            ends[1].as_dvec3().distance(next.centre) < 0.002,
            "rope {index}"
        );
        // Its top is up, and its +X is the driver's left, as a kit has it.
        let left = hangs.transform_vector3(glam::Vec3::X).as_dvec3();
        assert!(left.dot(here.right) < -0.99 && hangs.transform_vector3(glam::Vec3::Y).y > 0.9);
    }
    // A post stands as the road does there: the same as a kit placed at its site.
    let stands = Site(posts[200]).transform().to_matrix();
    let top = stands.transform_point3(glam::Vec3::Y * 0.55).as_dvec3();
    assert!(top.distance(posts[200].centre + posts[200].up * 0.55) < 0.001);
}

#[test]
fn the_scene_has_a_post_a_tie_and_a_rope_for_every_bay() {
    let (road, rails) = (track::road(), rails("low"));
    let posts: usize = SIDES
        .iter()
        .map(|side| rails.posts(&road, *side, &[]).len())
        .sum();
    assert_eq!(rails.scene(&road, &[]).entity_count(), 3 * posts);
}

#[test]
fn a_free_bay_has_its_middle_where_it_is_asked_for_and_no_post_beside_it() {
    let (road, rails) = (track::road(), rails("mid"));
    let plain = rails.posts(&road, 1.0, &[]);
    let posts = rails.posts(&road, 1.0, &[444.0]);
    // The place on the line of the posts that the bay is asked for at.
    let frame = road.frame(444.0);
    let edge = road.width.around(444.0, road.line.length()) / 2.0;
    let middle = frame.centre + frame.right * (edge + 0.85);
    let mut near: Vec<f64> = posts
        .iter()
        .map(|post| post.centre.distance(middle))
        .collect();
    near.sort_by(f64::total_cmp);
    // Its two posts are a metre before and a metre after, and the next ones 3 m and 5 m,
    // as the sheet of the Print Works has them.
    for (found, asked) in near.iter().zip([1.0, 1.0, 3.0, 3.0, 5.0, 5.0]) {
        assert!((found - asked).abs() < 0.02, "{found} for {asked}");
    }
    // The sheet gives the stations of the two posts: 443.0005 m and 444.9989 m.
    let line = SectionPoint::right(0.85, 0.0);
    for (way, station) in [(-1.0, 443.0005), (1.0, 444.9989)] {
        let found = along(&road, &line, 444.0, way, Measure::Along);
        assert!((found - station).abs() < 0.002, "{found} for {station}");
    }
    // The runs before and after it take up what that moves: no post more or less than
    // one, and every bay within 2 cm of 2 m but the two at the start.
    assert!(posts.len().abs_diff(plain.len()) <= 1);
    for pair in posts[1..posts.len() - 1].windows(2) {
        let apart = pair[0].centre.distance(pair[1].centre);
        assert!((apart - 2.0).abs() < 0.02, "{apart}");
    }
    // The left rail is not asked for one, and the scene has it on the right only.
    let scene = rails.scene(&road, &track::FREE_BAYS).entity_count();
    assert_eq!(
        scene,
        3 * (posts.len() + rails.posts(&road, -1.0, &[]).len())
    );
}

/// The triangles of one bay in a tier: a post, the tie on it and the rope from it, as the
/// list of the kit counts them.
fn triangles_of_a_bay(tier: &str) -> u64 {
    let list = text(&format!("rail-3/{tier}/parts.json"));
    let list: serde_json::Value = serde_json::from_str(&list).expect("a list");
    let of = |part: &str| list["parts"][part]["triangles"].as_u64().expect("a count");
    of("post1") + of("tie1") + of("span0")
}

#[test]
fn the_rails_within_160_m_at_the_worst_place_of_the_lap() {
    let (road, rails) = (track::road(), rails("mid"));
    let posts: Vec<DVec3> = SIDES
        .iter()
        .flat_map(|side| rails.posts(&road, *side, &[]))
        .map(|post| post.centre)
        .collect();
    let within = |station: f64| {
        let eye = road.frame(station).centre;
        posts
            .iter()
            .filter(|post| post.distance(eye) < 160.0)
            .count() as u64
    };
    let (most, at) = (0..720)
        .map(|step| (within(f64::from(step) * 2.0), step * 2))
        .max()
        .expect("a station");
    // Every bay is the whole model today. With the eye anywhere on the lap, this is the
    // most that can be asked of a machine by the rails, before anything is left out for
    // being behind the eye or far away.
    // About 517 bays, with the eye at 944 m: 533,000 triangles in the mid tier and
    // 134,000 in the low one. A post more or less is within 160 m as the runs are fitted.
    assert!(
        (515..=519).contains(&most) && at == 944,
        "{most} bays at {at} m"
    );
    assert_eq!(
        (triangles_of_a_bay("mid"), triangles_of_a_bay("low")),
        (1030, 260)
    );
}
