"""Draws the little films of fire, dust and water, frame by frame, and the figures of numbers, on one sheet.

python tools/fx/books.py <sheet.webp> [preview.jpg] [clip ...]     named clips are drawn again on the sheet that is there

Balls of fire are heaps of balls that melt into each other, with lumps on them, seen from the game's camera
and lit by its sun; dust, water and flames are laid down stroke by stroke. Red: sunlight, green:
skylight, blue: heat, or foam on water, alpha: cover; the first three as square roots. The places of the clips are those
of `BOOKS` in assets/shaders/fx.wgsl.
"""
import sys
from itertools import chain
from multiprocessing import Pool

import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import gaussian_filter, map_coordinates, zoom

RIGHT = np.array([0.8660254, 0.0, -0.5], np.float32)
UP = np.array([-0.3345653, 0.7431448, -0.579484], np.float32)
LOOK = np.array([-0.3715724, -0.6691306, -0.6435823], np.float32)
SUN = np.array([0.6155, 0.5956, 0.5162], np.float32)
SUN /= np.linalg.norm(SUN)
WIDE = 2048
FINE = 2  # rays across a pixel
G = 9.8

# clip: x, y on the sheet, frames, pixels, metres across, height of its middle
CLIPS = {
    "burst": (0, 0, 32, 256, 3.0, 0.75),
    "splash": (0, 1024, 16, 256, 2.6, 0.62),
    "puff": (0, 1536, 32, 128, 1.7, 0.40),
    "fire": (1024, 1536, 32, 128, 1.6, 0.62),
    "wisp": (0, 2048, 32, 128, 1.8, 0.80),
}


def lumps(seed):
    """Noise that repeats every 32 units, -1..1."""
    rng = np.random.default_rng(seed)
    n = zoom(rng.standard_normal((32, 32, 32)), 2, order=3, mode="grid-wrap", grid_mode=True)
    n = gaussian_filter(n, 1.0, mode="wrap")
    return (n / np.abs(n).max() * 1.6).clip(-1, 1).astype(np.float32)


NOISE = lumps(5)


def noise(p, scale):
    return map_coordinates(NOISE, np.moveaxis(p * scale * 2, -1, 0) % 64, order=1, mode="grid-wrap")


def ease(a, b, x):
    x = np.clip((x - a) / (b - a), 0, 1)
    return x * x * (3 - 2 * x)


def dome(n, seed, low=0.0):
    """Directions spread evenly over the upper half of a ball."""
    rng = np.random.default_rng(seed)
    y = low + (1 - low) * (np.arange(n) + 0.5) / n
    a = np.arange(n) * 2.39996 + rng.uniform(-0.3, 0.3, n)
    r = np.sqrt(1 - y * y)
    return np.stack([np.cos(a) * r, y, np.sin(a) * r], -1), rng


class Heap:
    """Balls at one moment, and what their surface is like."""

    def __init__(self, at, size, melt=0.05, bumpy=0.10, scale=4.0, stretch=1.0, drift=(0, 0, 0), gone=0.0, glow=None, thick=0.0):
        keep = size > 0.004
        self.at, self.size = at[keep].astype(np.float32), size[keep].astype(np.float32)
        self.melt, self.bumpy, self.scale, self.stretch, self.drift, self.gone, self.glow, self.thick = melt, bumpy, scale, stretch, np.array(drift, np.float32), gone, glow, thick

    def bump(self, p):
        """Round lumps with sharp folds between them, like cauliflower; 0 in the folds."""
        q = p / self.stretch + self.drift
        # the lumps themselves are bent, or they look like a pattern
        q = q + 0.10 * np.stack([noise(q + k * 5.7, self.scale * 0.8) for k in range(3)], -1)
        big = np.sqrt(np.abs(noise(q, self.scale)))
        mid = np.sqrt(np.abs(noise(q + 7.3, self.scale * 2.2)))
        fine = np.sqrt(np.abs(noise(q + 3.9, self.scale * 4.6)))
        return big * 0.62 + mid * 0.27 * (0.4 + big) + fine * 0.13 * (0.4 + mid)

    def far(self, p, fine=True):
        near = np.stack([np.linalg.norm(p - c, axis=-1) - r for c, r in zip(self.at, self.size)], -1)
        low = near.min(-1)
        d = low - self.melt * np.log(np.exp(-(near - low[..., None]) / self.melt).sum(-1))
        if fine:
            d = d - self.bumpy * (self.bump(p) - 0.35)
            if self.gone:
                q = p / self.stretch
                hole = noise(q + 3.1, self.scale * 0.9) * 0.6 + noise(q + 1.7, self.scale * 2.4) * 0.4
                d = d + self.gone * (0.42 + hole)
        return d


