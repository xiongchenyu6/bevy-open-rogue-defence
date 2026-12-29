"""What all six battlefields share: the lane, its parapets and the gate in its four states."""
import random
from kit import *

LANE = 4.9           # half width of the level road
FRONT = -5.2         # the face of the gate that the enemy strikes
LAIRS = ((2.2, 8.9), (7.3, 8.9), (12.4, 8.9))    # where the camp leaders sleep, on a ledge 0.88 m above the road


def clear_of_lairs(x, y, r=3.0): return all(math.hypot((x - a) / 1.2, y - c) > r for a, c in LAIRS)


def level_lairs(X, Y, Z):
    for x, y in LAIRS: Z = mix(Z, .88, smooth(2.6, 1.7, np.hypot((X - x) / 1.12, Y - y)))
    return Z


def tint_lairs(X, Y, C, n, m):
    """burnt ground, pale sand and sick moss round the three of them"""
    for (x, y), r, c, v in zip(LAIRS, (2.4, 2.3, 2.4), ((.055, .040, .036), (.23, .25, .24), (.085, .11, .035)), (.3, .15, .3)): C = mix(C, np.array(c) * (1 + v * m[..., None]), smooth(r + .8, r - .5, np.hypot((X - x) / 1.1, Y - y) + .35 * n))
    return C


def lane(paving="paving.flag", drift=(.215, .165, .115), much=.10, seed=41):
    """the level road, with earth, sand or snow drifted along its edges"""
    b = Build("road"); b.box(-26, -5.7, -.6, 32, 5.75, 0, paving); b.done()
    dirt = lambda X, Y: smooth(.10, .42, fbm(X * .28, Y * .5, seed) + .55 * smooth(3.2, 4.9, np.abs(Y)) - much)
    land("road_drift", -25, -4.95, 31, 4.95, lambda X, Y: .012 + .03 * dirt(X, Y), lambda X, Y, Z, s: np.array(drift) * (1 + .18 * vnoise(X * 2.4, Y * 2.4, 6)[..., None]), .09, keep=lambda X, Y: dirt(X, Y) > .30)


def viaduct(wall="stone", cap="stone_pale", dark="stone_dark"):
    """retaining wall under the near parapet, carried on arches"""
    b = Build("viaduct"); b.box(-26, -6.05, -.42, 32, -5.45, -.12, cap, .04); b.box(-26, -5.95, -1.6, 32, -5.5, -.42, wall + ".block"); b.box(-26, -6.1, -1.85, 32, -5.5, -1.6, cap, .04)
    x = -24.0
    while x < 32:
        b.box(x - .85, -6.35, -14, x + .85, -5.5, -1.85, wall + ".block"); b.box(x - .95, -6.45, -3.5, x + .95, -5.5, -3.25, cap, .04); w = 2.15; n = 12; cx = x + .85 + w
        arch = [(cx - w * math.cos(math.pi * k / n), -3.4 + w * .72 * math.sin(math.pi * k / n)) for k in range(n + 1)]; face = [(x + .85, -1.85), (x + .85, -3.4)] + arch[1:-1] + [(x + .85 + 2 * w, -3.4), (x + .85 + 2 * w, -1.85)]; b.upright(face, -6.0, -5.5, wall + ".block")
        for k in range(n): a, c = math.pi * k / n, math.pi * (k + 1) / n; q = lambda t, r: (cx - r * math.cos(t), -3.4 + r * (.72 if r <= w else .74) * math.sin(t)); b.upright([q(a, w), q(c, w), q(c, w + .34), q(a, w + .34)], -6.12, -5.9, cap if k % 2 else wall)
        b.box(x + .85, -4.2, -14, x + .85 + 2 * w, -4.0, -1.6, dark + ".block"); x += 1.7 + 2 * w
    b.done()


