"""Impacts by modal synthesis: a sum of exponentially damped sinusoids, excited by the force
of a contact.

The model follows van den Doel, Kry and Pai, "FoleyAutomatic: physically-based sound effects
for interactive simulation and animation" (SIGGRAPH 2001), with the damping of a material
from Klatzky, Pai and Krotkov, "Perception of material from contact sounds" (Presence, 2000):
a mode at f Hz decays at d = d0 + pi * f * tan_phi per second, so the higher modes of a
material with a large internal friction (wood) die fast and those of a small one (metal,
glass) ring.

The force of the contact is half a sine as long as the contact. By the contact law of Hertz
its length falls as the speed of impact to the power -1/5, so a harder hit is shorter and
its spectrum reaches higher modes: force drives brightness and loudness together.

Variation for each hit: the point that is struck (it sets the amplitude of each mode by the
shape of the mode there), the speed within 15 %, the length of the contact, and the
frequencies within 0.4 %.
"""

import math
import random

from dsp import (RATE, add_into, biquad, half_sine_pulse, mode_response, one_pole_lowpass,
                 white)

# Speeds of impact in metres a second for the three forces of the study.
FORCES = {"soft": 0.6, "medium": 2.0, "hard": 6.0}


def plate_modes(f11, aspect, stiff_x, stiff_y, count, top, x, y):
    """Modes of a simply supported rectangular plate, (m^2 sx + n^2 sy / aspect^2), struck at
    (x, y) in [0, 1]^2: the frequency and the amplitude of the shape of each mode there."""
    base = stiff_x + stiff_y / aspect**2
    modes = []
    for m in range(1, 14):
        for n in range(1, 14):
            ratio = (m * m * stiff_x + n * n * stiff_y / aspect**2) / base
            f = f11 * ratio
            if f < top:
                shape = math.sin(m * math.pi * x) * math.sin(n * math.pi * y)
                modes.append((f, shape))
    modes.sort()
    return modes[:count]


def damped(modes, d0, tan_phi, tilt, f_ref, rng, detune=0.004):
    """(f, d, a) of each mode: damping of the material, amplitude falling with frequency by
    `tilt`, and the frequency moved within `detune` (a share)."""
    out = []
    for f, shape in modes:
        f *= 1.0 + rng.uniform(-detune, detune)
        d = d0 + math.pi * f * tan_phi
        out.append((f, d, shape * (f_ref / f) ** tilt))
    return out


def with_twins(modes, rng, spread, level):
    """Adds a twin a little above each mode: a symmetric object has pairs of modes at almost
    the same frequency, which beat as a metal or a glass rings."""
    out = list(modes)
    for f, d, a in modes:
        twin = f * (1.0 + rng.uniform(0.3, 1.0) * spread)
        out.append((twin, d * rng.uniform(0.9, 1.1), a * level * rng.uniform(0.4, 1.0)))
    return out


def wood_modes(rng):
    x, y = rng.uniform(0.15, 0.85), rng.uniform(0.15, 0.85)
    # A board of 40 x 25 cm, stiffer along the grain.
    modes = plate_modes(210.0, 1.6, 1.0, 0.35, 32, 8000.0, x, y)
    out = damped(modes, d0=28.0, tan_phi=0.022, tilt=0.25, f_ref=210.0, rng=rng)
    # The air in the box under the board (a crate): a low, hollow mode.
    out.append((118.0 * rng.uniform(0.97, 1.03), 45.0, 0.9))
    return out


def metal_modes(rng):
    x, y = rng.uniform(0.1, 0.9), rng.uniform(0.1, 0.9)
    # A steel plate of about 35 x 28 cm, 4 mm.
    modes = plate_modes(140.0, 1.25, 1.0, 1.0, 110, 14000.0, x, y)
    out = damped(modes, d0=1.8, tan_phi=0.0006, tilt=0.2, f_ref=140.0, rng=rng, detune=0.002)
    return with_twins(out, rng, spread=0.006, level=0.7)


def stone_modes(rng):
    # A stone of about 12 cm, of no regular shape: modes spread at random between 1.1 and
    # 14 kHz, more of them higher up, as in a solid of irregular shape.
    shape_rng = random.Random(7)  # the same stone each time; the point struck varies
    modes = []
    for _ in range(54):
        f = 1100.0 * (14000.0 / 1100.0) ** (shape_rng.random() ** 0.8)
        modes.append((f, rng.uniform(-1.0, 1.0)))
    return damped(modes, d0=70.0, tan_phi=0.006, tilt=0.15, f_ref=1100.0, rng=rng, detune=0.004)


