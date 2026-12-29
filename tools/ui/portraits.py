"""The painted portraits of the commanders: what they show stands in portraits.json next to this file.

portraits.py list <rawdir> <sheetdir> <list.json>   the pictures to paint, two of each, from the picture sheets of the cast
portraits.py cut <rawdir> <tiledir>                 assets/ui/portraits/<hero>.webp, and <tiledir>/hero_<hero>.png for tiles.py
In portraits.json "take" is the chosen picture, "bust" what of it the portrait shows and "face" what the small tile shows:
the middle of the upper edge, or of the face, and the width, all as shares of the picture.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__)); OUT = f"{HERE}/../../assets/ui/portraits"; SIZE = (640, 800)
book = json.load(open(f"{HERE}/portraits.json"))


def paint(raw, sheets, out):
    jobs = [{"out": f"{raw}/{hero}.{n}.png", "label": f"{hero} {n}", "size": "832x1040", "seed": h["seed"] + n, "refs": [f"{sheets}/{hero}.{h['sheet']}.png"],
             "prompt": book["style"].format(subject=h["subject"], ground=h["ground"])} for hero, h in book["heroes"].items() for n in (1, 2)]
    json.dump(jobs, open(out, "w")); print(len(jobs), "pictures")


def cut(raw, tiles):
    from PIL import Image
    for hero, h in book["heroes"].items():
        im = Image.open(f"{raw}/{hero}.{h['take']}.png").convert("RGB"); w, high = im.size
        x, y, wide = h["bust"]; part = im.crop((round((x - wide / 2) * w), round(y * high), round((x + wide / 2) * w), round(y * high + wide * w * SIZE[1] / SIZE[0])))
        part.resize(SIZE, Image.LANCZOS).save(f"{OUT}/{hero}.webp", quality=88, method=6)
        x, y, wide = h["face"]; r = wide * w / 2; im.crop((round(x * w - r), round(y * high - r), round(x * w + r), round(y * high + r))).resize((512, 512), Image.LANCZOS).save(f"{tiles}/hero_{hero}.png")
        print(hero, part.size)


what, *rest = sys.argv[1:] or [""]
if what == "list": paint(*rest)
elif what == "cut": cut(*rest)
else: sys.exit(__doc__)
