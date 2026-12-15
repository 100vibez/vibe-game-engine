"""Shared parts of the models: noise, filters, resonators, envelopes, a reverberator.

Standard library only. A signal is a list of floats at RATE samples a second. Every
random value comes from a `random.Random` made from a seed, so a seed gives the same
samples again.
"""

import math
import random

RATE = 48000
TWO_PI = 2.0 * math.pi


def silence(seconds):
    return [0.0] * int(seconds * RATE)


def add_into(target, source, at, gain=1.0):
    """Adds `source` into `target` from sample `at`, growing `target` when needed."""
    end = at + len(source)
    if end > len(target):
        target.extend([0.0] * (end - len(target)))
    for i, value in enumerate(source):
        target[at + i] += gain * value


def scale(signal, gain):
    return [gain * value for value in signal]


def peak(signal):
    return max((abs(value) for value in signal), default=0.0)


def db(amplitude):
    return 20.0 * math.log10(max(amplitude, 1e-12))


def from_db(decibels):
    return 10.0 ** (decibels / 20.0)


# Noise -------------------------------------------------------------------------------


def white(rng, count):
    return [rng.uniform(-1.0, 1.0) for _ in range(count)]


def pink(rng, count):
    """Pink noise by the filter of Paul Kellet (economy form): -3 dB an octave."""
    b0 = b1 = b2 = 0.0
    out = []
    for _ in range(count):
        w = rng.uniform(-1.0, 1.0)
        b0 = 0.99765 * b0 + w * 0.0990460
        b1 = 0.96300 * b1 + w * 0.2965164
        b2 = 0.57000 * b2 + w * 1.0526913
        out.append(0.25 * (b0 + b1 + b2 + w * 0.1848))
    return out


def brown(rng, count):
    """Brown (red) noise: integrated white noise with a leak, -6 dB an octave."""
    value = 0.0
    out = []
    for _ in range(count):
        value = 0.998 * value + 0.04 * rng.uniform(-1.0, 1.0)
        out.append(value)
    return out


