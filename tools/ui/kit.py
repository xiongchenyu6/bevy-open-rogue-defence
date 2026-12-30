#!/usr/bin/env python3
"""Draws the frames of the interface: ink plates with a bronze edge, buttons, slots, bars, ribbon.

kit.py <assets/ui> [preview.jpg]
Writes kit.webp (everything at twice its size on screen) and kit.json. For each piece: x, y, width, height, the border to slice at,
how far the painted edge reaches inwards, and how much of each corner inside it the edge cuts off.
"""
import json
import sys
from pathlib import Path

import cv2
import numpy as np

INK, DEEP = (30, 38, 52), (15, 20, 30)
BRONZE = [(66, 40, 22), (150, 104, 58), (222, 172, 104), (255, 232, 184)]  # shadow to highlight
OVER = 3  # drawn larger, then reduced
rng = np.random.default_rng(7)


def grid(w, h):
    y, x = np.mgrid[0:h * OVER, 0:w * OVER].astype(np.float32)
    return (x + 0.5) / OVER, (y + 0.5) / OVER


def plate(w, h, inset, cut):
    """signed distance to a rectangle with cut corners, below zero inside"""
    x, y = grid(w, h)
    dx, dy = np.abs(x - w / 2) - (w / 2 - inset), np.abs(y - h / 2) - (h / 2 - inset)
    return np.maximum(np.maximum(dx, dy), (dx + dy + cut) * 0.7071)


def disc(w, h, inset):
    x, y = grid(w, h)
    return np.hypot(x - w / 2, y - h / 2) - (min(w, h) / 2 - inset)


def cover(distance):
    return np.clip(0.5 - distance * OVER, 0, 1)


