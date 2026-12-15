"""Wind and fire: filtered noise whose filters and levels follow slow random curves, and
for fire, crackles at random times.

Both follow the layered designs of Farnell, "Designing Sound" (MIT Press, 2010): wind as a
broad band of noise whose centre and level follow the speed of the wind, a narrow band that
whistles at a pitch that rises with the speed (an edge tone: f = St v / d, with the number
of Strouhal St about 0.2), and leaves that rustle only in strong gusts; fire as a low roar,
a lapping middle, a quiet hiss and crackles that come in clusters.
"""

import math
import random

from dsp import (RATE, add_into, biquad, brown, pink, poisson_times,
                 slow_random, svf, white)


def gusts(rng, count):
    """The speed of the wind from 0 to 1: a slow swell, faster gusts on it, and lulls."""
    slow = stretched(slow_random(rng, count, 0.12))
    fast = stretched(slow_random(rng, count, 0.5, smooth=1))
    out = []
    for s, f in zip(slow, fast):
        g = 0.38 + 0.28 * s + 0.34 * f
        out.append(min(1.0, max(0.03, g)) ** 1.4)
    return out


def stretched(curve):
    """A curve scaled so that its largest swing reaches -1 or 1: smoothing makes it small."""
    top = max(abs(v) for v in curve) or 1.0
    return [v / top for v in curve]


def wind_side(rng, speed):
    count = len(speed)
    body = svf(pink(rng, count), [180.0 + 900.0 * g for g in speed], q=0.9, mode="band")
    body = biquad(body, "highpass", 50.0, 0.7)
    whistle = svf(white(rng, count), [420.0 + 950.0 * g for g in speed], q=14.0, mode="band")
    leaves = biquad(biquad(white(rng, count), "highpass", 2200.0, 0.7), "lowpass", 7000.0, 0.7)
    flutter = slow_random(rng, count, 9.0, smooth=1)
    buffet = biquad(biquad(brown(rng, count), "lowpass", 110.0, 0.7), "highpass", 35.0, 0.7)
    out = []
    for i, g in enumerate(speed):
        rustle = max(0.0, g - 0.45) ** 2 * (0.6 + 0.4 * flutter[i])
        out.append(1.3 * (0.05 + 0.95 * g**1.3) * body[i] + 0.6 * g * g * whistle[i]
                   + 0.12 * rustle * leaves[i] + 0.25 * g * g * buffet[i])
    return out


def wind(seed, seconds=12.0):
    """Gusty wind in stereo: one curve of speed, reaching the right side 0.35 s after the left,
    as a gust that passes across."""
    rng = random.Random(seed)
    lag = int(0.35 * RATE)
    count = int(seconds * RATE)
    speed = gusts(rng, count + lag)
    return wind_side(rng, speed[lag:]), wind_side(rng, speed[:count])


def crackle(rng):
    """One crackle: one to three clicks within a few ms, each a burst of 0.2-1.5 ms through a
    band at 1.5-7 kHz; now and then a pop, larger and lower, as a pocket of resin bursts."""
    out = []
    pop = rng.random() < 0.06
    for _ in range(rng.choice((1, 1, 2, 3))):
        length = int(rng.uniform(0.0002, 0.0015) * RATE) + 2
        if pop:
            length *= 4
        burst = [rng.uniform(-1, 1) * math.exp(-5.0 * i / length) for i in range(length)]
        centre = rng.uniform(400, 1100) if pop else rng.uniform(1500, 7000)
        click = biquad(burst + [0.0] * 200, "bandpass", centre, rng.uniform(1.5, 4.0))
        add_into(out, click, int(rng.uniform(0.0, 0.005) * RATE), 3.0 if pop else 1.0)
    return out


def fire_side(rng, count, clusters, seconds):
    flicker = slow_random(rng, count, 3.0)
    lapping_curve = slow_random(rng, count, 7.0, smooth=1)
    roar = biquad(brown(rng, count), "lowpass", 380.0, 0.7)
    roar = biquad(roar, "highpass", 70.0, 0.7)
    lapping = biquad(pink(rng, count), "bandpass", 750.0, 0.8)
    hiss = biquad(white(rng, count), "bandpass", 3500.0, 0.9)
    out = []
    for i in range(count):
        lap = max(0.0, lapping_curve[i]) ** 2
        out.append(0.3 * (0.65 + 0.35 * flicker[i]) * roar[i] + 0.35 * lap * lapping[i]
                   + 0.012 * (0.8 + 0.2 * flicker[i]) * hiss[i])
    rate = lambda t: 0.08 + 0.92 * max(0.0, clusters[min(int(t * RATE), count - 1)]) ** 2
    for t in poisson_times(rng, 40.0, seconds, rate):
        size = min(rng.paretovariate(1.8) - 1.0, 5.0)
        add_into(out, crackle(rng), int(t * RATE), 0.2 * size)
    return out[:count]


def fire(seed, seconds=12.0):
    """A wood fire in stereo: crackles cluster when a shared slow curve is high."""
    rng = random.Random(seed)
    count = int(seconds * RATE)
    clusters = slow_random(rng, count, 0.8)
    return fire_side(rng, count, clusters, seconds), fire_side(rng, count, clusters, seconds)