def stream(x, bank, mat="tide", kind="water", pale="stone_pale", stone="stone", rock="rock", low=-13, high=True):
    """from the heights behind, under the road, out of a stone mouth and down; bank(X, Y) is the ground it runs over"""
    w = Build(kind + "_stream"); path = [(x + .3 * float(vnoise(y * .5, 0, 2)), y, float(bank(np.array([[x]]), np.array([[y]]))[0, 0]) + .10) for y in np.arange(5.9, 12.6, .35)]
    for (ax, ay, az), (bx, by, bz) in zip(path, path[1:]): w.add([(ax - .48, ay, az), (ax + .48, ay, az), (bx + .48, by, bz), (bx - .48, by, bz)], [(0, 1, 2, 3)], mat)
    w.done(); f = Build(kind + "_fall"); high and f.add([(x - .5, 12.5, .3), (x + .5, 12.5, .3), (x + .42, 13.3, 3.4), (x - .42, 13.3, 3.4), (x + .40, 14.2, 5.6), (x - .40, 14.2, 5.6), (x + .4, 15.5, 7.2), (x - .4, 15.5, 7.2)], [(0, 1, 2, 3), (3, 2, 4, 5), (5, 4, 6, 7)], mat)
    steps = [(-6.35, -.98), (-6.75, -1.25), (-7.05, -2.2), (-7.2, -4.5), (-7.3, -8), (-7.35, low)]; [f.add([(x - .42, a, b), (x + .42, a, b), (x + .42, c, d), (x - .42, c, d)], [(3, 2, 1, 0)], mat) for (a, b), (c, d) in zip(steps, steps[1:])]; f.done()
    s = Build("spout"); s.box(x - .85, -6.5, -1.7, x + .85, -5.6, -.30, pale, .06); s.box(x - .52, -6.75, -1.35, x + .52, -6.4, -1.12, stone, .04); s.box(x - .44, -6.52, -1.12, x + .44, -6.45, -.55, "soot"); s.box(x - .85, 5.62, -.1, x + .85, 6.05, .30, pale, .04); s.done()
    b = Build("stream_rocks"); g = random.Random(4)
    for i in range(22): y = 6.2 + 6.2 * i / 21; q = -1 if i % 2 else 1; b.at(x + q * g.uniform(.62, .95) + .3 * float(vnoise(y * .5, 0, 2)), y, g.uniform(-.05, .25), rz=g.uniform(0, 360)); b.boulder(g.uniform(.20, .42), pale if i % 3 == 0 else rock, 200 + i, .75, .35, 2, 6); b.__exit__()
    b.done()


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


def turret_top(b, kind, h, m, cap, roof, crest):
    """what the two turrets beside the door wear"""
    if kind == "merlons":
        for k in range(9):
            with b.at(0, 0, 0, rz=40 * k + 10): b.box(.92, -.26, h, 1.28, .26, h + .66, m, .04); b.box(.88, -.30, h + .66, 1.32, .30, h + .78, cap, .03)
    elif kind == "domes": b.lathe([(1.38, h), (1.42, h + .16), (1.22, h + .20)], cap, 22); b.lathe([(1.20, h + .18), (1.24, h + .5), (1.10, h + .95), (.74, h + 1.35), (.24, h + 1.62), (.10, h + 1.9)], roof + ".tile", 22); b.lathe([(.12, h + 1.85), (.18, h + 2.0), (.05, h + 2.15), (.01, h + 2.6)], crest, 10)
    elif kind == "cones": b.lathe([(1.56, h - .08), (1.02, h + .75), (.52, h + 1.65), (.03, h + 2.7)], roof + ".tile", 22, smooth=False); b.tube([(0, 0, h + 2.6), (0, 0, h + 3.2)], [.05, .01], crest, 6)
    elif kind == "stacks":   # iron-bound chimneys
        b.lathe([(1.30, h), (1.30, h + .22), (.95, h + .3), (.80, h + 1.3), (.92, h + 1.36), (.92, h + 1.6), (.66, h + 1.6), (.62, h + 1.2)], m, 18); b.lathe([(.90, h + .75), (.92, h + .92)], crest, 18); b.lathe([(.62, h + 1.3), (.02, h + 1.34)], "lava", 14)
    elif kind == "thorns":
        b.lathe([(1.36, h), (1.36, h + .18), (.9, h + .22)], cap, 22); b.lathe([(.86, h + .2), (.66, h + .9), (.24, h + 2.1), (.02, h + 3.5)], roof + ".tile", 8, math.pi / 8, smooth=False)
        for k in range(8):
            with b.at(0, 0, 0, rz=45 * k): b.tube([(1.12, 0, h + .1), (1.36, 0, h + .7), (1.18, 0, h + 1.5)], [.14, .11, .005], cap, 5)


