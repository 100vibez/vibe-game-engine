# The Copper Cut

A copper two-seater on the first 420 m of a mountain road, to be driven.

Run from the repository root with the [Quick Start prerequisites](../../docs/getting-started/quick-start.md#what-you-need).

```bash
cargo run --release -p copper-cut
```

## The models

The models of the road and of the car are not in the repository. Without them the road is
plain and the car is a box on four wheels. With the archives of the kits in a folder, this
unpacks them once:

```bash
python3 examples/copper-cut/unpack-kits.py <folder of the archives>
```

They go to `examples/copper-cut/kits`, which git ignores. Two variables of the environment
change what is used:

| Variable | What it does |
|---|---|
| `COPPER_KITS` | Another folder of unpacked kits |
| `COPPER_TIER` | `mid`, or `low` for a slower computer |

## Pictures from the fixed eyes

```bash
cargo run --release -p copper-cut --bin stills -- <folder for the pictures>
```

This opens no window. It writes one picture for each of the three eyes of the kits and prints
the time and the number of triangles of a frame.
