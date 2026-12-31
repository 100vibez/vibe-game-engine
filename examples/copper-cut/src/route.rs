//! The route of a pack: the middle of its road, its start and its end, as the file
//! `collision/route.json` of the pack gives them (version 1 of its form). The pack is the
//! folder that the program chose ([`crate::pack`]) or that `COPPER_ROUTE` names; without one
//! the road is that of the first drive.
//!
//! The points of a route are in the world of the engine already, in metres with Y up, and
//! right is seen along rising stations. Nothing here turns the sign of an axis:
//! [`crate::road::to_world`] is for the old survey only.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use glam::{DMat3, DQuat, DVec3};
use serde_json::Value;
use vibe_engine::prelude::*;

use crate::road::{Course, Point};

/// The variable that names the folder of the pack.
pub const FOLDER: &str = "COPPER_ROUTE";
/// The version of the form that is read.
pub const VERSION: u64 = 1;
/// How far over the road a car is put, in metres: it settles on its wheels from there.
pub const RIDE: f64 = 0.08;
/// How far after the barrier of the start a car is put back at the least, in metres.
const AFTER: f64 = 12.0;
/// How far before the barrier of the end a car is put back at the least, in metres.
const BEFORE: f64 = 20.0;

/// A route.
#[derive(Debug, Clone)]
pub struct Route {
    /// Its road. The stations of its survey are those of the route.
    pub course: Course,
    /// Where a car stands at the start.
    pub start: Transform,
    /// The station of the route at which the drive ends: the barrier at its end
    /// (`drive_to`), or without one as far as the road is drawn (`drawn_to`).
    pub end: f64,
    /// The stations between which a car is put back: 12 m after the barrier of the start
    /// and 20 m before that of the end, or without barriers a metre within its points.
    pub kept: (f64, f64),
    /// How far the middle of the right lane is to the right of the middle of the road, in
    /// metres.
    pub lane: f64,
}
resource!(Route);

/// How a car is turned whose nose is along `forward` and whose roof is towards `up`.
fn turned(forward: DVec3, up: DVec3) -> Quat {
    let right = forward.cross(up).normalize();
    DQuat::from_mat3(&DMat3::from_cols(right, right.cross(forward), -forward)).as_quat()
}

fn number(value: &Value, what: &str) -> Result<f64, String> {
    let number = value.as_f64().filter(|number| number.is_finite());
    number.ok_or(format!("{what} is not a number"))
}

fn vector(value: &Value, what: &str) -> Result<DVec3, String> {
    let at = |axis: usize| number(&value[axis], what);
    Ok(DVec3::new(at(0)?, at(1)?, at(2)?))
}

fn point(value: &Value) -> Result<Point, String> {
    let at = |name: &str| number(&value[name], name);
    Ok(Point {
        station: at("station")?,
        centre: DVec3::new(at("x")?, at("y")?, at("z")?),
        width: at("width_left")? + at("width_right")?,
        rise: at("cross_fall")?,
    })
}

/// Reads the text of a route.
///
/// # Errors
///
/// When the text is of another version, or when its points, its start or its lane are not
/// what the form says.
pub fn parse(text: &str) -> Result<Route, String> {
    let file: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
    if file["version"].as_u64() != Some(VERSION) {
        return Err(format!("not version {VERSION} of the form"));
    }
    let points = file["points"].as_array().ok_or("no points")?;
    let points: Vec<Point> = points.iter().map(point).collect::<Result<_, _>>()?;
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return Err("no points".to_owned());
    };
    let course = Course::through_points(&points).ok_or("the points are not a line")?;
    let start = &file["start"];
    let place = vector(&start["position"], "the place of the start")? + DVec3::Y * RIDE;
    let nose = vector(&start["direction"], "the direction of the start")?;
    if nose.length() < 0.5 || nose.normalize().y.abs() > 0.9 {
        return Err("the start has no direction along the ground".to_owned());
    }
    let start = Transform::from_position(place.as_vec3()).with_rotation(turned(nose, DVec3::Y));
    // The barriers of the drive, where the pack has them.
    let barrier = |name: &str| file.get(name).map(|at| number(at, name)).transpose();
    let (from, to) = (barrier("drive_from")?, barrier("drive_to")?);
    let end = match to {
        Some(to) => to,
        None => number(&file["drawn_to"], "drawn_to")?,
    };
    let kept = (
        from.map_or(first.station + 1.0, |from| from + AFTER),
        to.map_or(last.station - 1.0, |to| to - BEFORE),
    );
    Ok(Route {
        course,
        start,
        end,
        kept,
        lane: number(&file["lane_width"], "lane_width")? / 2.0,
    })
}

/// The road that the program chose at its start ([`choose`]).
static CHOSEN: OnceLock<Option<PathBuf>> = OnceLock::new();

/// Sets the pack that is driven, or `None` for the road of the first drive, for as long as
/// the program runs. Only the first call counts.
pub fn choose(pack: Option<PathBuf>) {
    let _ = CHOSEN.set(pack);
}

/// The folder of the pack: the one that the program chose, or the one that `COPPER_ROUTE`
/// names. `None` for the road of the first drive.
#[must_use]
pub fn folder() -> Option<PathBuf> {
    if let Some(chosen) = CHOSEN.get() {
        return chosen.clone();
    }
    let named = std::env::var_os(FOLDER).filter(|named| named != crate::pack::FIRST);
    named.map(PathBuf::from)
}

/// Reads the route of a pack.
///
/// # Errors
///
/// When the pack has no `collision/route.json`, or when [`parse`] does not read it.
pub fn read(folder: &Path) -> Result<Route, String> {
    let file = crate::collision::folder_of(folder).join("route.json");
    let text = std::fs::read_to_string(&file);
    parse(&text.map_err(|error| format!("{}: {error}", file.display()))?)
}

