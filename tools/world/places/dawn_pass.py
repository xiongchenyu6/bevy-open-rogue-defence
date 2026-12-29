"""Chapter 1, the Dawn Gate: a road on a viaduct along a mountain flank at sunrise, golden larches, three lairs in the rock."""
from fort import *

KEY = ((.62, -.52, .60), 4.6, (1.0, .80, .56), .035)
SKY = ((.40, .50, .78), .85)
LAMP_POWER = .8
MIST = (-3.0, 9.0, (.62, .70, .86), .80)         # it starts this high, is this deep, has this colour and covers this much
LAIRS = ((2.2, 8.9), (7.3, 8.9), (12.4, 8.9))    # where the camp leaders sleep
STREAM = -1.7


def bank(X, Y):
    """the ledge behind the lane, stepping up to the mountain"""
    n = fbm(X * .22, Y * .22, 3); Z = -.35 + 1.25 * smooth(5.9, 7.2, Y) + .16 * n + 2.6 * smooth(11.2, 14.3, Y + .9 * n) + .32 * np.maximum(Y - 14, 0)
    for x, y in LAIRS: Z = mix(Z, .88, smooth(2.6, 1.7, np.hypot((X - x) / 1.12, Y - y)))
    Z = mix(Z, -.30 + .5 * smooth(9, 12.4, Y), smooth(1.0, .45, np.abs(X - STREAM - .3 * vnoise(Y * .5, 0, 2)))); return mix(Z, .05, smooth(-6.4, -8.2, X) * smooth(12.5, 9.0, Y))


def bank_colour(X, Y, Z, steep):
    n, m = fbm(X * .35, Y * .35, 21), vnoise(X * 2.1, Y * 2.1, 5); C = np.array((.135, .125, .05)) * (1 + .22 * m[..., None]) * np.ones(X.shape + (3,)); C = mix(C, np.array((.30, .19, .05)), smooth(-.1, .45, n) * .75); C = mix(C, np.array((.20, .175, .15)) * (1 + .2 * m[..., None]), smooth(.55, 1.1, steep))
    (ax, ay), (bx, by), (cx, cy) = LAIRS; near = lambda x, y, r: smooth(r + .8, r - .5, np.hypot((X - x) / 1.1, Y - y) + .35 * n)
    C = mix(C, np.array((.055, .040, .036)) * (1 + .3 * m[..., None]), near(ax, ay, 2.4)); C = mix(C, np.array((.23, .25, .24)) * (1 + .15 * m[..., None]), near(bx, by, 2.3)); C = mix(C, np.array((.085, .11, .035)) * (1 + .3 * m[..., None]), near(cx, cy, 2.4))
    yard = smooth(-6.6, -7.8, X) * smooth(11.5, 9.0, Y); return mix(C, np.array((.21, .165, .12)) * (1 + .14 * m[..., None]), yard)


def valley(X, Y): n = fbm(X * .12, Y * .12, 8); return -11.5 + 2.6 * n + .5 * vnoise(X * .6, Y * .6, 2) - .28 * np.maximum(-Y - 10, 0) + 1.4 * smooth(-9, -6, Y) - 1.2 * smooth(0, 16, X)


def valley_colour(X, Y, Z, steep): m = vnoise(X * 1.4, Y * 1.4, 15); C = np.array((.085, .095, .06)) * (1 + .25 * m[..., None]) * np.ones(X.shape + (3,)); C = mix(C, np.array((.16, .15, .145)), smooth(.5, 1.0, steep)); return mix(C, np.array((.20, .14, .05)), smooth(.1, .5, fbm(X * .3, Y * .3, 31)) * .6)


def lane():
    b = Build("road"); b.box(-26, -5.7, -.6, 32, 5.75, 0, "paving.flag"); b.done()
    dirt = lambda X, Y: smooth(.10, .42, fbm(X * .28, Y * .5, 41) + .55 * smooth(3.2, 4.9, np.abs(Y)) - .10)   # earth drifted along the edges
    land("road_earth", -25, -4.95, 31, 4.95, lambda X, Y: .012 + .03 * dirt(X, Y), lambda X, Y, Z, s: np.array((.215, .165, .115)) * (1 + .18 * vnoise(X * 2.4, Y * 2.4, 6)[..., None]), .09, keep=lambda X, Y: dirt(X, Y) > .30)


