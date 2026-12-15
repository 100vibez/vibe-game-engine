#!/usr/bin/env python3
"""Makes the sounds and the music of the platformer, from the descriptions in this file.

- `assets/sounds/*.wav`: the effects, mono, 16 bits, 22050 samples a second.
- `assets/music/title.ogg` and `assets/music/level.ogg`: two loops, Ogg Vorbis. As WAV they
  would be 2.7 MB; as Ogg they are about a tenth of it. `ffmpeg` with `libvorbis` encodes
  them, with its flags for output that is the same in every run.

Each effect is a list of voices, tables of parameters for the one synthesizer in `synth.py`.
The music is notes, in patterns, played by instruments made of the same voices. Run the script
again after a change: `python3 examples/platformer/make_sounds.py`. It prints the peak and the
loudness of each file. With `--pictures DIR` it also draws the waveform and the spectrogram of
each file into `DIR`, with `ffmpeg`.
"""

import argparse
import math
import os
import shutil
import struct
import subprocess
import sys
import tempfile

# `synth.py` is next to this script; no compiled copy of it is left in the example.
sys.dont_write_bytecode = True
from synth import RATE, normalize, note_hz, render_song, render_sound

HERE = os.path.dirname(os.path.abspath(__file__))
SOUNDS = os.path.join(HERE, "assets", "sounds")
MUSIC = os.path.join(HERE, "assets", "music")

# The effects: the voices, and the peak of the file in dB below full scale. The peaks set
# how loud each effect is against the others and against the music.
EFFECTS = {
    # A square wave that slides up a tenth.
    "jump": (-9.0, [
        {"wave": "square", "pitch": 300.0, "slide": 15, "slide_time": 0.14, "duty": 0.5,
         "duty_end": 0.25, "decay": 0.16, "sustain": 0.0, "gate": 0.16},
    ]),
    # A low thump that falls an octave, and a short puff of dark noise.
    "land": (-7.0, [
        {"wave": "triangle", "pitch": 150.0, "slide": -12, "slide_time": 0.06,
         "decay": 0.08, "sustain": 0.0, "gate": 0.08},
        {"wave": "noise", "pitch": 3000.0, "lowpass": 2200.0, "decay": 0.05, "sustain": 0.0,
         "gate": 0.05, "volume": 0.6},
    ]),
    # A soft scuff of dark noise, for every other footfall.
    "step": (-16.0, [
        {"wave": "noise", "pitch": 2500.0, "lowpass": 1600.0, "decay": 0.035, "sustain": 0.0,
         "gate": 0.035},
    ]),
    # A square wave that slides down, with a hiss: through the planks.
    "drop": (-7.0, [
        {"wave": "square", "pitch": 640.0, "slide": -14, "slide_time": 0.2, "duty": 0.25,
         "decay": 0.22, "sustain": 0.0, "gate": 0.22},
        {"wave": "noise", "pitch": 6000.0, "lowpass": 3000.0, "decay": 0.15, "sustain": 0.0,
         "gate": 0.15, "volume": 0.35},
    ]),
    # A long fall of three octaves, warbling: into a gap.
    "fall": (-13.0, [
        {"wave": "square", "pitch": 880.0, "slide": -36, "slide_time": 0.75, "duty": 0.5,
         "vibrato": (0.6, 10.0, 0.0), "sustain": 1.0, "gate": 0.7, "release": 0.12},
    ]),
    # A fanfare in C major: three short notes up to a long C, with a third and a bass under it.
    "flag": (-3.0, [
        {"wave": "square", "pitch": note_hz("C5"), "arpeggio": [0, 4, 7], "arpeggio_step": 0.09,
         "duty": 0.5, "sustain": 0.8, "gate": 0.26, "release": 0.01, "volume": 0.5},
        {"wave": "square", "pitch": note_hz("C6"), "at": 0.27, "duty": 0.5, "decay": 0.5,
         "sustain": 0.55, "vibrato": (0.25, 6.0, 0.15), "gate": 0.75, "release": 0.25,
         "volume": 0.5},
        {"wave": "square", "pitch": note_hz("E5"), "at": 0.27, "duty": 0.125, "decay": 0.5,
         "sustain": 0.5, "gate": 0.75, "release": 0.25, "volume": 0.3},
        {"wave": "triangle", "pitch": note_hz("C3"), "at": 0.27, "sustain": 0.9, "gate": 0.75,
         "release": 0.25, "volume": 0.6},
    ]),
    # A short high blip.
    "menu_move": (-14.0, [
        {"wave": "square", "pitch": note_hz("E6"), "duty": 0.125, "decay": 0.045,
         "sustain": 0.0, "gate": 0.045},
    ]),
    # Two notes an octave apart, upwards.
    "menu_select": (-11.0, [
        {"wave": "square", "pitch": note_hz("E5"), "arpeggio": [0, 12], "arpeggio_step": 0.05,
         "duty": 0.25, "sustain": 0.8, "gate": 0.1, "release": 0.04},
    ]),
    # The same, downwards: the game stops.
    "pause": (-12.0, [
        {"wave": "square", "pitch": note_hz("E6"), "arpeggio": [0, -12], "arpeggio_step": 0.05,
         "duty": 0.25, "sustain": 0.8, "gate": 0.1, "release": 0.04},
    ]),
}

