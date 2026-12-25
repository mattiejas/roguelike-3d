#!/usr/bin/env python3
"""Makes every sound in the game from scratch, into assets/sounds.

    python3 art/sounds/make.py          all of them
    python3 art/sounds/make.py jump     only these

Needs nothing but Python 3. The same script always makes the same files. For each sound it
prints the length, the highest peak and the average level, in decibels below the maximum.
"""

import math
import random
import sys
import wave
from array import array
from pathlib import Path

RATE = 32000
OUT = Path(__file__).resolve().parents[2] / "assets" / "sounds"
TAU = 2 * math.pi


# Every sound is a list of samples. These make and change such lists.


def tone(seconds, pitch, shape=math.sin):
    """A wave whose pitch, in Hz, is a function of how far along it is, from 0 to 1."""
    count, phase, out = int(seconds * RATE), 0.0, []
    for i in range(count):
        out.append(shape(phase))
        phase += TAU * pitch(i / count) / RATE
    return out


def buzz(phase):
    """Rich, like a reed or a horn."""
    return sum(math.sin(phase * n) / n for n in range(1, 9)) * 0.6


def hollow(phase):
    """Woody and round, like a slide whistle or a kazoo in a tube."""
    return math.sin(phase) + 0.28 * math.sin(3 * phase) + 0.1 * math.sin(5 * phase)


def rubber(phase):
    """Squeaky, like a balloon."""
    return math.tanh(2.2 * math.sin(phase) + 0.9 * math.sin(2 * phase + 0.6))


def noise(seconds, rng):
    return [rng.uniform(-1, 1) for _ in range(int(seconds * RATE))]


def band(samples, centre, sharpness):
    """Keeps what is around `centre` Hz, which may be a function of how far along it is."""
    low = mid = 0.0
    out = []
    count = len(samples)
    for i, sample in enumerate(samples):
        hz = centre(i / count) if callable(centre) else centre
        f = 2 * math.sin(math.pi * min(hz, RATE / 6.5) / RATE)
        low += f * mid
        high = sample - low - mid / sharpness
        mid += f * high
        out.append(mid / sharpness)
    return out


def muffle(samples, hz):
    """Takes away what is above `hz`."""
    keep = math.exp(-TAU * hz / RATE)
    state, out = 0.0, []
    for sample in samples:
        state = sample + (state - sample) * keep
        out.append(state)
    return out


def fade(samples, length, attack=0.002):
    """Starts within `attack` seconds, then dies away. After `length` seconds little is left."""
    out = []
    for i, sample in enumerate(samples):
        t = i / RATE
        out.append(sample * min(t / attack, 1) * math.exp(-3.5 * t / length))
    return out


def swell(samples, curve):
    count = len(samples)
    return [sample * curve(i / count) for i, sample in enumerate(samples)]


def gain(samples, amount):
    return [sample * amount for sample in samples]


def mix(*layers):
    """Each layer is a sound, or a sound and the second it starts at."""
    out = []
    for layer in layers:
        samples, start = layer if isinstance(layer, tuple) else (layer, 0)
        first = int(start * RATE)
        out.extend([0.0] * (first + len(samples) - len(out)))
        for i, sample in enumerate(samples):
            out[first + i] += sample
    return out


def crunch(samples, drive):
    """Squashes the peaks, which makes it louder and rougher."""
    return [math.tanh(sample * drive) for sample in samples]


def seamless(samples, overlap=0.25):
    """Blends the end into the start, so that it can repeat without a seam."""
    n = int(overlap * RATE)
    body, tail = samples[:-n], samples[-n:]
    for i in range(n):
        part = i / n
        body[i] = body[i] * math.sqrt(part) + tail[i] * math.sqrt(1 - part)
    return body


def bounce(depth, speed, settle):
    """The wobble of a spring, as a factor on the pitch."""
    return lambda at: 1 + depth * math.sin(TAU * speed * at) * math.exp(-settle * at)


