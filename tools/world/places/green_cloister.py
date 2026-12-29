"""Chapter 5, the Green Cloister: a white marble cloister that the forest has taken back, blossom trees, a lily pond under the road, late morning in spring."""
from fort import *

KEY = ((.54, -.48, .69), 4.5, (1.0, .94, .78), .035)
SKY = ((.50, .68, .66), .95)
LAMP_POWER = .4
MIST = (-30.0, 9.0, (.70, .84, .72), .0)
STREAM = -1.7
POND = -3.1


def bank(X, Y):
    n = fbm(X * .2, Y * .2, 23); Z = -.35 + 1.25 * smooth(5.9, 7.2, Y) + .12 * n + 1.2 * smooth(11.4, 14.0, Y + .5 * n) + .22 * np.maximum(Y - 14, 0); Z = level_lairs(X, Y, Z); Z = mix(Z, -.30 + .5 * smooth(9, 12.4, Y), smooth(1.0, .45, np.abs(X - STREAM - .3 * vnoise(Y * .5, 0, 2)))); return mix(Z, .05, smooth(-6.4, -8.2, X) * smooth(12.5, 9.0, Y))


def bank_colour(X, Y, Z, steep):
    n, m = fbm(X * .35, Y * .35, 21), vnoise(X * 2.1, Y * 2.1, 5); C = np.array((.115, .185, .040)) * (1 + .20 * m[..., None]) * np.ones(X.shape + (3,)); C = mix(C, np.array((.20, .27, .055)), smooth(-.05, .4, n) * .8); C = mix(C, np.array((.055, .10, .030)), smooth(.1, .45, fbm(X * .5, Y * .5, 11)) * .6); C = mix(C, np.array((.20, .19, .15)) * (1 + .2 * m[..., None]), smooth(.6, 1.1, steep))
    C = mix(C, np.array((.62, .30, .37)), smooth(.12, .4, vnoise(X * .45 + 3, Y * .45, 71)) * smooth(.0, .5, vnoise(X * 5, Y * 5, 8)) * .55)      # fallen petals
    C = tint_lairs(X, Y, C, n, m); return mix(C, np.array((.235, .225, .155)) * (1 + .12 * m[..., None]), smooth(-6.6, -7.8, X) * smooth(11.5, 9.0, Y))


shore = lambda X: -14.2 + 1.3 * np.sin(X * .30 + .5) + .8 * np.sin(X * .83)


def garden(X, Y): n = fbm(X * .22, Y * .22, 6); return np.where(True, mix(POND + .02, POND + 1.0 + .5 * n - .10 * (Y + 16), smooth(.5, -1.4, Y - shore(X) + .5 * n)), 0)


def garden_colour(X, Y, Z, steep):
    m = vnoise(X * 1.8, Y * 1.8, 15); d = Y - shore(X) + .5 * fbm(X * .22, Y * .22, 6); wet = mix(np.array((.018, .115, .085)), np.array((.06, .27, .17)), smooth(3.4, .2, d)) * (1 + .06 * m[..., None]); wet = mix(wet, np.array((.30, .44, .34)), smooth(.03, .0, np.abs(vnoise(X * .5, Y * 1.6, 17))) * .35); green = mix(np.array((.115, .20, .040)), np.array((.21, .28, .06)), smooth(-.2, .3, fbm(X * .4, Y * .4, 19))) * (1 + .18 * m[..., None]); return mix(green, wet, smooth(-.3, .35, d))


