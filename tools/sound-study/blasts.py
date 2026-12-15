"""A shot of a pistol and an explosion: a pressure wave, a body of noise, and the place.

The wave of a blast in free air has the form of Friedlander: p(t) = (1 - t/T) exp(-b t/T),
a step up, a fall through zero at T and a longer negative phase (Friedlander, "The
diffraction of sound pulses", Proc. Royal Society A, 1946). A pistol's is about a millisecond
long; an explosion's tens of milliseconds. On it lie the noise of the gas that leaves the
muzzle, a low thump, the mechanism, and later the casing that falls on the ground (an impact
of the modal model). The place is most of the character: outdoors, a few late, dark, diffuse
echoes from the land and buildings and a long low tail; in a room, early reflections within
25 ms and a dense reverberation.
"""

import math
import random

from dsp import (RATE, add_into, biquad, brown, exp_decay, fdn_reverb, half_sine_pulse,
                 mode_response, one_pole_lowpass, poisson_times, slow_random, soft_clip, svf,
                 white)
import impacts


def friedlander(length_t, b, total_s):
    count = int(total_s * RATE)
    rise = 3
    out = []
    for i in range(count):
        t = i / RATE
        p = (1.0 - t / length_t) * math.exp(-b * t / length_t)
        out.append(p * min(1.0, (i + 1) / rise))
    return out


def casing(rng):
    """A brass casing that falls on hard ground and bounces three times, each bounce
    sooner and softer (a restitution of about 0.5)."""
    out = []
    at, gap, speed = 0.0, rng.uniform(0.09, 0.13), 1.0
    for _ in range(4):
        modes = [(f * rng.uniform(0.99, 1.01), 40.0 + f * 0.004, a)
                 for f, a in ((4100, 1.0), (7300, 0.7), (11300, 0.5), (15400, 0.3))]
        pulse = half_sine_pulse(0.00008)
        hit = [0.0] * int(0.25 * RATE)
        for f, d, a in modes:
            add_into(hit, mode_response(f, d, a * speed, pulse, len(hit)), 0)
        add_into(out, hit, int(at * RATE))
        at += gap
        gap *= rng.uniform(0.45, 0.6)
        speed *= rng.uniform(0.5, 0.7)
    return out


def pistol(rng):
    """One shot, dry: the wave, the muzzle noise, a thump, the slide."""
    length = int(1.0 * RATE)
    blast = friedlander(rng.uniform(0.0007, 0.001), 1.6, 0.012)
    noise = white(rng, length)
    body_env = exp_decay(length, rng.uniform(0.045, 0.065), attack_s=0.0002)
    body = biquad([n * e for n, e in zip(noise, body_env)], "lowpass", 4000.0, 0.6)
    body = biquad(body, "peak", 1400.0, 0.8, 5.0)
    thump = mode_response(rng.uniform(140, 170), 45.0, 0.3, half_sine_pulse(0.0015), length)
    out = [0.0] * length
    add_into(out, blast, 0, 1.0)
    add_into(out, body, 0, 1.0)
    add_into(out, thump, 0, 1.0)
    out = soft_clip(out, 2.5)
    slide = [0.0] * int(0.2 * RATE)
    for f in (2300.0, 3900.0, 5600.0, 8200.0):
        f *= rng.uniform(0.97, 1.03)
        add_into(slide, mode_response(f, 140.0, 0.05, half_sine_pulse(0.0001), len(slide)), 0)
    add_into(out, slide, int(rng.uniform(0.008, 0.014) * RATE))
    add_into(out, casing(rng), int(rng.uniform(0.45, 0.6) * RATE), 0.02)
    return out


def diffuse(rng, signal, smear_s):
    """A smeared copy, as an echo from trees or a rough wall: the signal through a short
    burst of decaying noise."""
    taps = [(int(rng.uniform(0, smear_s) * RATE), rng.uniform(-1, 1)) for _ in range(24)]
    out = [0.0] * (len(signal) + int(smear_s * RATE))
    for delay, gain in taps:
        weight = gain * math.exp(-3.0 * delay / (smear_s * RATE)) / 5.0
        add_into(out, signal, delay, weight)
    return out


def outdoors(rng, dry, echoes):
    """Echoes from the land, each later one darker; then a long low tail."""
    sides = []
    for _ in range(2):
        out = list(dry) + [0.0] * int(2.5 * RATE)
        for delay, gain, cutoff in echoes:
            delay *= rng.uniform(0.9, 1.1)
            echo = diffuse(rng, biquad(dry, "lowpass", cutoff, 0.7), 0.05)
            add_into(out, echo, int(delay * RATE), gain)
        sides.append(out)
    left, right = fdn_reverb(biquad(dry, "lowpass", 900.0, 0.7), rt60=2.2, damping_hz=700.0,
                             size=2.0, tail_s=2.5, seed=rng.randrange(1000))
    pre = int(0.06 * RATE)
    add_into(sides[0], left, pre, 0.35)
    add_into(sides[1], right, pre, 0.35)
    return sides[0], sides[1]