# The instruments of the music. `pitch: None` takes the pitch of the note.
LEAD = [{"wave": "square", "pitch": None, "duty": 0.25, "attack": 0.004, "decay": 0.1,
         "sustain": 0.6, "release": 0.05, "vibrato": (0.18, 5.5, 0.2), "volume": 0.32}]
SOFT_LEAD = [{"wave": "square", "pitch": None, "duty": 0.5, "attack": 0.01, "decay": 0.2,
              "sustain": 0.5, "release": 0.12, "vibrato": (0.15, 5.0, 0.25), "volume": 0.26}]
STAB = [{"wave": "square", "pitch": None, "duty": 0.5, "decay": 0.06, "sustain": 0.25,
         "release": 0.03, "volume": 0.1}]
ARPEGGIO = [{"wave": "square", "pitch": None, "duty": 0.125, "decay": 0.12, "sustain": 0.2,
             "release": 0.04, "volume": 0.11}]
BASS = [{"wave": "triangle", "pitch": None, "decay": 0.06, "sustain": 0.85, "release": 0.03,
         "volume": 0.5}]
KICK = [{"wave": "triangle", "pitch": 160.0, "slide": -20, "slide_time": 0.07, "decay": 0.12,
         "sustain": 0.0, "volume": 0.6}]
SNARE = [
    {"wave": "noise", "pitch": 9000.0, "decay": 0.11, "sustain": 0.0, "volume": 0.28},
    {"wave": "triangle", "pitch": 230.0, "slide": -5, "slide_time": 0.05, "decay": 0.05,
     "sustain": 0.0, "volume": 0.25},
]
HAT = [{"wave": "noise", "pitch": 22050.0, "highpass": 6000.0, "decay": 0.025, "sustain": 0.0,
        "volume": 0.16}]
DRUMS = {"k": KICK, "s": SNARE, "h": HAT}

# Chords by name: their notes from the root, which is the first.
CHORDS = {
    "C": ["C", "E", "G"], "G": ["G", "B", "D"], "Am": ["A", "C", "E"], "F": ["F", "A", "C"],
    "Em": ["E", "G", "B"], "D": ["D", "F#", "A"],
}


def melody(text, unit):
    """Notes from text: a name and a length in `unit` steps each, `.` for a rest; `|` between
    bars is only for the reader."""
    words = text.replace("|", " ").split()
    notes, step = [], 0
    for name, length in zip(words[::2], words[1::2]):
        length = int(length) * unit
        if name != ".":
            notes.append((step, length, note_hz(name)))
        step += length
    return notes


def bass(chords, steps_per_bar, pattern):
    """The root of each chord, low: `pattern` is octaves (0 or 1) for each eighth of a bar,
    `-` holding the note before."""
    notes, eighth = [], steps_per_bar // 8
    for bar, chord in enumerate(chords):
        root = CHORDS[chord][0]
        octave = 2 if root[0] in "EFGAB" else 3
        for i, mark in enumerate(pattern):
            if mark == "-":
                continue
            held = 1 + len(pattern[i + 1:]) - len(pattern[i + 1:].lstrip("-"))
            hz = note_hz(f"{root}{octave + int(mark)}")
            notes.append((bar * steps_per_bar + i * eighth, held * eighth, hz))
    return notes


