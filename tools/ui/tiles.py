"""The painted square pictures of the interface: what is on them stands in tiles.json next to this file.

tiles.py list <rawdir> <list.json>        the pictures to paint, for tools/art/pics.py (FLUX.2 klein 4B, Apache-2.0)
tiles.py pack <rawdir> [id ...]           crop, darken towards the edge, 192 px, all on assets/ui/tiles.mips.webp with their
                                          names in assets/ui/tiles.json; what <rawdir> lacks stays as it is on the sheet
tiles.py look <sheet.jpg> [cell]          every tile with its name, to look at
<rawdir> also holds hero_<id>.png, cut from the painted portraits; "empty" and "pause" are drawn here.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = f"{HERE}/../../assets/ui"; SHEET = f"{OUT}/tiles.mips.webp"; BOOK = f"{OUT}/tiles.json"
SIZE = 192; EDGE = 4; CELL = SIZE + 2 * EDGE; COLUMNS = 16   # the game knows these too: src/game/kit.rs


def subjects():
    book = json.load(open(f"{HERE}/tiles.json")); seeds = book.get("seeds", {})
    return {name: (book["style"].format(subject=what, ground=group["ground"]), seeds.get(name, 7)) for group in book["groups"].values() for name, what in group["tiles"].items()}


def drawn():
    """What needs no painter."""
    from PIL import Image; import numpy as np
    y, x = np.mgrid[-1:1:SIZE * 1j, -1:1:SIZE * 1j]; glow = np.clip(1 - np.hypot(x, y) * .75, 0, 1)[..., None]; ground = lambda c: (np.array([14, 18, 28]) + glow * np.array(c)).clip(0, 255).astype(np.uint8)
    bars = ground((20, 23, 30)); s = SIZE / 192; [bars.__setitem__((slice(int(56 * s), int(136 * s)), slice(int(a * s), int((a + 22) * s))), (238, 214, 160)) for a in (62, 108)]
    return {"empty": Image.fromarray(ground((14, 16, 22))), "pause": Image.fromarray(bars)}


def tile(path):
    from PIL import Image; import numpy as np
    y, x = np.mgrid[-1:1:SIZE * 1j, -1:1:SIZE * 1j]; edge = np.clip((np.maximum(abs(x), abs(y)) - .72) / .28, 0, 1); shade = (1 - .5 * edge ** 1.6)[..., None]
    im = Image.open(path).convert("RGB"); w, h = im.size; cut = round(min(w, h) * .03); im = im.crop((cut, cut, w - cut, h - cut)).resize((SIZE, SIZE), Image.LANCZOS)
    return Image.fromarray((np.asarray(im, np.float32) * shade).astype(np.uint8))


def places(names): return {n: (i % COLUMNS * CELL + EDGE, i // COLUMNS * CELL + EDGE) for i, n in enumerate(names)}


def on_the_sheet():
    from PIL import Image
    if not os.path.exists(BOOK): return {}
    page = Image.open(SHEET).convert("RGB"); return {n: page.crop((x, y, x + SIZE, y + SIZE)) for n, (x, y) in places(json.load(open(BOOK))).items()}


def pack(raw, names):
    from PIL import Image; import numpy as np
    have = on_the_sheet(); have.update(drawn()); found = {f[:-4] for f in os.listdir(raw) if f.endswith(".png")}
    for n in names or sorted(found): have[n] = tile(f"{raw}/{n}.png")
    heroes = [n for n in have if n.startswith("hero_")]; order = [n for n in [*subjects(), *sorted(heroes), *drawn()] if n in have]; print("missing:", *[n for n in subjects() if n not in have])
    page = np.zeros((-(-len(order) // COLUMNS) * CELL, COLUMNS * CELL, 3), np.uint8)
    # every tile runs on over its edge, so that its small copies do not mix with its neighbours
    for n, (x, y) in places(order).items(): page[y - EDGE:y + SIZE + EDGE, x - EDGE:x + SIZE + EDGE] = np.pad(np.asarray(have[n]), ((EDGE, EDGE), (EDGE, EDGE), (0, 0)), "edge")
    Image.fromarray(page).save(SHEET, quality=88, method=6); json.dump(order, open(BOOK, "w"), indent=0); print(len(order), "tiles", page.shape, os.path.getsize(SHEET) // 1024, "KB")


def look(path, cell=150):
    from PIL import Image, ImageDraw
    have = on_the_sheet(); cols = 14; page = Image.new("RGB", (cols * cell, -(-len(have) // cols) * (cell + 14)), (24, 24, 28)); draw = ImageDraw.Draw(page)
    for i, (n, im) in enumerate(have.items()): x, y = i % cols * cell, i // cols * (cell + 14); page.paste(im.resize((cell - 6, cell - 6)), (x + 3, y + 3)); draw.text((x + 4, y + cell - 2), n[:24], fill=(230, 210, 150))
    page.save(path, quality=86)


what, *rest = sys.argv[1:] or [""]
if what == "list":
    jobs = [{"out": f"{rest[0]}/{n}.png", "size": "512x512", "seed": seed, "prompt": text, "label": n} for n, (text, seed) in subjects().items()]; json.dump(jobs, open(rest[1], "w")); print(len(jobs), "pictures")
elif what == "pack": pack(rest[0], rest[1:])
elif what == "look": look(rest[0], int(rest[1]) if len(rest) > 1 else 150)
else: sys.exit(__doc__)
