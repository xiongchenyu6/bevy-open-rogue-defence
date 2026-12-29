"""The air of the six gates. Each is a circle of forty seconds with things that happen once in it, far away."""
from listing import sound
from stuff import *

LONG, OVER, TAIL = 40.0, 2.5, 8.0  # the circle, what crosses at its seam, what may ring on over its end


def gusts(rate, seed, sharp=1.5):
    return sway(LONG, rate, seed, sharp)[: n_of(LONG + OVER + 0.5)]


def wind(gust, seed, deep=(110, 260), bright=(500, 1700), hiss=0.35):
    """Open air on both sides: a body that swells and a hiss that comes only with the gusts."""
    long, sides = len(gust) / SR, []
    for s in range(2):
        g = np.roll(gust, n_of(0.3) * s) * wander(long, 0.9, seed + s, 0.75, 1.0)[: len(gust)]
        body_ = glide(noise(long, seed + 10 + s, -4), deep[0] + (deep[1] - deep[0]) * g, 0.7)
        top = glide(noise(long, seed + 20 + s, -3), bright[0] + (bright[1] - bright[0]) * g, 0.6)
        sides.append(body_ * (0.25 + 0.75 * g) * 2 + top * g**1.4 * hiss * 2)
    middle = noise(long, seed + 30, -6)
    return np.stack(sides, 1) + 0.35 * low(middle * (0.3 + 0.7 * gust), 140)[:, None]


def howl(gust, f, seed, side, q=11):
    """Wind in a gap of the masonry: the gap has a pitch, the wind bends it far and lets it go."""
    long = len(gust) / SR
    n = noise(long, seed, -2)
    bend = f * (0.8 + 0.42 * gust + 0.07 * wander(long, 1.1, seed + 1, -1, 1)[: len(gust)])
    x = glide(glide(n, bend, q), bend, 5) + 0.2 * glide(n, bend * 2.02, q)
    return place(x * gust**2.4 * wander(long, 0.5, seed + 2, 0.2, 1)[: len(gust)], side)


class Air:
    """A bed that crosses into itself, and events whose echoes run over the end."""

    def __init__(self):
        self.bed, self.events = blank(LONG + OVER, True), blank(LONG + TAIL, True)

    def under(self, x, gain, side=0.0):
        """A texture at a loudness (LUFS)."""
        x = place(x, side) if x.ndim == 1 else x
        assert len(x) >= len(self.bed), "the texture is too short"
        self.bed += x[: len(self.bed)] * db(gain - loudness(x))

    def event(self, x, at, side, gain, wet=-6.0, far=6000, kind="valley"):
        """Something that happens at a second, in the distance; `gain` is its loudest moment (LUFS)."""
        x = low(high(x, 60), far, 1)
        lay(self.events, within(place(x * db(gain - momentary(x)), side), kind, wet), at)

    def done(self):
        x = seamless(self.bed, LONG, OVER) + wrap(self.events, LONG)
        x = np.roll(x, -int(np.argmin(uniform_filter1d(np.abs(x).sum(1), n_of(0.004)))), 0)  # it begins where it is quietest
        return around(x, lambda y: low(y, 13000))


def woven(names, seed, speed=1.0, over=2.0):
    return weave(names, LONG + OVER + 0.2, seed, speed, over, True)


def bird(name, start, end, speed=1.0, below=1500):
    return high(clip(name, start, end, speed, a=0.05, b=0.15), below)