def burst(t):
    n = 46
    way, rng = dome(n, 2, -0.12)
    reach = rng.uniform(0.25, 1.10, n) * (1 - 0.30 * way[:, 1])
    open_ = 1 - np.exp(-6.0 * t)
    at = way * (reach * open_)[:, None] + [0, 0.30, 0]
    at[:, 1] += 0.60 * t**1.6
    size = rng.uniform(0.15, 0.34, n) * (0.40 + 0.85 * (1 - np.exp(-9 * t))) * (1 - 0.45 * ease(0.45, 1.0, t))
    young = 1 - ease(0.10, 0.78, t)

    def heat(p, bump, clear):
        """Pale on the lumps in the middle of the ball, orange between them and red at its rim; when it goes out the folds still glow."""
        rim = np.hypot(p @ RIGHT, (p - [0, 0.30 + 0.60 * t**1.6, 0]) @ UP) / (0.30 + 0.78 * open_)
        fold = 1 - ease(0.10, 0.62, bump + 0.25 * noise(p, 2.0))
        lump = ease(0.18, 0.72, bump + 0.35 * noise(p + 2, 1.6))
        return young**0.7 * (1.12 - 0.72 * np.clip(rim, 0, 1.2) ** 2) * (0.40 + 0.60 * clear) * (0.40 + 0.62 * lump) + 0.45 * fold * young**0.35 * ease(0.25, 0.55, t)

    return Heap(at, size, 0.045, 0.16 + 0.10 * open_, 3.4, 0.45 + 0.75 * open_, gone=0.62 * ease(0.30, 1.0, t) ** 1.3, glow=heat)


def wisp(t):
    at, size = [], []
    for arm in range(3):
        for k in range(16):
            u = t * 1.35 - k * 0.028
            if not 0 < u < 1:
                continue
            a = arm * 2.0944 + u * 7.5
            r = 0.66 * (1 - u) ** 0.8 + 0.03
            at.append([np.cos(a) * r, 0.12 + 1.25 * u**1.2, np.sin(a) * r])
            size.append(0.10 * (1 - k / 16) ** 0.8 * ease(0, 0.12, u) * (1 - ease(0.8, 1.0, u)))
    if not at:
        at, size = [[0, 0, 0]], [0.0]
    return Heap(np.array(at), np.array(size), 0.03, 0.12, 5.0, drift=(0, -t * 1.5, 0), thick=7.0)