# The sounds. Each gets its own random numbers, so that changing one leaves the others alone.


def roll(rng):
    """Four hard wheels rattling over concrete."""
    seconds, overlap = 1.5, 0.25
    raw = noise(seconds + overlap, rng)
    rumble = band(raw, 260, 1.6)
    chatter = muffle(band(raw, 1150, 2.5), 2800)
    # A whole number of turns, so that the rattle carries on over the seam.
    turns = 21 / seconds
    chatter = [
        sample * (0.35 + 0.65 * max(0, math.sin(TAU * turns * i / RATE)) ** 3)
        for i, sample in enumerate(chatter)
    ]
    ground = seamless(mix(gain(rumble, 1.3), gain(chatter, 1.7)), overlap)
    clicks = []
    for wheel in range(21):
        if rng.random() < 0.6:
            hz = rng.choice([1500, 1900, 2300])
            tick = fade(tone(0.03, lambda _: hz), 0.02)
            clicks.append((gain(tick, rng.uniform(0.05, 0.16)), wheel / turns))
    return mix(ground, *clicks)[: len(ground)]


def wallride(rng):
    """Wheels singing along a wall: a grind with a daft little whistle in it."""
    seconds, overlap = 1.5, 0.25
    raw = noise(seconds + overlap, rng)
    grind = muffle(band(raw, 1500, 4), 3000)
    hiss = muffle(band(raw, 2800, 3), 3500)
    low = band(raw, 380, 2)
    ground = seamless(mix(gain(grind, 1.5), gain(hiss, 0.4), gain(low, 1.0)), overlap)
    # The whistle repeats exactly: whole cycles of the pitch and of the wobble.
    count = len(ground)
    whistle = []
    for i in range(count):
        at = i / count
        phase = TAU * 930 * at + 9 * math.sin(TAU * 9 * at)
        whistle.append(0.075 * hollow(phase) * (0.7 + 0.3 * math.sin(TAU * 18 * at)))
    return mix(ground, whistle)


def jump(rng):
    """Boing, on a slide whistle."""
    wobble = bounce(0.22, 5, 2.5)
    boing = tone(0.32, lambda at: (260 + 560 * at ** 0.7) * wobble(at), hollow)
    kick = fade(band(noise(0.06, rng), 1300, 1.5), 0.04)
    return mix(fade(boing, 0.3, 0.004), gain(kick, 0.9))


def leap(rng):
    """A bigger one, with the air rushing past."""
    wobble = bounce(0.14, 7, 2)
    whistle = tone(0.5, lambda at: (340 + 1000 * at ** 0.8) * wobble(at), hollow)
    air = band(noise(0.5, rng), lambda at: 500 + 2600 * at, 2)
    air = swell(air, lambda at: math.sin(math.pi * at ** 0.6) ** 2)
    slap = fade(band(noise(0.08, rng), 900, 1.5), 0.06)
    return mix(gain(fade(whistle, 0.5, 0.004), 0.8), gain(air, 1.3), gain(slap, 1.4))


def land(rng):
    """Clack-clack: one skate, then the other."""

    def skate(hz):
        thud = fade(tone(0.12, lambda at: hz * (1 - 0.55 * at)), 0.09)
        clack = fade(band(noise(0.07, rng), 1700, 2.2), 0.035, 0.0005)
        wood = fade(tone(0.06, lambda _: hz * 4.7, hollow), 0.03, 0.0005)
        return mix(gain(thud, 0.5), gain(clack, 2.2), gain(wood, 0.7))

    return mix(skate(150), (gain(skate(185), 0.75), 0.055))


def shot(rng):
    """A cork leaving a toy pistol."""
    pop = tone(0.15, lambda at: 1150 * math.exp(-5 * at) + 190, hollow)
    puff = fade(band(noise(0.09, rng), lambda at: 2800 - 1700 * at, 1.4), 0.05, 0.0005)
    return mix(fade(pop, 0.1, 0.001), gain(puff, 1.1))


