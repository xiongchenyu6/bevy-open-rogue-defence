#!/usr/bin/env python3
"""Makes the two faces of the interface: one for text, one for titles.

uv run --no-project --with fonttools==4.63.0 tools/ui/font.py <folder with the original faces>

Latin letters and figures come from Alegreya Sans and Alegreya, Chinese from Noto Sans SC and Noto
Serif SC, cut down to the characters of the player-facing sources listed in src/game/localization.rs.
Run it after changing what the player reads. The originals: assets/fonts/SOURCE.md.
"""
import re
import sys
import tempfile
from pathlib import Path

from fontTools import merge, subset
from fontTools.ttLib import TTFont
from fontTools.ttLib.scaleUpem import scale_upem
from fontTools.varLib import instancer

ROOT = Path(__file__).resolve().parents[2]
FONTS = ROOT / "assets/fonts"
GAME = ROOT / "src/game"
# (file, latin face, its weight, how much larger it is set, chinese face, its weight)
FACES = [
    ("text.ttf", "AlegreyaSans-Medium.ttf", None, 1.10, "NotoSansSC[wght].ttf", 460),
    ("title.ttf", "Alegreya[wght].ttf", 800, 1.06, "NotoSerifSC[wght].ttf", 800),
]


def characters():
    listed = (GAME / "localization.rs").read_text().split("PLAYER_FACING_SOURCES: &[&str] = &[")[1]
    files = re.findall(r'include_str!\("(.+?)"\)', listed.split("];")[0])
    text = "".join((GAME / file).read_text() for file in files)
    return {ord(c) for c in text if c.isprintable()} | set(range(0x20, 0x7F))


def cut(font, wanted):
    options = subset.Options(
        layout_features=["kern"],
        notdef_outline=True,
        name_IDs=["*"],
        hinting=False,
        drop_tables=["GDEF", "BASE", "STAT", "DSIG", "vhea", "vmtx", "VORG", "MVAR", "HVAR", "VVAR", "avar"],
    )
    cutter = subset.Subsetter(options)
    cutter.populate(unicodes=wanted)
    cutter.subset(font)


def at_weight(font, weight):
    if weight:
        instancer.instantiateVariableFont(font, {"wght": weight}, inplace=True)
    return font


def lining_figures(font):
    """figures as tall as capitals and, where the face has them, all equally wide"""
    gsub = font["GSUB"].table
    for tag in ("lnum", "tnum"):
        swap = {}
        for record in gsub.FeatureList.FeatureRecord:
            if record.FeatureTag == tag:
                for index in record.Feature.LookupListIndex:
                    for table in gsub.LookupList.Lookup[index].SubTable:
                        table = getattr(table, "ExtSubTable", table)
                        swap |= getattr(table, "mapping", {})
        for cmap in font["cmap"].tables:
            for code in range(ord("0"), ord("9") + 1):
                name = cmap.cmap.get(code)
                if name in swap:
                    cmap.cmap[code] = swap[name]


def face(folder, out, latin, latin_weight, scale, chinese, chinese_weight, wanted):
    a = at_weight(TTFont(folder / latin), latin_weight)
    lining_figures(a)
    # signs that belong to the Chinese text as well keep its width
    own = {c for c in wanted if c in a.getBestCmap() and (c < 0x250 or c in (0x2013, 0x2019))}
    cut(a, own)
    b = at_weight(TTFont(folder / chinese), chinese_weight)
    rest = {c for c in wanted if c in b.getBestCmap()} - own
    cut(b, rest)
    missing = wanted - own - rest
    if missing:
        sys.exit(f"{out}: nobody has {''.join(map(chr, sorted(missing)))}")
    units = b["head"].unitsPerEm
    scale_upem(a, round(units * scale))
    a["head"].unitsPerEm = units
    with tempfile.TemporaryDirectory() as folder:
        paths = [f"{folder}/{i}.ttf" for i in range(2)]
        b.save(paths[0])
        a.save(paths[1])
        font = merge.Merger().merge(paths)
    # none of the faces has the space at which no line ends, see `held` in src/game/kit.rs
    for table in font["cmap"].tables:
        table.cmap[0x202F] = table.cmap[0x20]
    title = f"Rogue Commander {Path(out).stem.title()}"
    for record in font["name"].names:
        if record.nameID in (1, 3, 4, 16):
            record.string = title
        elif record.nameID == 6:
            record.string = title.replace(" ", "")
    font.save(FONTS / out)
    print(out, len(own), "+", len(rest), "characters,", (FONTS / out).stat().st_size, "bytes")


def main():
    wanted = characters()
    for spec in FACES:
        face(Path(sys.argv[1]), *spec, wanted)


if __name__ == "__main__":
    main()
