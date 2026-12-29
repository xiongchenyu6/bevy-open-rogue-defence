"""Paint a battlefield from its Blender pictures.

paint.py <place> <rawdir> <workdir> [--seeds 1,2,3,4]      only the first pass with several seeds, for choosing
paint.py <place> <rawdir> <workdir> --out assets/places/<place>

The whole view is repainted once, pulled back onto the layout, enlarged, then repainted again in overlapping parts for
brushwork at full size. Every part keeps the light of the whole picture and is joined along the seam where neighbours agree best.
The damaged states of the gate are painted the same way with the same seed; only the part of the picture that they change is kept.

PAINTER   command: <out.png> <WxH> <seed> <prompt> -r <reference.png>   (sd.cpp with FLUX.2 klein 4B)
ENLARGER  command: <in.png> <out.png>                                   (RealESRGAN x4plus)
"""
import argparse
import hashlib
import json
import os
import shlex
import subprocess
import sys

import cv2
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
import export

STYLE = ("Repaint this plain 3D layout as a finished hand-painted environment for a premium fantasy action game. Confident painterly gouache and oil brushwork, crisp silhouettes, "
         "worn bevelled edges, rich believable materials: {materials}. {look} The road is a calm quiet surface with low contrast. "
         "Keep every object and every edge exactly where it is and add no new objects, same shape, same size, same high isometric camera, same composition, same framing. "
         "Clean still picture without people, animals, writing or border.")
REFINE = ("Refine this crop of a hand-painted game environment into a high-resolution finished painting. Keep the exact layout, every edge, every object, all colours and all light exactly as they are. "
          "Add fine hand-painted detail: {detail}. Painterly gouache brushwork with crisp edges.")
WIDTH, PART = 4096, (1280, 1024)
STATES = ("cracked", "broken", "fallen")


def run(command, *args):
    r = subprocess.run([*shlex.split(command), *map(str, args)], capture_output=True, text=True)
    if r.returncode: sys.exit(f"{command} failed: {(r.stderr or r.stdout)[-800:]}")


def structure(img):
    """edges and texture without colour or brightness, comparable between a render and a painting"""
    g = cv2.cvtColor(img, cv2.COLOR_BGR2GRAY).astype(np.float32); m = cv2.GaussianBlur(g, (0, 0), 12); s = np.sqrt(cv2.GaussianBlur((g - m) ** 2, (0, 0), 12)) + 4; return np.clip((g - m) / s * 50 + 128, 0, 255)


