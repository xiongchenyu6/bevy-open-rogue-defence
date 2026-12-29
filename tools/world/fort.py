"""What all six battlefields share: the lane, its parapets and the gate in its four states."""
import random
from kit import *

LANE = 4.9           # half width of the level road
FRONT = -5.2         # the face of the gate that the enemy strikes


def parapet(name, x0, x1, y, mat="stone.block", cap="stone_pale", gaps=(), h=.86, post=3.6, seed=0, inner=1):
    """low wall along the lane; y is its middle line, gaps are broken stretches (x, width)"""
    b = Build(name); g = random.Random(seed); x = x0
    while x < x1 - .05:
        w = min(g.uniform(1.0, 1.7), x1 - x); mid = x + w / 2; gone = max([1 - abs(mid - a) / (k / 2) for a, k in gaps if abs(mid - a) < k / 2], default=0); top = h * (1 - gone) if gone else h
        if top > .15: b.box(x + .012, y - .26, -.2, x + w - .012, y + .26, top + g.uniform(-.02, .02), mat, .03)
        if not gone: b.box(x + .012, y - .33, top, x + w - .012, y + .33, top + .13, cap, .03)
        x += w
    n = max(1, round((x1 - x0) / post))
    for i in range(n + 1):
        p = x0 + (x1 - x0) * i / n
        if any(abs(p - a) < k / 2 + .3 for a, k in gaps): continue
        b.box(p - .36, y - .36, -.2, p + .36, y + .36, h + .28, mat, .05); b.box(p - .44, y - .44, h + .28, p + .44, y + .44, h + .42, cap, .04)
        with b.at(p, y, h + .42): b.lathe([(.30, 0), (.22, .10), (.05, .30)], cap, 4, math.pi / 4, smooth=False)
    b.done()
    for a, k in gaps: rubble(a, y - inner * .1, 0, k * .42, 16, seed + int(a * 7) % 50, mat.split(".")[0], .34)


def door(b, state, wood="wood", metal="iron", crest="bronze"):
    """two leaves of heavy planks with bands and a round crest, 3.2 m wide"""
    if state == "fallen":
        for x, y, turn, tilt in ((-4.5, -1.3, 14, 6), (-6.6, 1.0, -24, -5)):
            with b.at(x, y, .16, rz=turn, ry=tilt):
                for i in range(5): b.box(-1.3 + (i % 2) * .2, -.78 + i * .32, 0, 1.3 - (i % 3) * .3, -.48 + i * .32, .15, wood, .02)
                b.box(-.9, -.8, .15, -.7, .8, .2, metal); b.box(.5, -.8, .15, .7, .8, .2, metal)
        return
    r = random.Random(4)
    for s in (-1, 1):
        lean = {"whole": 0, "cracked": 3, "broken": 11}[state] * (1 if s > 0 else -.7)
        with b.at(FRONT - .25, s * 1.6, 0, rz=lean * s):
            for i in range(5):
                y0, y1 = -s * (.02 + .315 * i), -s * (.02 + .315 * (i + 1) - .02); y0, y1 = min(y0, y1), max(y0, y1); hole = state == "broken" and i in (2, 3) or state == "cracked" and i == 3 and s > 0
                if hole: cut = r.uniform(.9, 1.5); b.box(-.1, y0, 0, .1, y1, cut, wood, .02); b.box(-.1, y0, cut + r.uniform(.5, 1.0), .1, y1, 2.95, wood, .02)
                else: b.box(-.1, y0, 0, .1, y1, 2.95, wood, .02)
            for z in (.35, 1.45, 2.5): b.box(.08, min(0, -s * 1.58), z - .10, .17, max(0, -s * 1.58), z + .10, metal, .02)
            for z in (.35, 1.45, 2.5):
                for i in range(5): b.box(.15, -s * (.17 + .315 * i) - .05, z - .05, .22, -s * (.17 + .315 * i) + .05, z + .05, metal, .02)
    if state in ("whole", "cracked"):
        with b.at(FRONT - .04, 0, 1.62, ry=90): b.lathe([(.62, 0), (.62, .10), (.50, .16), (.44, .10), (.20, .12), (.12, .22), (.02, .26)], crest, 28); [b.beam((math.cos(a) * .2, math.sin(a) * .2, .12), (math.cos(a) * .58, math.sin(a) * .58, .10), .10, .06, "gold") for a in (k * TAU / 8 for k in range(8))]


def beacon(x, y, z, stone, metal):
    """the great fire bowl over the door; the game draws its flame, which burns as high as the gate is sound"""
    b = Build("beacon")
    with b.at(x, y, z):
        b.box(-.72, -.72, 0, .72, .72, .18, stone, .04); b.lathe([(.52, .18), (.40, .30), (.34, .55), (.46, .68)], stone, 8, math.pi / 8, smooth=False)
        b.lathe([(.20, .66), (.60, .78), (.86, 1.02), (.94, 1.26), (.99, 1.30), (.95, 1.36), (.82, 1.30), (.70, 1.12), (.05, 1.06)], metal, 28); b.lathe([(.72, 1.10), (.45, 1.24), (.02, 1.30)], "soot", 14)
        for k in range(8):
            with b.at(0, 0, 0, rz=45 * k): b.tube([(.52, 0, .74), (.80, 0, .92), (1.02, 0, 1.22), (1.13, 0, 1.52)], [.05, .06, .05, .01], "gold", 6)
    b.done()


