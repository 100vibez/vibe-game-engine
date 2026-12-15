"""Footsteps: the force of a foot on the ground over time drives the sound of the surface.

The force of one step has two parts, the heel and then the ball of the foot (Cook, "Modeling
Bill's gait: analysis and parametric synthesis of walking sounds", AES 22nd International
Conference, 2002). A granular surface (gravel, snow, dry grass) is many small collisions
whose rate follows the force and its rise, filtered by a few resonances of the surface: the
stochastic particle model of Cook, "Physically informed sonic modeling (PhISM): synthesis
of percussive sounds" (Computer Music Journal 21(3), 1997). A hard floor (wood) is an impact
of the modal model under the heel and under the toe, with a scuff between them.

A walk is eight steps at a cadence of about 110 steps a minute: each step varies in time
(within 12 ms), force, the gap from heel to toe and the resonances; the two feet differ a
little in level and side.
"""

import math
import random

from dsp import (RATE, add_into, biquad, half_sine_pulse, mode_response, one_pole_lowpass,
                 white)
from impacts import damped, plate_modes


def step_force(rng, heel_to_toe, weight):
    """The force of one step, from 0 to about 1: a sharp heel, then a slower roll onto the
    ball of the foot, then the lift."""
    length = int((heel_to_toe + 0.22) * RATE)
    toe_at = heel_to_toe * RATE
    heel_rise, heel_fall = 0.012 * RATE, 0.07 * RATE
    toe_rise, toe_fall = 0.04 * RATE, 0.09 * RATE
    toe_level = rng.uniform(0.55, 0.8)
    out = []
    for i in range(length):
        heel = (i / heel_rise) if i < heel_rise else math.exp(-(i - heel_rise) / heel_fall)
        j = i - toe_at
        if j < 0:
            toe = 0.0
        elif j < toe_rise:
            toe = 0.5 - 0.5 * math.cos(math.pi * j / toe_rise)
        else:
            toe = math.exp(-(j - toe_rise) / toe_fall)
        out.append(weight * max(heel, toe_level * toe))
    return out


def particles(rng, force, rate, grain_s, shape):
    """Many small collisions: their rate follows the force and how fast it rises
    (`shape` mixes the two), each a burst of noise that decays in `grain_s`, with sizes
    from a power law, so a few are much louder than the rest."""
    out = [0.0] * (len(force) + int(10 * grain_s * RATE))
    decay = math.exp(-1.0 / (grain_s * RATE))
    before = 0.0
    for i, f in enumerate(force):
        rise = max(0.0, f - before) * RATE * 0.02
        before = f
        density = rate * ((1.0 - shape) * f + shape * min(rise, 3.0)) / RATE
        if rng.random() < density:
            size = rng.paretovariate(2.2) - 1.0
            amp = min(size, 6.0) * (0.3 + f) * rng.choice((-1.0, 1.0))
            k = i
            while abs(amp) > 1e-4 and k < len(out):
                out[k] += amp * rng.uniform(-1.0, 1.0)
                amp *= decay
                k += 1
    return out


def resonate(signal, bands, rng):
    """The resonances of a surface: band-pass filters in parallel, each moved a little."""
    out = [0.0] * len(signal)
    for centre, q, gain in bands:
        band = biquad(signal, "bandpass", centre * rng.uniform(0.9, 1.1), q)
        for i, v in enumerate(band):
            out[i] += gain * v
    return out


def thud(rng, force, cutoff, level):
    """The low thud of the body's weight landing: noise shaped by the force, low-passed."""
    noise = white(rng, len(force))
    shaped = [level * f * f * n for f, n in zip(force, noise)]
    return one_pole_lowpass(one_pole_lowpass(shaped, cutoff), cutoff)


def gravel(rng, force):
    grains = particles(rng, force, rate=2600.0, grain_s=0.0012, shape=0.55)
    bands = ((900.0, 1.6, 0.5), (2300.0, 2.2, 0.9), (4800.0, 2.5, 0.7), (8000.0, 2.0, 0.35))
    out = biquad(resonate(grains, bands, rng), "lowpass", 11000.0, 0.7)
    add_into(out, thud(rng, force, 140.0, 1.4), 0)
    return out


