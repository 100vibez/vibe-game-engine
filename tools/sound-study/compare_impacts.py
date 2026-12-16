#!/usr/bin/env python3
"""A page to compare the impacts of the engine (REQ-AUDIO-010) with those of the prototype
(`impacts.py`) by ear: the four surfaces at three forces, the engine's also at two sizes.

First the engine writes its files:

    cargo test -p vibe-audio --release --test impacts -- --ignored --nocapture --test-threads 1

then this script renders the prototype's same hits (its seeds of the study), draws a waveform
and a spectrogram of every file with ffmpeg, and writes `target/impacts/index.html`. Standard
library only. Decision record: docs/decisions/ADR-0124-sounds-of-the-world-made-by-models.md.
"""

import array
import html
import math
import os
import shutil
import subprocess
import sys
import wave

import impacts
from dsp import RATE, dc_block, fade, from_db, peak, scale, svf
from render import ROOT, write_wav

OUT = os.path.join(ROOT, "target", "impacts")
SURFACES = (("wood", 11), ("metal", 12), ("stone", 13), ("glass", 14))
# The seconds from one hit to the next in a file, as in the study.
GAPS = {"wood": 0.55, "metal": 2.0, "stone": 0.5, "glass": 1.4}
FORCES = ("soft", "medium", "hard")
SIZES = ("reference", "double")

STYLE = """
body { font: 15px/1.45 system-ui, sans-serif; margin: 2em auto; max-width: 1400px;
       color: #1d1d1f; background: #fafafa; padding: 0 1em; }
h2 { margin-top: 2em; border-bottom: 1px solid #ccc; }
table { border-collapse: collapse; width: 100%; }
td, th { vertical-align: top; padding: .4em; border: 1px solid #ddd; background: #fff; }
th { background: #f0f0f0; } audio { width: 100%; }
.name { font-family: ui-monospace, monospace; font-size: .85em; }
details img { display: block; max-width: 100%; margin: .3em 0; }
"""

INTRO = """
<p>Impacts of the four surfaces of <code>assets/surfaces/</code>, computed by
<code>vibe_audio::ImpactVoice</code> (issue #976), beside the prototype of the study
(<code>tools/sound-study/impacts.py</code>, issue #973). Each file has three hits, each from
another seed: another point struck and another tuning. Speeds: soft 0.6, medium 2, hard
6 m/s. The engine's files of one surface share one gain, as the prototype's do, so the forces
and sizes compare within a surface; each side is brought to a peak of -1.5 dBFS on its own.</p>
<p>The prototype has one size. "Double" is the engine's object twice as large: every mode an
octave lower, a contact twice as long. Listen with headphones, at one volume for the page.</p>
"""


def prototype(material, seed):
    """The prototype's three forces of `material`, with one gain, as `render.py` makes them."""
    signals = [dc_block(impacts.render(material, force, seed)) for force in FORCES]
    gain = from_db(-1.5) / max(peak(s) for s in signals)
    for force, signal in zip(FORCES, signals):
        out = fade(scale(signal, gain), 0.001, 0.03)
        write_wav(os.path.join(OUT, f"prototype-{material}-{force}.wav"), [out])


def hits(name, material):
    """The samples of each of the three hits of a file."""
    with wave.open(os.path.join(OUT, name + ".wav"), "rb") as file:
        data = array.array("h", file.readframes(file.getnframes()))
    samples = [v / 32767.0 for v in data]
    gap = int(GAPS[material] * RATE)
    return [samples[k * gap:(k + 1) * gap] for k in range(3)]


def decay(samples):
    """The seconds in which the energy falls by 60 dB: twice the fall from -5 to -35 dB of
    the energy that is left (Schroeder)."""
    total = sum(v * v for v in samples)
    left, at_5, at_35 = total, None, None
    for i, v in enumerate(samples):
        left -= v * v
        level = 10.0 * math.log10(max(left, 1e-30) / total)
        if at_5 is None and level < -5.0:
            at_5 = i
        if level < -35.0:
            at_35 = i
            break
    fall = (at_35 if at_35 is not None else len(samples)) - (at_5 or 0)
    return 2.0 * fall / RATE


def measure(name, material):
    """The share of the energy of the three hits above 2 kHz (a high-pass of 12 dB an octave,
    as the engine's test measures it), and the median of their decays."""
    three = hits(name, material)
    total = sum(v * v for hit in three for v in hit)
    above = sum(v * v for hit in three for v in svf(hit, 2000.0, 0.5, "high"))
    return above / total, sorted(decay(hit) for hit in three)[1]


