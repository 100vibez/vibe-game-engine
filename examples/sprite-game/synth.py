"""A small synthesizer in the manner of old game consoles, for `make_sounds.py`.

Everything is made from voices. A voice is a table of parameters (a dict):

| Key | Meaning | Default |
|---|---|---|
| `wave` | `square`, `triangle` or `noise` | `square` |
| `pitch` | Hz; for `noise`, how often the noise changes. `None` in an instrument: the note's | |
| `slide` | Semitones that the pitch moves, over `slide_time` seconds, evenly in semitones | 0 |
| `arpeggio` | Semitones added to the pitch in turn, each for `arpeggio_step` seconds; the last stays | |
| `vibrato` | `(semitones, Hz, delay in seconds)` | none |
| `duty` | Part of a period that a square wave is high; `duty_end` at the end of the voice | 0.5 |
| `short` | For `noise`: the short pattern of 93 steps, which sounds like a metal tone | False |
| `attack`, `decay`, `sustain`, `release` | The envelope: seconds, seconds, level, seconds | |
| `volume` | The factor on the voice | 1 |
| `lowpass`, `highpass` | Cut-off frequencies of a filter of one pole, in Hz | none |
| `at` | Seconds after the start of the sound at which the voice starts | 0 |
| `gate` | Seconds that the voice is held before its release (effects only) | |

A sound is a list of voices played together. An effect is a sound with its gates; an
instrument is a sound whose voices with `pitch: None` take the pitch of each note, held for
the length of the note. Every voice starts and ends at silence, so a sound has no click.

Only the Python standard library is used, and the same parameters always give the same samples.
"""

import math

RATE = 22050

# At least this much attack and release, so that no voice starts or stops with a jump.
MIN_ATTACK = 0.002
MIN_RELEASE = 0.005


def note_hz(name):
    """The frequency of a note such as `A4` (440 Hz), `F#5` or `Bb3`."""
    steps = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}
    semitone = steps[name[0]]
    rest = name[1:]
    if rest[0] in "#b":
        semitone += 1 if rest[0] == "#" else -1
        rest = rest[1:]
    midi = 12 * (int(rest) + 1) + semitone
    return 440.0 * 2.0 ** ((midi - 69) / 12.0)


def envelope(voice, t, gate):
    """The level of a voice at `t` seconds, held for `gate` seconds."""
    attack = max(voice.get("attack", 0.0), MIN_ATTACK)
    decay = voice.get("decay", 0.0)
    sustain = voice.get("sustain", 1.0)
    release = max(voice.get("release", 0.0), MIN_RELEASE)
    if t >= gate:
        held = envelope(voice, gate - 1e-9, gate + 1.0) if gate > 0 else 0.0
        return max(0.0, held * (1.0 - (t - gate) / release))
    if t < attack:
        return t / attack
    if decay > 0 and t < attack + decay:
        return 1.0 - (1.0 - sustain) * (t - attack) / decay
    return sustain


def pitch_at(voice, base, t):
    """The frequency of a voice at `t` seconds: slide, arpeggio and vibrato."""
    semitones = 0.0
    slide = voice.get("slide", 0.0)
    if slide:
        slide_time = voice.get("slide_time", 0.1)
        semitones += slide * min(t / slide_time, 1.0)
    arpeggio = voice.get("arpeggio")
    if arpeggio:
        index = min(int(t / voice.get("arpeggio_step", 0.05)), len(arpeggio) - 1)
        semitones += arpeggio[index]
    vibrato = voice.get("vibrato")
    if vibrato and t > vibrato[2]:
        depth, speed, delay = vibrato
        semitones += depth * math.sin(2.0 * math.pi * speed * (t - delay))
    return base * 2.0 ** (semitones / 12.0)


def blep(phase, step):
    """The correction of a step of a square wave near a jump, so that it does not alias."""
    if phase < step:
        x = phase / step
        return x + x - x * x - 1.0
    if phase > 1.0 - step:
        x = (phase - 1.0) / step
        return x * x + x + x + 1.0
    return 0.0