@sound("places/dawn_pass", loop=True)
def dawn_pass(n):
    """High in the mountains at sunrise: a wide wind, the first birds, and the fire bowl beside the gate."""
    a, g = Air(), gusts(0.16, 21000)
    a.under(wind(g, 21010, (120, 300), (600, 2100), 0.4), -21)
    a.under(woven((151853, 386574), 21020), -29)
    a.under(howl(g, 349, 21030, -0.6), -36)
    fire = band(woven((370938, 87168), 21040), 120, 7000)
    a.under(fire * [0.45, 1.0], -29)
    flap = np.clip(0.5 + 0.5 * low(noise(LONG + OVER, 21050), 9)[: n_of(LONG + OVER)] / 0.02, 0.1, 1.7)
    a.under(band(noise(LONG + OVER, 21051, -5), 60, 380) * flap, -30, 0.45)
    for name, start, end, speed, at, side, gain in ((164483, 1.6, 4.2, 0.9, 3.0, -0.7, -33), (351649, 0.8, 4.6, 0.85, 11.5, 0.6, -36), (434024, 0.2, 3.4, 0.9, 18.0, -0.3, -35), (164483, 1.6, 4.2, 1.02, 25.5, 0.8, -37), (434024, 8.0, 12.0, 0.95, 31.0, -0.8, -36)):
        a.event(bird(name, start, end, speed), at, side, gain, -3)
    a.event(band(clip("yell-RavenBlackSandBasin", 0.0, 3.0, 0.9, a=0.05, b=0.4), 300, 4000), 21.8, 0.4, -37, 0, 2500)
    for k, at in enumerate((7.5, 15.4, 28.7, 36.8)):  # the banner on the wall
        a.event(band(onset(clip((244977, 244979, 244976, 244979)[k], speed=0.75)), 60, 2500), at, 0.65, -36 - k % 2, -12, 2500, "road")
    a.event(low(rubble(1.0, 7, 21060, curve([(0, 1), (1.0, 0.1)])), 3000), 33.6, -0.75, -39, 0, 3500)
    return a.done()


@sound("places/tidal_causeway", loop=True)
def tidal_causeway(n):
    """The sea on both sides of the road: swell, water that runs off the stones, gulls, a ship's timber."""
    a, g = Air(), gusts(0.14, 21100)
    a.under(low(woven((425073, 425072, 425074), 21110, 0.9, 4.0), 5000, 1), -21)
    a.under(woven((333923,), 21120, 0.9, 4.0), -26)
    a.under(wind(g, 21130, (110, 240), (500, 1600), 0.3), -26)
    for start, at, side, speed, gain in ((0.2, 4.0, -0.7, 0.95, -33), (3.0, 13.0, 0.5, 0.9, -36), (0.6, 22.5, 0.8, 1.0, -34), (2.2, 33.5, -0.4, 0.88, -36)):
        a.event(high(clip(166703, start, start + 3.6, speed, a=0.2, b=1.0), 700), at, side, gain, -2, 4500)
    for k, at in enumerate((9.2, 27.0)):  # a barge at its rope
        a.event(band(clip(402464, 0.2 + k, 1.8 + k, 0.55), 120, 2000), at, (0.6, -0.6)[k], -37, -6, 1800)
    for k, at in enumerate((1.5, 8.0, 17.0, 24.6, 30.2, 37.5)):  # it slaps against the wall
        a.event(splash(k, 0.9, 0.7 + 0.05 * k, 120), at, (-0.8, 0.7, 0.3, -0.5, 0.8, -0.2)[k], -34 - k % 3, -8, 3500)
    a.event(mix((bronze(float(hz(62)), 3.0, 21140, 0.6), 0, 0), (bronze(float(hz(62)), 2.6, 21141, 0.5), 1.3, -4)), 19.4, -0.85, -38, 2, 1500)  # a buoy
    return a.done()


