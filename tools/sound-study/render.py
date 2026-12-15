#!/usr/bin/env python3
"""Renders the sounds of the study of issue #973 (sounds of the world made by models) to WAV
files at 48 kHz, checks them, draws a waveform and a spectrogram of each with ffmpeg, and
writes a page to listen to them.

    python3 tools/sound-study/render.py            all sounds
    python3 tools/sound-study/render.py impacts    one family (or several)

Output: `target/world-sounds/` of the repository; open `target/world-sounds/index.html`.
Standard library only; ffmpeg draws the pictures when it is found. A seed gives the same
samples again. Decision record: docs/decisions/ADR-0124-sounds-of-the-world-made-by-models.md.
"""

import array
import json
import multiprocessing
import os
import shutil
import subprocess
import sys
import time
import wave

from dsp import RATE, db, dc_block, fade, from_db, peak, scale
from page import write_page
from sounds import SOUNDS

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
OUT = os.path.join(ROOT, "target", "world-sounds")
LIMIT_DB = -1.0


def as_channels(signal):
    return list(signal) if isinstance(signal, tuple) else [signal]


def write_wav(path, channels):
    count = max(len(c) for c in channels)
    data = array.array("h")
    for i in range(count):
        for channel in channels:
            value = channel[i] if i < len(channel) else 0.0
            data.append(int(round(max(-1.0, min(1.0, value)) * 32767)))
    with wave.open(path, "wb") as file:
        file.setnchannels(len(channels))
        file.setsampwidth(2)
        file.setframerate(RATE)
        file.writeframes(data.tobytes())


def check(channels):
    """Peak, the level at both ends, the mean (DC) and the largest step between samples."""
    top = max(peak(c) for c in channels)
    ends = max(max(abs(c[0]), abs(c[-1])) for c in channels)
    mean = max(abs(sum(c) / len(c)) for c in channels)
    step = max(max(abs(c[i] - c[i - 1]) for i in range(1, len(c))) for c in channels)
    return {"peak_db": round(db(top), 2), "ends": ends, "dc": mean, "step": round(step, 3),
            "seconds": round(len(channels[0]) / RATE, 2), "channels": len(channels)}


def pictures(name):
    ffmpeg = shutil.which("ffmpeg") or "/usr/sbin/ffmpeg"
    if not os.path.exists(ffmpeg):
        return
    wav = os.path.join(OUT, name + ".wav")
    # The height sets the length of the transform: 1024 rows give bins of about 23 Hz,
    # which the low end of a logarithmic scale needs. The picture is then made smaller.
    spectrum = ("showspectrumpic=s=720x1024:legend=1:fscale=log:scale=log:mode=combined:"
                "drange=96:color=intensity,scale=880:520")
    waves = "showwavespic=s=720x140:split_channels=0:colors=0x1f77b4:scale=sqrt"
    for filt, ending in ((spectrum, "spectrum"), (waves, "wave")):
        out = os.path.join(OUT, f"{name}.{ending}.png")
        subprocess.run([ffmpeg, "-v", "error", "-y", "-i", wav, "-lavfi", filt, "-frames:v",
                        "1", out], check=True)


def render_one(index):
    """Renders one entry of SOUNDS (one sound, or a group that shares a gain) and returns
    its checks. Called by index: the entries hold functions, which are not sent between
    processes."""
    entry = SOUNDS[index]
    started = time.time()
    # A high-pass at 15 Hz takes out the drift of brown noise and of the long waves, as a
    # microphone and a loudspeaker would.
    rendered = [(item, [dc_block(c) for c in as_channels(item["make"]())])
                for item in entry["items"]]
    loudest = max(peak(c) for _, chans in rendered for c in chans)
    gain = from_db(entry.get("peak_db", -1.5)) / loudest
    results = []
    for item, chans in rendered:
        chans = [fade(scale(c, gain), 0.001, item.get("fade_out", 0.03)) for c in chans]
        path = os.path.join(OUT, item["name"] + ".wav")
        write_wav(path, chans)
        pictures(item["name"])
        result = check(chans)
        result.update(name=item["name"], ok=result["peak_db"] < LIMIT_DB and result["ends"] < 1e-3)
        results.append(result)
    elapsed = time.time() - started
    for result in results:
        result["render_s"] = round(elapsed / len(results), 1)
        print(f"{result['name']}: {result['seconds']} s, peak {result['peak_db']} dBFS, "
              f"ends {result['ends']:.1e}, dc {result['dc']:.1e}, step {result['step']}, "
              f"{'ok' if result['ok'] else 'FAILED'}", flush=True)
    return results


def main(families):
    os.makedirs(OUT, exist_ok=True)
    entries = [i for i, e in enumerate(SOUNDS) if not families or e["family"] in families]
    jobs = int(os.environ.get("SOUND_STUDY_JOBS", "4"))
    with multiprocessing.Pool(jobs) as pool:
        lists = pool.map(render_one, entries, chunksize=1)
    checks_path = os.path.join(OUT, "checks.json")
    checks = {}
    if os.path.exists(checks_path):
        with open(checks_path, encoding="utf-8") as file:
            checks = json.load(file)
    for results in lists:
        for result in results:
            checks[result["name"]] = result
    with open(checks_path, "w", encoding="utf-8") as file:
        json.dump(checks, file, indent=1, sort_keys=True)
    write_page(OUT, SOUNDS, checks)
    failed = [name for name, r in checks.items() if not r["ok"]]
    print(f"{len(checks)} sounds, page: {os.path.join(OUT, 'index.html')}")
    if failed:
        print("FAILED:", ", ".join(failed))
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(set(sys.argv[1:])))