def terrace():
    """the road rests on a garden wall with blind arches, moss at the waterline"""
    b = Build("terrace"); b.box(-26, -6.10, -.42, 32, -5.45, -.12, "marble", .04); b.box(-26, -5.95, -5, 32, -5.5, -.42, "marble_old.block"); b.box(-26, -6.35, -5, 32, -5.5, POND + .35, "marble_old.block", .04); x = -24.4
    while x < 32:
        b.box(x - .34, -6.28, -5, x + .34, -5.8, -.42, "marble", .04); w = 1.45; cx = x + 1.8; n = 12; ring = lambda r: [(cx - r * math.cos(math.pi * k / n), -1.75 + r * .82 * math.sin(math.pi * k / n)) for k in range(n + 1)]; b.upright([(cx - w, POND + .35), *ring(w), (cx + w, POND + .35)], -5.99, -5.9, "moss"); face = ring(w + .22)
        for k in range(n): b.upright([ring(w)[k], ring(w)[k + 1], face[k + 1], face[k]], -6.1, -5.92, "marble")
        x += 3.6
    b.done(); ivy([p for i, (a, c, h) in enumerate(((-24, -14, 1.9), (-9.5, -5.4, 2.0), (-3.0, 1.8, 1.7), (3.4, 9.0, 2.1), (10.2, 14.4, 1.6), (15.5, 21, 2.0))) for p in curtain(170, (a, -6.12, -.14), (c, -6.12, -.14), h, (0, -1, 0), i)], .23, seed=4)


def lilies():
    b = Build("lily_pads"); g = random.Random(9)
    for i, (x, y, _) in enumerate(spread(120, -14, -13.4, 22, -6.9, 19, lambda x, y: vnoise(x * .3, y * .3, 44) > -.12, gap=.5)):
        r = g.uniform(.20, .44); a = g.random() * TAU; b.prism([(x, y)] + [(x + r * math.cos(a + .25 + k * (TAU - .5) / 11), y + r * math.sin(a + .25 + k * (TAU - .5) / 11)) for k in range(12)], POND + .03, POND + .07, "leaf_spring" if i % 3 else "leaf", "leaf_dark")
        if i % 6 == 0:
            for k in range(9): q = k * TAU / 9; b.leaf((x, y, POND + .08), (math.cos(q), math.sin(q), .9), .22, .09, "petal" if i % 12 else "marble", -.1)
    b.done(); r = Build("reeds"); g = random.Random(5)
    for x, y, _ in spread(46, -14, -15, 22, -11.0, 8, lambda x, y: abs(y - shore(x)) < .8):
        for _ in range(8): h = g.uniform(.8, 1.7); d = g.uniform(-.2, .2), g.uniform(-.2, .2); r.leaf((x + d[0], y + d[1], POND - .1), (d[0] * .7, d[1] * .7, 1), h, .06, "leaf_spring" if g.random() < .5 else "leaf", .12, g.uniform(-1, 1))
    r.done()


def ruins():
    """what is left of the cloister behind the lairs"""
    up = lambda x, y: float(bank(np.array([[x]]), np.array([[y]]))[0, 0]); arcade("arcade", 3.7, 16.7, 12.2, 1.35, 2.7, 2.17, gone=(1, 4), roof="roof_copper"); arcade("arcade_near", -6.1, -2.6, 9.9, .82, 2.3, 1.75); b = Build("ruins"); b.box(3.2, 11.7, .4, 17.4, 13.6, 1.36, "marble_old.slab", .05); b.box(3.0, 11.4, .4, 17.6, 11.75, 1.12, "marble", .04)
    for x, y, h in ((-3.4, 7.3, 1.5), (18.9, 7.4, 3.0), (18.9, 9.6, 1.2)): column(b, x, y, up(x, y) - .05, h, .30, "marble", True)
    for x, y, a in ((-4.9, 8.0, 32), (4.7, 7.0, -12), (10.0, 6.9, 14)):
        with b.at(x, y, up(x, y) + .22, rz=a, ry=90): b.lathe([(.29, -.8), (.29, .8), (.02, .8)], "marble", 16)
    b.done(); rubble(6.6, 11.3, .9, .8, 18, 41, "marble", .34); rubble(13.2, 11.3, .9, .9, 20, 43, "marble", .36); ivy([p for i, (a, c) in enumerate(((3.7, 5.9), (8.1, 12.4), (14.6, 16.7))) for p in curtain(120, (a, 11.9, 5.7), (c, 11.9, 5.7), 1.8, (0, -1, 0), 20 + i)] + curtain(120, (-6.1, 9.62, 4.55), (-3.6, 9.62, 4.55), 1.7, (0, -1, 0), 27), .22, seed=8)