class Oscillator:
    """The wave of one voice, one sample after the other."""

    def __init__(self, voice):
        self.wave = voice.get("wave", "square")
        self.short = voice.get("short", False)
        self.phase = 0.0
        self.lfsr = 1
        self.noise = 1.0

    def sample(self, hz, duty):
        step = min(hz / RATE, 0.5)
        self.phase += step
        wrapped = self.phase >= 1.0
        self.phase -= math.floor(self.phase)
        if self.wave == "triangle":
            return 4.0 * abs(self.phase - 0.5) - 1.0
        if self.wave == "noise":
            if wrapped:
                self.next_noise()
            return self.noise
        value = 1.0 if self.phase < duty else -1.0
        return value + blep(self.phase, step) - blep((self.phase - duty) % 1.0, step)

    def next_noise(self):
        """A shift register of 15 bits, as in the noise channel of old consoles."""
        tap = 6 if self.short else 1
        bit = (self.lfsr ^ (self.lfsr >> tap)) & 1
        self.lfsr = (self.lfsr >> 1) | (bit << 14)
        self.noise = 1.0 if self.lfsr & 1 else -1.0


class Filter:
    """A low-pass and a high-pass filter of one pole each, either of them optional."""

    def __init__(self, voice):
        self.low = self.coefficient(voice.get("lowpass"))
        self.high = self.coefficient(voice.get("highpass"))
        self.low_state = 0.0
        self.high_state = 0.0

    @staticmethod
    def coefficient(hz):
        return None if hz is None else 1.0 - math.exp(-2.0 * math.pi * hz / RATE)

    def apply(self, value):
        if self.low is not None:
            self.low_state += self.low * (value - self.low_state)
            value = self.low_state
        if self.high is not None:
            self.high_state += self.high * (value - self.high_state)
            value -= self.high_state
        return value


def render_voice(voice, gate, pitch=None):
    """The samples of one voice held for `gate` seconds, with its release after it."""
    base = voice.get("pitch") or pitch
    length = gate + max(voice.get("release", 0.0), MIN_RELEASE)
    count = int(length * RATE)
    duty, duty_end = voice.get("duty", 0.5), voice.get("duty_end", voice.get("duty", 0.5))
    volume = voice.get("volume", 1.0)
    wave, smooth = Oscillator(voice), Filter(voice)
    samples = []
    for i in range(count):
        t = i / RATE
        part = i / count
        value = wave.sample(pitch_at(voice, base, t), duty + (duty_end - duty) * part)
        samples.append(volume * envelope(voice, t, gate) * smooth.apply(value))
    return samples


def mix_into(target, samples, start, wrap=False):
    """Adds samples into `target` from `start`; with `wrap`, what goes past its end is added at
    its beginning, so that a loop flows on from its end into its start."""
    size = len(target)
    for i, value in enumerate(samples):
        at = start + i
        if wrap:
            target[at % size] += value
        elif at < size:
            target[at] += value


def render_sound(voices, gate=None, pitch=None):
    """A sound: its voices mixed, each from its `at`."""
    parts = []
    for voice in voices:
        held = voice.get("gate", gate)
        parts.append((int(voice.get("at", 0.0) * RATE), render_voice(voice, held, pitch)))
    out = [0.0] * max(start + len(samples) for start, samples in parts)
    for start, samples in parts:
        mix_into(out, samples, start)
    return out


def normalize(samples, peak_db):
    """The samples scaled so that their highest peak is at `peak_db` dB below full scale."""
    peak = max(abs(value) for value in samples)
    factor = 10.0 ** (peak_db / 20.0) / peak
    return [value * factor for value in samples]


def render_song(song):
    """A loop of music: each part is notes played by an instrument.

    `song` has `bpm`, `bars`, `beats_per_bar` (4 unless it says), `steps_per_bar` (the grid
    of the notes) and `parts`, each a
    dict with `instrument` (a sound) and `notes`, a list of `(step, length in steps, pitch in
    Hz or None)`. A part with `echo: (steps, factor)` is played again, later and quieter.
    Tails that go past the end of the loop are added at its start.
    """
    beats = song.get("beats_per_bar", 4)
    step_seconds = 60.0 / song["bpm"] * beats / song["steps_per_bar"]
    total_steps = song["bars"] * song["steps_per_bar"]
    out = [0.0] * round(total_steps * step_seconds * RATE)
    cache = {}
    for part in song["parts"]:
        plays = [(0, 1.0)]
        if "echo" in part:
            plays.append(part["echo"])
        for step, length, hz in part["notes"]:
            key = (id(part["instrument"]), length, hz)
            if key not in cache:
                cache[key] = render_sound(part["instrument"], length * step_seconds * 0.9, hz)
            for delay, factor in plays:
                start = round((step + delay) * step_seconds * RATE)
                mix_into(out, [factor * value for value in cache[key]], start, wrap=True)
    return out