def drift(ref, img, size, reach):
    """how far img moved from ref, as a smooth field, with the median and 90th percentile in pixels"""
    a, b = structure(ref), structure(img); h, w = a.shape; win = cv2.createHanningWindow((size, size), cv2.CV_32F); num, den = np.zeros((h // 8 + 1, w // 8 + 1, 2), np.float32), np.zeros((h // 8 + 1, w // 8 + 1), np.float32); far = []
    for y in range(0, h - size + 1, size // 2):
        for x in range(0, w - size + 1, size // 2):
            (dx, dy), q = cv2.phaseCorrelate(a[y:y + size, x:x + size], b[y:y + size, x:x + size], win)
            if q > 0.12 and np.hypot(dx, dy) < reach: c = (y + size // 2) // 8, (x + size // 2) // 8; num[c] += np.array([dx, dy]) * q; den[c] += q; far.append(np.hypot(dx, dy))
    k = size / 10; num, den = cv2.GaussianBlur(num, (0, 0), k), cv2.GaussianBlur(den, (0, 0), k); return cv2.resize(num / (den[..., None] + 1e-4), (w, h), interpolation=cv2.INTER_CUBIC), (np.median(far), np.percentile(far, 90)) if far else (0.0, 0.0)


def pull_back(ref, img, passes):
    h, w = img.shape[:2]; gx, gy = np.meshgrid(np.arange(w, dtype=np.float32), np.arange(h, dtype=np.float32)); total = np.zeros((h, w, 2), np.float32); out = img; seen = []
    for size, reach in passes:
        field, stat = drift(ref, out, size, reach); seen.append("%.1f/%.1f" % stat); total = cv2.remap(total, gx + field[..., 0], gy + field[..., 1], cv2.INTER_LINEAR, borderMode=cv2.BORDER_REPLICATE) + field; out = cv2.remap(img, gx + total[..., 0], gy + total[..., 1], cv2.INTER_LANCZOS4, borderMode=cv2.BORDER_REFLECT)
    return out, " -> ".join(seen + ["%.1f/%.1f" % drift(ref, out, *passes[-1])[1]])


def keep_light(whole, part, sigma=26):
    """the part's brushwork under the whole picture's light"""
    whole, part = whole.astype(np.float32), part.astype(np.float32); a, b = ((x / 255.0) ** 2.2 for x in (whole, part)); e = 0.004; ratio = np.clip((cv2.GaussianBlur(a, (0, 0), sigma) + e) / (cv2.GaussianBlur(b, (0, 0), sigma) + e), 0.4, 2.5); out = (np.clip(b * ratio, 0, 1) ** (1 / 2.2)).astype(np.float32)
    # colour follows the whole picture more closely than brightness does, or neighbouring parts differ in tint
    x, y = cv2.cvtColor(whole / 255, cv2.COLOR_BGR2Lab), cv2.cvtColor(out, cv2.COLOR_BGR2Lab); y[..., 1:] += cv2.GaussianBlur(x[..., 1:] - y[..., 1:], (0, 0), 9); return np.clip(cv2.cvtColor(y, cv2.COLOR_Lab2BGR) * 255, 0, 255)


def seam(a, b):
    """weight of b along the cheapest cut through the overlap (axis 1 runs across the cut)"""
    cost = cv2.GaussianBlur(np.abs(a - b).sum(2), (0, 0), 2) + 1; h, w = cost.shape; acc = cost.copy()
    for y in range(1, h): p = np.pad(acc[y - 1], 1, constant_values=1e9); acc[y] += np.minimum(np.minimum(p[:-2], p[1:-1]), p[2:])
    cut = np.empty(h, int); edge = min(12, w // 4); cut[-1] = edge + acc[-1, edge:w - edge].argmin()
    for y in range(h - 2, -1, -1): lo, hi = max(cut[y + 1] - 1, edge), min(cut[y + 1] + 2, w - edge); cut[y] = lo + acc[y, lo:hi].argmin()
    return np.clip((np.arange(w)[None] - cut[:, None]) / 10 + 0.5, 0, 1)[..., None].astype(np.float32)


def join(a, b, overlap):
    """brushwork changes along the seam, broad colour across the whole overlap"""
    p, q = a[:, -overlap:], b[:, :overlap]; w = seam(p, q); wide = np.linspace(0, 1, overlap, dtype=np.float32)[None, :, None]; wide = wide * wide * (3 - 2 * wide); low = [cv2.GaussianBlur(np.ascontiguousarray(i), (0, 0), 30) for i in (p, q)]
    return np.concatenate([a[:, :-overlap], (p - low[0]) * (1 - w) + (q - low[1]) * w + low[0] * (1 - wide) + low[1] * wide, b[:, overlap:]], 1)


def misty(img, z, mist):
    """depth: what lies far below the road sinks into haze"""
    top, deep, colour, most = mist; k = (np.clip((top - z) / deep, 0, 1) ** .8 * most)[..., None]; lin = (img / 255.0) ** 2.2; return np.clip((lin * (1 - k) + np.array(colour[::-1]) ** 2.2 * k) ** (1 / 2.2) * 255, 0, 255).astype(np.uint8)


class Painter:
    def __init__(self, place, raw, work, seed):
        self.words = json.load(open(f"{HERE}/places/{place}.json")); self.raw, self.meta, self.seed = raw, json.load(open(f"{raw}/place.json")), seed or self.words.get("seed", 1); self.text = STYLE.format(materials=self.words["materials"], look=self.words["look"])
        # work is kept per layout, wording and seed, so an interrupted run continues and a changed one starts again
        mark = hashlib.md5(open(f"{raw}/beauty.whole.png", "rb").read() + json.dumps([STYLE, REFINE, {k: v for k, v in self.words.items() if k != "light"}, self.seed, self.meta["mist"]]).encode()).hexdigest()[:8]; self.work = f"{work}/{place}-{mark}"; os.makedirs(self.work, exist_ok=True)

    def file(self, name): return f"{self.work}/{name}.png"

    def layout(self, state):
        f = self.file(f"in.{state}")
        if not os.path.exists(f): z = np.load(f"{self.raw}/data.{state}.npz")["z"]; cv2.imwrite(f, misty(cv2.imread(f"{self.raw}/beauty.{state}.png"), z, self.meta["mist"]))
        return cv2.imread(f)

    def base(self, state="whole"):
        img = self.layout(state); f = self.file(f"base.{state}")
        if not os.path.exists(f):
            run(os.environ["PAINTER"], self.file("raw"), f"{img.shape[1]}x{img.shape[0]}", self.seed, self.text, "-r", self.file(f"in.{state}")); out, moved = pull_back(img, cv2.imread(self.file("raw")), [(192, 24), (96, 12)]); print(state, "drift median/p90 px:", moved, flush=True); cv2.imwrite(f, out)
        return cv2.imread(f)

    def fine(self, img, name, size):
        """enlarge to size, then repaint in overlapping parts"""
        big = self.file(f"{name}.large")
        if not os.path.exists(big): cv2.imwrite(self.file("small"), img); run(os.environ["ENLARGER"], self.file("small"), self.file("x4")); cv2.imwrite(big, cv2.resize(cv2.imread(self.file("x4")), size, interpolation=cv2.INTER_AREA)); os.remove(self.file("x4"))
        large = cv2.imread(big); W, H = size; pw, ph = min(PART[0], W), min(PART[1], H); count = lambda full, part: 1 if full <= part else int(np.ceil((full - 160) / (part - 160))); nx, ny = count(W, pw), count(H, ph); xs, ys = ([round(i * (full - part) / max(n - 1, 1)) for i in range(n)] for full, part, n in ((W, pw, nx), (H, ph, ny))); parts = []
        for i in range(nx * ny):
            x, y = xs[i % nx], ys[i // nx]; whole = large[y:y + ph, x:x + pw]; src, dst = self.file(f"{name}.in{i:02}"), self.file(f"{name}.part{i:02}")
            if not os.path.exists(dst): cv2.imwrite(src, whole); run(os.environ["PAINTER"], dst, f"{pw}x{ph}", self.seed * 100 + i, REFINE.format(detail=self.words["detail"]), "-r", src)
            fixed, moved = pull_back(whole, cv2.imread(dst), [(256, 40), (128, 20), (64, 8)]); print(name, "part", i, "drift", moved, flush=True); parts.append(keep_light(whole, fixed))
        rows = []
        for r in range(ny):
            row = parts[r * nx]
            for c in range(1, nx): row = join(row, parts[r * nx + c], xs[c - 1] + pw - xs[c])
            rows.append(row.transpose(1, 0, 2))
        out = rows[0]
        for r in range(1, ny): out = join(out, rows[r], ys[r - 1] + ph - ys[r])
        # the broad and the fine part of a join can add up to more than white
        return np.clip(out.transpose(1, 0, 2), 0, 255)


def changed(raw, state):
    """how much of every pixel a state of the gate changes: its own surfaces and the shadows they no longer throw"""
    a, b = (np.load(f"{raw}/data.{s}.npz")["z"] for s in ("whole", state)); p, q = (cv2.imread(f"{raw}/beauty.{s}.png").astype(np.float32) for s in ("whole", state)); m = ((np.abs(a - b) > .04) | (np.abs(p - q).max(2) > 26)).astype(np.uint8); m = cv2.morphologyEx(m, cv2.MORPH_OPEN, np.ones((3, 3), np.uint8)); m = cv2.dilate(m, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (17, 17))); return cv2.GaussianBlur(m.astype(np.float32), (0, 0), 5)


def main():
    ap = argparse.ArgumentParser(); [ap.add_argument(n) for n in ("place", "raw", "work")]; ap.add_argument("--seeds"); ap.add_argument("--seed", type=int); ap.add_argument("--states", default=",".join(STATES)); ap.add_argument("--out"); a = ap.parse_args()
    if a.seeds:
        for s in a.seeds.split(","): p = Painter(a.place, a.raw, a.work, int(s)); cv2.imwrite(f"{a.work}/{a.place}.seed{s}.png", p.base())
        return
    p = Painter(a.place, a.raw, a.work, a.seed); base = p.base(); h, w = base.shape[:2]; k = WIDTH / w; final = p.file("final.whole")
    if not os.path.exists(final): cv2.imwrite(final, p.fine(base, "whole", (WIDTH, round(h * k))).astype(np.uint8))
    whole = cv2.imread(final); masks = {s: changed(a.raw, s) for s in a.states.split(",") if s}; any_ = np.max(list(masks.values()), 0) > .01 if masks else np.zeros((h, w), bool); crops = {}
    if masks:
        # one box for all states, on a grid of eight layout pixels
        ys, xs = np.nonzero(any_); x0, y0, x1, y1 = max(xs.min() - 24, 0) // 8 * 8, max(ys.min() - 24, 0) // 8 * 8, min(-(-(xs.max() + 24) // 8) * 8, w), min(-(-(ys.max() + 24) // 8) * 8, h); box = [int(v) for v in (x0, y0, x1, y1)]; print("gate box", box)
        for state, mask in masks.items():
            f = p.file(f"final.{state}"); W, H = round((x1 - x0) * k), round((y1 - y0) * k); X, Y = round(x0 * k), round(y0 * k); old = whole[Y:Y + H, X:X + W].astype(np.float32)
            if not os.path.exists(f):
                img = p.base(state); img = keep_light(base, img, 90) if state != "fallen" else img.astype(np.float32); new = p.fine(img[y0:y1, x0:x1].astype(np.uint8), state, (W, H)); m = cv2.resize(mask[y0:y1, x0:x1], (W, H), interpolation=cv2.INTER_CUBIC)[..., None]; cv2.imwrite(f, np.clip(old * (1 - m) + new * m, 0, 255).astype(np.uint8))
            crops[state] = cv2.imread(f)
        export.write(a.raw, a.out, whole, crops, box, p.words["light"])
    print("painted", a.place)


if __name__ == "__main__": main()