def build(state):
    lane("marble_paving.flag", (.105, .155, .045), .19, 61); terrace(); lilies(); land("water_pond", -28, -34, 42, -5.6, garden, garden_colour, .25, .25); stream(STREAM, bank, "tide", "water", "marble", "marble_old", "rock", POND); land("land", -26, 5.76, 34, 32, bank, bank_colour, .22); m = dict(mat="marble_old.block", cap="marble")
    parapet("parapet_far", -6.6, 15.4, 5.42, gaps=((4.9, 1.6), (11.2, 1.4)), seed=42, inner=-1, **m); parapet("parapet_near", -4.6, 15.2, -5.42, gaps=((6.2, 1.8),), seed=45, **m); parapet("parapet_yard", -26, -8.6, -5.42, seed=48, **m)
    gate(state, "marble_old", "marble", "roof_copper", "wood", "bronze", "gold", "cloth_green", "cloth_gold", tops="domes"); yard("cloth_green", "cloth_gold", "cloth_white", "cloth_green"); outer_gate("marble_old", -5); lairs("rock", "marble", "marble_old"); ruins()
    ivy([p for i, (a, c, y) in enumerate(((-1.0, 1.8, 5.1), (7.2, 9.6, 5.1), (12.4, 14.8, 5.1))) for p in curtain(80, (a, y, 1.0), (c, y, 1.0), .9, (0, -1, 0), 30 + i)], .19, seed=12)
    keep = lambda x, y: clear_of_lairs(x, y, 2.9) and x > -7.2 and abs(x - STREAM) > 1 and not (3 < x < 17.6 and y > 11.2); up = lambda x, y: bank(np.array([[x]]), np.array([[y]]))[0, 0]
    for i, (x, y, h, r, leaf, bright, share) in enumerate(((5.0, 11.3, 4.4, 1.8, "petal", "petal_pale", .35), (10.1, 11.2, 4.6, 1.9, "petal", "petal_pale", .35), (-4.6, 13.0, 5.6, 2.4, "leaf", "leaf_spring", .4), (.2, 13.0, 6.0, 2.6, "leaf_spring", "leaf", .3), (16.2, 10.6, 4.6, 1.9, "petal", "petal_pale", .35), (20.6, 9.0, 5.8, 2.5, "leaf", "leaf_spring", .4), (8.0, 16.6, 7.4, 3.2, "leaf", "leaf_spring", .35), (14.0, 16.8, 7.6, 3.2, "leaf_spring", "leaf", .3), (20.4, 14.0, 7.6, 3.2, "leaf", "leaf_spring", .35), (-13, 13, 7.0, 3.0, "leaf", "leaf_spring", .35), (-10.6, -15.6, 5.6, 2.4, "leaf_spring", "leaf", .3), (1.4, -17.8, 5.6, 2.4, "petal", "petal_pale", .35), (15.8, -14.8, 5.4, 2.3, "leaf", "leaf_spring", .4))): broadleaf(x, y, up(x, y) if y > 0 else POND + .8, h, r, 70 + i, leaf, bright, share)
    b = Build("boulders")
    for i, (x, y, z) in enumerate(spread(26, -6, 6.3, 25, 11, 24, keep, up, 1.0)): b.at(x, y, z, rz=i * 40); b.boulder(.2 + .4 * (i * 13 % 10) / 10, "rock" if i % 2 else "marble_old", 100 + i, .7, .35, 3, 6); b.__exit__()
    b.done(); tufts(spread(420, -5, 5.9, 25, 12, 25, keep, up), .32, ("grass", "leaf_spring", "leaf"), 9, 22); tufts(spread(40, -4, -5.0, 16, 5.0, 26, lambda x, y: abs(y) > 4.2), .22, ("grass", "leaf_spring"), 7, 23); ground_leaves(spread(260, -5, -4.8, 17, 4.8, 27, lambda x, y: vnoise(x * .35, y * .35, 71) > .05), ("petal", "petal_pale"), .085, 3, "petals")
