"""The list of sounds that the study renders: for each, the family, the name of the file,
the function that makes it, and one line on the model and its parameters.

An entry with several items gives them one gain, so that their levels compare (the three
forces of one material)."""

import impacts
import steps
import water
import air
import blasts

IMPACT_LINES = {
    "wood": "a board of 40 x 25 cm over a box: 32 plate modes from 210 Hz, stiffer along the "
            "grain, d = 28 + pi f 0.022 /s, a hollow mode at 118 Hz; contact 0.45 ms at 2 m/s",
    "metal": "a steel plate of 35 x 28 cm: 110 plate modes from 140 Hz, each with a twin "
             "0.2-0.6 % above (beating), d = 1.8 + pi f 0.0006 /s; contact 0.25 ms at 2 m/s",
    "stone": "a stone of 12 cm of no regular shape on a stone floor: 54 modes at random from "
             "1.1 to 14 kHz, d = 70 + pi f 0.006 /s, the floor's modes from 310 Hz and a thump "
             "at 105 Hz, grit after hard hits; contact 0.12 ms",
    "glass": "a bottle: 6 bending modes of a cylindrical shell from 1.65 kHz and 2 of the "
             "bottom, each with a twin, d = 5 + pi f 0.00032 /s; contact 0.09 ms",
}


def impact_entry(material, seed):
    items = []
    for force, speed in impacts.FORCES.items():
        items.append({
            "name": f"impact-{material}-{force}",
            "about": f"{material.capitalize()}, {force} ({speed} m/s): {IMPACT_LINES[material]}. "
                     "Three hits, each struck at another point, speed within 15 %.",
            "make": lambda m=material, f=force: impacts.render(m, f, seed),
        })
    return {"family": "impacts", "items": items, "peak_db": -1.5}


SOUNDS = [impact_entry(m, s) for m, s in (("wood", 11), ("metal", 12), ("stone", 13),
                                           ("glass", 14))]
SOUNDS[0]["about"] = (
    "Modal synthesis: a sum of exponentially damped sinusoids, one per mode of the object, "
    "excited by half a sine of force as long as the contact. A harder hit is louder (speed^0.85) "
    "and shorter (speed^-0.2), so it reaches higher modes and is brighter.")

STEP_LINES = {
    "grass": "a muffled thud of soil (noise low-passed at 180 Hz, shaped by the force squared), "
             "the swish of blades (noise 2.5-9 kHz following a slowed force) and a few dry "
             "stems (160 grains a second at the peak)",
    "gravel": "grains at up to 2600 a second, following the force and its rise, each 1.2 ms, "
              "sizes from a power law, through bands at 0.9, 2.3, 4.8 and 8 kHz; a thud at 140 Hz",
    "snow": "fine grains at up to 9000 a second, 0.6 ms each, mostly on the rise of the force, "
            "through bands at 0.7, 1.7 and 3.2 kHz, low-passed at 3.8 kHz; a soft thud",
    "wood": "a hard heel and then the toe on a board 3.5 times longer than wide (90 modes from "
            "88 Hz, contact 0.35 and 0.6 ms), a scuff between them, and a creak on some steps "
            "(a wandering train of 30-70 pulses a second through three resonances)",
}


def step_entry(surface, seed):
    return {"family": "steps", "peak_db": -1.5, "items": [{
        "name": f"steps-{surface}",
        "about": f"Eight steps on {surface}, 110 a minute: {STEP_LINES[surface]}.",
        "make": lambda: steps.walk(surface, seed),
    }]}


SOUNDS += [step_entry(s, n) for s, n in (("grass", 21), ("gravel", 22), ("wood", 23),
                                          ("snow", 24))]
SOUNDS[len(SOUNDS) - 4]["about"] = (
    "The force of each step (a sharp heel, then the ball of the foot 85-125 ms later) drives "
    "the surface. Each step varies in time (12 ms), force (15 %), heel-to-toe gap and "
    "resonances; the feet alternate a little left and right.")