def gate(state, wall="stone", cap="stone_pale", roof="roof", wood="wood", metal="iron", crest="bronze", cloth="cloth_red", trim="cloth_gold", tower_h=5.6, near_roof=False, tops="merlons", slit="soot"):
    """wall across the lane with a gatehouse in the middle and a tower at each end; bitten away as it takes damage"""
    m, r = wall + ".block", random.Random(9); bite = {"whole": 0, "cracked": .35, "broken": .8, "fallen": 1}[state]; b = Build("gate_wall"); x0, x1, top = FRONT - 1.9, FRONT, 3.3
    # the curtain in short lengths, so that each can lose height
    for s in (-1, 1):
        n = 5
        for i in range(n):
            a, c = s * (1.95 + (5.75 - 1.95) * i / n), s * (1.95 + (5.75 - 1.95) * (i + 1) / n); a, c = min(a, c), max(a, c); hit = {"cracked": .5 * (i == 2 and s > 0), "broken": (1.0 if i == 1 and s > 0 else .8 if i == 2 and s > 0 else .7 if i == 3 and s < 0 else 0), "fallen": (2.4 if i < 2 else 1.7 if i == 2 else .8) * (1.0 if s > 0 else .85)}.get(state, 0); z = top - hit
            b.box(x0, a, -.3, x1, c, z, m)
            if hit < .1: b.box(x0 - .06, a, z - .22, x1 + .10, c, z, cap); crenels(b, x0, x1, a + .06, c - .06, z, m, sides="X", size=.66, gap=.4, cap=cap); b.box(x0, a, z, x0 + .28, c, z + .5, m)
    # plinth and string course tie it together
    if state != "fallen": b.box(x1, -5.75, -.2, x1 + .16, -2.9, .5, cap, .05); b.box(x1, 2.9, -.2, x1 + .16, 5.75, .5, cap, .05)
    # gatehouse: two half round turrets, lintel and a hood over the door
    for s in (-1, 1):
        lost = {"broken": .7 * (s > 0), "fallen": 2.6 if s > 0 else 1.5}.get(state, 0); h = 4.7 - lost
        with b.at(FRONT - .95, s * 2.45):
            b.lathe([(1.30, -.2), (1.22, .5), (1.12, .75), (1.10, h - .7), (1.26, h - .35), (1.26, h)] if lost < .1 else [(1.30, -.2), (1.22, .5), (1.12, .75), (1.10, h)], m, 22)
            if lost < .1: turret_top(b, tops, h, m, cap, roof, crest)
            for a in (-12, 0):
                with b.at(0, 0, 2.0, rz=a * s): b.box(1.02, -.07, 0, 1.13, .07, .75, slit)
    if state != "fallen":
        b.box(x0, -1.6, 3.05, x1 - .02, 1.6, 4.05, m); b.box(x0 - .05, -1.75, 4.05, x1 + .12, 1.75, 4.27, cap, .04); crenels(b, x0, x1, -1.7, 1.7, 4.27, m, sides="X", size=.6, gap=.42, h=.62, cap=cap)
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
    round_tower("tower_far", FRONT - 1.0, 7.0, -.4, tower_h + .9, 1.75, (3.0, roof), 11, m, ((-62, 2.4), (-20, 3.6)), cap=cap, glow=slit); round_tower("tower_near", FRONT - 1.0, -7.05, -9.0, tower_h - 1.0, 1.75, (3.0, roof) if near_roof else None, 11, m, ((-80, 2.0), (-35, 2.8), (-60, -2.5), (-100, -4.5)), cap=cap, glow=slit)
    for y in (-3.05, 3.05): torch(FRONT + .28, y * 1.0, 1.9)