def crown(frames, pixels, across, middle):
    """A splash, laid down stroke by stroke from the back to the front: tongues of water that bend outwards, break into
    drops and fall, pale where they are thin and white along their edges, and foam that runs ahead of them on the ground."""
    n = pixels * 2
    rng = np.random.default_rng(3)
    c = ((np.arange(n) + 0.5) / n * 2 - 1).astype(np.float32) * across / 2
    high, side = np.meshgrid(-c, c, indexing="ij")
    ground = side[..., None] * RIGHT + high[..., None] * UP + np.array([0, middle, 0], np.float32)
    ground = ground - LOOK * (ground[..., 1] / LOOK[1])[..., None]
    far = np.hypot(ground[..., 0], ground[..., 2])
    # where to, how fast up and outwards, how broad, where on its way it begins
    strokes = []
    for count, up, out, broad, tail in ((13, (2.9, 4.4), (0.9, 1.8), (0.15, 0.23), 0.0), (5, (3.6, 4.6), (0.1, 0.5), (0.16, 0.22), 0.0), (8, (1.5, 2.3), (1.7, 2.7), (0.10, 0.15), 0.0), (60, (2.4, 5.6), (0.5, 2.8), (0.022, 0.055), 0.97)):
        for i in range(count):
            strokes.append(((i + rng.uniform(-0.35, 0.35)) / count * 2 * np.pi, rng.uniform(*up), rng.uniform(*out), rng.uniform(*broad), tail, rng.uniform(0, 30)))
    strokes.sort(key=lambda k: -(np.cos(k[0]) * LOOK[0] + np.sin(k[0]) * LOOK[2]))
    films = []
    for i in range(frames):
        t = (i + 0.6) / frames
        s = 0.03 + 0.55 * t
        fall = 8.4 * s * s
        px = np.zeros((n, n, 4), np.float32)

        def lay(red, green, blue, cover):
            px[:] = px * (1 - cover[..., None]) + np.stack([red * cover, green * cover, blue * cover, cover], -1)

        front, late = 0.20 + 1.35 * s, ease(0.25, 1.0, t)
        torn = noise(ground, 3.0) * 0.6 + noise(ground + 4, 8.0) * 0.4
        inside = ease(front, front - 0.12, far + torn * 0.16) * (1 - ease(0.35, 0.85, t + torn * 0.35))
        lay(0.22 + 0.3 * ease(-0.1, 0.3, torn), 0.45, 0.45 * ease(0.16, 0.26, np.abs(noise(ground + 8, 5.0))), inside * 0.8)
        gaps = ease(-0.30, 0.30, noise(ground / np.maximum(far, 0.05)[..., None], 1.6))
        rim = 1 - np.abs(far + torn * 0.14 - front) / (0.05 + 0.10 * (1 - gaps))
        # foam is a net of bubbles
        lace = np.abs(noise(ground + 6, 6.0)) * 0.55 + np.abs(noise(ground + 2, 12.0)) * 0.45
        lay(0.45 + torn * 0.5, 0.62 + torn * 0.3, 0.8, ease(0.0, 0.25, rim - late * (0.05 + 1.2 * gaps) - ease(0.05, 0.9, t) * 2.6 * lace) * (1 - ease(0.7, 1.0, t)))
        w = np.linspace(0, 1, 30)
        for turn, up, out, broad, tail, own in strokes:
            at = tail + (1 - tail) * w
            fast = 0.10 + 0.90 * at
            reach = 0.20 + 0.35 * s + 1.35 * out * fast**2 * s
            y = up * fast * s - fall
            wide = broad * np.minimum(s / 0.10, 1) * (1 - 0.35 * t)
            if tail == 0:
                # broad at its foot and round at its end, and in the air it falls apart into drops
                whole = 1.20 - 0.72 * ease(0.0, 0.80, at) + 0.22 * np.exp(-(((at - 0.91) / 0.09) ** 2))
                drop = np.sqrt(np.clip(np.sin(np.pi * (at * 4.3 + own)) ** 2 - 0.30, 0, 1))
                wide = wide * (whole + (drop * (0.55 + 0.7 * at) - whole) * late) * (1 - ease(0.72, 1.02, t))
            else:
                wide = wide * (0.25 + 0.75 * w)
            x = np.cos(turn) * reach * RIGHT[0] + np.sin(turn) * reach * RIGHT[2] + y * RIGHT[1]
            v = np.cos(turn) * reach * UP[0] + np.sin(turn) * reach * UP[2] + (y - middle) * UP[1]
            on = (y > -0.03) & (wide > 0.004)
            if on.sum() < 2:
                continue
            m = float(wide.max()) + 0.02
            box = (side > x[on].min() - m) & (side < x[on].max() + m) & (high > v[on].min() - m) & (high < v[on].max() + m)
            rows, cols = np.where(box.any(1))[0], np.where(box.any(0))[0]
            if len(rows) == 0 or len(cols) == 0:
                continue
            cut = np.s_[rows[0] : rows[-1] + 1, cols[0] : cols[-1] + 1]
            sx, sy = side[cut], high[cut]
            deep, place, across_ = np.full(sx.shape, -9.0), np.zeros(sx.shape), np.zeros(sx.shape)
            for k in range(len(w) - 1):
                if not (on[k] and on[k + 1]):
                    continue
                dx, dy = x[k + 1] - x[k], v[k + 1] - v[k]
                long = max(dx * dx + dy * dy, 1e-8)
                f = np.clip(((sx - x[k]) * dx + (sy - v[k]) * dy) / long, 0, 1)
                ox, oy = sx - x[k] - f * dx, sy - v[k] - f * dy
                thick = np.maximum(wide[k] + f * (wide[k + 1] - wide[k]), 0.004)
                d = np.hypot(ox, oy)
                more = (thick - d) > deep
                deep = np.where(more, thick - d, deep)
                place = np.where(more, at[k] + f * (at[k + 1] - at[k]), place)
                across_ = np.where(more, d / thick * np.sign(ox * dy - oy * dx), across_)
            cover = np.clip(deep / (across / n) + 0.5, 0, 1)
            streak = noise(np.stack([across_ * 0.5 + own, place * 0.8, np.full_like(place, own)], -1), 2.6)
            edge = ease(0.62, 0.92, np.abs(across_))
            head = ease(0.35, 0.80, place)
            foam = np.clip(edge * 0.62 * head + ease(0.88, 1.05, place) * 0.45 + ease(0.20, 0.36, streak) * 0.35 * head, 0, 1)
            light = 0.10 + 0.40 * place + 0.24 * (1 - across_**2) * head
            full = [np.zeros((n, n), np.float32) for _ in range(4)]
            for whole, part in zip(full, (light, 0.35 + 0.55 * place, foam, cover)):
                whole[cut] = part
            lay(*full)
        films.append(px.reshape(pixels, 2, pixels, 2, 4).mean((1, 3)))
    return films


