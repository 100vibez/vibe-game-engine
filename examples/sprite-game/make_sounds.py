#!/usr/bin/env python3
"""Makes the sounds and the music of Fallen Stars, from the descriptions in this file.

- `assets/sounds/*.wav`: the effects, mono, 16 bits, 22050 samples a second.
- `assets/music/title.ogg` and `assets/music/level.ogg`: two loops, Ogg Vorbis. As WAV they
  would be about 3.2 MB; as Ogg they are about a tenth of it. `ffmpeg` with `libvorbis`
  encodes them, with its flags for output that is the same in every run.

Each effect is a list of voices, tables of parameters for the one synthesizer in `synth.py`.
The music is notes, in patterns, played by instruments made of the same voices. Run the script
again after a change: `python3 examples/sprite-game/make_sounds.py`. It prints the peak and the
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
    # A soft brush of the feet through the grass: dark noise that swells and fades.
    "step": (-15.0, [
        {"wave": "noise", "pitch": 5000.0, "lowpass": 2400.0, "highpass": 300.0,
         "attack": 0.012, "decay": 0.05, "sustain": 0.0, "gate": 0.062},
    ]),
    # A star is taken: a chime that climbs the chord of D (A, D, F#, A), ringing, with a
    # softer echo of it a moment later.
    "star": (-8.0, [
        {"wave": "square", "pitch": note_hz("A5"), "arpeggio": [0, 5, 9, 12],
         "arpeggio_step": 0.045, "duty": 0.125, "decay": 0.3, "sustain": 0.0, "gate": 0.3,
         "vibrato": (0.12, 7.0, 0.14), "volume": 0.6},
        {"wave": "triangle", "pitch": note_hz("A5"), "arpeggio": [0, 5, 9, 12],
         "arpeggio_step": 0.045, "decay": 0.35, "sustain": 0.0, "gate": 0.35},
        {"wave": "square", "pitch": note_hz("A6"), "at": 0.16, "duty": 0.125, "decay": 0.2,
         "sustain": 0.0, "gate": 0.2, "volume": 0.2},
    ]),
    # The last star: a gentle call in D major, up to a long D with its chord under it, and
    # twinkles above that fade.
    "all_stars": (-4.0, [
        {"wave": "triangle", "pitch": note_hz("D5"), "arpeggio": [0, 4, 7], "arpeggio_step": 0.14,
         "sustain": 0.9, "gate": 0.4, "release": 0.03, "volume": 0.9},
        {"wave": "square", "pitch": note_hz("D5"), "arpeggio": [0, 4, 7], "arpeggio_step": 0.14,
         "duty": 0.25, "lowpass": 3500.0, "sustain": 0.8, "gate": 0.4, "release": 0.03,
         "volume": 0.25},
        {"wave": "triangle", "pitch": note_hz("D6"), "at": 0.42, "decay": 0.6, "sustain": 0.6,
         "vibrato": (0.2, 5.0, 0.2), "gate": 0.75, "release": 0.3, "volume": 0.8},
        {"wave": "square", "pitch": note_hz("F#5"), "at": 0.42, "duty": 0.125, "decay": 0.6,
         "sustain": 0.45, "gate": 0.75, "release": 0.3, "volume": 0.25},
        {"wave": "triangle", "pitch": note_hz("D3"), "at": 0.42, "sustain": 0.9, "gate": 0.75,
         "release": 0.3, "volume": 0.5},
        {"wave": "square", "pitch": note_hz("A6"), "at": 0.6, "arpeggio": [0, 5, 9, 12, 9, 5],
         "arpeggio_step": 0.07, "duty": 0.125, "decay": 0.5, "sustain": 0.0, "gate": 0.5,
         "volume": 0.12},
    ]),
    # A soft tick, high: the focus moves.
    "menu_move": (-15.0, [
        {"wave": "triangle", "pitch": note_hz("A6"), "decay": 0.05, "sustain": 0.0,
         "gate": 0.05},
        {"wave": "square", "pitch": note_hz("A6"), "duty": 0.125, "decay": 0.02, "sustain": 0.0,
         "gate": 0.02, "volume": 0.3},
    ]),
    # Up a fifth, D to A, bright: a button is pressed.
    "menu_select": (-11.0, [
        {"wave": "triangle", "pitch": note_hz("D6"), "arpeggio": [0, 7], "arpeggio_step": 0.06,
         "sustain": 0.8, "gate": 0.13, "release": 0.06},
        {"wave": "square", "pitch": note_hz("D6"), "arpeggio": [0, 7], "arpeggio_step": 0.06,
         "duty": 0.25, "decay": 0.1, "sustain": 0.3, "gate": 0.13, "release": 0.06,
         "volume": 0.35},
    ]),
    # Down a fifth and an octave, A to D, softer: the game stops.
    "pause": (-12.0, [
        {"wave": "triangle", "pitch": note_hz("A5"), "arpeggio": [0, -7], "arpeggio_step": 0.08,
         "sustain": 0.8, "gate": 0.17, "release": 0.08},
        {"wave": "square", "pitch": note_hz("A5"), "arpeggio": [0, -7], "arpeggio_step": 0.08,
         "duty": 0.125, "decay": 0.12, "sustain": 0.3, "gate": 0.17, "release": 0.08,
         "volume": 0.3},
    ]),
}

# The instruments of the music. `pitch: None` takes the pitch of the note.
# The title: a soft triangle with a faint square an octave above it, like a music box.
MUSIC_BOX = [
    {"wave": "triangle", "pitch": None, "attack": 0.005, "decay": 0.5, "sustain": 0.35,
     "release": 0.25, "vibrato": (0.12, 4.5, 0.3), "volume": 0.5},
    {"wave": "square", "pitch": None, "arpeggio": [12], "duty": 0.125, "decay": 0.25,
     "sustain": 0.0, "release": 0.05, "volume": 0.06},
]
# The level: a round square through a low-pass, like a little flute.
FLUTE = [{"wave": "square", "pitch": None, "duty": 0.5, "lowpass": 2500.0, "attack": 0.02,
          "decay": 0.15, "sustain": 0.6, "release": 0.08, "vibrato": (0.15, 5.0, 0.22),
          "volume": 0.3}]
# The notes of the chords, short and soft.
BELL = [{"wave": "square", "pitch": None, "duty": 0.125, "decay": 0.3, "sustain": 0.0,
         "release": 0.05, "volume": 0.07}]
PLUCK = [{"wave": "square", "pitch": None, "duty": 0.25, "lowpass": 3000.0, "decay": 0.12,
          "sustain": 0.1, "release": 0.04, "volume": 0.08}]
BASS = [{"wave": "triangle", "pitch": None, "decay": 0.3, "sustain": 0.5, "release": 0.06,
         "volume": 0.45}]
# Soft drums: a low thump and a shaker.
THUMP = [{"wave": "triangle", "pitch": 110.0, "slide": -12, "slide_time": 0.08, "decay": 0.1,
          "sustain": 0.0, "volume": 0.35}]
SHAKER = [{"wave": "noise", "pitch": 22050.0, "highpass": 5000.0, "attack": 0.008,
           "decay": 0.03, "sustain": 0.0, "volume": 0.07}]

# Chords by name: their notes from the root, which is the first.
CHORDS = {
    "F": ["F", "A", "C"], "Dm": ["D", "F", "A"], "Bb": ["Bb", "D", "F"], "C": ["C", "E", "G"],
    "Am": ["A", "C", "E"], "D": ["D", "F#", "A"], "G": ["G", "B", "D"], "A": ["A", "C#", "E"],
    "Bm": ["B", "D", "F#"], "F#m": ["F#", "A", "C#"], "Em": ["E", "G", "B"],
}


def bars(text):
    """Chords or lines of drums, one for each bar; `|` is only for the reader."""
    return text.replace("|", " ").split()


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


def root_hz(chord, up=0):
    """The root of a chord, low, raised by `up` semitones."""
    root = CHORDS[chord][0]
    octave = 2 if root[0] in "EFGAB" else 3
    return note_hz(f"{root}{octave}") * 2.0 ** (up / 12.0)


def bass(chords, steps_per_bar, beat, pattern):
    """The bass: for each beat of `pattern`, `r` the root, `f` the fifth above it, `o` the
    root an octave up, `-` holding the note before."""
    notes, up = [], {"r": 0, "f": 7, "o": 12}
    for bar, chord in enumerate(chords):
        for i, mark in enumerate(pattern):
            if mark == "-":
                continue
            rest = pattern[i + 1:]
            held = 1 + len(rest) - len(rest.lstrip("-"))
            notes.append((bar * steps_per_bar + i * beat, held * beat, root_hz(chord, up[mark])))
    return notes


def chord_notes(chords, steps_per_bar, places, pattern, length):
    """Notes of each chord in octave 4 at the steps `places` of a bar: `pattern` says which
    note (0 the root, 1 the third, 2 the fifth) or a string of them played together."""
    notes = []
    for bar, chord in enumerate(chords):
        names = CHORDS[chord]
        for place, which in zip(places, pattern):
            for index in str(which):
                hz = note_hz(names[int(index)] + "4")
                notes.append((bar * steps_per_bar + place, length, hz))
    return notes


def hits(lines, steps_per_bar, letter):
    """The steps of one drum, from a line of letters for each bar: a letter for each step."""
    return [(bar * steps_per_bar + i, 1, None)
            for bar, line in enumerate(lines) for i, mark in enumerate(line) if mark == letter]


# The title: F major, a waltz in 3/4 at 84 beats a minute, 16 bars, on a grid of sixteenths.
TITLE_CHORDS = bars("F Dm Bb C | F Am Bb C | Dm Bb F C | Bb C F F")
TITLE_TUNE = """
A5 4 C6 2 | D6 4 A5 2 | F5 4 G5 2 | E5 6 |
A5 4 C6 2 | E6 4 C6 2 | D6 2 C6 2 Bb5 2 | G5 6 |
F5 2 A5 2 D6 2 | D6 4 C6 2 | C6 2 A5 2 F5 2 | G5 4 E5 2 |
F5 2 G5 2 Bb5 2 | A5 2 G5 2 E5 2 | F5 6 | . 6
"""

# The level: D major, 4/4 at 100 beats a minute, 16 bars, on a grid of sixteenths.
LEVEL_CHORDS = bars("D G D A | Bm G A A | D F#m G D | Em A D D")
LEVEL_TUNE = """
F#5 2 A5 2 D6 3 A5 1 | B5 4 G5 2 . 2 | F#5 2 A5 2 D6 2 E6 2 | C#6 6 . 2 |
D6 2 C#6 2 B5 2 F#5 2 | G5 3 A5 1 B5 4 | A5 2 G5 2 F#5 2 E5 2 | E5 6 . 2 |
F#5 3 G5 1 A5 4 | C#6 3 B5 1 A5 4 | B5 2 D6 2 B5 2 G5 2 | A5 6 . 2 |
G5 2 B5 2 E6 3 D6 1 | C#6 2 A5 2 E5 2 G5 2 | F#5 2 E5 2 D5 4 | . 4 A4 1 B4 1 C#5 1 E5 1
"""
LEVEL_DRUMS = ["t.s.s.s.t.s.s.s."] * 15 + ["t.s.s.s.t.s.sss."]


def title_song():
    steps, beat = 12, 4
    return {
        "bpm": 84, "bars": 16, "beats_per_bar": 3, "steps_per_bar": steps, "peak": -6.0,
        "parts": [
            {"instrument": MUSIC_BOX, "notes": melody(TITLE_TUNE, 2), "echo": (3, 0.3)},
            {"instrument": BELL, "notes": chord_notes(TITLE_CHORDS, steps, [4, 8], ["12", "12"],
                                                      2)},
            {"instrument": BASS, "notes": bass(TITLE_CHORDS, steps, beat, "r--")},
        ],
    }


def level_song():
    steps, beat = 16, 4
    broken = chord_notes(LEVEL_CHORDS, steps, range(0, 16, 2), [0, 2, 1, 2, 0, 2, 1, 2], 2)
    return {
        "bpm": 100, "bars": 16, "steps_per_bar": steps, "peak": -6.0,
        "parts": [
            {"instrument": FLUTE, "notes": melody(LEVEL_TUNE, 2)},
            {"instrument": PLUCK, "notes": broken},
            {"instrument": BASS, "notes": bass(LEVEL_CHORDS, steps, beat, "rfof")},
            {"instrument": THUMP, "notes": hits(LEVEL_DRUMS, steps, "t")},
            {"instrument": SHAKER, "notes": hits(LEVEL_DRUMS, steps, "s")},
        ],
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