def ember_den(x, y, rock="rock"):
    cliff("lair_rock", [(x - 3.0, y + 1.4), (x - 1.8, y + 2.5), (x + 1.8, y + 2.6), (x + 2.6, y + 1.9)], .3, lambda t, px, py: 3.4 + 1.0 * math.sin(t * 9), .22, 4, .8, .22, lambda X, Y, Z, C: mix(C * .55, np.array((.03, .025, .025)), smooth(2.6, .8, Z)), mat=rock)
    b = Build("ember_den"); n = 16; b.upright([(x - 1.35 * math.cos(math.pi * k / n), .7 + 2.1 * math.sin(math.pi * k / n) ** .8) for k in range(n + 1)], y + 1.35, y + 1.6, "soot"); b.upright([(x - .8 * math.cos(math.pi * k / n), .7 + 1.1 * math.sin(math.pi * k / n)) for k in range(n + 1)], y + 1.30, y + 1.36, "ember")
    for k in range(9): a = math.pi * k / 8; b.at(x - 1.6 * math.cos(a), y + 1.35, .75 + 2.2 * math.sin(a), rz=k * 40); b.boulder(.52, "basalt", 40 + k, .9, .4, 2, 6); b.__exit__()
    b.done(); LAMPS.append((x, y + .9, 1.5, "glow", (1.0, .30, .06))); r = random.Random(3); c = Build("ember_cracks")
    for i in range(7):
        a = i * TAU / 7 + .3; p = (x + math.cos(a) * .5, y - .2 + math.sin(a) * .4, .905); pts = [p]
        for _ in range(4): a += r.uniform(-.5, .5); p = (p[0] + math.cos(a) * .42, p[1] + math.sin(a) * .36, .905); pts.append(p)
        c.tube(pts, [.05, .06, .05, .035, .01], "lava", 5)
    c.done(); bones(x - 1.7, y - .9, .9, .8, 8, 2); bones(x + 1.8, y - .7, .9, .6, 6, 5)
    for i, (dx, dy) in enumerate(((-2.4, -.2), (2.4, .1), (-2.1, 1.0))): stakes([(x + dx, y + dy)], .9, i, 1.7, (.2, -.3), "soot")


def tide_pool(x, y, rock="rock", pale="stone_pale", stone="stone"):
    b = Build("tide_rim"); n = 22
    for k in range(n): a = k * TAU / n; b.at(x + math.cos(a) * 2.1, y + .5 + math.sin(a) * 1.45, .86, rz=k * 47); b.boulder(.30 + .14 * (k * 7 % 5) / 4, pale if k % 3 else stone, 60 + k, .75, .35, 2, 5); b.__exit__()
    for k, (dx, dy, h) in enumerate(((-2.2, 1.3, 1.3), (-1.8, 1.7, 1.9), (2.1, 1.4, 1.6), (2.5, .9, 1.0), (1.7, 1.8, 1.1))): b.at(x + dx, y + dy, .7, rz=k * 50, ry=(-14 if dx < 0 else 14)); b.lathe([(.05, 0), (.26, .15), (.22, h * .7), (.01, h)], "crystal", 6, smooth=False); b.__exit__()
    b.done(); w = Build("water_tide"); w.prism([(x + math.cos(k * TAU / n) * 1.95, y + .5 + math.sin(k * TAU / n) * 1.3) for k in range(n)], .6, .93, "tide"); w.done(); LAMPS.append((x, y + .6, 1.4, "glow", (.10, .75, .85)))
    cliff("lair_rock", [(x - 2.4, y + 2.4), (x, y + 2.8), (x + 2.4, y + 2.4)], .4, lambda t, px, py: 3.2 + .7 * math.sin(t * 7 + 1), .28, 9, .7, .22, mat=rock); f = Build("water_fall"); f.add([(x - .42, y + 1.75, .95), (x + .42, y + 1.75, .95), (x + .34, y + 2.25, 3.0), (x - .34, y + 2.25, 3.0), (x + .3, y + 3.2, 3.4), (x - .3, y + 3.2, 3.4)], [(0, 1, 2, 3), (3, 2, 4, 5)], "tide"); f.done()