def cloud(frames, pixels, across, middle):
    """Dust: round lobes one before the other, each light above and in shade below, that swell and drift apart
    until they are eaten away from within and only wisps are left."""
    n = pixels * 2
    rng = np.random.default_rng(14)
    c = ((np.arange(n) + 0.5) / n * 2 - 1).astype(np.float32) * across / 2
    high, side = np.meshgrid(-c + middle, c, indexing="ij")
    # where to, how big, when
    lobes = [(np.cos(a) * far, 0.10 + 0.42 * rise, big, own) for a, far, rise, big, own in zip(np.arange(17) * 2.39996, rng.uniform(0.10, 0.52, 17), rng.uniform(0, 1, 17) ** 1.5, rng.uniform(0.13, 0.25, 17), rng.uniform(0, 30, 17))]
    lobes.sort(key=lambda k: -k[1])
    films = []
    for i in range(frames):
        t = ((i + 0.6) / frames) ** 1.25
        open_, gone = 1 - np.exp(-5.0 * t), ease(0.30, 1.15, t)
        px = np.zeros((n, n, 4), np.float32)
        for x, y, big, own in lobes:
            size = big * (0.45 + 0.75 * open_)
            dx, dy = side - x * open_, high - (y * (0.35 + 0.65 * open_) + 0.16 * t)
            p = np.stack([dx + own, dy - 0.25 * t, np.full_like(dx, own + 0.35 * t)], -1)
            curl = noise(p, 3.4) * 0.45 + noise(p + 6, 7.5) * 0.45 + noise(p + 3, 16.0) * 0.30
            deep = 1 - np.hypot(dx, dy * 1.12) / size + curl * 0.95
            worn = noise(p + 11, 4.2) * 0.6 + noise(p + 2, 10.0) * 0.4
            cover = ease(0.02, 0.16, deep) * ease(gone * 1.7 - 0.62, gone * 1.7 - 0.44, 0.9 * worn + 0.45 * np.clip(deep, 0, 1) + 0.25)
            # three tones with an edge between them, as a brush leaves them
            lit = (dy * 0.80 + dx * 0.45) / size + curl * 1.1
            sun = 0.10 + 0.40 * ease(-0.22, 0.02, lit) + 0.50 * ease(0.34, 0.60, lit)
            sky = 0.40 + 0.50 * ease(-0.8, 0.7, dy / size + curl * 0.5)
            thin = cover * (0.96 - 0.30 * gone)
            px = px * (1 - thin[..., None]) + np.stack([sun * thin, sky * thin, sun * 0, thin], -1)
        films.append(px.reshape(pixels, 2, pixels, 2, 4).mean((1, 3)))
    return films


