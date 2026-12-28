# Roads

A road or a race track is given to the engine as a line: points of its middle, with a bank and a width along it ([ADR-0216](../decisions/ADR-0216-a-road-is-a-line-with-a-section-swept-along-it.md)). From that one table the engine makes the picture of the road and the ground under the wheels, and answers where something is along it. The code is in `vibe_engine::assets::road`. It is data and arithmetic: it needs no window.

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

## The section and the sweep

A `Section` is a cut across the road: a list of bands ([REQ-ASSET-038](../requirements/assets/REQ-ASSET-038.md)). A `Band` goes through points, and a `SectionPoint` is so many metres out from the middle or from an edge, and so many metres over the surface. A point at an edge moves with the width of the road.

```rust,no_run
use vibe_engine::assets::road::{Band, Road, Section, SectionPoint, SweptRoad};

fn sweep(road: &Road) -> SweptRoad {
    // The deck, and a wall of 0.5 m at each edge that faces the road.
    let wall = |points| Band::new(points).of(1, 1);
    let section = Section::deck()
        .with(wall(vec![SectionPoint::left(0.0, 0.5), SectionPoint::left(0.0, 0.0)]))
        .with(wall(vec![SectionPoint::right(0.0, 0.0), SectionPoint::right(0.0, 0.5)]));
    // The rows of the picture are 2 m apart, those of the ground 0.5 m.
    road.sweep(&section, 2.0, 0.5)
}
```

A band faces up where its points go from left to right, as seen along the road. `.of(surface, material)` gives a band its kind of surface for the ground and its material for the picture; `.unseen()` makes it ground only and `.untouched()` picture only.

`road.sweep(&section, drawn_spacing, ground_spacing)` puts the section at rows along the road and joins the rows by triangles:

- `swept.drawn` has one `DrawnMesh` for each material: positions, normals, texture coordinates (across the band, and along the road) and indices.
- `swept.ground` has one `GroundMesh` for each kind of surface: positions and triangles.

The rows of the picture and of the ground have their own spacing. Give the ground the same spacing on every machine, whatever the machine can draw: the ground is what a lap is driven on. A closed road ends on the corners of its first row, so a wheel rolls over the start without a step.

### Lanes

A quad between two rows is two triangles. It is flat only where the road is straight and leans the same at both rows. Where the lean changes, or where the road climbs in a bend, the two triangles make a fold, and a wheel that drives over a wide quad feels a change of slope twice in every row. So the sweep cuts every stretch of a band between two of its points into lanes of a metre or less, as many in every row, in the ground and in what is drawn ([REQ-ASSET-040](../requirements/assets/REQ-ASSET-040.md), [ADR-0217](../decisions/ADR-0217-a-road-is-dressed-by-ranges-lanes-points-and-laid-meshes.md)).

On a deck of 12 m whose lean changes by 20° in 100 m, a quad from edge to edge is 5 mm away from the smooth road in its middle. With lanes of a metre it is 0.4 mm.

Lanes cost triangles: a band has as many times more as it has lanes. A deck of 8 m with rows half a metre apart has 3,200 triangles of ground in 100 m and not 400; the track of the kart program, 1,440 m long and 11 to 14 m wide, has 80,640 and not 5,760. Lanes about as wide as the rows of the ground are long are enough. `SweepOptions` says otherwise:

```rust,no_run
use vibe_engine::assets::road::{Road, Section, SweepOptions, SweptRoad};

fn sweep(road: &Road, is_straight: bool) -> SweptRoad {
    let options = SweepOptions::new(2.0, 0.5);
    // A road that is straight and does not change its lean needs no lanes.
    let options = if is_straight {
        options.without_lanes()
    } else {
        options.with_lanes(0.5)
    };
    road.sweep_with(&Section::deck(), &options)
}
```

A band keeps its own points: lanes are cut between them. The ground and what is drawn have the same lanes.

### Where a picture lies

Across a band a picture lies in metres, from the first point of the band. `Band::textured(from, to)` gives the band a part of the picture: its first point is at `from` and its last one at `to`, wherever the road gets wider. So a deck, a kerb and a rail can share one picture.