def slow_random(rng, count, rate_hz, smooth=2):
    """A smooth random curve in [-1, 1]: random points `rate_hz` a second, joined by
    cosine steps and smoothed again. Drives gusts, flicker and drift."""
    step = max(1, int(RATE / rate_hz))
    points = [rng.uniform(-1.0, 1.0) for _ in range(count // step + 3)]
    out = []
    for i in range(count):
        k, frac = divmod(i, step)
        t = 0.5 - 0.5 * math.cos(math.pi * frac / step)
        out.append(points[k] * (1.0 - t) + points[k + 1] * t)
    for _ in range(smooth):
        out = one_pole_lowpass(out, rate_hz * 2.0)
    return out


# Filters -----------------------------------------------------------------------------


def one_pole_lowpass(signal, cutoff):
    a = math.exp(-TWO_PI * cutoff / RATE)
    y = 0.0
    out = []
    for x in signal:
        y = (1.0 - a) * x + a * y
        out.append(y)
    return out


def one_pole_highpass(signal, cutoff):
    low = one_pole_lowpass(signal, cutoff)
    return [x - l for x, l in zip(signal, low)]


def biquad_coefficients(kind, freq, q, gain_db=0.0):
    """Coefficients from the cookbook of Robert Bristow-Johnson ("Cookbook formulae for
    audio EQ biquad filter coefficients"), normalised so that a0 = 1."""
    freq = min(max(freq, 10.0), 0.49 * RATE)
    w0 = TWO_PI * freq / RATE
    cos_w, sin_w = math.cos(w0), math.sin(w0)
    alpha = sin_w / (2.0 * q)
    if kind == "lowpass":
        b = ((1 - cos_w) / 2, 1 - cos_w, (1 - cos_w) / 2)
        a = (1 + alpha, -2 * cos_w, 1 - alpha)
    elif kind == "highpass":
        b = ((1 + cos_w) / 2, -(1 + cos_w), (1 + cos_w) / 2)
        a = (1 + alpha, -2 * cos_w, 1 - alpha)
    elif kind == "bandpass":  # peak gain 1 at the centre
        b = (alpha, 0.0, -alpha)
        a = (1 + alpha, -2 * cos_w, 1 - alpha)
    elif kind == "peak":
        big_a = 10 ** (gain_db / 40)
        b = (1 + alpha * big_a, -2 * cos_w, 1 - alpha * big_a)
        a = (1 + alpha / big_a, -2 * cos_w, 1 - alpha / big_a)
    else:
        raise ValueError(kind)
    return (b[0] / a[0], b[1] / a[0], b[2] / a[0], a[1] / a[0], a[2] / a[0])


def biquad(signal, kind, freq, q=0.707, gain_db=0.0):
    b0, b1, b2, a1, a2 = biquad_coefficients(kind, freq, q, gain_db)
    x1 = x2 = y1 = y2 = 0.0
    out = []
    for x in signal:
        y = b0 * x + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2
        x2, x1, y2, y1 = x1, x, y1, y
        out.append(y)
    return out


def svf(signal, cutoffs, q, mode="low"):
    """A state-variable filter in the topology-preserving form (Zavalishin, "The Art of VA
    Filter Design", 2012) whose cutoff moves: `cutoffs` is a list as long as the signal,
    or one number. `mode` is low, band or high."""
    k = 1.0 / q
    ic1 = ic2 = 0.0
    out = []
    fixed = not isinstance(cutoffs, list)
    g = math.tan(math.pi * min(cutoffs, 0.45 * RATE) / RATE) if fixed else 0.0
    for i, x in enumerate(signal):
        if not fixed:
            g = math.tan(math.pi * min(max(cutoffs[i], 20.0), 0.45 * RATE) / RATE)
        a1 = 1.0 / (1.0 + g * (g + k))
        v3 = x - ic2
        v1 = a1 * ic1 + g * a1 * v3
        v2 = ic2 + g * v1
        ic1 = 2.0 * v1 - ic1
        ic2 = 2.0 * v2 - ic2
        if mode == "low":
            out.append(v2)
        elif mode == "band":
            out.append(v1)
        else:
            out.append(x - k * v1 - v2)
    return out


# Resonators and envelopes ------------------------------------------------------------


def mode_response(freq, decay, amplitude, excitation, length):
    """One mode of a modal model: a two-pole resonator at `freq` Hz whose amplitude falls
    by e every 1/`decay` seconds, driven by `excitation` (a force, normalised so that a unit
    impulse gives `amplitude`). Stops when it is 100 dB below its start."""
    if freq >= 0.47 * RATE:
        return []
    r = math.exp(-decay / RATE)
    theta = TWO_PI * freq / RATE
    c1, c2 = 2.0 * r * math.cos(theta), -r * r
    gain = amplitude * math.sin(theta)
    audible = len(excitation) + int(RATE * math.log(1e5) / max(decay, 1e-3))
    count = min(length, audible)
    y1 = y2 = 0.0
    out = [0.0] * count
    ex_len = len(excitation)
    for i in range(count):
        x = excitation[i] if i < ex_len else 0.0
        y = c1 * y1 + c2 * y2 + gain * x
        out[i] = y
        y2, y1 = y1, y
    return out


def half_sine_pulse(width_s, height=1.0):
    """The force of a short contact: half a sine over the time of contact. Its spectrum
    falls above about 1.5 / width: a shorter contact is brighter."""
    count = max(2, int(width_s * RATE))
    norm = 2.0 / count  # unit area, so a resonator's response does not depend on width
    return [height * norm * math.sin(math.pi * (i + 0.5) / count) for i in range(count)]


def exp_decay(count, seconds_to_minus_60db, attack_s=0.0005):
    """An envelope: a short linear rise, then an exponential fall of 60 dB in the time."""
    rate = math.log(1000.0) / max(seconds_to_minus_60db, 1e-4)
    attack = max(1, int(attack_s * RATE))
    out = []
    for i in range(count):
        rise = min(1.0, (i + 1) / attack)
        out.append(rise * math.exp(-rate * i / RATE))
    return out


def fade(signal, fade_in_s=0.002, fade_out_s=0.02):
    """Raised-cosine fades at both ends, so a sound starts and ends at silence."""
    out = list(signal)
    n_in = min(len(out), int(fade_in_s * RATE))
    n_out = min(len(out), int(fade_out_s * RATE))
    for i in range(n_in):
        out[i] *= 0.5 - 0.5 * math.cos(math.pi * i / n_in)
    for i in range(n_out):
        out[-1 - i] *= 0.5 - 0.5 * math.cos(math.pi * i / n_out)
    return out


def soft_clip(signal, drive):
    """A saturation by tanh, scaled back so that small signals keep their level."""
    return [math.tanh(drive * x) / drive for x in signal]


def dc_block(signal, cutoff=15.0):
    return one_pole_highpass(signal, cutoff)


# Reverberation -----------------------------------------------------------------------

FDN_LENGTHS_MS = (29.7, 37.1, 41.1, 43.7, 53.3, 59.9, 67.7, 73.1)


def fdn_reverb(signal, rt60, damping_hz, size=1.0, tail_s=None, seed=0):
    """A feedback delay network of eight lines with a Householder matrix (Jot and Chaigne,
    "Digital delay networks for designing artificial reverberators", AES 1991). Each line
    loses 60 dB in `rt60` seconds and is darker by a one-pole low-pass at `damping_hz`.
    Returns (left, right): the late reverberation only, without the dry signal."""
    rng = random.Random(seed)
    lengths = [int(ms * size * RATE / 1000.0 * rng.uniform(0.97, 1.03)) for ms in FDN_LENGTHS_MS]
    gains = [10.0 ** (-3.0 * n / (rt60 * RATE)) for n in lengths]
    lines = [[0.0] * n for n in lengths]
    heads = [0] * 8
    lows = [0.0] * 8
    a = math.exp(-TWO_PI * damping_hz / RATE)
    total = len(signal) + int((tail_s if tail_s is not None else rt60) * RATE)
    left, right = [0.0] * total, [0.0] * total
    sign_l = (1, -1, 1, -1, 1, 1, -1, -1)
    sign_r = (1, 1, -1, -1, -1, 1, 1, -1)
    outs = [0.0] * 8
    for i in range(total):
        x = signal[i] if i < len(signal) else 0.0
        for j in range(8):
            lows[j] = (1.0 - a) * lines[j][heads[j]] * gains[j] + a * lows[j]
            outs[j] = lows[j]
        mean = 0.25 * sum(outs)  # Householder: y = x - 2/N * sum(x)
        l_sum = r_sum = 0.0
        for j in range(8):
            value = outs[j]
            lines[j][heads[j]] = value - mean + x
            heads[j] = (heads[j] + 1) % lengths[j]
            l_sum += sign_l[j] * value
            r_sum += sign_r[j] * value
        left[i] = 0.25 * l_sum
        right[i] = 0.25 * r_sum
    return left, right


def poisson_times(rng, rate_per_s, seconds, rate_curve=None):
    """Event times of a Poisson process. With `rate_curve` (a function of time to a factor),
    the rate changes over time (thinning)."""
    times, t = [], 0.0
    top = rate_per_s
    while True:
        t += rng.expovariate(top)
        if t >= seconds:
            return times
        if rate_curve is None or rng.random() < rate_curve(t):
            times.append(t)