def flames(frames, pixels, across, middle):
    """Tongues of fire: drops of heat that rise, grow thin and go out, over and over, so that the end meets the beginning.
    Bright at the root, red at the tips, round below: it burns on a torch as well as on the ground."""
    n = pixels * 2
    rng = np.random.default_rng(23)
    y, x = np.meshgrid(np.arange(n), np.arange(n), indexing="ij")
    # drawn for a flame of 1.2 m
    side, high = (x + 0.5 - n / 2) * 1.2 / n, (n / 2 - y - 0.5) * 1.2 / n + 0.50
    # when, where, how big, how it swings; the tongue in the middle is the tallest
    drops = []
    for i in range(26):
        at = rng.uniform(-0.21, 0.21)
        drops.append((i / 26 + rng.uniform(-0.02, 0.02), at, (1.14 - 2.2 * abs(at)) * rng.uniform(0.66, 1.0), rng.uniform(0, 1)))
    films = []
    for i in range(frames):
        t = i / frames
        turn = 2 * np.pi * t
        p = np.stack([side, high + 0.16 * np.sin(turn), np.full_like(side, 0.16 * np.cos(turn))], -1).astype(np.float32)
        free = np.clip(high * 1.5, 0.12, 1)
        across_ = side + free * (noise(p, 3.2) * 0.095 + noise(p + 5, 8.0) * 0.035)
        up = high + free * noise(p + 9, 5.0) * 0.06
        # the bed that joins them
        field = 0.85 * np.exp(-((across_ / 0.21) ** 2) - ((up - 0.13) / 0.085) ** 2)
        for start, at, big, way in drops:
            age = (t + start) % 1
            size = 0.098 * big**0.4 * (1 - age) ** 0.8 * min(1.0, 0.5 + age * 5)
            dx = across_ - at * (1 - 0.45 * age) - 0.085 * age * np.sin(2 * np.pi * (way + age * 1.2))
            dy = (up - 0.12 - 0.92 * big * age**1.2) / size
            # a drop with a long point
            thin = 1 - 0.72 * np.clip(dy / 3.4, 0, 1)
            field += np.exp(-1.6 * ((dx / (size * thin)) ** 2 + (dy / np.where(dy > 0, 3.2, 1.0)) ** 2))
        # white only at the root of the tongues
        heat = (0.56 * ease(0.12, 1.0, field) + 0.46 * ease(1.1, 2.7, field)) * (1 - 0.66 * np.clip(high / 0.80, 0, 1) ** 0.9)
        heat = zoom(heat, 0.5, order=1, grid_mode=True, mode="nearest")
        px = np.zeros((pixels, pixels, 4), np.float32)
        px[..., 2], px[..., 3] = heat, ease(0.04, 0.22, heat)
        films.append(px)
    return films