def plague_mire(x, y, rock="rock"):
    b = Build("water_mire"); n = 20; b.prism([(x + math.cos(k * TAU / n) * (1.75 + .25 * math.sin(k * 2.3)), y + .7 + math.sin(k * TAU / n) * 1.15) for k in range(n)], .6, .915, "plague"); b.done(); LAMPS.append((x, y + .8, 1.3, "glow", (.40, .85, .15))); m = Build("fungus"); r = random.Random(6)
    for k in range(15):
        a, d = r.uniform(-.3, math.pi + .3), r.uniform(1.9, 2.7); s = r.uniform(.5, 1.25); m.at(x + math.cos(a) * d, y + .5 + math.sin(a) * d * .75, .82, scale=s, ry=r.uniform(-12, 12)); m.lathe([(.13, 0), (.09, .3), (.10, .62)], "bone", 9); m.lathe([(.10, .58), (.46, .55), (.42, .72), (.24, .90), (.02, .96)], "plague" if k % 3 == 0 else "leaf_violet", 14); m.__exit__()
    m.done(); dead_tree(x + 2.3, y + 1.9, .9, 4.6, 4, "bark"); cliff("lair_rock", [(x - 2.6, y + 2.6), (x, y + 2.9), (x + 2.6, y + 2.5)], .4, lambda t, px, py: 2.9 + .8 * math.sin(t * 8 + 2), .3, 14, .7, .22, lambda X, Y, Z, C: mix(C, np.array((.09, .13, .04)), smooth(1.9, .8, Z) * .7), mat=rock); bones(x - 1.9, y - .6, .9, .7, 7, 8)


def lairs(rock="rock", pale="stone_pale", stone="stone"): ember_den(*LAIRS[0], rock); tide_pool(*LAIRS[1], rock, pale, stone); plague_mire(*LAIRS[2], rock)


def yard(cloth="cloth_red", trim="cloth_gold", cloth2="cloth_blue", trim2="cloth_pale"):
    """behind the gate: the garrison's court"""
    tent(-13.6, 8.0, .05, 24, 3.4, 4.0, 2.5, cloth, trim); tent(-9.6, 9.6, .05, -8, 2.8, 3.4, 2.2, cloth2, trim2); spears(-10.4, 4.2, .0, 10); cart(-14.2, 3.0, 0, 200); brazier(-9.0, 5.6, .05, 1.1); banner(-8.6, 6.6, 0, 4.4, 1.0, cloth, trim, 20, seed=2); banner(-15.4, 5.4, 0, 4.4, 1.0, cloth, trim, 12, seed=5)
    b = Build("stores"); crate(b, -11.8, 6.4, .05, .8, 10); crate(b, -12.6, 6.0, .05, .7, -14); crate(b, -12.1, 6.3, .82, .6, 25); barrel(b, -10.9, 6.6, .05); barrel(b, -10.3, 6.9, .05, .9); barrel(b, -8.9, -4.2); barrel(b, -9.5, -4.4, 0, .9); crate(b, -10.5, -4.3, 0, .75, 8); b.done()


def outer_gate(mat="stone", low=-9):
    """what is left of the outer wall, where the enemy comes through"""
    for y, h, s in ((7.1, 3.4, 1), (-7.0, 1.2, -1)):
        b = Build("ruin"); b.at(17.0, y); b.lathe([(1.9, low if y < 0 else -.4), (1.75, .6), (1.7, h - .5), (1.66, h)], mat + ".block", 24); r = random.Random(int(h * 10))
        for k in range(11): a = k * TAU / 11; t = r.uniform(.2, 1.2) if k % 3 else 0; b.at(math.cos(a) * 1.35, math.sin(a) * 1.35, h - .1, rz=math.degrees(a)); b.box(-.32, -.42, 0, .32, .42, t + .12, mat + ".block", .05); b.__exit__()
        b.__exit__(); b.done(); rubble(16.0, y - s * 1.8, 0, .8, 20, 11 + s, mat, .42); rubble(18.3, y - s * 1.7, 0, .8, 14, 14 + s, mat, .4)
    stakes([(17.7, 4.6), (18.3, 3.9), (17.5, 3.6)], 0, 3, 2.1, (-1.1, -.1), "wood_dark"); stakes([(18.6, -4.7), (17.9, -4.3)], 0, 4, 2.0, (-1.0, .1), "wood_dark"); banner(18.8, 5.0, 0, 4.8, 1.1, "cloth_dark", "blood", 70, .3, seed=9, torn=1.0); banner(17.0, 7.4, 3.4, 3.0, .9, "cloth_dark", "blood", 60, .3, seed=4, torn=1.0)
    brazier(19.6, -4.7, 0, 1.2)