OUTDOOR_ECHOES = ((0.14, 0.35, 3000.0), (0.31, 0.25, 2000.0), (0.52, 0.17, 1400.0),
                  (0.83, 0.11, 1000.0), (1.25, 0.07, 700.0))


def in_a_room(rng, dry):
    """A room of concrete of about 6 x 4 m: early reflections within 25 ms, then a dense
    reverberation of 0.8 s with a mode of the room at 90 Hz."""
    sides = []
    for _ in range(2):
        out = list(dry) + [0.0] * int(1.2 * RATE)
        for _ in range(7):
            delay = rng.uniform(0.003, 0.025)
            add_into(out, one_pole_lowpass(dry, 6000.0), int(delay * RATE), rng.uniform(0.2, 0.45))
        sides.append(out)
    boomy = biquad(dry, "peak", 90.0, 2.0, 6.0)
    left, right = fdn_reverb(boomy, rt60=0.8, damping_hz=6000.0, size=0.55, tail_s=1.2,
                             seed=rng.randrange(1000))
    pre = int(0.012 * RATE)
    add_into(sides[0], left, pre, 0.5)
    add_into(sides[1], right, pre, 0.5)
    return sides[0], sides[1]


def shots(seed, place, count=3):
    rng = random.Random(seed)
    gap = 2.4 if place == "outdoors" else 1.5
    left, right = [], []
    for k in range(count):
        dry = pistol(rng)
        if place == "outdoors":
            l, r = outdoors(rng, dry, OUTDOOR_ECHOES)
        else:
            l, r = in_a_room(rng, dry)
        add_into(left, l, int((0.05 + k * gap) * RATE))
        add_into(right, r, int((0.05 + k * gap) * RATE))
    return left, right


def debris(rng, seconds):
    """Stones and splinters that fall back after an explosion, fewer as time passes."""
    sides = ([0.0] * int((seconds + 0.6) * RATE), [0.0] * int((seconds + 0.6) * RATE))
    rate = lambda t: math.exp(-(t - 0.5) / 0.9) if t > 0.5 else 0.0
    for t in poisson_times(rng, 22.0, seconds, rate):
        material = "stone" if rng.random() < 0.7 else "wood"
        hit = impacts.hit(material, rng.uniform(0.6, 3.0), rng)
        pan = rng.uniform(-0.9, 0.9)
        gain = 0.05 * rng.uniform(0.2, 1.0)
        add_into(sides[0], hit, int(t * RATE), gain * (1.0 - pan))
        add_into(sides[1], hit, int(t * RATE), gain * (1.0 + pan))
    return sides


def explosion(seed, seconds=7.0):
    """An explosion outdoors: a long wave, a body of noise whose filter closes from 5 kHz to
    150 Hz, a rolling rumble, debris, and the echoes of the land."""
    rng = random.Random(seed)
    count = int(seconds * RATE)
    blast = friedlander(0.028, 1.3, 0.25)
    noise = [0.6 * w + 4.0 * b for w, b in zip(white(rng, count), brown(rng, count))]
    cutoffs = [150.0 + 4850.0 * math.exp(-i / (0.35 * RATE)) for i in range(count)]
    body = svf(noise, cutoffs, q=0.8, mode="low")
    body_env = exp_decay(count, 2.6, attack_s=0.003)
    roll = slow_random(rng, count, 1.5)
    rumble = biquad(biquad(brown(rng, count), "lowpass", 90.0, 0.7), "highpass", 25.0, 0.7)
    rumble_env = exp_decay(count, 5.5, attack_s=0.12)
    out = [0.0] * count
    for i in range(count):
        out[i] = (0.55 * body[i] * body_env[i]
                  + 2.2 * rumble[i] * rumble_env[i] * (0.7 + 0.3 * roll[i]))
    add_into(out, blast, 0, 1.4)
    out = soft_clip(out, 2.0)
    left, right = outdoors(rng, out, ((0.35, 0.25, 1500.0), (0.8, 0.18, 900.0),
                                      (1.6, 0.1, 600.0)))
    falling = debris(rng, 3.5)
    add_into(left, falling[0], 0)
    add_into(right, falling[1], 0)
    end = int((seconds + 1.0) * RATE)
    return left[:end], right[:end]