def film(job):
    name, i = job
    _, _, frames, pixels, across, middle = CLIPS[name]
    # the first moments are the fastest
    t = ((i + 0.6) / frames) ** (1.0 if name == "wisp" else 1.25)
    heap = globals()[name](t)
    n = pixels * FINE
    picture = np.zeros((n, n, 4), np.float32)
    if len(heap.size) == 0:
        return name, i, picture[::FINE, ::FINE]
    c = ((np.arange(n) + 0.5) / n * 2 - 1).astype(np.float32) * across / 2
    v, u = np.meshgrid(-c, c, indexing="ij")
    start = u[..., None] * RIGHT + v[..., None] * UP + np.array([0, middle, 0], np.float32) - LOOK * across
    depth = np.zeros((n, n), np.float32)
    live = np.ones((n, n), bool)
    hit = np.zeros((n, n), bool)
    for _ in range(90):
        if not live.any():
            break
        p = start[live] + depth[live][:, None] * LOOK
        d = heap.far(p)
        there = d < 0.006
        ids = np.argwhere(live)
        hit[tuple(ids[there].T)] = True
        depth[live] += np.maximum(d, 0.006) * 0.62
        stop = there | (depth[live] > across * 2)
        live[tuple(ids[stop].T)] = False
    if heap.thick:
        # fire has no skin: what counts is how much of it lies behind each other
        ids = np.argwhere(hit)
        p = start[hit] + depth[hit][:, None] * LOOK
        deep = np.zeros(len(p), np.float32)
        step = 0.035
        for k in range(26):
            deep += np.maximum(-heap.far(p + LOOK * step * (k + 0.5)), 0) * step
        heat = 1 - np.exp(-deep * heap.thick * 14)
        px = np.zeros((len(p), 4), np.float32)
        px[:, 2], px[:, 3] = heat, np.clip(heat * 5, 0, 1)
        picture[tuple(ids.T)] = px
    elif hit.any():
        ids = np.argwhere(hit)
        p = start[hit] + depth[hit][:, None] * LOOK
        e = 0.02
        g = np.stack([heap.far(p + np.eye(3, dtype=np.float32)[k] * e) - heap.far(p - np.eye(3, dtype=np.float32)[k] * e) for k in range(3)], -1)
        g /= np.maximum(np.linalg.norm(g, axis=-1, keepdims=True), 1e-5)
        sun = np.clip(g @ SUN * 0.80 + 0.20, 0, 1)
        clear = np.ones(len(p), np.float32)
        for k in range(1, 9):
            clear = np.minimum(clear, 0.5 + 0.5 * np.clip(heap.far(p + g * 0.03 + SUN * 0.07 * k, k < 4) / (0.035 * k), -1, 1))
        open_ = np.ones(len(p), np.float32)
        for k in range(1, 5):
            open_ -= np.clip(0.08 * k - heap.far(p + g * 0.08 * k, False), 0, 1) * (2.2 / 2**k)
        open_ = np.clip(open_, 0.12, 1)
        px = np.zeros((len(p), 4), np.float32)
        px[:, 0] = np.clip(sun * clear, 0, 1.4)
        px[:, 1] = open_ * (0.62 + 0.38 * g[:, 1])
        if heap.glow:
            px[:, 2] = np.clip(heap.glow(p, heap.bump(p), open_), 0, 1.3)
        # the rim is thin
        px[:, 3] = ease(0.02, 0.42, -(g @ LOOK)) * 0.55 + 0.45
        picture[tuple(ids.T)] = px
    small = picture.reshape(pixels, FINE, pixels, FINE, 4).mean((1, 3))
    return name, i, small