Along the road a picture lies in metres too, and `SweepOptions::with_picture_every(metres)` makes it repeat every so many metres. On a closed road it should meet itself at the start line. `Road::picture_length_near(about)` gives the length nearest to `about` that fits the road a whole number of times, and `SweptRoad::picture_break` says by how much of a repeat a picture does not fit, 0 when it does.

```rust,no_run
use vibe_engine::assets::road::{Band, Road, Section, SectionPoint, SweepOptions, SweptRoad};

fn sweep(road: &Road) -> SweptRoad {
    // The deck has the middle half of the picture, in a pattern of about 10 m.
    let deck = vec![SectionPoint::left(0.0, 0.0), SectionPoint::right(0.0, 0.0)];
    let section = Section::default().with(Band::new(deck).textured(0.25, 0.75));
    let pattern = road.picture_length_near(10.0);
    let options = SweepOptions::new(2.0, 0.5).with_picture_every(pattern);
    road.sweep_with(&section, &options)
}
```

To draw a swept road and to collide with it, put its meshes into the store of models under a name, in a startup system. The road is then a model like one from a file: `Mesh::asset(name)` draws it, and a `Collider` with the shape `ColliderShape::ModelTriMesh` of that name collides with it.

## What stands beside a road and what lies on it

A thing with a body is **placed**: a post, a pile, a gantry is a model that stands, unbent, at a point of the road. A thing that is flat or thin is **laid**: a mark of paint or a line follows the road with every one of its corners ([REQ-ASSET-041](../requirements/assets/REQ-ASSET-041.md), [ADR-0217](../decisions/ADR-0217-a-road-is-dressed-by-ranges-lanes-points-and-laid-meshes.md)). Laid, a box of 2 m on a bend of 15 m would shear; placed, a mark of 4 m would stand off the road at a crest.

### Points along an edge

`road.along_edge(&point, spacing, from)` gives points along the line that a point of the section draws along the road, `spacing` metres apart **along that line**, the first one at the station `from`. The posts of a rail are 2 m apart along the rail: on the outside of a bend that is less than 2 m of the road, and on the inside more. Around a ring of 100 m a rail at 107 m has 336 posts and one at 93 m has 292.

`road.along_edge_between(&point, spacing, from, to)` gives the points of a stretch: one at `from`, one at `to`, and the others between them the same way apart, as near to `spacing` as a whole number of bays allows. On a closed road the stretch can go through the start: from 1.2 m to -1.2 m is the whole lap but for 2.4 m, which leaves a bay of its own over a start line, with no post on it.

```rust,no_run
use glam::{DQuat, DVec3};
use vibe_engine::assets::road::{Road, SectionPoint};

/// Where the posts of a rail stand, 0.85 m outside the right edge and 2 m apart.
fn posts(road: &Road) -> Vec<(DVec3, DQuat)> {
    let posts = road.along_edge(&SectionPoint::right(0.85, 0.0), 2.0, 0.0);
    // A post leans with the road. `frame.upright()` would stand it straight up.
    let place = |frame: &vibe_engine::assets::road::RoadFrame| (frame.centre, frame.turn());
    posts.frames.iter().map(place).collect()
}
```

Each point is a `RoadFrame`: its `centre` is the point, its `forward` is along the line, and `frame.turn()` is the turn for a model that has its front along -Z. `frame.upright()` is the same place with the up of the world, for what stands straight on a road that leans, as a pile under it. `posts.stations` has the station of each point.

On a closed road the points go once around, and the spacing is changed a little so that the last point is as far from the first as every point is from the next: `posts.spacing` says what it became. On an open road the points go on to the end.

### A mesh laid on the road

`road.lay(&mesh, station, &band, &options)` lays a mesh on a band of the road. The mesh is read as it would lie on a straight, level road that goes along -Z from the origin: `x` is metres to the right of the centre line, `y` metres over the band, and `-z` metres along the road from `station`. On such a road it is moved and nothing else; on any other road every corner goes to its own place.

