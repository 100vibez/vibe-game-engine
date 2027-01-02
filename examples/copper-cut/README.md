# The Copper Cut

A copper two-seater on the 1.3 km of Fern Weir, to be driven against the clock.

## Start it

You need the [Quick Start prerequisites](../../docs/getting-started/quick-start.md#what-you-need)
and Python 3. Every command runs from the root of the repository.

**1. Unpack the models, once.** They are not in the repository. They come as a folder with
four folders in it that belong together:

```text
models/
  copper/                the archives, with copper-cut-420.json and scenery/
  copper-shell-second/   the body of the car
  gear-3/                its wheels
  cabin-4/               the cabin with the driver
```

```bash
python3 examples/copper-cut/unpack-kits.py <folder>/models/copper
```

This checks the archives and puts everything into `examples/copper-cut/kits`, which git
ignores. It ends with `the kits are in …`. Run it again when the models change.

**2. Put the road in its place, once.** The road, its trees and its ground are a folder of
their own, the pack of Fern Weir. Copy it or link it to `examples/copper-cut/fern-weir`, which
git ignores too, so that `examples/copper-cut/fern-weir/collision/route.json` is there:

```bash
ln -s <folder of the pack> examples/copper-cut/fern-weir
```

**3. Start the game.**

```bash
cargo run --release -p copper-cut
```

The first time, this builds the engine, which takes some minutes.

When the car or the road is not in its place, the program says in one line what is missing and
where it belongs, and ends.

**4. Press Enter** when the title stands over the road. It counts down from three, then hold
`W`. The clock stops at the finish line, 90 m before the barrier at the end: brake there. Enter
drives again. To only watch, press `P` after the countdown.

## Look at the car alone

```bash
cargo run --release -p copper-cut --no-default-features --bin turntable
```

This opens a window with the car on a plain ground, in its finest model at every distance. It
needs the models of step 1, not the road. `--no-default-features` leaves out what reads the
gamepads of the machine; `--bin turntable` alone does not.

| Hand | What it does |
|---|---|
| Drag with the left button | Turns round the car, and from the ground to above |
| Wheel | Goes nearer to what is under the pointer, down to a wheel nut, or farther |
| Drag with the right button, or Shift and the left, or the arrows | Moves the picture |
| `1` to `6` | Whole car, side, tail, front wheel, door joint, tail lamp |
| `T` held | Turns the sun round the car, with Shift the other way |
| `L` | The light of the island, or long bright bars over the car: an even surface bends them evenly, and a bump shows as a kink |
| `K` | The copper paint, or a plain bright metal without any picture on it. The bars start with the metal, because the copper is too rough to mirror them |
| `O` | Lamps on or off |
| `N` | The next car, when several files are given, with Shift the one before |
| `B` | All of them beside each other, and back |

Files of other bodies can follow, to compare them: `... --bin turntable -- <first.glb>
<second.glb>`. Their paint is what has a clear coat over a metal. They stand on the wheels of the
kits; `<first.glb>,<folder>` puts one on the wheels and brakes of another folder, which has all
eight by the same names (`spinFL.glb`, `carrierFL.glb` and so on; one that is missing is named, and
the program ends). `... --bin turntable -- frames <folder>` writes the same as pictures from a list
of eyes, without a window.

## Another route

A route is a folder of its own, a pack, with its models, its ground and its light. It is not in
the repository. `COPPER_ROUTE` names another one than that of Fern Weir, and the car still
comes from the unpacked kits:

```bash
COPPER_ROUTE=<folder of the pack> cargo run --release -p copper-cut
```

`COPPER_ROUTE=first` opens the first 420 m of the road before it. It needs no pack, and without
the kits it is a plain road with a box on four wheels.

| In the pack | What it is |
|---|---|
| `copper-cut-420.json` | The list of its models with their places, in the form of the first road |
| `collision/route.json` | The middle of the road, the start, the ends, the sun and the sky |
| `collision/collision.json`, `collision.bin` | What the wheels stand on and what the car runs into |

An entry of the list can have a `colourFactor`: three linear numbers, from 0 on, that multiply
the base colour of the whole model at that place, bark and leaves alike. Without it nothing is
changed. Places of one file that differ only in it are still drawn together.

The places are in the world of the engine, so no axis is turned. Exposure, air and grade of a
route are set in `look/route.rs`.

A route of 1.3 km with 25,805 models is read in 15 to 20 s on an Apple M5 and takes 4.3 GB of
memory. At 1920 x 1080 and at up to 100 km/h a frame takes there, from the seat and from outside:
11.8 and 12.0 ms at the low level, 12.6 and 13.6 ms at medium, 15.6 and 16.7 ms at high, where a
quarter to a third of the frames take longer than 17.5 ms. This was measured without a window, in
a release build, with two frames in flight as in a game.

## Driving

The drive starts in the driver's seat, with the car at rest in the right lane. The car is held
until the countdown is over. The clock runs from there to the finish line, whose distance is
written for the last 300 m. The best time of the sitting stands under the time of each run; a
run that the program drove a part of does not count.

| Key | What it does |
|---|---|
| Enter | Starts the drive from the title, drives again after the finish, and goes on after a pause |
| `W` or up | Throttle |
| `S` or down | Brake. At a standstill it drives backwards |
| `A` `D` or left, right | Steering. It comes in over a third of a second, as far as the tyres can follow |
| `C` `V` | The next view, and the one before |
| `1` to `6` | Each view: see [the views](#the-views) |
| `Q` `E`, or the mouse with a button held | Looks around the car, in the views 1 and 2 |
| `R` | Puts the car back on the road, 8 m before where it is |
| Backspace | Takes the car back to the start, for a new run |
| Escape | Pauses the drive and gives the pointer of the mouse back, which is hidden while driving. Escape or Enter goes on |
| `P` | Lets a driver that follows the right lane drive the proof run of the design, or a route to its end |
| `H` | Takes the speed and the gear off the screen, and puts them back |
| `N` | A line of numbers: station, place across the road, turns of the engine |

A car that falls off the mountain is put back on the road by itself.

### The views

Places are in metres from the road under the middle between the axles. A change of view is a
cut, and its name is shown for a second and a half.

| Key | View | Where the eye is |
|---|---|---|
| `1` | Near | 5.6 behind, 2.05 high |
| `2` | Far and high | 10.5 behind, 4.6 high |
| `3` | Low behind the wheel | 3.1 behind, 1.45 to the side with more room, 0.55 high. When both sides are free that is the one with more road |
| `4` | Bonnet | 1.15 ahead, 1.06 high, on the body |
| `5` | Bumper | 2.25 ahead, 0.45 high, on the body. The body is not drawn, its shadow is |
| `6` | Driver's seat | At the head of the driver |

A seventh view, from the front, 5.2 ahead and looking back, is coming. No key chooses it yet: when
the nose of the car is at a wall, a corner of the car can be behind that camera.

In the views 1, 2 and 3 a ball goes from the car to the camera in every frame, so that nothing
solid is between them. The camera begins to go nearer 0.3 s before it must, and lifts over the roof
when less than 3 m is left. Leaves and limbs are not solid: a high view goes through
them, and when the car leaves the road a limb can stand before view 2.

The trunks of a pack are solid up to 3 m, and view 2 is higher than that. **As a stopgap** the
program makes them longer, to at most 8 m, for the camera alone: a car does not meet that part. It
goes when a pack gives its trunks as high as they are drawn.

## The road and the car

The road is the survey `assets/copper-data-1`: a row every 0.5 m of its centre line. The
survey is a plan from above with +X to the right. The world of this example has +X to the
left and the road leaving along +Z, as the models have it, so the sign of X is turned once,
in `road::to_world`. A station is a length along the points of the survey. The curve of the
engine through them is a little longer, so `Course::at` and `Course::surveyed` change one
into the other.

The wheels ride on the triangles of `assets/copper-cut-420-contacts` on the first 420 m:
the pavement with the bed of the gutter, which only goes down from the grade, and its 15
pools, at most 27 mm deep.
`COPPER_CONTACTS` names another folder of them. Beside the asphalt, and on the straight
after 420 m, the ground is swept from the survey with the section of the road sheet. The
wall at the right from 278 m to 312 m is from `walls.csv`.

The car has the numbers of its build sheet as data (`car.rs`, `driving.rs`, `gearbox.rs`):
1,425 kg with 43% on the front wheels, rear drive, at most 7.2 m/s² of drive and 10.5 m/s²
of braking, seven gears with 90 ms without drive in a change. The gearbox changes up at
4,800 turns with the pedal released and at 8,000 with the pedal down, and in between by the
pedal.

## Films

| Variable | What it does |
|---|---|
| `COPPER_FILM=<folder>` | The proof run is driven and written as pictures, 30 for a second |
| `COPPER_FILM_VIEW=<1 to 6>` | The film is from this view, not from the first one |
| `COPPER_FILM_SEAT=1` | The film is from the driver's seat, not from behind the car |
| `COPPER_FILM_END=<station>` | The film ends at this station of the survey |
| `COPPER_CHECKS=<folder>` | Writes `A.png`, `C.png` and `B.png` from the three fixed eyes |
| `COPPER_ARCHES=<folder>` | Pictures of the wheels in their arches: at full lock, and dropped onto the springs |
| `COPPER_NUMBERS=1` | The line of numbers is on from the start |
| `COPPER_FILM_SMOOTHING=fast` or `none` | Another smoothing of edges than that of the look |
| `COPPER_PACE=1` | The proof run with the clock of the machine: logs the times between frames |

## The sound

The sound of the car is computed while it drives; there is no sound file of it. `sound.rs` tells it
in each step what the car does, and `sound/` makes the samples: the pulses of the eight
cylinders from the same turns as the dial, the iron grate under each axle at 118 m, the
return of the engine from the slate at the left, the tyres on the wet road, the wind, and a
slap of water when a wheel goes into one of the pools at the right edge, from 24 m to 55 m.
Tyres that have used up their grip and go aside are heard scrubbing on the wet asphalt.
A car that hits a wall, a rail or a tree is heard too, at the side of the hit: from 0.25 m/s of
speed that it takes, and louder up to 8 m/s. A car that scrapes along a wall is heard when it
comes against it, not while it scrapes. The physics tells of the hits, and they change nothing
in the drive.

The grate, the slate and the pools belong to the first road. On the route of a pack they are
not heard. A pack says in an optional `sound.json` where water falls beside its route:

```json
{
  "version": 1,
  "falls": [{"at": [-171.7, 63.1, 363.9], "level": 1.0}],
  "bed": {"file": "forest.wav", "level": 1.4}
}
```

`at` is the middle of the fall in metres in the world, and `level` is 1 for a weir of 2 m, at
most 2. It is as loud as it gets up to 20 m from it and is not heard beyond 300 m. `bed` may be
left out. It names a recording in the folder of the pack, a WAV file of 16 bits with two sides,
that goes round and round under the whole drive. Its end has to lead into its beginning.

`cargo run --release -p copper-cut --bin listen -- <file.wav>` writes the sound of the proof
run to a file, heard from behind the car. After the file, `seat` is from the driver's seat,
and `gutter` takes the right wheels through the pools, which the proof run leaves out. With
`COPPER_ROUTE=<pack>` it is the whole drive of that route, step for step the one of its film,
so the file lies under the film from its first picture on. `keys <keys.json>` after the file is
the sound of a drive that is played from its keys.

## Measured drives

| Command | What it does |
|---|---|
| `cargo run --release -p copper-cut --bin stills -- drive` | Draws the first 420 m without a window, from the seat and from behind, at the medium and the high level, and says how long the frames took |
| `cargo run --release -p copper-cut --bin stills -- <folder> pad-front pad-left pad-rear` | Draws the car alone on a level pad under the light of the road, from the three eyes of its accepted paintings, each with the sun on the side that it sees. `COPPER_SIZE=5000x2770` (the side: `5000x1600`) is the size of the paintings, `COPPER_PAD_FLAG=1` puts a flag in the beam of the sun, `COPPER_PAD_BOX=0` leaves out the box that the car mirrors. The air of the road veils the car from these eyes: `COPPER_LOOK_HAZE=0 COPPER_LOOK_SHAFTS=0 COPPER_LOOK_AIR=100000000` takes it away |
| `COPPER_ROUTE=<pack> cargo run --release -p copper-cut --bin stills -- <folder> route 0 120` | Draws the car at these stations of the route, from the seat and from outside. Without stations it draws every 120 m. `size 1250` draws it there from behind, from the side and from straight above, to compare it with the road. `views 120 650` draws the car at these stations from the six views and, as number 7, from the one that is coming; `views 120 view-2 view-6` only from the second and the sixth. `cost 125` writes no picture: it says what a frame costs from the seat while the car stands there, with the draws of the camera and of each shadow map, and the time of each pass |
| `COPPER_ROUTE=<pack> cargo run --release -p copper-cut --bin stills -- <folder> route-drive` | Drives the route by itself to its end, says how far the car was from its lane and whether a wheel lost the ground, and draws the drive from both views at `COPPER_LEVEL`. Its times are of frames that are each waited for, which is longer than in a game. `COPPER_TIMES=<file>` keeps the time of every frame with its station |
| `COPPER_ROUTE=<pack> cargo run --release -p copper-cut --bin stills -- <folder> film view-2` | Drives the route by itself and makes a film of it from a view, 30 pictures a second, `view-2.mp4`. It needs `ffmpeg`. `times view-2` makes no film and writes what every frame costs, with its station, into `times-2.csv` |
| `COPPER_ROUTE=<pack> cargo run --release -p copper-cut --bin stills -- <folder> hand` | Drives the game without a window as a person with a keyboard would, with keys that are down or up and a sixth of a second late: the start, the bends, a wall, the way back onto the road, a hard brake in the tightest bend, the finish, and again. Writes the keys to `keys.json` and what they do to `keys.csv` |
| `COPPER_ROUTE=<pack> cargo run --release -p copper-cut --bin stills -- <folder> keys view-6 view-2` | Plays the keys of `<folder>/keys.json` in the game and makes a film of each view, with what the game writes on the screen |
| `COPPER_PROOF=<folder> cargo run --release -p copper-cut` | Drives the first 420 m twice in the window without a sound, presses the keys for the view and the restart, writes the three fixed eyes, says how long the frames took, and ends within two minutes |

## The look and the models

Variables of the environment change what is drawn:

| Variable | What it does |
|---|---|
| `COPPER_LEVEL` | The level of the look: `low`, `medium` (also without it) or `high` |
| `COPPER_TIER` | The models: `mid` (also without it), `low` for a slower computer, or `high` for the finest body and wheels of the car, with the rest in `mid` |
| `COPPER_KITS` | Another folder of unpacked kits |
| `COPPER_LOOK_SEAT_STOPS` | How many stops brighter the picture from the driver's seat is exposed than the one from behind the car: 0.9 without it, `0` turns it off. A change of view takes half a second |
| `COPPER_LOOK_SEAT_NEAREST` | What is nearer than this to the driver's eye is cut away, in metres: 0.05 without it, so that the lining of the roof stays whole. A smaller one makes the depth of far things coarser |
| `COPPER_LOOK_REGION` | How much darker the light beside a bright spot stays inside a bright region of the picture, as a part of each stop: 0.2 without it. With 0.8 a dark cloud stands in front of the viaduct at 420 m from the driver's seat |

Medium is the level for an Apple M5: at 1920 x 1080 a frame takes 10 to 12 ms. The high level
looks better in single pictures, but more of its frames take longer than 17.5 ms, and the
drive is less smooth.

## Pictures from the fixed eyes

```bash
cargo run --release -p copper-cut --bin stills -- <folder for the pictures>
```

This opens no window. It writes one picture for each of the three eyes of the kits and prints
the time and the number of triangles of a frame.