def snow(rng, force):
    grains = particles(rng, force, rate=9000.0, grain_s=0.0006, shape=0.75)
    bands = ((700.0, 1.2, 0.6), (1700.0, 1.6, 0.8), (3200.0, 1.8, 0.4))
    out = biquad(biquad(resonate(grains, bands, rng), "lowpass", 3800.0, 0.7), "lowpass",
                 3800.0, 0.7)
    add_into(out, thud(rng, force, 90.0, 0.6), 0)
    return out


def grass(rng, force):
    """Grass on soft ground: a muffled thud of the soil, the swish of blades brushed by the
    shoe as it lands and lifts, and a few dry stems that snap."""
    out = thud(rng, force, 180.0, 1.6)
    brush = white(rng, len(force))
    lagged = one_pole_lowpass(force, 12.0)
    swish = [b * (0.6 * l + 0.4 * f) for b, l, f in zip(brush, lagged, force)]
    swish = biquad(biquad(swish, "highpass", 2500.0, 0.7), "lowpass", 9000.0, 0.7)
    add_into(out, swish, 0, 0.11)
    stems = particles(rng, force, rate=160.0, grain_s=0.0009, shape=0.6)
    add_into(out, resonate(stems, ((2600.0, 2.0, 0.5), (5200.0, 2.0, 0.4)), rng), 0)
    return biquad(out, "lowpass", 12000.0, 0.7)


def floor_board(rng, at, speed, length, width):
    """A hard heel or toe on a wooden floor: modes of a long board on joists."""
    x, y = rng.uniform(0.2, 0.8), rng.uniform(0.2, 0.8)
    modes = plate_modes(88.0, 3.5, 1.0, 0.25, 90, 7000.0, x, y)
    pulse = half_sine_pulse(width)
    out = [0.0] * length
    for f, d, a in damped(modes, d0=24.0, tan_phi=0.02, tilt=0.12, f_ref=88.0, rng=rng):
        add_into(out, mode_response(f, d, speed * a, pulse, length - at), at)
    return out


def creak(rng, at, length):
    """Stick and slip of a board against a nail: a train of pulses whose rate wanders
    between 30 and 70 a second, through the board's middle resonances."""
    count = int(rng.uniform(0.12, 0.22) * RATE)
    train = [0.0] * count
    phase, rate = 0.0, rng.uniform(30.0, 45.0)
    for i in range(count):
        rate += rng.uniform(-0.4, 0.5)
        phase += max(rate, 20.0) / RATE
        if phase >= 1.0:
            phase -= 1.0
            train[i] = math.sin(math.pi * i / count)
    sound = resonate(train, ((620.0, 9.0, 1.0), (1150.0, 9.0, 0.7), (2300.0, 6.0, 0.3)), rng)
    out = [0.0] * length
    add_into(out, sound, at, 0.35)
    return out[:length]


def wood(rng, force, heel_to_toe):
    length = len(force) + int(0.25 * RATE)
    out = floor_board(rng, 0, rng.uniform(0.9, 1.1), length, 0.00035)
    toe_at = int(heel_to_toe * RATE)
    add_into(out, floor_board(rng, toe_at, rng.uniform(0.35, 0.5), length, 0.0006), 0)
    scuff = biquad(white(rng, len(force)), "bandpass", 1800.0, 0.8)
    roll = [s * f * 0.04 for s, f in zip(scuff, force)]
    add_into(out, roll, 0)
    if rng.random() < 0.3:
        add_into(out, creak(rng, toe_at - int(0.04 * RATE), length), 0)
    return out[:length]


SURFACES = {"grass": grass, "gravel": gravel, "snow": snow, "wood": wood}


def walk(surface, seed, steps=8, interval=0.545):
    """Eight steps on a surface, as a stereo pair: the left and right feet a little apart."""
    rng = random.Random(seed)
    left, right = [], []
    for k in range(steps):
        heel_to_toe = rng.uniform(0.085, 0.125)
        foot = 1.0 if k % 2 == 0 else 0.9
        force = step_force(rng, heel_to_toe, foot * rng.uniform(0.85, 1.1))
        make = SURFACES[surface]
        sound = make(rng, force, heel_to_toe) if surface == "wood" else make(rng, force)
        at = int((0.08 + k * interval + rng.uniform(-0.012, 0.012)) * RATE)
        pan = 0.18 if k % 2 == 0 else -0.18
        add_into(left, sound, at, 1.0 - pan)
        add_into(right, sound, at, 1.0 + pan)
    tail = [0.0] * int(0.4 * RATE)
    return left + tail, right + tail
