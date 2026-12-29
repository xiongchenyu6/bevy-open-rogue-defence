"""Turn a painted battlefield into the files the game loads.

plate.webp   the painting, 4096 wide
gate.webp    the same corner of it for each damaged state of the gate, one below the other
height.webp  lossless, half the size: R,G height above -16 m in millimetres (high, low byte), B surface (0 solid, 128 water, 200 falling water); the gate's states follow below
aux.webp     a quarter of the size: R,G horizontal normal, B how far the wind moves the surface, A how much of the key light reaches it
place.json   view, light, lamps and boxes
"""
import json
import os

import cv2
import numpy as np

SWAY = {"tree": .6, "grass": .5, "banner": 1.0, "tent": .15, "reed": 1.0}


def webp(path, bgr, quality):
    """quality above 100 is lossless"""
    os.makedirs(os.path.dirname(path), exist_ok=True); assert cv2.imwrite(path, bgr, [cv2.IMWRITE_WEBP_QUALITY, quality]), path; print(os.path.basename(path), bgr.shape[1], "x", bgr.shape[0], os.path.getsize(path) // 1024, "KB")


def heights(raw, state, names):
    d = np.load(f"{raw}/data.{state}.npz"); top = max(map(int, names)) + 2; kind = np.zeros(top, np.uint8)
    for i, n in names.items(): kind[int(i)] = 200 if n == "water_fall" else 128 if n.startswith("water") else 0
    mm = np.clip(np.rint((d["z"] + 16) * 1000), 0, 65535).astype(np.uint16); mm[d["ids"] == 0] = 0; return np.dstack([kind[d["ids"]], mm & 255, mm >> 8]).astype(np.uint8), d


def write(raw, out, whole, crops, box):
    meta = json.load(open(f"{raw}/place.json")); webp(f"{out}/plate.webp", whole, 90); webp(f"{out}/gate.webp", np.concatenate(list(crops.values())), 90); x0, y0, x1, y1 = box; high, d = heights(raw, "whole", meta["objects"]["whole"]); h, w = high.shape[:2]; bw, bh = x1 - x0, y1 - y0
    page = np.zeros((h + -(-len(crops) // (w // bw)) * bh, w, 3), np.uint8); page[:h] = high; slots = []
    for i, state in enumerate(crops): x, y = i % (w // bw) * bw, h + i // (w // bw) * bh; page[y:y + bh, x:x + bw] = heights(raw, state, meta["objects"][state])[0][y0:y1, x0:x1]; slots.append([x, y])
    webp(f"{out}/height.webp", page, 101); sway = np.zeros(max(map(int, meta["objects"]["whole"])) + 2, np.float32)
    for i, n in meta["objects"]["whole"].items(): sway[int(i)] = SWAY.get(n, 0)
    small = (w // 2, h // 2); shrink = lambda a, s: cv2.resize(cv2.GaussianBlur(a.astype(np.float32), (0, 0), s), small, interpolation=cv2.INTER_AREA); n = shrink(d["normal"].astype(np.float32) / 127, 1.2); webp(f"{out}/aux.webp", np.clip(np.dstack([shrink(sway[d["ids"]], 4) * 255, n[..., 1] * 127 + 128, n[..., 0] * 127 + 128, shrink(d["sun"], 1.5)]), 0, 255).astype(np.uint8), 90)
    keys = ("size", "centre", "right", "up", "look", "key", "lamps", "lairs"); json.dump({**{k: meta[k] for k in keys}, "gate": {"box": box, "slots": slots, "page": [w, page.shape[0]], "plate": [w, h], "states": list(crops)}}, open(f"{out}/place.json", "w"), separators=(",", ":"))