def gate(state, wall="stone", cap="stone_pale", roof="roof", wood="wood", metal="iron", crest="bronze", cloth="cloth_red", trim="cloth_gold", tower_h=5.6, near_roof=False):
    """wall across the lane with a gatehouse in the middle and a tower at each end; bitten away as it takes damage"""
    m, r = wall + ".block", random.Random(9); bite = {"whole": 0, "cracked": .35, "broken": .8, "fallen": 1}[state]; b = Build("gate_wall"); x0, x1, top = FRONT - 1.9, FRONT, 3.3
    # the curtain in short lengths, so that each can lose height
    for s in (-1, 1):
        n = 5
        for i in range(n):
            a, c = s * (1.95 + (5.75 - 1.95) * i / n), s * (1.95 + (5.75 - 1.95) * (i + 1) / n); a, c = min(a, c), max(a, c); hit = {"cracked": .5 * (i == 2 and s > 0), "broken": (1.0 if i == 1 and s > 0 else .8 if i == 2 and s > 0 else .7 if i == 3 and s < 0 else 0), "fallen": (2.4 if i < 2 else 1.7 if i == 2 else .8) * (1.0 if s > 0 else .85)}.get(state, 0); z = top - hit
            b.box(x0, a, -.3, x1, c, z, m)
            if hit < .1: b.box(x0 - .06, a, z - .22, x1 + .10, c, z, cap); crenels(b, x0, x1, a + .06, c - .06, z, m, sides="X", size=.66, gap=.4); b.box(x0, a, z, x0 + .28, c, z + .5, m)
    # plinth and string course tie it together
    if state != "fallen": b.box(x1, -5.75, -.2, x1 + .16, -2.9, .5, cap, .05); b.box(x1, 2.9, -.2, x1 + .16, 5.75, .5, cap, .05)
    # gatehouse: two half round turrets, lintel and a hood over the door
    for s in (-1, 1):
        lost = {"broken": .7 * (s > 0), "fallen": 2.6 if s > 0 else 1.5}.get(state, 0); h = 4.7 - lost
        with b.at(FRONT - .95, s * 2.45):
            b.lathe([(1.30, -.2), (1.22, .5), (1.12, .75), (1.10, h - .7), (1.26, h - .35), (1.26, h)] if lost < .1 else [(1.30, -.2), (1.22, .5), (1.12, .75), (1.10, h)], m, 22)
            if lost < .1:
                for k in range(9):
                    with b.at(0, 0, 0, rz=40 * k + 10): b.box(.92, -.26, h, 1.28, .26, h + .66, m, .04); b.box(.88, -.30, h + .66, 1.32, .30, h + .78, cap, .03)
            for a in (-12, 0):
                with b.at(0, 0, 2.0, rz=a * s): b.box(1.02, -.07, 0, 1.13, .07, .75, "soot")
    if state != "fallen":
        b.box(x0, -1.6, 3.05, x1 - .02, 1.6, 4.05, m); b.box(x0 - .05, -1.75, 4.05, x1 + .12, 1.75, 4.27, cap, .04); crenels(b, x0, x1, -1.7, 1.7, 4.27, m, sides="X", size=.6, gap=.42, h=.62)
        for y in (-1.25, -.42, .42, 1.25): b.box(x1 - .02, y - .13, 3.55, x1 + .30, y + .13, 4.05, cap, .04)
        b.box(x0, -1.6, -.25, x1 - .4, 1.6, .02, "paving_dark"); b.box(x0 + .1, -1.6, 0, x0 + .2, 1.6, 3.05, "soot")
    door(b, state, wood, metal, crest); b.done()
    if state != "fallen": beacon(FRONT - 1.0, 0, 4.27, cap, crest)
    if state in ("whole", "cracked", "broken"):
        for y in (-4.1, 4.1):
            if not (state == "broken" and y > 0): banner(FRONT + .05, y, .2, 2.75, 1.05, cloth, trim, 90, .10, pole=False, seed=int(y * 3), torn=0 if state == "whole" else .6)
    if state != "whole": rubble(FRONT + .5, 3.4, 0, .5 + bite * 1.0, int(10 + 26 * bite), 3, wall, .3 + .22 * bite)
    if state in ("broken", "fallen"): rubble(FRONT + .4, -3.6, 0, 1.2, 20, 5, wall, .42); rubble(FRONT - .4, 2.1, .1, 1.5, 30, 7, wall, .5)
    if state == "fallen": rubble(FRONT - .9, -1.9, .2, 1.9, 42, 8, wall, .55); rubble(FRONT - .9, 3.4, .6, 1.8, 40, 9, wall, .55); rubble(FRONT - 1.0, .3, 0, 1.3, 26, 10, wall, .5)
    # the end towers stand through everything
    round_tower("tower_far", FRONT - 1.0, 7.0, -.4, tower_h + .9, 1.75, (3.0, roof), 11, m, ((-62, 2.4), (-20, 3.6))); round_tower("tower_near", FRONT - 1.0, -7.05, -9.0, tower_h - 1.0, 1.75, (3.0, roof) if near_roof else None, 11, m, ((-80, 2.0), (-35, 2.8), (-60, -2.5), (-100, -4.5)))
    for y in (-3.05, 3.05): torch(FRONT + .28, y * 1.0, 1.9)