SOUNDS += [
    {"family": "water", "peak_db": -3.0, "about": (
        "Bubbles (van den Doel, 2005): a bubble of radius r rings at about 3/r Hz, decays at "
        "d = 0.13 f + 0.0072 f^1.5 per second and rises in pitch by f0 (1 + xi d t)."),
     "items": [{"name": "water-drips", "make": lambda: water.drips(31), "about": (
         "Drops every 0.5-0.9 s into water in a small tiled room: a splash of 3 ms, then in "
         "85 % of drops a bubble of 2.5-6.5 mm (460-1200 Hz), xi 0.15-0.6; a reverberator "
         "of eight delay lines, 0.9 s")}]},
    {"family": "water", "peak_db": -6.0, "items": [{
        "name": "water-stream", "make": lambda: water.stream(32), "about": (
            "A brook: 900 bubbles a second on each side, thinned by a slow swell, radii "
            "0.8-8 mm from p(r) ~ r^-2, xi up to 0.25, over pink noise between 150 Hz and 1.4 kHz")}]},
    {"family": "water", "peak_db": -3.0, "items": [{
        "name": "water-pouring", "make": lambda: water.pouring(33), "about": (
            "Water poured into a bottle of 25 cm: 900 bubbles a second and band noise through "
            "a resonant band-pass (Q 7) at c / 4L of the air left, rising 340 Hz to 2.9 kHz "
            "in 6 s")}]},
    {"family": "rain", "peak_db": -3.0, "about": (
        "Rain: drops at random times (Poisson), each on hard ground (a tick of 0.6-2 ms), on a "
        "leaf (a ringing pat of 3-8 ms) or into a puddle (a splash and a bubble of 1.1-2.8 mm), "
        "at a random side and a level from a power law of distance, over pink noise between "
        "400 Hz and 9 kHz. The two share one gain."),
     "items": [
         {"name": "rain-light", "make": lambda: water.rain(41, 70.0, 0.012),
          "about": "Light rain: 70 drops a second, a quiet bed"},
         {"name": "rain-heavy", "make": lambda: water.rain(42, 2200.0, 0.09),
          "about": "Heavy rain: 2200 drops a second, a bed 17 dB louder and a low rumble "
                   "(pink noise between 60 and 250 Hz)"}]},
]

SOUNDS += [
    {"family": "air", "peak_db": -4.0, "items": [{
        "name": "wind-gusty", "make": lambda: air.wind(51), "about": (
            "Gusty wind: a speed curve (a swell at 0.12 Hz, gusts at 0.5 Hz) moves a broad band "
            "of pink noise (180-1080 Hz, Q 0.9, level speed^1.3), a whistling narrow band (420-1370 Hz, Q 14, "
            "level speed^2), leaves 2.2-7 kHz above speed 0.45, and a low buffet; the right "
            "side hears each gust 0.35 s later")}]},
    {"family": "air", "peak_db": -4.0, "items": [{
        "name": "fire", "make": lambda: air.fire(52), "about": (
            "A wood fire: a roar (brown noise 70-380 Hz) that flickers at about 3 Hz, a lapping "
            "band at 750 Hz, a quiet hiss at 3.5 kHz, and crackles up to 40 a second, clustered "
            "by a slow curve, each 1-3 clicks of 0.2-1.5 ms at 1.5-7 kHz; 6 % are lower pops")}]},
    {"family": "blasts", "peak_db": -1.5, "about": (
        "A pistol: a Friedlander wave of 0.7-1 ms, muzzle noise that decays in 45-65 ms "
        "(low-passed at 4 kHz, +5 dB at 1.4 kHz), a thump at 140-170 Hz, all through a tanh "
        "saturation; the slide 8-14 ms later (four modes at 2.3-8.2 kHz); a casing that "
        "bounces four times from 0.45-0.6 s. Three shots, each varied."),
     "items": [
         {"name": "shot-outdoors", "make": lambda: blasts.shots(61, "outdoors"), "about": (
             "Outdoors: five diffuse echoes at 0.14-1.25 s, each darker (3 kHz down to 700 Hz), "
             "and a low tail of 2.2 s after 60 ms")},
         {"name": "shot-room", "make": lambda: blasts.shots(62, "room"), "about": (
             "In a concrete room of about 6 x 4 m: seven reflections within 25 ms and a "
             "reverberation of 0.8 s, with a room mode at 90 Hz")}]},
    {"family": "blasts", "peak_db": -1.5, "items": [{
        "name": "explosion", "make": lambda: blasts.explosion(63), "about": (
            "An explosion outdoors: a Friedlander wave of 28 ms, noise whose low-pass closes "
            "from 5 kHz to 150 Hz (time constant 0.35 s) and decays in 2.6 s, a rumble below "
            "90 Hz that rolls and decays in 5.5 s, tanh saturation, three late echoes, and "
            "debris that falls from 0.5 s (stone and wood impacts of the modal model)")}]},
]