def stabs(chords, steps_per_bar):
    """The third and the fifth of each chord on the off-beats."""
    notes, eighth = [], steps_per_bar // 8
    for bar, chord in enumerate(chords):
        for i in (1, 3, 5, 7):
            for name in CHORDS[chord][1:]:
                notes.append((bar * steps_per_bar + i * eighth, eighth // 2, note_hz(name + "4")))
    return notes


def arpeggio(chords, steps_per_bar):
    """The notes of each chord up and down, in eighths."""
    notes, eighth = [], steps_per_bar // 8
    for bar, chord in enumerate(chords):
        root, third, fifth = CHORDS[chord]
        names = [root + "4", third + "4", fifth + "4", root + "5"]
        for i, name in enumerate(names + names[2:0:-1] + names[:1] + names[1:2]):
            notes.append((bar * steps_per_bar + i * eighth, eighth, note_hz(name)))
    return notes


def drums(bars, steps_per_bar):
    """Drums from a line of letters for each bar, a letter for each step: `k` kick, `s` snare,
    `h` hat, `.` nothing. Returns a part for each drum."""
    parts = {letter: [] for letter in DRUMS}
    for bar, line in enumerate(bars):
        for i, letter in enumerate(line):
            if letter in parts:
                parts[letter].append((bar * steps_per_bar + i, 1, None))
    return [{"instrument": DRUMS[letter], "notes": notes} for letter, notes in parts.items()]


# The level: C major, 150 beats a minute, 16 bars, on a grid of sixteenths.
LEVEL_CHORDS = "C G Am F | C G F G | Am F C G | F G C C".replace("|", " ").split()
LEVEL_TUNE = """
E5 2 G5 2 C6 2 G5 1 E5 1 | D5 2 G5 2 B5 2 A5 1 G5 1 | C5 2 E5 2 A5 2 G5 1 E5 1 |
F5 2 E5 1 D5 1 C5 2 . 2 | E5 2 G5 2 C6 2 D6 1 E6 1 | D6 2 B5 2 G5 2 A5 1 B5 1 |
C6 2 A5 2 F5 2 A5 1 G5 1 | G5 4 . 2 D5 1 E5 1 | A5 3 G5 1 E5 2 C5 2 | F5 3 E5 1 F5 2 A5 2 |
G5 3 E5 1 C5 2 E5 2 | D5 3 C5 1 B4 2 D5 2 | A5 3 G5 1 F5 2 A5 2 | B5 3 A5 1 G5 2 B5 2 |
C6 2 G5 2 E5 2 G5 2 | C6 4 . 4
"""
BEAT = "k.h.s.h.k.k.s.h."
LEVEL_DRUMS = [BEAT] * 7 + ["k.h.s.h.k.h.s.ss"] + [BEAT] * 7 + ["k.h.s.h.k.s.ssss"]

# The title: G major, 108 beats a minute, 16 bars, slower and softer, with an echo.
TITLE_CHORDS = "G Em C D | G Em C D | Em C G D | C D G G".replace("|", " ").split()
TITLE_TUNE = """
D5 2 G5 2 B5 3 A5 1 | G5 4 E5 4 | E5 2 G5 2 C6 3 B5 1 | A5 6 . 2 |
D5 2 G5 2 B5 3 A5 1 | G5 2 B5 2 E6 4 | D6 2 C6 2 B5 2 A5 2 | F#5 4 A5 4 |
B5 4 G5 2 E5 2 | C6 4 G5 2 E5 2 | D6 3 B5 1 G5 4 | A5 6 . 2 |
E6 3 D6 1 C6 2 B5 2 | A5 3 B5 1 C6 2 A5 2 | B5 4 A5 2 F#5 2 | G5 6 . 2
"""
TITLE_DRUMS = ["k.....h.......h."] * 16


def level_song():
    steps = 16
    return {
        "bpm": 150, "bars": 16, "steps_per_bar": steps, "peak": -6.0,
        "parts": [
            {"instrument": LEAD, "notes": melody(LEVEL_TUNE, 2)},
            {"instrument": STAB, "notes": stabs(LEVEL_CHORDS, steps)},
            {"instrument": BASS, "notes": bass(LEVEL_CHORDS, steps, "01010101")},
        ] + drums(LEVEL_DRUMS, steps),
    }


def title_song():
    steps = 16
    return {
        "bpm": 108, "bars": 16, "steps_per_bar": steps, "peak": -5.0,
        "parts": [
            {"instrument": SOFT_LEAD, "notes": melody(TITLE_TUNE, 2), "echo": (3, 0.35)},
            {"instrument": ARPEGGIO, "notes": arpeggio(TITLE_CHORDS, steps)},
            {"instrument": BASS, "notes": bass(TITLE_CHORDS, steps, "0---1-0-")},
        ] + drums(TITLE_DRUMS, steps),
    }


def wav_bytes(samples):
    """A WAV file of mono samples, 16 bits."""
    data = b"".join(struct.pack("<h", round(max(-1.0, min(1.0, v)) * 32767)) for v in samples)
    header = struct.pack("<4sI4s4sIHHIIHH4sI", b"RIFF", 36 + len(data), b"WAVE", b"fmt ", 16,
                         1, 1, RATE, RATE * 2, 2, 16, b"data", len(data))
    return header + data


def write(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as file:
        file.write(data)


def ffmpeg():
    found = shutil.which("ffmpeg")
    if found is None:
        sys.exit("ffmpeg is needed to encode the music as Ogg Vorbis")
    return found


def write_ogg(path, samples):
    """Encodes the music with libvorbis, without anything that changes from run to run."""
    with tempfile.TemporaryDirectory() as folder:
        wav = os.path.join(folder, "music.wav")
        write(wav, wav_bytes(samples))
        command = [ffmpeg(), "-v", "error", "-y", "-i", wav, "-c:a", "libvorbis", "-q:a", "4",
                   "-fflags", "+bitexact", "-flags:a", "+bitexact", "-map_metadata", "-1",
                   path]
        subprocess.run(command, check=True)


def report(name, samples, loop=False):
    """Prints the peak, the loudness and the largest jump at the ends of a sound."""
    peak = max(abs(v) for v in samples)
    rms = math.sqrt(sum(v * v for v in samples) / len(samples))
    if loop:
        ends = abs(samples[0] - samples[-1])
    else:
        ends = max(abs(samples[0]), abs(samples[-1]))
    db = lambda value: 20.0 * math.log10(max(value, 1e-9))
    print(f"{name:12} {len(samples) / RATE:6.2f} s  peak {db(peak):6.1f} dBFS  "
          f"RMS {db(rms):6.1f} dBFS  jump at the ends {ends:.4f}")


def draw(pictures, path):
    """The waveform and the spectrogram of a file, as PNG pictures."""
    os.makedirs(pictures, exist_ok=True)
    name = os.path.splitext(os.path.basename(path))[0]
    filters = {
        "wave": "showwavespic=s=600x160:colors=0x3b5dc9:scale=lin",
        "spectrum": "showspectrumpic=s=600x300:legend=1:scale=log",
    }
    for kind, graph in filters.items():
        out = os.path.join(pictures, f"{name}-{kind}.png")
        command = [ffmpeg(), "-v", "error", "-y", "-i", path, "-lavfi", graph, out]
        subprocess.run(command, check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--pictures", help="a folder for waveforms and spectrograms")
    args = parser.parse_args()
    written = []
    for name, (peak, voices) in EFFECTS.items():
        samples = normalize(render_sound(voices), peak)
        report(name, samples)
        path = os.path.join(SOUNDS, f"{name}.wav")
        write(path, wav_bytes(samples))
        written.append(path)
    for name, song in (("title", title_song()), ("level", level_song())):
        samples = normalize(render_song(song), song["peak"])
        report(name, samples, loop=True)
        path = os.path.join(MUSIC, f"{name}.ogg")
        os.makedirs(MUSIC, exist_ok=True)
        write_ogg(path, samples)
        written.append(path)
    for path in written if args.pictures else []:
        draw(args.pictures, path)


if __name__ == "__main__":
    main()