def viaduct():
    """retaining wall under the near parapet, carried on arches"""
    b = Build("viaduct"); b.box(-26, -6.05, -.42, 32, -5.45, -.12, "stone_pale", .04); b.box(-26, -5.95, -1.6, 32, -5.5, -.42, "stone.block"); b.box(-26, -6.1, -1.85, 32, -5.5, -1.6, "stone_pale", .04)
    x = -24.0
    while x < 32:
        b.box(x - .85, -6.35, -14, x + .85, -5.5, -1.85, "stone.block"); b.box(x - .95, -6.45, -3.5, x + .95, -5.5, -3.25, "stone_pale", .04); w = 2.15; n = 12; cx = x + .85 + w
        arch = [(cx - w * math.cos(math.pi * k / n), -3.4 + w * .72 * math.sin(math.pi * k / n)) for k in range(n + 1)]; face = [(x + .85, -1.85), (x + .85, -3.4)] + arch[1:-1] + [(x + .85 + 2 * w, -3.4), (x + .85 + 2 * w, -1.85)]; b.upright(face, -6.0, -5.5, "stone.block")
        for k in range(n): a, c = math.pi * k / n, math.pi * (k + 1) / n; q = lambda t, r: (cx - r * math.cos(t), -3.4 + r * (.72 if r <= w else .74) * math.sin(t)); b.upright([q(a, w), q(c, w), q(c, w + .34), q(a, w + .34)], -6.12, -5.9, "stone_pale" if k % 2 else "stone")
        b.box(x + .85, -4.2, -14, x + .85 + 2 * w, -4.0, -1.6, "stone_dark.block"); x += 1.7 + 2 * w
    b.done()


def stream():
    """snow water from the mountain: down the rock, under the road, out of a stone mouth and into the valley"""
    x = STREAM; w = Build("water_stream"); path = [(x + .3 * float(vnoise(y * .5, 0, 2)), y, float(bank(np.array([[x]]), np.array([[y]]))[0, 0]) + .10) for y in np.arange(5.9, 12.6, .35)]
    for (ax, ay, az), (bx, by, bz) in zip(path, path[1:]): w.add([(ax - .48, ay, az), (ax + .48, ay, az), (bx + .48, by, bz), (bx - .48, by, bz)], [(0, 1, 2, 3)], "tide")
    w.done(); f = Build("water_fall"); f.add([(x - .5, 12.5, .3), (x + .5, 12.5, .3), (x + .42, 13.3, 3.4), (x - .42, 13.3, 3.4), (x + .40, 14.2, 5.6), (x - .40, 14.2, 5.6), (x + .4, 15.5, 7.2), (x - .4, 15.5, 7.2)], [(0, 1, 2, 3), (3, 2, 4, 5), (5, 4, 6, 7)], "tide")
    steps = [(-6.35, -.98), (-6.75, -1.25), (-7.05, -2.2), (-7.2, -4.5), (-7.3, -8), (-7.35, -13)]; [f.add([(x - .42, a, b), (x + .42, a, b), (x + .42, c, d), (x - .42, c, d)], [(3, 2, 1, 0)], "tide") for (a, b), (c, d) in zip(steps, steps[1:])]; f.done()
    s = Build("spout"); s.box(x - .85, -6.5, -1.7, x + .85, -5.6, -.30, "stone_pale", .06); s.box(x - .52, -6.75, -1.35, x + .52, -6.4, -1.12, "stone", .04); s.box(x - .44, -6.52, -1.12, x + .44, -6.45, -.55, "soot"); s.box(x - .85, 5.62, -.1, x + .85, 6.05, .30, "stone_pale", .04); s.done()
    b = Build("stream_rocks"); g = random.Random(4)
    for i in range(22): y = 6.2 + 6.2 * i / 21; q = -1 if i % 2 else 1; b.at(x + q * g.uniform(.62, .95) + .3 * float(vnoise(y * .5, 0, 2)), y, g.uniform(-.05, .25), rz=g.uniform(0, 360)); b.boulder(g.uniform(.20, .42), "stone_pale" if i % 3 == 0 else "rock", 200 + i, .75, .35, 2, 6); b.__exit__()
    b.done()


