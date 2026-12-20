"""Replay or analyse the M5 path in REQ-RND-024, criterion 4."""

import argparse
import csv
import json
import os
from pathlib import Path
from statistics import mean, median, stdev, variance
import subprocess

ORDERS = ("AB", "AB", "BA", "AB", "BA", "AB", "BA")
KEYS = [f"{i}{side}" for i, order in enumerate(ORDERS) for side in order]
FRAMES = 300


def state():
    script = ("ObjC.import('Foundation'); var p=$.NSProcessInfo.processInfo; "
              "[p.thermalState,p.isLowPowerModeEnabled].join(',')")
    return dict(load=os.getloadavg(),
                battery=subprocess.check_output(["pmset", "-g", "batt"], text=True),
                thermal_low_power=subprocess.check_output(
                    ["osascript", "-l", "JavaScript", "-e", script], text=True).strip())


def save(path, samples):
    with path.open("x", newline="") as file:
        writer = csv.writer(file, lineterminator="\n")
        writer.writerow(["frame", *KEYS])
        for i in range(FRAMES):
            writer.writerow([i, *(samples[k][i] for k in KEYS)])


def replay(folder):
    folder.mkdir()
    samples = {}
    geometry = None
    for key in KEYS:
        n = "0" if key.endswith("A") else "1024"
        print(key, flush=True)
        before = state()
        result = subprocess.check_output(
            ["target/release/vibe-benchmark", "lamp-budget", n],
            env=dict(os.environ, WGPU_BACKEND="metal"), text=True)
        after = state()
        data = json.loads(result.strip().splitlines()[-1])
        data.update(before=before, after=after)
        (folder / f"{key}.json").write_text(json.dumps(data, indent=2))
        report = data["report"]
        run, = report["runs"]
        counts = run["frame_counts"]
        drawn = counts["draw_calls"], counts["triangles"]
        geometry = geometry or drawn
        if (drawn != geometry or not all(drawn) or run["frames"] != FRAMES
                or len(data["ns"]) != FRAMES or run["scene"] != f"lamp-budget-{n}"
                or not report["gpu"].startswith("Apple M5, metal,")
                or (report["width"], report["height"], report["lighting"])
                != (1920, 1080, "deferred")):
            raise ValueError(f"{key}: check fixture, GPU and frame counts")
        samples[key] = data["ns"]
    save(folder / "frames.csv", samples)


def views(label, values):
    print(label, "frames over 1 ms", [i for i, x in enumerate(values) if x > 1])
    for width in (1, 10, 30):
        peak, start = max((mean(values[i:i+width]), i)
                          for i in range(FRAMES - width + 1))
        print(f"{width} frames: peak {peak:.9f} ms at {start}..{start+width-1}")


def analyse(path):
    with path.open(newline="") as file:
        header, *rows = csv.reader(file)
    if header != ["frame", *KEYS] or len(rows) != FRAMES:
        raise ValueError("expected warmup plus six pairs of 300 frames")
    for i, row in enumerate(rows):
        if (len(row) != len(header) or int(row[0]) != i
                or any(int(t) <= 0 for t in row[1:])):
            raise ValueError(f"invalid frame {i}")
    totals = {k: sum(int(r[j]) for r in rows) for j, k in enumerate(KEYS, 1)}
    a, b, diffs = [], [], []
    for i, order in enumerate(ORDERS):
        x, y = totals[f"{i}A"], totals[f"{i}B"]
        delta = (y-x) / FRAMES / 1e6
        print(i, order, x, y, f"{delta:.9f} ms")
        if i:
            a.append(x / FRAMES / 1e6)
            b.append(y / FRAMES / 1e6)
            diffs.append(delta)
    print("path medians A, B and difference (ms)", median(a), median(b), median(b)-median(a))
    print("paired median, mean, SD (ms), variance (ms²)",
          median(diffs), mean(diffs), stdev(diffs), variance(diffs))
    print("AB, BA means (ms)", mean(diffs[::2]), mean(diffs[1::2]))
    separate, paired = [], []
    for row in rows:
        t = dict(zip(KEYS, map(int, row[1:])))
        x, y = ([t[f"{i}{side}"] for i in range(1, 7)] for side in "AB")
        separate.append((median(y)-median(x)) / 1e6)
        paired.append(median(v-u for u, v in zip(x, y)) / 1e6)
    views("difference of medians", separate)
    views("median of paired differences", paired)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["run", "analyse"])
    parser.add_argument("path", type=Path, help="new run directory or existing CSV")
    args = parser.parse_args()
    if args.action == "run":
        replay(args.path)
    else:
        analyse(args.path)
