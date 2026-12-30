"""Draws the little films of fire, dust and water, frame by frame, and the digits, on one sheet.

python tools/fx/books.py <sheet.webp> [preview.jpg] [clip ...]     named clips are drawn again on the sheet that is there

Clouds are heaps of balls that melt into each other, with lumps on them, seen from the game's camera
and lit by its sun: round, clear shapes, as a painter would lay them down. Red: sunlight, green:
skylight, blue: heat, alpha: cover; the first three as square roots. The places of the clips are those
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
    "slam": (0, 1024, 32, 256, 5.0, 0.25),
    "splash": (0, 2048, 16, 256, 2.6, 0.55),
    "puff": (0, 2560, 32, 128, 1.7, 0.40),
    "fire": (1024, 2560, 32, 128, 1.2, 0.50),
    "wisp": (0, 3072, 32, 128, 1.8, 0.80),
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

    def __init__(self, at, size, melt=0.05, bumpy=0.10, scale=4.0, stretch=1.0, drift=(0, 0, 0), gone=0.0, hot=0.0, thick=0.0, sheet=None):
        keep = size > 0.004
        self.at, self.size = at[keep].astype(np.float32), size[keep].astype(np.float32)
        self.melt, self.bumpy, self.scale, self.stretch, self.drift, self.gone, self.hot, self.thick, self.sheet = melt, bumpy, scale, stretch, np.array(drift, np.float32), gone, hot, thick, sheet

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
        if self.sheet is not None:
            d = np.minimum(d, self.sheet(p))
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
    return Heap(at, size, 0.045, 0.16 + 0.10 * open_, 3.4, 0.45 + 0.75 * open_, gone=0.62 * ease(0.30, 1.0, t) ** 1.3, hot=1 - ease(0.06, 0.70, t))


def slam(t):
    rng = np.random.default_rng(4)
    n = 90
    a = np.arange(n) / n * 2 * np.pi * 2 + rng.uniform(-0.12, 0.12, n)
    late = (np.arange(n) >= n // 2) * 1.0
    r = 0.40 + (rng.uniform(1.45, 1.90, n) - 0.85 * late) * (1 - np.exp(-5.2 * t))
    size = rng.uniform(0.11, 0.27, n) * (0.5 + 0.9 * (1 - np.exp(-7 * t))) * (1 - 0.40 * ease(0.4, 1.0, t))
    at = np.stack([np.cos(a) * r, size * 0.30 + 0.35 * t * rng.uniform(0.2, 1.0, n), np.sin(a) * r], -1)
    return Heap(at, size, 0.05, 0.17, 2.9, 0.65 + 0.8 * (1 - np.exp(-5 * t)), gone=0.40 * ease(0.30, 1.0, t) ** 1.2)


def puff(t):
    n = 20
    way, rng = dome(n, 9, -0.05)
    way[:, 1] *= 0.55
    at = way * (rng.uniform(0.12, 0.56, n) * (1 - np.exp(-5.5 * t)))[:, None] + [0, 0.10, 0]
    at[:, 1] += 0.30 * t**1.4
    size = rng.uniform(0.08, 0.20, n) * (0.4 + 0.9 * (1 - np.exp(-9 * t))) * (1 - 0.40 * ease(0.45, 1.0, t))
    return Heap(at, size, 0.03, 0.10, 5.4, 0.6 + 0.7 * (1 - np.exp(-5 * t)), gone=0.20 * ease(0.35, 1.0, t) ** 1.2)


def splash(t):
    s = 0.02 + 0.62 * t
    n = 64
    rng = np.random.default_rng(3)
    turn = rng.uniform(0, 2 * np.pi, n)
    out, up = rng.uniform(0.7, 1.9, n), rng.uniform(1.6, 3.7, n)
    drop = rng.uniform(0.022, 0.070, n) * (1 - 0.6 * ease(0.5, 1.0, t))
    at, size = [], []
    for k in range(5):
        # a strand: its tail left the water later
        u = np.maximum(s - k * 0.012, 0)
        y = up * u - G / 2 * u * u
        at.append(np.stack([np.cos(turn) * (0.24 + out * u), y, np.sin(turn) * (0.24 + out * u)], -1))
        size.append(drop * (1.0 - 0.17 * k) * (y > -0.02) * (u > 0))
    u = max(s - 0.17, 0)
    y = 2.6 * u - G / 2 * u * u
    for k in range(6):
        at.append(np.array([[0, max(y - k * 0.10, 0), 0]]))
        size.append(np.array([(0.085 - 0.004 * k) * (y - k * 0.10 > 0)]))
    high = max(2.35 * s - G / 2 * s * s, 0) * (1 - ease(0.55, 0.85, t))

    def crown(p):
        r = np.hypot(p[..., 0], p[..., 2])
        a = np.arctan2(p[..., 2], p[..., 0])
        top = high * (0.72 + 0.20 * np.sin(a * 9 + 1) + 0.12 * np.sin(a * 17))
        wall = np.abs(r - (0.24 + 1.05 * s + 0.35 * p[..., 1])) - 0.028 * (1 - 0.6 * ease(0.2, 0.7, t))
        return np.maximum(wall * 0.8, np.maximum(p[..., 1] - top, -p[..., 1])) if high > 0.03 else np.full(r.shape, 9.0, np.float32)

    return Heap(np.concatenate(at), np.concatenate(size), 0.02, 0.05, 5.0, gone=0.10 * ease(0.15, 0.8, t), sheet=crown)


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


def flames(frames, pixels, across, middle):
    """Tongues of fire: drops of heat that rise, grow thin and go out, over and over, so that the end meets the beginning.
    Bright at the root, red at the tips, round below: it burns on a torch as well as on the ground."""
    n = pixels * 2
    rng = np.random.default_rng(23)
    y, x = np.meshgrid(np.arange(n), np.arange(n), indexing="ij")
    side, high = (x + 0.5 - n / 2) * across / n, (n / 2 - y - 0.5) * across / n + middle
    # when, where, how big, how it swings; the tongue in the middle is the tallest
    drops = []
    for i in range(26):
        at = rng.uniform(-0.17, 0.17)
        drops.append((i / 26 + rng.uniform(-0.02, 0.02), at, (1.12 - 2.6 * abs(at)) * rng.uniform(0.72, 1.0), rng.uniform(0, 1)))
    films = []
    for i in range(frames):
        t = i / frames
        turn = 2 * np.pi * t
        p = np.stack([side, high + 0.16 * np.sin(turn), np.full_like(side, 0.16 * np.cos(turn))], -1).astype(np.float32)
        free = np.clip(high * 1.5, 0.12, 1)
        across_ = side + free * (noise(p, 3.2) * 0.095 + noise(p + 5, 8.0) * 0.035)
        up = high + free * noise(p + 9, 5.0) * 0.06
        # the bed that joins them
        field = 0.85 * np.exp(-((across_ / 0.21) ** 4) - ((up - 0.13) / 0.085) ** 2)
        for start, at, big, way in drops:
            age = (t + start) % 1
            size = 0.108 * big**0.4 * (1 - age) ** 0.8 * min(1.0, 0.5 + age * 5)
            dx = across_ - at * (1 - 0.45 * age) - 0.085 * age * np.sin(2 * np.pi * (way + age * 1.2))
            dy = (up - 0.12 - 0.92 * big * age**1.2) / size
            # a drop with a long point
            thin = 1 - 0.72 * np.clip(dy / 3.4, 0, 1)
            field += np.exp(-1.6 * ((dx / (size * thin)) ** 2 + (dy / np.where(dy > 0, 3.2, 1.0)) ** 2))
        # white only at the root of the tongues
        heat = (0.58 * ease(0.12, 1.0, field) + 0.36 * ease(1.3, 3.2, field)) * (1 - 0.66 * np.clip(high / 0.80, 0, 1) ** 0.9)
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
        shine = 0
        if name == "splash":
            half = SUN - LOOK
            half /= np.linalg.norm(half)
            shine = np.clip(g @ half, 0, 1) ** 40 * 1.2
            sun = sun * 0.6
        px = np.zeros((len(p), 4), np.float32)
        px[:, 0] = np.clip(sun * clear + shine, 0, 1.4)
        px[:, 1] = open_ * (0.62 + 0.38 * g[:, 1])
        if heap.hot:
            # it glows out of the folds
            fold = 1 - ease(0.10, 0.62, heap.bump(p) + 0.25 * noise(p / heap.stretch, 2.0))
            px[:, 2] = np.clip(heap.hot**0.8 * (fold * 1.25 + 0.9 * ease(0.70, 1.0, heap.hot)), 0, 1.3)
        # the rim is thin
        px[:, 3] = 1 if name == "splash" else ease(0.02, 0.42, -(g @ LOOK)) * 0.55 + 0.45
        picture[tuple(ids.T)] = px
    small = picture.reshape(pixels, FINE, pixels, FINE, 4).mean((1, 3))
    return name, i, small


def digits(sheet):
    """0 to 9, 64 pixels each, from (1024, 3072) to the right. Red: the figure, alpha: with its outline."""
    fine = 4
    font = ImageFont.truetype(FONT, 50 * fine)
    for i in range(10):
        layers = []
        for stroke in (1.6, 6.5):
            cell = Image.new("L", (64 * fine, 64 * fine))
            ImageDraw.Draw(cell).text((32 * fine, 32 * fine), str(i), 255, font, anchor="mm", stroke_width=round(stroke * fine))
            layers.append(np.asarray(cell.resize((64, 64), Image.Resampling.BOX), np.float32) / 255)
        px = sheet[3072:3136, 1024 + i * 64 : 1088 + i * 64]
        px[..., 0], px[..., 1:3], px[..., 3] = layers[0], 0, layers[1]


FONT = "assets/fonts/title.ttf"
TALL = 3584


def main():
    names = sys.argv[3:] or [*CLIPS, "digits"]
    sheet = np.zeros((TALL, WIDE, 4), np.float32)
    if sys.argv[3:]:
        sheet[:] = np.asarray(Image.open(sys.argv[1]), np.float32) / 255
        sheet[..., :3] **= 2
    if "digits" in names:
        digits(sheet)
        names.remove("digits")
    flows = [("fire", i, px) for i, px in enumerate(flames(*CLIPS["fire"][2:]))] if "fire" in names else []
    with Pool(8) as pool:
        for name, i, px in chain(flows, pool.imap_unordered(film, [(n, i) for n in names if n != "fire" for i in range(CLIPS[n][2])])):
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