def ember_den(x, y):
    cliff("lair_rock", [(x - 3.0, y + 1.4), (x - 1.8, y + 2.5), (x + 1.8, y + 2.6), (x + 2.6, y + 1.9)], .3, lambda t, px, py: 3.4 + 1.0 * math.sin(t * 9), .22, 4, .8, .22, lambda X, Y, Z, C: mix(C * .55, np.array((.03, .025, .025)), smooth(2.6, .8, Z)))
    b = Build("ember_den"); n = 16; b.upright([(x - 1.35 * math.cos(math.pi * k / n), .7 + 2.1 * math.sin(math.pi * k / n) ** .8) for k in range(n + 1)], y + 1.35, y + 1.6, "soot"); b.upright([(x - .8 * math.cos(math.pi * k / n), .7 + 1.1 * math.sin(math.pi * k / n)) for k in range(n + 1)], y + 1.30, y + 1.36, "ember")
    for k in range(9): a = math.pi * k / 8; b.at(x - 1.6 * math.cos(a), y + 1.35, .75 + 2.2 * math.sin(a), rz=k * 40); b.boulder(.52, "basalt", 40 + k, .9, .4, 2, 6); b.__exit__()
    b.done(); LAMPS.append((x, y + .9, 1.5, "glow", (1.0, .30, .06))); r = random.Random(3); c = Build("ember_cracks")
    for i in range(7):
        a = i * TAU / 7 + .3; p = (x + math.cos(a) * .5, y - .2 + math.sin(a) * .4, .905); pts = [p]
        for _ in range(4): a += r.uniform(-.5, .5); p = (p[0] + math.cos(a) * .42, p[1] + math.sin(a) * .36, .905); pts.append(p)
        c.tube(pts, [.05, .06, .05, .035, .01], "lava", 5)
    c.done(); bones(x - 1.7, y - .9, .9, .8, 8, 2); bones(x + 1.8, y - .7, .9, .6, 6, 5)
    for i, (dx, dy) in enumerate(((-2.4, -.2), (2.4, .1), (-2.1, 1.0))): stakes([(x + dx, y + dy)], .9, i, 1.7, (.2, -.3), "soot")


def tide_pool(x, y):
    b = Build("tide_rim"); n = 22
    for k in range(n): a = k * TAU / n; b.at(x + math.cos(a) * 2.1, y + .5 + math.sin(a) * 1.45, .86, rz=k * 47); b.boulder(.30 + .14 * (k * 7 % 5) / 4, "stone_pale" if k % 3 else "stone", 60 + k, .75, .35, 2, 5); b.__exit__()
    for k, (dx, dy, h) in enumerate(((-2.2, 1.3, 1.3), (-1.8, 1.7, 1.9), (2.1, 1.4, 1.6), (2.5, .9, 1.0), (1.7, 1.8, 1.1))): b.at(x + dx, y + dy, .7, rz=k * 50, ry=(-14 if dx < 0 else 14)); b.lathe([(.05, 0), (.26, .15), (.22, h * .7), (.01, h)], "crystal", 6, smooth=False); b.__exit__()
    b.done(); w = Build("water_tide"); w.prism([(x + math.cos(k * TAU / n) * 1.95, y + .5 + math.sin(k * TAU / n) * 1.3) for k in range(n)], .6, .93, "tide"); w.done(); LAMPS.append((x, y + .6, 1.4, "glow", (.10, .75, .85)))
    cliff("lair_rock", [(x - 2.4, y + 2.4), (x, y + 2.8), (x + 2.4, y + 2.4)], .4, lambda t, px, py: 3.2 + .7 * math.sin(t * 7 + 1), .28, 9, .7, .22); f = Build("water_fall"); f.add([(x - .42, y + 1.75, .95), (x + .42, y + 1.75, .95), (x + .34, y + 2.25, 3.0), (x - .34, y + 2.25, 3.0), (x + .3, y + 3.2, 3.4), (x - .3, y + 3.2, 3.4)], [(0, 1, 2, 3), (3, 2, 4, 5)], "tide"); f.done()


