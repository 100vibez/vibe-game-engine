# Roads

A road or a race track is given to the engine as a line: points of its middle, with a bank and a width along it ([ADR-0216](../decisions/ADR-0216-a-road-is-a-line-with-a-section-swept-along-it.md)). Everything else comes from that one table: where the road is at a station, which way is across it and up from it, and where something is along it. The code is in `vibe_engine::assets::road`. It is data and arithmetic: it needs no window.

This page describes what is there today. What is missing is listed in [Not there yet](#not-there-yet).

## The line

`CentreLine::through` makes a smooth line through points, in their order ([REQ-ASSET-037](../requirements/assets/REQ-ASSET-037.md)). It passes through every point. A closed line comes back to its first point.

```rust,no_run
use vibe_engine::advanced::math::DVec3;
use vibe_engine::assets::road::{CentreLine, Road, RoadError};

fn square_track() -> Result<Road, RoadError> {
    // A track around a square of 200 m. Forward is -Z where +X is to the right.
    let corners = [
        DVec3::new(0.0, 0.0, 0.0),
        DVec3::new(0.0, 0.0, -200.0),
        DVec3::new(200.0, 0.0, -200.0),
        DVec3::new(200.0, 0.0, 0.0),
    ];
    let line = CentreLine::through(&corners, true)?;
    // No bank, 9 m wide.
    Ok(Road::level(line, 9.0))
}
```

A **station** is the way along the line from its first point, in metres. `line.length()` is the station of the end. On a closed line the stations go around: the station of the length is station zero again, and any number is a station.

| Call | Gives |
|---|---|
| `line.at(station)` | The place of the line there, and the direction along it |
| `line.station_of_point(index)` | The station of a point that the line was made through |
| `line.nearest(point, near)` | The station of the place on the line that is nearest to a point of the world |
| `line.scaled_to(length)` | The same line, larger or smaller about its first point, with this length |

The points are in 64 bits (`DVec3`), and a station is exact to a fraction of a millimetre on a road of kilometres. The fewer points a bend has, the less it is the circle that was meant: with a point every 13 m on a bend of 100 m the line is 0.7 mm from the circle.

## Bank and width

`Keys` are numbers at stations with straight lines between them: `Keys::new(vec![(0.0, 9.0), (300.0, 14.0)])`. Before the first key and after the last one the number stays. On a closed road the last key runs into the first.

A `Road` is a line with `bank` keys, in degrees, and `width` keys, in metres from edge to edge. A positive bank lifts the right edge.

`road.frame(station)` is the road at a station: `centre`, `forward`, `right` (across the road along its surface) and `up` (out of its surface), each of length one. Without a bank, right is level.

## Where something is on the road

```rust,no_run
use vibe_engine::advanced::math::DVec3;
use vibe_engine::assets::road::Road;

/// Whether a point is on the paved part. `station` is where it was a step ago.
fn is_on_the_road(road: &Road, position: DVec3, station: &mut Option<f64>) -> bool {
    // The first time anywhere on the road. After it near where it was: 20 m along the
    // road each way.
    let place = road.place_of(position, station.map(|station| (station, 20.0)));
    *station = Some(place.station);
    place.right.abs() <= road.width_at(place.station) / 2.0
}
```

`place.station` is the station, `place.right` how far the point is to the right of the middle of the road along its surface (negative to the left), and `place.height` how far it is over the surface. Something is on the paved part when `place.right.abs() <= road.width_at(place.station) / 2.0`.

With a station and a reach as the second argument, only that part of the line is looked at. It costs the same on a long road as on a short one, and where a road passes over itself it gives the deck that the vehicle is on.

## Not there yet

- The picture of the road and the ground under the wheels, swept from a section across the road.
- Gates and laps.
- A branch that leaves a road and comes back to it.
- The order of the vehicles in a race.
- A file format for a road, and editing a road in the editor. A game reads its own table and makes the `Road` from it.
- A road that goes straight up, as in a loop.