def figures(sheet):
    """`FIGURES`, 64 pixels each, from (1024, 2048) to the right. Red: the figure, alpha: with its outline."""
    fine = 4
    font = ImageFont.truetype(FONT, 50 * fine)
    for i, figure in enumerate(FIGURES):
        layers = []
        for stroke in (1.6, 6.5):
            cell = Image.new("L", (64 * fine, 64 * fine))
            # letters stand on the line of the digits
            high = sum(font.getbbox("0", anchor="ls")[1::2]) / 2
            ImageDraw.Draw(cell).text((32 * fine, 32 * fine - high), figure, 255, font, anchor="ms", stroke_width=round(stroke * fine))
            layers.append(np.asarray(cell.resize((64, 64), Image.Resampling.BOX), np.float32) / 255)
        px = sheet[2048:2112, 1024 + i * 64 : 1088 + i * 64]
        px[..., 0], px[..., 1:3], px[..., 3] = layers[0], 0, layers[1]


FONT = "assets/fonts/title.ttf"
FIGURES = "0123456789.km"  # as in src/game/fx/numbers.rs
TALL = 2560


def main():
    names = sys.argv[3:] or [*CLIPS, "figures"]
    sheet = np.zeros((TALL, WIDE, 4), np.float32)
    if sys.argv[3:]:
        sheet[:] = np.asarray(Image.open(sys.argv[1]), np.float32) / 255
        sheet[..., :3] **= 2
    if "figures" in names:
        figures(sheet)
        names.remove("figures")
    flat = {"fire": flames, "splash": crown, "puff": cloud}
    flows = [(n, i, px) for n in names if n in flat for i, px in enumerate(flat[n](*CLIPS[n][2:]))]
    with Pool(8) as pool:
        for name, i, px in chain(flows, pool.imap_unordered(film, [(n, i) for n in names if n not in flat for i in range(CLIPS[n][2])])):
            x, y, _, size, *_ = CLIPS[name]
            r, c = divmod(i, 8)
            a = px[..., 3:]
            px[..., :2] /= np.maximum(a, 1e-3)
            edge = np.clip(np.minimum(np.arange(size), np.arange(size)[::-1]) / (size * 0.04), 0, 1)
            px[..., 2:] *= (edge[:, None] * edge[None])[..., None]
            sheet[y + r * size : y + (r + 1) * size, x + c * size : x + (c + 1) * size] = px
    data = np.concatenate([np.sqrt(np.clip(sheet[..., :3], 0, 1)), np.clip(sheet[..., 3:], 0, 1)], -1)
    Image.fromarray((data * 255 + 0.5).astype(np.uint8), "RGBA").save(sys.argv[1], quality=90, method=6, exact=True)
    if len(sys.argv) > 2:
        a, h = sheet[..., 3:], sheet[..., 2:3]
        lit = sheet[..., :1] * [1.05, 0.86, 0.62] + sheet[..., 1:2] * [0.40, 0.44, 0.60]
        skin = np.array([0.66, 0.55, 0.42]) * np.ones_like(lit)
        skin[:1024] = [0.24, 0.20, 0.19]
        skin[2048:2560] = [0.20, 0.62, 0.70]
        # as `burning` in the shader paints it
        flame, shine = np.array([1.0, 0.36, 0.06]), lambda lo, hi: ease(lo, hi, h)
        fire = flame * (flame * 0.55 + 0.15) * (1 - shine(0.10, 0.50)) + flame * shine(0.10, 0.50)
        fire = fire * (1 - shine(0.52, 0.92)) + ((flame * 0.25 + 0.75) * 1.5 + 0.12) * shine(0.52, 0.92)
        fire *= shine(0.0, 0.42)
        rgb = np.array([0.42, 0.39, 0.36]) * (1 - a) + (lit * skin * (1 - 0.7 * np.clip(h, 0, 1)) + fire) * a
        Image.fromarray((np.clip(rgb, 0, 1) ** (1 / 2.2) * 255).astype(np.uint8)).save(sys.argv[2], quality=88)


if __name__ == "__main__":
    main()