@sound("places/ember_foundry", loop=True)
def ember_foundry(n):
    """The furnaces never go out: a roar behind walls, slag that boils, hammers in the next hall, steam."""
    a, g = Air(), gusts(0.3, 21200, 1.0)
    a.under(low(woven((395883, 387924), 21210, 0.75, 3.0), 1400) * (0.6 + 0.4 * g[: n_of(LONG + OVER + 0.2)])[:, None], -21)
    a.under(np.stack([band(noise(LONG + OVER, 21220 + s, -6), 34, 130) for s in range(2)], 1), -25)
    a.under(band(woven((418274, 370938), 21230, 0.85), 400, 6000), -33)
    boil = lambda q: low(drop(q, q.uniform(0.22, 0.42)), 1400) * q.uniform(0.2, 1)
    for k, side in enumerate((-0.6, 0.55)):
        a.under(grains(LONG + OVER, 3.0, 21240 + k, boil), -32, side)
    for k, (at, side) in enumerate(((3.0, -0.7), (12.6, 0.6), (24.2, -0.5), (33.8, 0.75))):  # the smiths next door
        x = blank(3.0)
        for j in range((5, 4, 6, 4)[k]):
            lay(x, even(low(tap("Anvil_Hit1_v3_rr1_Mid" if j % 2 else "Anvil_Hit1_v2_rr1_Mid", 0.8, 0.16, 0.86 + 0.05 * (k % 2)), 5000)), 0.46 * j, -3 * (j % 2))
        a.event(x, at, side, -36 - k % 2, 3, 2400)
    for k, at in enumerate((9.0, 20.6, 38.0)):
        a.event(high(clip(334674, 0.3, 3.0, 0.8, a=0.2, b=1.5), 900), at, (0.8, -0.8, 0.2)[k], -38, -4, 5000)
    for k, at in enumerate((17.0, 30.0)):
        links = shape(band(weave((340534, 386172), 2.4, 21260 + k, 0.6, 0.05), 200, 3500), [(0, 0), (0.3, 1), (2.3, 0)])
        a.event(links, at, (0.4, -0.7)[k], -38, -2, 2600)
    a.event(mix((tap(BIG[3], 1.2, 0.3, 0.5, 30, 500), 0, 0), (tap(386196, 1.0, 0.2, 0.45, 100, 1500), 0, -6)), 7.0, 0.3, -34, 2, 900)  # the big press
    a.event(mix((tap(BIG[4], 1.2, 0.3, 0.5, 30, 500), 0, 0), (tap(386196, 1.0, 0.2, 0.45, 100, 1500), 0, -6)), 27.4, 0.3, -35, 2, 900)
    return a.done()


@sound("places/frozen_bridge", loop=True)
def frozen_bridge(n):
    """A bridge over nothing: thin wind that finds every gap, snow that drifts, ice that works below."""
    a, g = Air(), gusts(0.2, 21300, 1.3)
    a.under(wind(g, 21310, (200, 420), (1100, 3600), 0.7), -22)
    a.under(woven((407024, 407011), 21320, 0.9, 2.5), -28)
    a.under(howl(g, 587, 21330, -0.7, 14), -33)
    a.under(howl(np.roll(g, n_of(1.7)), 440, 21340, 0.7, 13), -33)
    a.under(howl(np.roll(g, n_of(5.0)), 784, 21350, 0.1, 16), -38)
    snow = np.stack([band(noise(LONG + OVER, 21360 + s, 0), 3500, 9000) * np.roll(g, n_of(0.4 * s))[: n_of(LONG + OVER)] ** 2 for s in range(2)], 1)
    a.under(snow, -36)
    r = dice(21370)
    for k, (at, speed, side, gain) in enumerate(((2.6, 0.4, 0.7, -33), (10.0, 0.3, -0.6, -32), (16.3, 0.5, 0.2, -36), (21.7, 0.33, -0.8, -34), (29.5, 0.42, 0.5, -33), (36.4, 0.28, -0.2, -34))):
        crack = mix((high(event(342546, k, 0.5, speed), 80), 0, 0), (grains(0.8, 14, 21380 + k, lambda q: ice(q, speed=q.uniform(0.5, 0.9)) * q.uniform(0.1, 0.6), curve([(0, 1), (0.8, 0)])), 0.05, -8))
        a.event(crack, at, side, gain, 1, 3500)
    for k, at in enumerate((13.4, 32.6)):  # the deck
        a.event(band(clip(127555, speed=(0.45, 0.5)[k], a=0.2, b=0.5), 90, 1800), at, (0.4, -0.4)[k], -37, -3, 1600)
    for k in range(4):  # icicles
        a.event(ring([(r.uniform(2300, 3800) * f, 0.12 / f, -4 * i) for i, f in enumerate((1, 1.52, 2.4))], 0.6, 21390 + k), 5.5 + 9.3 * k + r.uniform(0, 2), r.uniform(-0.8, 0.8), -45, 0, 7000)
    return a.done()


