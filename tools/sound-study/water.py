"""Water and rain from bubbles and small impacts.

A bubble that forms in water rings at the frequency of Minnaert, about 3 / r Hz for a radius
of r metres, decays fast and rises in pitch as it nears the surface. The model and its
constants are those of van den Doel, "Physically based models for liquid sounds" (ACM
Transactions on Applied Perception 2(4), 2005): decay d = 0.13 f + 0.0072 f^1.5 per second,
frequency f(t) = f0 (1 + xi d t). A drop is a small splash and one bubble; a stream is
hundreds of bubbles a second with radii from a power law; rain is many drops on hard ground,
leaves and puddles over a bed of distant drops (filtered noise).
"""

import math
import random

from dsp import (RATE, TWO_PI, add_into, biquad, fdn_reverb, one_pole_lowpass, pink,
                 poisson_times, slow_random, svf, white)


def bubble(radius, xi, amplitude):
    """One bubble of `radius` m: a sine at 3/r Hz that decays and rises in pitch."""
    f0 = 3.0 / radius
    d = 0.13 * f0 + 0.0072 * f0**1.5
    count = int(math.log(2000.0) / d * RATE) + 1
    rise = xi * d
    phase = 0.0
    attack = max(2, int(0.0004 * RATE))
    out = []
    for i in range(count):
        t = i / RATE
        phase += TWO_PI * f0 * (1.0 + rise * t) / RATE
        env = math.exp(-d * t) * min(1.0, (i + 1) / attack)
        out.append(amplitude * env * math.sin(phase))
    return out


def splash(rng, length_s, centre, q, amplitude):
    """The small sound of a drop that meets a surface: a burst of noise in a band."""
    count = max(4, int(length_s * RATE))
    burst = [rng.uniform(-1.0, 1.0) * math.exp(-6.0 * i / count) for i in range(count)]
    return [amplitude * v for v in biquad(burst, "bandpass", centre, q)]


def drop(rng):
    """A drop into a sink or a bucket: a splash, then 2-12 ms later, mostly, a bubble."""
    out = splash(rng, 0.003, rng.uniform(1500, 4000), 0.8, 0.25)
    if rng.random() < 0.85:
        radius = rng.uniform(0.0025, 0.0065)
        size = (radius / 0.004) ** 1.2
        add_into(out, bubble(radius, rng.uniform(0.15, 0.6), size), int(rng.uniform(0.002, 0.012) * RATE))
    return out


def drips(seed, seconds=7.0):
    """Drops falling every 0.5-0.9 s into water in a small tiled room."""
    rng = random.Random(seed)
    dry, t = [], 0.3
    while t < seconds - 0.5:
        add_into(dry, drop(rng), int(t * RATE), rng.uniform(0.6, 1.0))
        t += rng.uniform(0.5, 0.9)
    dry += [0.0] * int(1.0 * RATE)
    left, right = fdn_reverb(dry, rt60=0.9, damping_hz=5000.0, size=0.6, tail_s=0.0, seed=seed)
    return ([d + 0.35 * l for d, l in zip(dry, left)], [d + 0.35 * r for d, r in zip(dry, right)])


def bubble_field(rng, seconds, rate, r_min, r_max, beta, xi_max, rate_curve=None, power=0.9):
    """Many bubbles at random times, radii from p(r) ~ r^-beta in [r_min, r_max], amplitude
    (r / r_max)^power."""
    out = [0.0] * int((seconds + 0.2) * RATE)
    for t in poisson_times(rng, rate, seconds, rate_curve):
        u = rng.random()
        e = 1.0 - beta
        radius = (r_min**e + u * (r_max**e - r_min**e)) ** (1.0 / e)
        amplitude = (radius / r_max) ** power * rng.uniform(0.5, 1.0)
        add_into(out, bubble(radius, rng.uniform(0.0, xi_max), amplitude), int(t * RATE))
    return out