def measures():
    """A table in Markdown of the files at the reference size."""
    rows = ["| Surface | Force | Prototype: above 2 kHz | Engine: above 2 kHz | "
            "Prototype: T60 | Engine: T60 |", "|---|---|---|---|---|---|"]
    for material, _ in SURFACES:
        for force in FORCES:
            old = measure(f"prototype-{material}-{force}", material)
            new = measure(f"new-{material}-{force}-reference", material)
            rows.append(f"| {material} | {force} | {100 * old[0]:.1f} % | {100 * new[0]:.1f} % "
                        f"| {old[1]:.2f} s | {new[1]:.2f} s |")
    return "\n".join(rows)


def pictures(name):
    ffmpeg = shutil.which("ffmpeg") or "/usr/sbin/ffmpeg"
    wav = os.path.join(OUT, name + ".wav")
    spectrum = ("showspectrumpic=s=720x1024:legend=1:fscale=log:scale=log:mode=combined:"
                "drange=96:color=intensity,scale=880:520")
    waves = "showwavespic=s=720x140:split_channels=0:colors=0x1f77b4:scale=sqrt"
    for filt, ending in ((spectrum, "spectrum"), (waves, "wave")):
        out = os.path.join(OUT, f"{name}.{ending}.png")
        subprocess.run([ffmpeg, "-v", "error", "-y", "-i", wav, "-lavfi", filt, "-frames:v",
                        "1", out], check=True)


def cell(name):
    if not os.path.exists(os.path.join(OUT, name + ".wav")):
        return "<td></td>"
    safe = html.escape(name)
    return (f'<td><div class="name">{safe}.wav</div>'
            f'<audio controls preload="none" src="{safe}.wav"></audio>'
            f'<details><summary>Pictures</summary>'
            f'<img src="{safe}.spectrum.png" alt="spectrogram of {safe}">'
            f'<img src="{safe}.wave.png" alt="waveform of {safe}"></details></td>')


def page(table):
    parts = ['<!DOCTYPE html>\n<html lang="en"><head><meta charset="utf-8">',
             "<title>Impacts: the engine beside the prototype</title>",
             f"<style>{STYLE}</style></head><body>",
             "<h1>Impacts: the engine beside the prototype</h1>", INTRO]
    for material, _ in SURFACES:
        parts.append(f"<h2>{material.capitalize()}</h2><table>")
        parts.append("<tr><th>Force</th><th>Prototype</th><th>Engine, reference size</th>"
                     "<th>Engine, double size</th></tr>")
        for force in FORCES:
            parts.append(f"<tr><th>{force}</th>{cell(f'prototype-{material}-{force}')}"
                         + "".join(cell(f"new-{material}-{force}-{size}") for size in SIZES)
                         + "</tr>")
        parts.append("</table>")
    rows = [line.strip("|").split("|") for line in table.splitlines()]
    parts.append("<h2>Measures of the three hits of each file, reference size</h2>"
                 "<p>Above 2 kHz: the share of the energy, through a high-pass of 12 dB an "
                 "octave. T60: the median of the three hits of the seconds in which the energy "
                 "falls by 60 dB (Schroeder, from -5 to -35 dB).</p><table>")
    parts.append("<tr>" + "".join(f"<th>{html.escape(c.strip())}</th>" for c in rows[0]) + "</tr>")
    for row in rows[2:]:
        parts.append("<tr>" + "".join(f"<td>{html.escape(c.strip())}</td>" for c in row) + "</tr>")
    parts.append("</table>")
    parts.append("</body></html>\n")
    with open(os.path.join(OUT, "index.html"), "w", encoding="utf-8") as file:
        file.write("\n".join(parts))


def main():
    os.makedirs(OUT, exist_ok=True)
    if not os.path.exists(os.path.join(OUT, "new-wood-soft-reference.wav")):
        print("The engine's files are missing: run the ignored test first (see the top).")
        return 1
    for material, seed in SURFACES:
        prototype(material, seed)
    names = sorted(f[:-4] for f in os.listdir(OUT) if f.endswith(".wav"))
    for name in names:
        pictures(name)
    table = measures()
    page(table)
    print(table)
    print(f"{len(names)} files, page: {os.path.join(OUT, 'index.html')}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
