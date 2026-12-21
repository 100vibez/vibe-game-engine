"""Join the lamp counters and the timestamp report by frame, keeping the raw rows."""

from collections import defaultdict
from pathlib import Path
from statistics import median
import csv
import sys


def rows(log):
    counts, passes, lamps, edits = {}, {}, {}, set()
    for line in log.splitlines():
        kind, *parts = line.split(",")
        if kind == "lamp":
            case, slot, lamp, members, first, layers, draws = parts
            key = case, int(slot)
            assert key not in lamps
            lamps[key] = tuple(map(int, (lamp, members, first, layers, draws)))
        elif kind == "edit":
            assert parts[1] == "unchanged"
            edits.add(int(parts[0]))
        elif kind in ("frame", "gpu", "serial"):
            order, case, frame, *data = parts
            key = int(order), case, int(frame)
            if kind == "frame":
                assert key not in counts
                counts[key] = tuple(map(int, data))
            else:
                assert key not in passes
                passes[key] = (kind, data)
    expected = {(i, c, f) for i in range(3) for c in ("all", "half", "only") for f in range(300)}
    assert edits == {0, 1, 2} and set(counts) == set(passes) == expected
    return counts, passes, lamps


def check(counts, lamps):
    for case, n in [("all", 1024), ("half", 512)]:
        records = [lamps[case, i] for i in range(n)]
        assert sorted(row[0] for row in records) == [
            i for i in range(1024) if n == 1024 or i % 4 < 2
        ]
        totals = tuple(sum(row[i] for row in records) for i in (1, 3, 4))
        for (_, c, _), (visits, uploads, entries, candidates, layers, draws, cpu) in counts.items():
            if c == case or (case == "half" and c == "only"):
                assert visits == candidates == n and uploads == 0 and cpu > 0
                assert (entries, layers, draws) == totals


def report(counts, passes, lamps):
    methods = {value[0] for value in passes.values()}
    assert len(methods) == 1
    method = methods.pop()
    with Path("lamps.csv").open("w") as file:
        writer = csv.writer(file, lineterminator="\n")
        writer.writerow("case slot lamp memberships first_plus_one layers draws".split())
        for key, data in lamps.items():
            writer.writerow([*key, *data])
    timings = defaultdict(list)
    with Path("frames.csv").open("w") as file:
        writer = csv.writer(file, lineterminator="\n")
        names = None
        for key, data in counts.items():
            pairs = [part.rsplit("=", 1) for part in passes[key][1]]
            if names is None:
                names = [name for name, _ in pairs]
                writer.writerow("order case frame visits uploads memberships candidates layers draws read_ns".split()
                                + [f"{name}_{t}_ns" for name in names for t in ("record", method)])
            assert names == [name for name, _ in pairs]
            ns = [int(x) for _, times in pairs for x in times.split("+")]
            writer.writerow([*key, *data, *ns])
            timings["read", key[1]].append(data[-1])
            for name, duration in zip(names, ns[1::2], strict=True):
                timings[name, key[1]].append(duration)
    print("microseconds", method)
    for key, values in timings.items():
        assert len(values) == 900
        print(*key, *(f"{fn(values)/1000:.3f}" for fn in (min, median, max)))


if __name__ == "__main__":
    data = rows(Path(sys.argv[1]).read_text())
    check(data[0], data[2])
    report(*data)