def glass_modes(rng):
    # A glass bottle: the bending modes of a cylindrical shell, n(n^2-1)/sqrt(n^2+1),
    # and two modes of the bottom.
    base = 1650.0 * rng.uniform(0.995, 1.005)
    ring = [n * (n * n - 1) / math.sqrt(n * n + 1) for n in range(2, 8)]
    position = rng.uniform(0.2, 0.9)
    modes = []
    for i, r in enumerate(ring):
        f = base * r / ring[0]
        shape = 0.5 + 0.5 * math.cos((i + 1) * math.pi * position)
        modes.append((f, shape + 0.15))
    modes += [(base * 1.71, 0.35), (base * 4.63, 0.25)]
    out = damped(modes, d0=5.0, tan_phi=0.00032, tilt=0.15, f_ref=base, rng=rng, detune=0.0015)
    return with_twins(out, rng, spread=0.0035, level=0.8)


def floor_modes(rng):
    """The stone floor under a stone that hits it: a thick slab, heavily damped, that fills
    the middle between the thump and the stone's own high modes."""
    x, y = rng.uniform(0.2, 0.8), rng.uniform(0.2, 0.8)
    modes = plate_modes(310.0, 1.4, 1.0, 1.0, 24, 2500.0, x, y)
    return damped(modes, d0=110.0, tan_phi=0.012, tilt=0.4, f_ref=310.0, rng=rng)


def excited(f, width):
    """How much half a sine of force of `width` seconds excites a mode at `f` Hz, 1 at 0 Hz:
    |cos(pi f w)| / |1 - (2 f w)^2|."""
    x = 2.0 * f * width
    if abs(1.0 - x * x) < 1e-6:
        return math.pi / 4.0
    return abs(math.cos(math.pi * f * width) / (1.0 - x * x))


def contact_noise(rng, speed, centre, q, length_s, level):
    """The sound of the contact itself: a short burst of noise in a band, louder with the
    speed to the power 1.5."""
    count = int(length_s * RATE)
    burst = white(rng, count)
    burst = [v * math.exp(-5.0 * i / count) for i, v in enumerate(burst)]
    burst = biquad(burst, "bandpass", centre * rng.uniform(0.85, 1.15), q)
    return [level * speed**1.5 * v for v in burst]


def grit(rng, speed, length):
    """Small chips and grains that bounce after a hard hit on stone: a few tiny clicks in
    the first 40 ms, through a high band."""
    out = [0.0] * length
    for _ in range(int(speed * 1.2)):
        at = int(rng.uniform(0.003, 0.04) * RATE)
        click = contact_noise(rng, speed * rng.uniform(0.1, 0.35), rng.uniform(3000, 8000),
                              2.0, 0.002, 0.02)
        add_into(out, click, at)
    return out[:length]


MATERIALS = {
    # modes, contact time at 2 m/s (s), length (s), contact noise (centre, q, s, level),
    # floor thump (Hz, decay, level), space between hits (s)
    "wood": (wood_modes, 0.00045, 0.5, (1800.0, 0.8, 0.004, 0.012), None, 0.55),
    "metal": (metal_modes, 0.00025, 3.2, (4500.0, 1.0, 0.002, 0.004), None, 2.0),
    "stone": (stone_modes, 0.00012, 0.45, (3000.0, 0.6, 0.004, 0.03), (105.0, 60.0, 0.3), 0.5),
    "glass": (glass_modes, 0.00009, 1.5, (6000.0, 1.2, 0.0015, 0.004), None, 1.4),
}


def hit(material, speed, rng):
    """One impact of `material` at `speed` m/s, its samples at full scale before the
    common gain of the material."""
    make_modes, contact, length_s, noise, thump, _ = MATERIALS[material]
    speed *= rng.uniform(0.85, 1.15)
    width = contact * (speed / 2.0) ** -0.2 * rng.uniform(0.9, 1.1)
    pulse = half_sine_pulse(width)
    length = int(length_s * RATE)
    out = [0.0] * length
    modes = make_modes(rng)
    loudest = max(abs(a) for _, _, a in modes)
    for f, d, a in modes:
        # A mode that the contact hardly excites is left out, as a real-time model would.
        if abs(a) * excited(f, width) > 1e-3 * loudest:
            add_into(out, mode_response(f, d, a, pulse, length), 0)
    centre, q, noise_s, level = noise
    add_into(out, contact_noise(rng, speed, centre, q, noise_s, level), 0)
    if thump is not None:
        f, d, level = thump
        soft = half_sine_pulse(width * 8.0)
        add_into(out, mode_response(f * rng.uniform(0.95, 1.05), d, level, soft, length), 0)
        for f, d, a in floor_modes(rng):
            add_into(out, mode_response(f, d, 0.9 * a, soft, length), 0)
    if material == "stone" and speed > 1.0:
        add_into(out, grit(rng, speed, length), 0)
    out = out[:length]
    if material == "wood":
        out = one_pole_lowpass(out, 9000.0)
    return [speed**0.85 * v for v in out]


def render(material, force, seed):
    """Three hits of one material and force, each varied, spaced as the material rings."""
    rng = random.Random(seed)
    gap = MATERIALS[material][5]
    out = []
    for k in range(3):
        add_into(out, hit(material, FORCES[force], rng), int((0.05 + k * gap) * RATE))
    return out