def stream(seed, seconds=8.0):
    """A brook: two fields of bubbles, one for each side, and a bed of low noise that swells."""
    rng = random.Random(seed)
    count = int((seconds + 0.2) * RATE)
    sides = []
    for _ in range(2):
        swell = slow_random(rng, count, 0.7)
        curve = lambda t, s=swell: 0.55 + 0.45 * s[min(int(t * RATE), len(s) - 1)]
        field = bubble_field(rng, seconds, 900.0, 0.0008, 0.008, 2.0, 0.25, curve, 0.5)
        bed = biquad(biquad(pink(rng, count), "lowpass", 1400.0, 0.6), "highpass", 150.0, 0.7)
        bed = [0.12 * b * (0.7 + 0.3 * s) for b, s in zip(bed, swell)]
        sides.append([f + b for f, b in zip(field, bed)])
    left = [0.75 * a + 0.25 * b for a, b in zip(sides[0], sides[1])]
    right = [0.25 * a + 0.75 * b for a, b in zip(sides[0], sides[1])]
    return left, right


def pouring(seed, seconds=6.0):
    """Water poured into a bottle 25 cm high: the turbulent stream and its bubbles, through
    the resonance of the air left in the bottle, a quarter-wave tube whose length falls as it
    fills, so the pitch rises from about 340 Hz to 2.9 kHz."""
    rng = random.Random(seed)
    count = int(seconds * RATE)
    field = bubble_field(rng, seconds, 900.0, 0.001, 0.008, 2.2, 0.3)[:count]
    noise = biquad(white(rng, count), "bandpass", 1200.0, 0.5)
    source = [f + 0.35 * n for f, n in zip(field, noise)]
    centres = []
    for i in range(count):
        air = 0.25 - 0.22 * (i / count) ** 0.9
        centres.append(343.0 / (4.0 * air))
    resonance = svf(source, centres, q=7.0, mode="band")
    flow = [min(1.0, i / (0.25 * RATE)) for i in range(count)]
    mono = [w * (0.4 * s + 1.4 * r) for w, s, r in zip(flow, source, resonance)]
    return mono


def rain_drop(rng):
    """One drop of rain: on hard ground (a tick), on a leaf (a pat with a ring), or into a
    puddle (a small splash and a high bubble)."""
    kind = rng.random()
    if kind < 0.65:
        return splash(rng, rng.uniform(0.0006, 0.002), rng.uniform(1800, 7000), 1.0, 1.0)
    if kind < 0.9:
        return splash(rng, rng.uniform(0.003, 0.008), rng.uniform(2200, 4500), 3.0, 1.6)
    out = splash(rng, 0.0015, rng.uniform(2500, 6000), 1.0, 0.5)
    add_into(out, bubble(rng.uniform(0.0011, 0.0028), rng.uniform(0.1, 0.5), 0.8), int(0.002 * RATE))
    return out


def rain(seed, drops_per_second, bed_level, seconds=8.0):
    """Rain: drops at random times and sides, louder or quieter by a power law of distance,
    over a bed of pink noise between 400 Hz and 9 kHz that swells a little."""
    rng = random.Random(seed)
    count = int((seconds + 0.1) * RATE)
    left, right = [0.0] * count, [0.0] * count
    for t in poisson_times(rng, drops_per_second, seconds):
        sound = rain_drop(rng)
        gain = min(1.0, 0.08 * rng.paretovariate(1.6))
        pan = rng.uniform(-1.0, 1.0)
        at = int(t * RATE)
        add_into(left, sound, at, gain * math.sqrt(0.5 * (1.0 - pan)))
        add_into(right, sound, at, gain * math.sqrt(0.5 * (1.0 + pan)))
    beds = []
    for _ in range(2):
        bed = biquad(biquad(pink(rng, count), "highpass", 400.0, 0.7), "lowpass", 9000.0, 0.7)
        swell = slow_random(rng, count, 0.4)
        beds.append([bed_level * b * (0.85 + 0.15 * s) for b, s in zip(bed, swell)])
    left = [v + b for v, b in zip(left[:count], beds[0])]
    right = [v + b for v, b in zip(right[:count], beds[1])]
    if drops_per_second > 500:
        rumble = biquad(biquad(pink(rng, count), "lowpass", 250.0, 0.7), "highpass", 60.0, 0.7)
        left = [v + 0.8 * bed_level * r for v, r in zip(left, rumble)]
        right = [v + 0.8 * bed_level * r for v, r in zip(right, rumble)]
    return left, right