impl Route {
    /// A place to put the car back on the road at a station of the route: in the middle of
    /// the right lane, turned along the road and leaning with it, [`RIDE`] over it. The
    /// station is kept within [`Self::kept`], so that no car is put into a barrier.
    #[must_use]
    pub fn recovery(&self, station: f64) -> Transform {
        let station = station.clamp(self.kept.0, self.kept.1.max(self.kept.0));
        let frame = self.course.road.frame(self.course.at(station));
        let place = frame.centre + frame.right * self.lane + frame.up * RIDE;
        Transform::from_position(place.as_vec3()).with_rotation(turned(frame.forward, frame.up))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A route as a pack writes it: 60 m of road along -X that climbs 5% and rises 2% to
    /// its right, with stations from -10, and its start in the right lane at station 0.
    fn made_up() -> String {
        let points: Vec<Value> = (-10..=50)
            .map(|station| {
                let along = f64::from(station);
                serde_json::json!({
                    "station": station, "x": 100.0 - along, "y": 40.0 + along * 0.05, "z": 7.0,
                    "width_left": 3.3, "width_right": 3.3, "cross_fall": 0.02,
                    "direction": [-1.0, 0.05, 0.0], "right": [0.0, 0.0, -1.0],
                })
            })
            .collect();
        serde_json::json!({
            "version": 1, "unit": "metre", "closed": false, "drawn_from": 0, "drawn_to": 40,
            "road_width": 6.6, "lane_width": 3.3,
            "start": {"position": [100.0, 40.033, 5.35], "heading": -1.5708,
                "direction": [-1.0, 0.0, 0.0]},
            "points": points,
        })
        .to_string()
    }

    #[test]
    fn a_route_is_a_road_through_its_points_as_they_are() {
        let route = parse(&made_up()).expect("the route");
        assert_eq!(
            (route.end, route.kept, route.lane),
            (40.0, (-9.0, 49.0), 1.65)
        );
        // The station of the route is that of its file, and no axis is turned.
        let frame = route.course.road.frame(route.course.at(20.0));
        assert!(frame.centre.distance(DVec3::new(80.0, 41.0, 7.0)) < 1.0e-6);
        assert!(frame.forward.x < -0.99);
        // Right of a road along -X is -Z, and a rise to the right lifts it.
        assert!(frame.right.z < -0.99, "{}", frame.right);
        assert!((frame.right.y - 0.02).abs() < 1.0e-3, "{}", frame.right);
        assert!((route.course.road.width_at(route.course.at(20.0)) - 6.6).abs() < 1.0e-9);
        let place = route
            .course
            .road
            .place_of(DVec3::new(70.0, 41.5, 5.0), None);
        assert!((route.course.surveyed(place.station) - 30.0).abs() < 0.01);
        assert!((place.right - 2.0).abs() < 0.01, "{}", place.right);
    }

    #[test]
    fn the_start_and_the_way_back_are_in_the_right_lane_along_the_road() {
        let route = parse(&made_up()).expect("the route");
        // The start is where the file has it, a hand over the road, its nose along -X.
        let start = route.start;
        assert!(start.position.distance(Vec3::new(100.0, 40.113, 5.35)) < 1.0e-4);
        assert!(start.forward().distance(Vec3::NEG_X) < 1.0e-5);
        assert!(start.right().distance(Vec3::NEG_Z) < 1.0e-5);
        // Put back at 20 m: 1.65 m to the right of the middle, 8 cm over the road there,
        // nose up the hill and roof leaning with the road.
        let back = route.recovery(20.0);
        let place = route.course.road.place_of(back.position.as_dvec3(), None);
        assert!((route.course.surveyed(place.station) - 20.0).abs() < 0.01);
        assert!((place.right - 1.65).abs() < 1.0e-4 && (place.height - 0.08).abs() < 1.0e-4);
        assert!(back.forward().x < -0.99 && back.forward().y > 0.04);
        assert!(back.up().z > 0.015, "{}", back.up());
        // Asked beyond an end, it is a metre within it.
        let last = route.recovery(500.0).position.as_dvec3();
        let last = route.course.road.place_of(last, None).station;
        assert!((route.course.surveyed(last) - 49.0).abs() < 0.01);
    }

    #[test]
    fn with_barriers_the_drive_ends_at_the_last_and_nobody_is_put_back_into_one() {
        let with = made_up().replace("\"closed\":false", "\"drive_from\":-4,\"drive_to\":44");
        assert_ne!(with, made_up());
        let route = parse(&with).expect("the route");
        assert_eq!((route.end, route.kept), (44.0, (8.0, 24.0)));
        let station = |asked: f64| {
            let place = route.recovery(asked).position.as_dvec3();
            route
                .course
                .surveyed(route.course.road.place_of(place, None).station)
        };
        assert!((station(-3.0) - 8.0).abs() < 0.01 && (station(43.0) - 24.0).abs() < 0.01);
        assert!((station(15.0) - 15.0).abs() < 0.01);
    }

    #[test]
    fn a_route_that_is_not_what_its_form_says_is_refused() {
        let other = made_up().replace("\"version\":1", "\"version\":3");
        assert!(parse(&other).expect_err("version").contains("version"));
        let no_start = made_up().replace("\"direction\":[-1.0,0.0,0.0]", "\"direction\":[0,1,0]");
        assert!(parse(&no_start).expect_err("start").contains("direction"));
        assert!(parse("{\"version\":1,\"points\":[]}").is_err());
    }
}