def plague_mire(x, y):
    b = Build("water_mire"); n = 20; b.prism([(x + math.cos(k * TAU / n) * (1.75 + .25 * math.sin(k * 2.3)), y + .7 + math.sin(k * TAU / n) * 1.15) for k in range(n)], .6, .915, "plague"); b.done(); LAMPS.append((x, y + .8, 1.3, "glow", (.40, .85, .15))); m = Build("fungus"); r = random.Random(6)
    for k in range(15):
        a, d = r.uniform(-.3, math.pi + .3), r.uniform(1.9, 2.7); s = r.uniform(.5, 1.25); m.at(x + math.cos(a) * d, y + .5 + math.sin(a) * d * .75, .82, scale=s, ry=r.uniform(-12, 12)); m.lathe([(.13, 0), (.09, .3), (.10, .62)], "bone", 9); m.lathe([(.10, .58), (.46, .55), (.42, .72), (.24, .90), (.02, .96)], "plague" if k % 3 == 0 else "leaf_violet", 14); m.__exit__()
    m.done(); dead_tree(x + 2.3, y + 1.9, .9, 4.6, 4, "bark"); cliff("lair_rock", [(x - 2.6, y + 2.6), (x, y + 2.9), (x + 2.6, y + 2.5)], .4, lambda t, px, py: 2.9 + .8 * math.sin(t * 8 + 2), .3, 14, .7, .22, lambda X, Y, Z, C: mix(C, np.array((.09, .13, .04)), smooth(1.9, .8, Z) * .7)); bones(x - 1.9, y - .6, .9, .7, 7, 8)


def yard():
    """behind the gate: the garrison's court"""
    tent(-13.6, 8.0, .05, 24, 3.4, 4.0, 2.5); tent(-9.6, 9.6, .05, -8, 2.8, 3.4, 2.2, "cloth_blue", "cloth_pale"); spears(-10.4, 4.2, .0, 10); cart(-14.2, 3.0, 0, 200); brazier(-9.0, 5.6, .05, 1.1); banner(-8.6, 6.6, 0, 4.4, 1.0, turn=20, seed=2); banner(-15.4, 5.4, 0, 4.4, 1.0, turn=12, seed=5)
    b = Build("stores"); crate(b, -11.8, 6.4, .05, .8, 10); crate(b, -12.6, 6.0, .05, .7, -14); crate(b, -12.1, 6.3, .82, .6, 25); barrel(b, -10.9, 6.6, .05); barrel(b, -10.3, 6.9, .05, .9); barrel(b, -8.9, -4.2); barrel(b, -9.5, -4.4, 0, .9); crate(b, -10.5, -4.3, 0, .75, 8); b.done()


def outer_gate():
    """what is left of the outer wall, where the enemy comes through"""
    for y, h, s in ((7.1, 3.4, 1), (-7.0, 1.2, -1)):
        b = Build("ruin"); b.at(17.0, y); b.lathe([(1.9, -9 if y < 0 else -.4), (1.75, .6), (1.7, h - .5), (1.66, h)], "stone.block", 24); r = random.Random(int(h * 10))
        for k in range(11): a = k * TAU / 11; t = r.uniform(.2, 1.2) if k % 3 else 0; b.at(math.cos(a) * 1.35, math.sin(a) * 1.35, h - .1, rz=math.degrees(a)); b.box(-.32, -.42, 0, .32, .42, t + .12, "stone.block", .05); b.__exit__()
        b.__exit__(); b.done(); rubble(16.0, y - s * 1.8, 0, .8, 20, 11 + s, big=.42); rubble(18.3, y - s * 1.7, 0, .8, 14, 14 + s, big=.4)
    stakes([(17.7, 4.6), (18.3, 3.9), (17.5, 3.6)], 0, 3, 2.1, (-1.1, -.1), "wood_dark"); stakes([(18.6, -4.7), (17.9, -4.3)], 0, 4, 2.0, (-1.0, .1), "wood_dark"); banner(18.8, 5.0, 0, 4.8, 1.1, "cloth_dark", "blood", 70, .3, seed=9, torn=1.0); banner(17.0, 7.4, 3.4, 3.0, .9, "cloth_dark", "blood", 60, .3, seed=4, torn=1.0)
    brazier(19.6, -4.7, 0, 1.2)