def grain(shape, size):
    """soft uneven paint, about -1..1"""
    out = np.zeros(shape, np.float32)
    for k, weight in ((size, 0.6), (size // 3, 0.3), (max(size // 9, 1), 0.2)):
        small = rng.normal(size=(shape[0] // k + 2, shape[1] // k + 2)).astype(np.float32)
        out += weight * cv2.resize(small, shape[::-1], interpolation=cv2.INTER_CUBIC)
    return out


def ramp(value, colours):
    at = np.clip(value, 0, 1) * (len(colours) - 1)
    low = np.clip(at.astype(int), 0, len(colours) - 2)
    table = np.float32(colours)
    return table[low] + (table[low + 1] - table[low]) * (at - low)[..., None]


class Layer:
    def __init__(self, w, h):
        self.size = (w, h)
        self.rgb = np.zeros((h * OVER, w * OVER, 3), np.float32)
        self.a = np.zeros((h * OVER, w * OVER), np.float32)

    def put(self, colour, alpha):
        colour = np.broadcast_to(np.float32(colour), self.rgb.shape)
        out = alpha + self.a * (1 - alpha)
        safe = np.maximum(out, 1e-6)
        self.rgb = (colour * alpha[..., None] + self.rgb * (self.a * (1 - alpha))[..., None]) / safe[..., None]
        self.a = out
        return self

    def metal(self, distance, outer, inner, colours=BRONZE, light=(-0.55, -0.83)):
        """a rounded band between two distances, lit from the upper left"""
        middle, half = (outer + inner) / 2, abs(outer - inner) / 2
        gy, gx = np.gradient(cv2.GaussianBlur(distance, (0, 0), 1.2))
        length = np.maximum(np.hypot(gx, gy), 1e-6)
        slope = np.clip((distance - middle) / half, -1, 1)
        lit = (gx * light[0] + gy * light[1]) / length * slope
        shade = 0.46 + 0.42 * lit + 0.12 * (1 - np.abs(slope)) + 0.05 * grain(distance.shape, 18)
        return self.put(ramp(shade, colours), cover(np.abs(distance - middle) - half))

    def picture(self):
        w, h = self.size
        alpha = self.a[..., None]
        small = cv2.resize(self.rgb * alpha, (w, h), interpolation=cv2.INTER_AREA)
        a = cv2.resize(self.a, (w, h), interpolation=cv2.INTER_AREA)
        rgb = small / np.maximum(a[..., None], 1e-6)
        return np.dstack([rgb[..., ::-1], a * 255]).clip(0, 255).astype(np.uint8)


def fill(layer, distance, top, bottom, alpha=1.0, paint=5.0, glow=None):
    h = distance.shape[0]
    t = np.linspace(0, 1, h, dtype=np.float32)[:, None]
    colour = np.float32(top) * (1 - t[..., None]) + np.float32(bottom) * t[..., None]
    colour = colour + (paint * grain(distance.shape, 60))[..., None]
    if glow is not None:
        colour = colour + np.float32(glow) * np.exp(distance / 9.0)[..., None]
    return layer.put(colour, cover(distance) * alpha)


def stud(layer, x, y, r, colours=BRONZE):
    """a small diamond on the edge"""
    gx, gy = grid(*layer.size)
    d = (np.abs(gx - x) + np.abs(gy - y)) * 0.7071 - r
    layer.put((10, 12, 18), cover(d - 1.6))
    left, up = gx < x, gy < y
    shade = np.where(up & left, 0.95, np.where(up, 0.72, np.where(left, 0.55, 0.3)))
    return layer.put(ramp(shade, colours), cover(d))


def panel(w=160, h=160, top=INK, bottom=DEEP, alpha=0.95, rich=True, colours=BRONZE, band=6.0, cut=18):
    """a `rich` one has a second line and studs at its corners"""
    layer = Layer(w, h)
    d = plate(w, h, 8, cut)
    layer.put((0, 0, 0), np.clip(1 - (d + 1) / 8, 0, 1) ** 2 * 0.5 * (d > -3))
    layer.put((9, 11, 17), cover(d - 1.5))
    fill(layer, d + band, top, bottom, alpha)
    layer.metal(d, -0.5, -band, colours)
    layer.put((9, 11, 17), cover(np.abs(d + band + 1.2) - 1.0) * 0.85)
    if rich:
        layer.put(ramp(np.full(d.shape, 0.42), colours), cover(np.abs(d + band + 7) - 0.8) * 0.5)
        for x in (15, w - 15):
            for y in (15, h - 15):
                stud(layer, x, y, 4.6, colours)
    return layer.picture()


def tooltip(w=96, h=96):
    layer = Layer(w, h)
    d = plate(w, h, 6, 12)
    layer.put((0, 0, 0), np.clip(1 - (d + 1) / 6, 0, 1) ** 2 * 0.5 * (d > -3))
    fill(layer, d, (24, 30, 42), (14, 18, 27), 1.0, 3)
    layer.metal(d, -0.5, -3.2)
    return layer.picture()


def button(kind, w=128, h=96):
    """ink with a bronze edge; `gold` for the one thing to do"""
    looks = {
        "button": ((44, 54, 72), (24, 30, 42), BRONZE, None),
        "button_over": ((66, 80, 104), (36, 46, 64), [(96, 62, 34), (190, 138, 80), (255, 212, 142), (255, 246, 214)], (26, 22, 10)),
        "button_down": ((20, 26, 36), (32, 40, 54), BRONZE, None),
        "button_off": ((36, 39, 46), (26, 28, 34), [(40, 40, 42), (74, 74, 76), (104, 104, 104), (130, 130, 128)], None),
        "gold": ((176, 112, 44), (104, 58, 22), [(88, 52, 24), (196, 142, 72), (255, 214, 136), (255, 246, 214)], None),
        "gold_over": ((222, 152, 66), (140, 82, 32), [(120, 76, 36), (232, 178, 98), (255, 234, 170), (255, 252, 232)], (40, 28, 8)),
        "gold_down": ((96, 54, 22), (140, 86, 36), [(88, 52, 24), (196, 142, 72), (255, 214, 136), (255, 246, 214)], None),
    }
    top, bottom, colours, glow = looks[kind]
    layer = Layer(w, h)
    d = plate(w, h, 6, 14)
    layer.put((0, 0, 0), np.clip(1 - (d + 1) / 6, 0, 1) ** 2 * 0.5 * (d > -3))
    layer.put((9, 11, 17), cover(d - 1.3))
    fill(layer, d + 4, top, bottom, 1.0, 4, glow)
    layer.metal(d, -0.4, -4.4, colours)
    y = grid(w, h)[1]
    if not kind.endswith("down"):
        layer.put((255, 255, 255), cover(np.abs(d + 6.2) - 0.8) * (y < h * 0.35) * 0.16)
    return layer.picture()


def slot(kind, w=112, h=112):
    """holds an icon; the middle stays open where the icon lies under it"""
    round_one = kind.startswith("round")
    layer = Layer(w, h)
    d = disc(w, h, 6) if round_one else plate(w, h, 6, 16)
    layer.put((0, 0, 0), np.clip(1 - (d + 1) / 6, 0, 1) ** 2 * 0.55 * (d > -4))
    layer.put((9, 11, 17), cover(np.abs(d + 3) - 5.2))
    bright = [(120, 76, 36), (232, 178, 98), (255, 234, 170), (255, 252, 232)]
    layer.metal(d, -0.4, -5.6, bright if kind.endswith("ready") else BRONZE)
    shade = np.clip(1 + (d + 6.6) / 9, 0, 1) ** 1.6 * cover(d + 6.4)
    layer.put((6, 8, 14), shade * 0.75)
    if kind.endswith("ready"):
        layer.put((255, 214, 130), np.exp(-np.abs(d + 7.5) / 2.2) * 0.75 * cover(d + 6))
    return layer.picture()


def backing(round_one, w=112, h=112):
    """lies under an icon, or shows that a slot is empty"""
    layer = Layer(w, h)
    d = disc(w, h, 9) if round_one else plate(w, h, 9, 14)
    fill(layer, d, (26, 32, 44), (14, 18, 26), 0.92, 4)
    return layer.picture()


def stick(w=232, h=232):
    """the field in which a thumb steers: an arrow to each side"""
    layer = Layer(w, h)
    d = disc(w, h, 8)
    layer.put((0, 0, 0), np.clip(1 - (d + 1) / 8, 0, 1) ** 2 * 0.45 * (d > -3))
    fill(layer, d, INK, DEEP, 0.7, 0)
    layer.metal(d, -0.5, -5.4)
    layer.put(ramp(np.full(d.shape, 0.42), BRONZE), cover(np.abs(d + 13) - 0.8) * 0.5)
    x, y = grid(w, h)
    x, y = x - w / 2, y - h / 2
    for out, side in ((x, y), (-x, y), (y, x), (-y, x)):
        arrow = np.maximum(np.abs(out + np.abs(side) - w * 0.37) * 0.7071 - 2.5, np.abs(side) - 12)
        layer.put((9, 11, 17), cover(arrow - 1.6) * 0.8)
        layer.put(ramp(np.full(d.shape, 0.7), BRONZE), cover(arrow))
    return layer.picture()


def knob(w=104, h=104):
    """what the thumb moves in it"""
    layer = Layer(w, h)
    d = disc(w, h, 8)
    layer.put((0, 0, 0), np.clip(1 - (d + 1) / 8, 0, 1) ** 2 * 0.6 * (d > -3))
    layer.put((9, 11, 17), cover(d - 1.5))
    fill(layer, d + 5, (58, 71, 94), (24, 31, 44), 1.0, 0)
    x, y = grid(w, h)
    shine = np.exp(-((x - w * 0.38) ** 2 + (y - h * 0.3) ** 2) / (w * 0.2) ** 2)
    layer.put((168, 190, 220), shine * 0.3 * cover(d + 8))
    layer.metal(d, -0.5, -6.6)
    layer.metal(d, -17.0, -20.4)
    return layer.picture()


def bar_frame(w=96, h=44):
    layer = Layer(w, h)
    d = plate(w, h, 5, 10)
    layer.put((0, 0, 0), np.clip(1 - (d + 1) / 5, 0, 1) ** 2 * 0.5 * (d > -3))
    layer.put((9, 11, 17), cover(d - 1.2))
    layer.put((10, 13, 20), cover(d + 4) * 0.94)
    layer.metal(d, -0.4, -4.4)
    return layer.picture()


def bar_fill(w=64, h=28):
    """white: the game gives it its colour"""
    layer = Layer(w, h)
    d = plate(w, h, 0, 5)
    y = grid(w, h)[1] / h
    value = 168 + 74 * np.exp(-((y - 0.24) / 0.17) ** 2) - 66 * np.clip((y - 0.55) / 0.45, 0, 1) + 6 * grain(d.shape, 40)
    layer.put(np.repeat(value[..., None], 3, 2), cover(d))
    return layer.picture()


def ribbon(w=320, h=120):
    """a notice across the picture that fades at both ends"""
    layer = Layer(w, h)
    x, y = grid(w, h)
    u = np.abs(x / w * 2 - 1)
    veil = np.clip((1 - u) / 0.55, 0, 1) ** 1.2
    band = np.clip((h * 0.36 - np.abs(y - h / 2)) / 4, 0, 1)
    layer.put(np.float32((16, 20, 30)) + (4 * grain(x.shape, 50))[..., None], veil * band * 0.86)
    for side in (-1, 1):
        line = np.abs(y - h / 2 - side * h * 0.36)
        layer.put(ramp(np.full(x.shape, 0.66), BRONZE), np.clip(1.6 - line, 0, 1) * veil)
        line = np.abs(y - h / 2 - side * (h * 0.36 - 6))
        layer.put(ramp(np.full(x.shape, 0.4), BRONZE), np.clip(1.1 - line, 0, 1) * veil * 0.6)
    return layer.picture()


def divider(w=256, h=20):
    layer = Layer(w, h)
    x, y = grid(w, h)
    veil = np.clip((1 - np.abs(x / w * 2 - 1)) / 0.8, 0, 1)
    layer.put(ramp(np.full(x.shape, 0.6), BRONZE), np.clip(1.4 - np.abs(y - h / 2), 0, 1) * veil)
    stud(layer, w / 2, h / 2, 4.5)
    return layer.picture()


def card(colours, glow, w=160, h=192):
    layer = Layer(w, h)
    d = plate(w, h, 10, 22)
    layer.put(glow, np.exp(-np.abs(d) / 5.0) * 0.55 * (d > -1))
    layer.put((9, 11, 17), cover(d - 1.5))
    fill(layer, d + 7, (34, 42, 58), (15, 20, 30), 0.98, 5)
    tint = np.exp((d + 7) / 16.0) * cover(d + 7)
    layer.put(glow, tint * 0.32)
    layer.metal(d, -0.5, -7.2, colours)
    layer.put((9, 11, 17), cover(np.abs(d + 8.6) - 1.1) * 0.9)
    layer.put(ramp(np.full(d.shape, 0.6), colours), cover(np.abs(d + 13) - 0.9) * 0.6)
    for x in (18, w - 18):
        for y in (18, h - 18):
            stud(layer, x, y, 5.4, colours)
    return layer.picture()


RARITY = {
    "card_r": ([(38, 56, 74), (92, 126, 156), (156, 194, 220), (226, 244, 255)], (110, 160, 200)),
    "card_sr": ([(54, 30, 84), (118, 74, 174), (184, 138, 240), (240, 220, 255)], (160, 96, 240)),
    "card_ssr": ([(92, 54, 14), (186, 124, 40), (255, 204, 96), (255, 246, 206)], (255, 180, 60)),
    "card_ur": ([(92, 16, 44), (190, 50, 92), (255, 128, 150), (255, 228, 226)], (255, 70, 120)),
}


def edge(inset, deep, cut):
    """What a plate with cut corners leaves free when its edge is painted `deep` inwards from `inset`"""
    return [round(inset + deep, 1), round(cut - (2 - 2 ** 0.5) * deep, 1)]


def pieces():
    """name, picture, border, edge"""
    none = [0, 0]
    yield "panel", panel(), 40, edge(8, 13.8, 18)
    yield "panel_plain", panel(rich=False, band=4.0, cut=14), 32, edge(8, 4, 14)
    yield "tooltip", tooltip(), 24, edge(6, 3.2, 12)
    for kind in ("button", "button_over", "button_down", "button_off", "gold", "gold_over", "gold_down"):
        yield kind, button(kind), 26, edge(6, 7, 14)
    for kind in ("slot", "slot_ready", "round", "round_ready"):
        yield kind, slot(kind), 0 if kind.startswith("round") else 30, edge(6, 5.6, 0 if kind.startswith("round") else 16)
    yield "slot_back", backing(False), 30, none
    yield "round_back", backing(True), 0, none
    yield "bar_frame", bar_frame(), 18, edge(5, 4.4, 10)
    yield "bar_fill", bar_fill(), 8, none
    yield "ribbon", ribbon(), 0, none
    yield "divider", divider(), 0, none
    for name, (colours, glow) in RARITY.items():
        yield name, card(colours, glow), 48, edge(10, 13.9, 22)
    yield "stick", stick(), 0, none
    yield "knob", knob(), 0, none
    white = np.full((8, 8, 4), 255, np.uint8)
    yield "white", white, 0, none


def main():
    out = Path(sys.argv[1])
    page = np.zeros((1024, 1024, 4), np.uint8)
    table, x, y, tall = {}, 2, 2, 0
    for name, picture, border, painted in pieces():
        h, w = picture.shape[:2]
        if x + w + 2 > page.shape[1]:
            x, y, tall = 2, y + tall + 4, 0
        page[y:y + h, x:x + w] = picture
        table[name] = [x, y, w, h, border, *painted]
        x, tall = x + w + 4, max(tall, h)
    used = y + tall + 2
    page = page[:int(np.ceil(used / 64) * 64)]
    print("page", page.shape, "pieces", len(table))
    cv2.imwrite(str(out / "kit.webp"), page, [cv2.IMWRITE_WEBP_QUALITY, 101])
    (out / "kit.json").write_text(json.dumps(table, indent=1) + "\n")
    if len(sys.argv) > 2:
        ground = np.full((*page.shape[:2], 3), (104, 122, 128), np.float32)
        a = page[..., 3:] / 255.0
        cv2.imwrite(sys.argv[2], ground * (1 - a) + page[..., :3] * a, [cv2.IMWRITE_JPEG_QUALITY, 92])


if __name__ == "__main__":
    main()