@sound("places/green_cloister", loop=True)
def green_cloister(n):
    """A garden that has taken back its cloister: water in a basin, leaves, bees, and birds that answer each other."""
    a, g = Air(), gusts(0.15, 21400)
    a.under(band(woven(("433589_jackthemurray_stream-river-water-up-close",), 21410, 0.95, 3.0), 250, 7000) * [1.0, 0.55], -26)
    a.under(wind(g * 0.8, 21420, (140, 300), (900, 2600), 0.5), -27)
    leaves = band(woven((390849,), 21430, 0.8, 1.5), 700, 6500)
    leaves = compress(leaves * db(-20 - loudness(leaves)), -16, 4, 0.0005, 0.06)
    a.under(leaves * (0.2 + g[: len(leaves)] ** 1.4)[:, None], -34)
    a.under(high(woven((223127, 182500), 21440, 0.95, 3.0), 1500), -34)
    for k, (at, side) in enumerate(((5.0, 0.7), (19.0, -0.5), (30.0, 0.4))):  # bees that pass
        flight = np.interp(np.arange(n_of(4.0)) / SR, [0, 1.6, 4.0], [0.92, 1.05, 0.88])
        x = band(tape(clip(345793, 0.4 + k, 5.4 + k), flight), 180, 3500)
        a.event(shape(x, [(0, 0), (1.6, 1), (3.8, 0)]), at, side, -36, -14, 3500, "road")
    for name, start, end, speed, at, side, gain in ((434024, 1.0, 6.0, 1.0, 1.0, -0.7, -33), (164483, 1.6, 4.2, 0.95, 8.6, 0.8, -35), (434024, 9.0, 14.0, 1.05, 14.5, 0.5, -34), (148155, 0.2, 3.0, 0.9, 23.0, -0.8, -35), (434024, 15.0, 19.0, 0.97, 27.0, -0.2, -34), (351649, 0.8, 5.0, 0.95, 34.5, 0.7, -37)):
        a.event(bird(name, start, end, speed), at, side, gain, -5)
    for k, m in enumerate((74, 69, 78)):  # wooden and metal chimes in a tree
        a.event(mix((handbell(m, 2.4, 0.7), 0, 0), (tap(KNOCKS[k], 0.2, 0.04, 0.9, 200), 0, -7)), (11.6, 12.3, 32.2)[k], -0.55, -40, -1, 4000)
    return a.done()


@sound("places/rift_citadel", loop=True)
def rift_citadel(n):
    """The rift itself: a tone that is more felt than heard, stones that float and touch, wind that seems to speak."""
    a, g = Air(), gusts(0.13, 21500)
    t = np.arange(n_of(LONG + OVER)) / SR
    for k, (f, gain, side) in enumerate(((55.0, -25, -0.2), (55.35, -25, 0.2), (82.6, -31, 0.5), (110.4, -34, -0.5), (164.9, -40, 0.1))):
        turn = round(f * LONG) / LONG  # whole periods in the circle
        a.under(tone(turn, LONG + OVER) * (0.7 + 0.3 * np.sin(2 * np.pi * (2 + k) / LONG * t)), gain, side)
    a.under(np.stack([band(noise(LONG + OVER, 21510 + s, -6), 40, 190) for s in range(2)], 1) * (0.5 + 0.5 * g[: n_of(LONG + OVER)])[:, None], -24)
    a.under(wind(g, 21520, (130, 300), (500, 1500), 0.25), -28)
    whisper = band(woven((193811,), 21530, 0.62, 3.0), 350, 3800)
    a.under(within(whisper, "valley", -2, 2.0)[: len(whisper)] * (0.1 + g[: len(whisper)] ** 2)[:, None], -35)
    a.under(howl(g, 262, 21540, -0.7), -35)
    a.under(howl(np.roll(g, n_of(2.6)), 277, 21550, 0.7), -35)
    for k, (at, side) in enumerate(((3.6, 0.7), (14.0, -0.6), (25.2, 0.3), (35.0, -0.8))):
        rub = band(clip(390858, speed=(0.3, 0.36, 0.28, 0.34)[k], a=0.3, b=0.8), 60, 1500)
        a.event(mix((rub, 0, 0), (tap(369981, 0.8, 0.14, 0.4, 45, 1500), len(rub) / SR * 0.7, 0)), at, side, -34, 1, 1400)
    for k, (m, at) in enumerate(((50, 8.0), (51, 19.5), (45, 30.0))):
        a.event(shape(tape(ghost(m + 12, 3.8, 21560 + k), 0.5), [(0, 0), (2.4, 1), (6.0, 0)]), at, (0.5, -0.5, 0.1)[k], -37, 3, 1600)
    return a.done()