```rust,no_run
use vibe_engine::assets::road::{Band, DrawnMesh, Road, SectionPoint, SweepOptions};

/// A line of paint across the start of a lap: 0.3 m long, 4 mm over the road.
fn start_line(road: &Road, options: &SweepOptions) -> DrawnMesh {
    let half = road.width_at(0.0) as f32 / 2.0;
    let line = DrawnMesh {
        positions: vec![
            [-half, 0.004, 0.15],
            [half, 0.004, 0.15],
            [half, 0.004, -0.15],
            [-half, 0.004, -0.15],
        ],
        normals: vec![[0.0, 1.0, 0.0]; 4],
        uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        indices: vec![0, 1, 2, 0, 2, 3],
    };
    // The band and the options that the road was swept with.
    let deck = Band::new(vec![SectionPoint::left(0.0, 0.0), SectionPoint::right(0.0, 0.0)]);
    road.lay(&line, 0.0, &deck, options)
}
```

**The triangles are cut** where the band has its rows, its lanes and the line across each of its quads, and every piece lies on one facet of what is drawn. A triangle is flat and the road is not: a mark of 4 m over a crest with a radius of 100 m, put down by its corners alone, is 16 mm under the road in its middle. Cut, it is 4 mm over every facet. So give `lay` the band and the `SweepOptions` that the road was swept with. A machine that draws the road in fewer rows lays its marks with its own options, and they lie on what it draws.

- `lay` lays on what is drawn. `lay_on_ground` lays on the rows of the ground, for a mesh that bodies and wheels meet.
- `lay_at(&mesh, (station, &point), &band, &options)` has the origin of the mesh at a point of the section: `x` is then metres to the right of that point and `y` metres over it. A rope between two posts is laid from the point where the posts stand, and stays there where the road gets wider. To make a mesh of 2 m fit the bay between two posts, multiply its `z` by the stations between them over 2.
- The band has to go from left to right, as a deck does. What reaches beyond it lies on its outermost lane, carried on.
- Normals turn with the road, and the places on a picture are carried to the new corners.
- On a closed road the stations go around: a mark from half a metre before the start line to half a metre after it is one call.
- A model that has its front along +Z is turned by half a turn about Y before it is laid, as before it is placed.

The result is a mesh like one of the sweep: put it into the store of models and draw it.

## Gates and laps

`Gates` are stations that have to be passed in their order ([REQ-ASSET-039](../requirements/assets/REQ-ASSET-039.md)). The last one ends a lap; on a closed road that is the line across the start.

```rust,no_run
use vibe_engine::advanced::math::DVec3;
use vibe_engine::assets::road::{Gates, Passed, Progress, Road};

fn gates_of(road: &Road) -> Gates {
    Gates::new(vec![160.0, 340.0, 520.0, 0.0], Some(road.line.length()))
}

/// In every fixed step, for each vehicle with its own `Progress`. `station` is where the
/// vehicle was a step ago.
fn step(road: &Road, gates: &Gates, progress: &mut Progress, position: DVec3, station: &mut f64) {
    let place = road.place_of(position, Some((*station, 20.0)));
    *station = place.station;
    let inside = place.right.abs() <= road.width_at(place.station) / 2.0;
    match gates.step(progress, place.station, inside, 5.0) {
        Passed::Lap(lap) => println!("lap {lap} is done"),
        Passed::Gate(index) => println!("gate {index} is passed"),
        Passed::Nothing => {}
    }
}
```

Two stations of one vehicle, a step apart, have the gate between them or not: no speed is too high for a gate. Only the gate that comes next counts, only forwards, and only while `inside` is true. The last number is the longest way in one step that counts as driven, in metres: a vehicle that the game puts somewhere else has not passed the gates between.

## Not there yet

- A branch that leaves a road and comes back to it.
- The order of the vehicles in a race.
- A file format for a road, and editing a road in the editor. A game reads its own table and makes the `Road` from it.
- A road that goes straight up, as in a loop.
