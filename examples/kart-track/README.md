# Kart track

A grey kart on a grey track. The track is a line of 1,440 m with banks and widths, read
from [a table](assets/main.csv) and swept into a road; the kart is one body of 190 kg on
four wheels that are not bodies. There is nothing else: no other karts, no jumps, no
scenery. It is here to judge how the kart drives.

Run from the repository root with the [Quick Start prerequisites](../../docs/getting-started/quick-start.md#what-you-need).

```bash
cargo run --release -p kart-track
```

## Controls

| Key | What it does |
|---|---|
| Up or W | Throttle |
| Down or S | Brake |
| Left and Right, or A and D | Steering |
| Space | Drift: hold it while you steer into a bend at more than 8 m/s; let go, brake or steer the other way to end it |
| R | Back to the start |
| P | A driver that follows the middle of the track takes over, and gives the kart back |
| O | That driver drifts in two bends (stations 195 to 240 and 340 to 390) |

The clock starts when the kart crosses the line and a lap counts when it has passed all
eight gates in their order.

## The numbers on the screen

- **Speed** in m/s and km/h. The kart reaches 22 m/s (79 km/h) and no more.
- **Lap** and **last**: the lap that runs and the one before it.
- **Station**: how far along the middle line the kart is, in metres from the start line.
- **Steering**: -1 is all the way to the right, +1 all the way to the left.
- **Body slip**: the angle between where the nose points and where the kart goes. By grip
  it stays near zero. In a drift the nose is shown turned into the bend by 12 to 24
  degrees; the kart itself goes around the bend on all four wheels.
- **Grip in use**: how much of what the front and the rear tyres can hold is in use.
- **Bend 195-265** and **bend 340-430**: the seconds between these stations, to compare a
  bend by grip with the same bend in a drift.

## A film without a person

With `KART_FILM=<folder>` the driver that follows the middle of the track drives one lap
and every second frame is written to the folder as a picture, 30 for a second of driving,
whatever the machine needs for a frame. `KART_FILM_END=<station>` ends the film after a
station of the first lap, `KART_FILM_DRIFT=1` lets the driver drift in the two bends, and
`KART_FILM_SIDE=1` puts the camera at the right side of the kart.

## The kart of a kit

The kart is a grey box on four wheels. It is drawn as a model when the program finds a
folder of kits: the folder that `KART_KITS` names, or `games/gust-guild/kits` of the
repository when it is there (`games/README.md`; its models need Git LFS). A kit is a folder
of model files and a list of its parts:

```text
<folder>/candidate-5/mid/parts.json
<folder>/candidate-5/mid/candidate-mid-shell.glb, candidate-mid-wheel1_1.glb, ...
```

Of the folders `candidate-<number>` the one with the highest number is taken. `KART_KIT`
names another kit (`KART_KIT=field-2/pip` is one of the eight racers), and `KART_KIT_TIER`
another tier than `mid` (`low` has fewer triangles). The list has format 2
(`games/gust-guild/kits/PARTS-FORMAT-2.md`). It gives each part its file, its parent, what
it is, the place of its pivot in metres from the root of the kit, and the axis that it
turns about:

```json
{ "format": 2, "kit": "candidate", "tier": "mid", "parts": {
  "wheel1_1": { "parent": "root", "file": "candidate-mid-wheel1_1.glb",
                "role": "wheel-front-left", "pivot": [0.61, 0.30, 0.60], "axis": [1, 0, 0] } } }
```

The program makes one entity of each part, under the part that the list names as its parent,
at its pivot, with the turn and the size that the list gives it at rest. A kit has its nose
along +Z and +X at the driver's left; the engine drives along -Z with +X at the right. So
the whole kit is turned by half a turn about the up axis, and nothing is mirrored. A part
with the role of a wheel (`wheel-front-left`, `wheel-rear-right`, ...) becomes that wheel of
the kart: it goes up and down with the suspension, steers about the up axis and rolls about
its own axis, one turn for each 1.88 m of road. A part with the role `trail` is not shown:
it belongs to speed, which this program does not show yet. A part with the role `fan` is
shown parked, at the first end of its turn: it opens with the charge of a drift, which this
program does not have yet. The other parts stay as the kit has them.

How the kart drives does not change: the physics is that of the grey box. When the list is
missing or wrong the program says why in the log and draws the grey box.

The first start with a kit prepares its pictures and takes about ten seconds longer.

## The track of a kit

With the same folder of kits the track is drawn in the colours of its deck kit, the newest
`deck-<number>`. The kit has one picture and a table, `section.json`, that says which part
of the picture lies on which band across the track: the deck, a band of scallops inside
each edge with their lobes towards the middle, a strip outside it, and the binding at the side. The program reads the table and
gives each band of its cut that part of the picture, repeating every 10 m; 1,440 m is 144
repeats, so the picture meets itself at the start line.

The ground does not change: a lap is driven on the same triangles, dressed or grey, and the
tests drive the same laps.

### The rails

The deck kit has a second table, `rail-section.json`, with the rule of the rails and the
name of the rail kit. With that kit in the folder, a post stands every 2 m outside each
edge of the track, 0.85 m from it, with a tie on it and a rope to the next post: 1,439
bays around the lap, 741 on the left and 698 on the right, because the lap turns to the
right and the left rail is the longer one. Every post, tie and rope is a copy of the one
model of the kit, placed by the road: the engine draws equal models together.

- The posts are the same way apart **along their own line**, not along the middle of the
  road, and the spacing is fitted so that a run of them ends on a post.
- Over the start line the rule leaves a bay of 2.40 m with no post on the line. Its two
  posts stand 7.60 m from the middle of the road, 1.20 m before and after the line along
  their own line on a plan; the road bends there, so the posts of the left rail are not
  opposite those of the right one.
- At 444 m the right rail has a bay with its middle there, so that no post stands beside
  the foot of the press: `FREE_BAYS` in [`track.rs`](src/track.rs).
- A rope is straight from post to post, and as long as they are apart.

For a kart the rail is the wall that the track had before, which is then not drawn: under
the posts lies a ledge in the red of the binding, and the binding goes down from its far
side. A kart is stopped 0.60 m outside the edge of the track, a quarter of a metre before
the rope that the driver sees. Without the rail kit the wall is drawn, in the binding.

Every bay is the whole model, near and far. With the eye anywhere on the lap, at most
about 517 bays are within 160 m (at 944 m): 533,000 triangles in the mid tier, 134,000 in
the low one.
A film says at its end what its last picture asked of the machine, in draw calls and
triangles.

`KART_KIT_TIER=low` is for a small machine: the pictures of 512 pixels, rows of the picture
every 2 m and not every metre, and lanes of the picture of up to 4 m, where the ground
keeps its lanes of a metre.

## The survey and the engine

The tables of the track ([`main.csv`](assets/main.csv), and `cloth.csv` and `plank.csv` for
the two cuts) are the designer's survey as it was written: a plan seen from above, with +X
to the right and +Z up the page, and Y up. That is a left-handed frame and the engine is
right-handed, so [one function](src/survey.rs) turns the sign of Z, once. Everything of the
survey goes through it. Without it the track would be its own mirror picture.

A kit has its own frame, a right-handed one, with its nose along +Z and +X at the driver's
left. It is placed by half a turn about the up axis and is not mirrored. The design sheets
give three points of the survey to check a reader with, and the tests of `survey.rs` hold
them: a piece of a kit that a sheet places lands within a tenth of a millimetre of the
sheet's point, the first bend goes left and the lap is one turn to the right, as on the
plan.

## Explore the program

See [the track](src/track.rs), [the kart](src/kart.rs), [the rules of the driver](src/driver.rs)
and the manual on [roads](../../docs/systems/roads.md) and on
[vehicles](../../docs/systems/physics.md#vehicles). Run the tests without a window with
`cargo test -p kart-track`.