def hit(rng):
    """A slap on jelly."""
    slap = fade(band(noise(0.08, rng), 1500, 1.2), 0.035, 0.0005)
    jelly = fade(tone(0.15, lambda at: 420 * (1 - 0.5 * at) * bounce(0.3, 3, 1)(at), rubber), 0.1)
    return mix(gain(slap, 1.7), gain(jelly, 0.5))


def slime_hop(rng):
    """Bloop."""
    blob = tone(0.17, lambda at: 260 + 560 * at ** 1.4, hollow)
    wet = band(noise(0.17, rng), lambda at: 500 + 1300 * at, 7)
    return mix(fade(blob, 0.17, 0.012), gain(fade(wet, 0.1, 0.006), 0.9))


def slime_swell(rng):
    """A balloon blown up far too fast. It strikes when this ends."""
    squeak = tone(0.45, lambda at: 300 + 620 * at ** 1.8 + 34 * math.sin(TAU * 13 * at), rubber)
    breath = band(noise(0.45, rng), lambda at: 700 + 1500 * at, 3)
    both = mix(gain(squeak, 0.55), gain(breath, 0.7))
    return swell(both, lambda at: (0.2 + 0.8 * at) * min(at / 0.05, 1) * min((1 - at) / 0.04, 1))


def slime_pop(rng):
    """The balloon loses, and what was in it lands everywhere."""
    burst = fade(band(noise(0.1, rng), 1900, 0.9), 0.04, 0.0005)
    deflate = tone(0.2, lambda at: 640 * (1 - 0.75 * at), rubber)
    drops = []
    for _ in range(6):
        start = rng.uniform(0.07, 0.24)
        hz = rng.uniform(380, 900)
        drop = fade(tone(0.06, lambda at, hz=hz: hz * (0.7 + 0.8 * at)), 0.045, 0.003)
        drops.append((gain(drop, rng.uniform(0.25, 0.5)), start))
    return mix(gain(burst, 1.8), gain(fade(deflate, 0.14), 0.6), *drops)


def spark(rng):
    """Bzzt."""
    crackle = [s if rng.random() < 0.22 else 0.0 for s in noise(0.24, rng)]
    crackle = band(crackle, lambda at: 3600 - 1600 * at, 1.3)
    arc = tone(0.24, lambda at: 105 + 900 * abs(math.sin(TAU * 7 * at)) * (1 - at), buzz)
    return mix(gain(fade(crackle, 0.2, 0.001), 2.6), gain(fade(arc, 0.17, 0.001), 0.55))


def explosion(rng):
    """KABOOM, with a bit of rubble. Mostly above the deepest bass, which laptops can't play."""
    boom = tone(0.9, lambda at: 58 + 210 * math.exp(-8 * at), hollow)
    blast = band(noise(0.9, rng), lambda at: 1100 - 800 * at, 0.8)
    crack = fade(band(noise(0.12, rng), 1500, 0.8), 0.06, 0.0005)
    rubble = []
    for _ in range(9):
        hz = rng.uniform(500, 1400)
        stone = fade(band(noise(0.05, rng), hz, 6), 0.035, 0.001)
        rubble.append((gain(stone, rng.uniform(0.5, 1.2)), rng.uniform(0.3, 0.78)))
    body = mix(gain(fade(boom, 0.6), 0.8), gain(fade(blast, 0.6), 3.2), gain(crack, 1.3))
    return mix(crunch(body, 1.6), *rubble)


def pickup(rng):
    """Ta-da, on a toy glockenspiel."""
    notes = []
    for step, hz in enumerate([784, 988, 1175, 1568]):
        bell = mix(
            fade(tone(0.32, lambda _: hz, hollow), 0.25),
            gain(fade(tone(0.15, lambda _: hz * 2.76), 0.07), 0.35),
        )
        notes.append((gain(bell, 0.6 if step < 3 else 0.8), 0.065 * step))
    return mix(*notes)