def build(state):
    lane(); viaduct(); stream(); land("land", -26, 5.76, 34, 32, bank, bank_colour, .22); land("valley", -28, -34, 42, 6, valley, valley_colour, .45); parapet("parapet_far", -6.6, 15.4, 5.42, gaps=((10.0, 1.5),), seed=2, inner=-1); parapet("parapet_near", -4.6, 15.2, -5.42, gaps=((3.0, 1.8), (11.6, 1.3)), seed=5); parapet("parapet_yard", -26, -8.6, -5.42, seed=8)
    gate(state); yard(); outer_gate(); ember_den(*LAIRS[0]); tide_pool(*LAIRS[1]); plague_mire(*LAIRS[2])
    cliff("mountain", [(-26, 17.5), (-14, 15.6), (-6, 15.0), (2, 14.4), (8, 14.6), (14, 13.8), (22, 12.0), (36, 11.5)], .6, lambda t, x, y: 11 + 2.5 * math.sin(x * .4), .35, 2, 1.5, .4)
    keep = lambda x, y: all(math.hypot((x - a) / 1.2, y - c) > 3.0 for a, c in LAIRS) and x > -7.2 and abs(x - STREAM) > 1.3; up = lambda x, y: bank(np.array([[x]]), np.array([[y]]))[0, 0]
    for i, (x, y, h, s) in enumerate(((4.8, 11.6, 6.0, 1), (9.9, 11.5, 6.6, 2), (15.4, 10.4, 6.2, 3), (19.6, 9.6, 6.8, 4), (21.8, 11.4, 7.2, 5), (-3.9, 10.6, 6.6, 6), (-5.4, 12.6, 7.0, 7), (17.2, 12.4, 7.6, 8), (-17.6, 10.6, 7.4, 9), (-16.0, 12.6, 6.6, 10), (-11.0, 13.4, 7.2, 11), (.3, 12.4, 6.2, 12))): larch(x, y, up(x, y), h, 1.25 + .05 * (i % 4), s)
    down = lambda x, y: valley(np.array([[x]]), np.array([[y]]))[0, 0]
    for i, (x, y, _) in enumerate(spread(52, -16, -26, 18, -8.8, 12, lambda x, y: abs(x - STREAM) > 1.6, gap=2.1)): larch(x, y, down(x, y), 6.4 + (i * 37 % 10) * .25, 1.5, 20 + i, "leaf_gold" if i % 3 else "leaf_dark")
    b = Build("boulders")
    for i, (x, y, z) in enumerate(spread(28, -4, 6.2, 24, 11.5, 4, keep, up, 1.0)): b.at(x, y, z + .05, rz=i * 40); b.boulder(.28 + .5 * (i * 13 % 10) / 10, "rock", 100 + i, .8, .4, 3, 7); b.__exit__()
    b.done(); tufts(spread(620, -5, 5.9, 26, 14, 5, keep, up), .30, ("grass", "leaf_gold", "moss"), 8, 2); tufts(spread(46, -4, -5.0, 16, 5.0, 6, lambda x, y: abs(y) > 4.3), .2, ("grass", "moss"), 6, 3); ground_leaves(spread(260, -5, -5, 19, 5, 7, lambda x, y: abs(y) > 2.4 + 2 * vnoise(x * .4, y * .4, 3)), seed=1); ground_leaves(spread(500, -5, 6, 24, 13, 8, keep, up), seed=2)
