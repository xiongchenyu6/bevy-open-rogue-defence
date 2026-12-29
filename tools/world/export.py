"""Turn a painted battlefield into the files the game loads.

plate.mips.webp  the painting, 4096 wide
gate.mips.webp   the same corner of it for each damaged state of the gate, one below the other
height.webp  lossless, half the size: R,G height above -16 m in millimetres (high, low byte), B surface (0 solid, 128 water, 200 falling water); the gate's states follow below
aux.webp     a quarter of the size: R,G horizontal normal (x, z), B how far the wind moves the surface, A how much of the key light reaches it
place.json   view, light, lamps, lairs, and where the key light reaches people on the road
still.mips.webp  the painting for the menus (assets/ui/places/<place>.mips.webp), 1920 wide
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


def turned(p): return [round(float(v), 4) for v in (p[0], p[2], -p[1])]


def sink(img, z, deep):
    """the ground far below the road goes under in the colour of the depth, so that the road stands out"""
    z = cv2.resize(z.astype(np.float32), img.shape[1::-1], interpolation=cv2.INTER_AREA); k = np.clip((deep["from"] - z) / (deep["from"] - deep["to"]), 0, 1); k = cv2.dilate((k * k * (3 - 2 * k) * deep["amount"]).astype(np.float32), np.ones((5, 5)))[..., None]
    return np.clip(img * (1 - k) + np.array(deep["colour"][::-1], np.float32) * 255 * k, 0, 255).astype(np.uint8)


def conquered(img, ids, names):
    """the banners on the outer tower are the enemy's: red in every place; their golden hems stay"""
    flag = np.zeros(max(map(int, names)) + 2, np.float32)
    for i, n in names.items(): flag[int(i)] = n == "banner"
    k = flag[ids]; k[:, :int(k.shape[1] * .88)] = 0; k = cv2.GaussianBlur(cv2.dilate(cv2.resize(k, img.shape[1::-1]), np.ones((5, 5))), (0, 0), 1.2)
    hsv = cv2.cvtColor(img, cv2.COLOR_BGR2HSV); h, s, v = cv2.split(hsv); k[(h > 14) & (h < 34) & (s > 90)] = 0; k = k[..., None]
    red = cv2.cvtColor(cv2.merge([np.full_like(h, 2), np.maximum(s, 180), (v * .8).astype(np.uint8)]), cv2.COLOR_HSV2BGR); return (img * (1 - k) + red * k).astype(np.uint8)


def write(raw, out, whole, crops, box, light):
    """everything in the game's axes: x along the road, y up, z towards the viewer"""
    meta = json.load(open(f"{raw}/place.json")); x0, y0, x1, y1 = box; light = dict(light); deep, tone = light.pop("deep", None), light.pop("tone", 1)  # tone: a pale painting is darkened so that light and people stand out from it
    whole, crops = (whole * tone).astype(np.uint8), {k: (v * tone).astype(np.uint8) for k, v in crops.items()}
    if deep: z = lambda state: np.load(f"{raw}/data.{state}.npz")["z"]; whole = sink(whole, z("whole"), deep); crops = {s: sink(c, z(s)[y0:y1, x0:x1], deep) for s, c in crops.items()}
    names = meta["objects"]["whole"]; whole = conquered(whole, np.load(f"{raw}/data.whole.npz")["ids"], names); webp(f"{out}/still.mips.webp", cv2.resize(whole, (1920, 1200), interpolation=cv2.INTER_AREA), 82)
    webp(f"{out}/plate.mips.webp", whole, 90); webp(f"{out}/gate.mips.webp", np.concatenate(list(crops.values())), 90); high, d = heights(raw, "whole", meta["objects"]["whole"]); h, w = high.shape[:2]; bw, bh = x1 - x0, y1 - y0; row = w // bw
    page = np.zeros((h + -(-len(crops) // row) * bh, w, 3), np.uint8); page[:h] = high; slots = []
    for i, state in enumerate(crops): x, y = i % row * bw, h + i // row * bh; page[y:y + bh, x:x + bw] = heights(raw, state, meta["objects"][state])[0][y0:y1, x0:x1]; slots.append([x, y])
    webp(f"{out}/height.webp", page, 101); sway = np.zeros(max(map(int, meta["objects"]["whole"])) + 2, np.float32)
    for i, n in meta["objects"]["whole"].items(): sway[int(i)] = SWAY.get(n, 0)
    small = (w // 2, h // 2); shrink = lambda a, s: cv2.resize(cv2.GaussianBlur(a.astype(np.float32), (0, 0), s), small, interpolation=cv2.INTER_AREA); n = shrink(d["normal"].astype(np.float32) / 127, 1.2)
    webp(f"{out}/aux.webp", np.clip(np.dstack([shrink(sway[d["ids"]], 4) * 255, 128 - n[..., 1] * 127, n[..., 0] * 127 + 128, shrink(d["sun"], 1.5)]), 0, 255).astype(np.uint8), 90)
    lit = meta["lane"]; grid = cv2.GaussianBlur(np.array(lit["lit"], np.float32), (0, 0), .7); lit["lit"] = "".join("0123456789abcdef"[int(round(v * 15))] for v in grid.ravel())
    json.dump({"size": meta["size"], **{k: turned(meta[k]) for k in ("centre", "right", "up", "look", "key")}, "lamps": [{"at": turned(l[:3]), "kind": l[3], "colour": l[4]} for l in meta["lamps"]], "lairs": [[x, -y] for x, y in meta["lairs"]], "lane": lit, "light": light, "gate": {"box": [x0 / w, y0 / h, x1 / w, y1 / h], "slots": slots}}, open(f"{out}/place.json", "w"), separators=(",", ":"))