def hurt(rng):
    """A pan to the head, and someone going "ow"."""
    pan = mix(
        *[
            gain(fade(tone(0.3, lambda _, hz=hz: hz), length, 0.001), loud)
            for hz, length, loud in [(410, 0.2, 0.6), (1065, 0.16, 0.35), (1730, 0.1, 0.25)]
        ]
    )
    voice = tone(0.3, lambda at: 300 - 130 * at, buzz)
    vowel = mix(
        band(voice, lambda at: 850 - 480 * at, 5),
        gain(band(voice, lambda at: 1300 - 500 * at, 6), 0.7),
    )
    ow = swell(vowel, lambda at: math.sin(math.pi * min(at * 1.6, 1) ** 0.5) if at < 0.62 else 0)
    thud = fade(tone(0.1, lambda at: 130 - 60 * at), 0.08)
    return mix(pan, gain(ow, 2.6), thud)


def wipeout(rng):
    """Wah, wah, waaah: a trombone with no sympathy."""
    notes = []
    for hz, start, seconds, droop in [
        (311, 0.0, 0.26, 0.0),
        (294, 0.28, 0.26, 0.0),
        (277, 0.56, 0.85, 0.16),
    ]:

        def pitch(at, hz=hz, droop=droop):
            return hz * (1 - droop * at ** 2) * (1 + (0.02 if droop else 0) * math.sin(TAU * 5 * at))

        def mouth(at):
            return 420 + 900 * math.sin(math.pi * at ** 0.6) ** 2

        horn = tone(seconds, pitch, buzz)
        horn = mix(band(horn, mouth, 2.5), gain(muffle(horn, 500), 0.4))
        edges = lambda at: min(at / 0.06, 1) * min((1 - at) / 0.2, 1)
        notes.append((swell(horn, edges), start))
    return mix(*notes)


# How high each may peak. How loud they are in the game is decided in src/sound/clips.rs.
PEAK = 0.8
LOOPS = [roll, wallride]
SOUNDS = LOOPS + [
    jump,
    leap,
    land,
    shot,
    hit,
    slime_hop,
    slime_swell,
    slime_pop,
    spark,
    explosion,
    pickup,
    hurt,
    wipeout,
]


def finish(samples, loops):
    middle = sum(samples) / len(samples)
    samples = [sample - middle for sample in samples]
    if not loops:
        # Never start or stop with a click.
        start, end = int(0.0005 * RATE), int(0.01 * RATE)
        for i in range(start):
            samples[i] *= i / start
        for i in range(end):
            samples[-1 - i] *= i / end
    highest = max(map(abs, samples))
    return [sample * PEAK / highest for sample in samples]


def decibels(level):
    return 20 * math.log10(level)


def main():
    wanted = sys.argv[1:]
    unknown = set(wanted) - {make.__name__ for make in SOUNDS}
    if unknown:
        sys.exit(f"No such sound: {', '.join(sorted(unknown))}")
    OUT.mkdir(parents=True, exist_ok=True)
    for make in SOUNDS:
        name = make.__name__
        if wanted and name not in wanted:
            continue
        samples = finish(make(random.Random(name)), make in LOOPS)
        data = array("h", (round(sample * 32767) for sample in samples))
        if sys.byteorder == "big":
            data.byteswap()
        with wave.open(str(OUT / f"{name}.wav"), "wb") as file:
            file.setnchannels(1)
            file.setsampwidth(2)
            file.setframerate(RATE)
            file.writeframes(data.tobytes())
        average = math.sqrt(sum(sample * sample for sample in samples) / len(samples))
        peak = decibels(max(map(abs, samples)))
        print(f"{name:12} {len(samples) / RATE:5.2f} s {peak:6.1f} dB {decibels(average):6.1f} dB")


if __name__ == "__main__":
    main()
