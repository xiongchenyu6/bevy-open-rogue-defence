"""Chapter 2, the Tidal Causeway: a sea fort on a dam between two bays at noon, turquoise shallows, a wreck on the reef, three lairs among the tide rocks."""
from fort import *

KEY = ((.50, -.42, .76), 4.4, (1.0, .95, .84), .03)
SKY = ((.46, .66, .86), 1.0)
LAMP_POWER = .35
MIST = (-30.0, 9.0, (.62, .82, .88), .0)
SEA = -1.75
REEF = ((1.6, -13.2, 1.7), (4.6, -11.0, 1.2), (-3.4, -12.0, 1.4), (8.6, -9.4, 1.1), (12.8, -8.5, 1.3), (6.4, -14.2, 1.5), (16.2, -7.8, .8), (-.6, -16.4, 1.7), (3.2, -8.3, .6))
coast = lambda X: 13.4 + 1.1 * np.sin(X * .42) + .6 * np.sin(X * 1.1 + 2)


def away(X, Y):
    """metres of open water between here and the next dry thing"""
    front = np.minimum(-7.0 - Y, np.min([np.hypot(X - x, Y - y) - r for x, y, r in REEF], 0)); return np.where(Y < 0, front, Y - coast(X))


def sea(X, Y): return SEA + .06 * fbm(X * .5, Y * .9, 3) + .03 * vnoise(X * 1.7, Y * 2.3, 4)


def sea_colour(X, Y, Z, steep):
    d = away(X, Y); q = d + 1.1 * fbm(X * .3, Y * .3, 7); C = np.array((.008, .085, .15)) * np.ones(X.shape + (3,)); C = mix(C, np.array((.012, .25, .29)), smooth(9.0, 3.2, q)); C = mix(C, np.array((.10, .46, .39)), smooth(3.4, .4, q)); C = mix(C, np.array((.26, .40, .28)), smooth(.12, .5, fbm(X * .18, Y * .18, 31)) * smooth(8, 2, d) * .55)
    wave = np.abs(((d * .8 + .5 * vnoise(X * .7, Y * .7, 12)) % 1.6) - .8); C = mix(C, np.array((.70, .82, .82)), smooth(.10, .02, wave) * smooth(4.2, 1.0, d) * smooth(-.1, .35, vnoise(X * .9, Y * .9, 14)) * .7); return mix(C, np.array((.80, .87, .87)), smooth(.55, .05, d + .35 * vnoise(X * 2.2, Y * 2.2, 9)))


def reef(X, Y):
    n = fbm(X * .3, Y * .3, 3); Z = -.35 + 1.25 * smooth(5.9, 7.2, Y) + .22 * n + .5 * smooth(9.5, 12, Y + n); Z = mix(Z, SEA - 1.6, smooth(-1.0, 1.4, Y - coast(X) + .7 * n)); Z = level_lairs(X, Y, Z); return mix(Z, .05, smooth(-6.4, -8.2, X) * smooth(14, 11, Y))


def reef_colour(X, Y, Z, steep):
    n, m = fbm(X * .3, Y * .3, 21), vnoise(X * 2.1, Y * 2.1, 5); C = np.array((.50, .40, .25)) * (1 + .10 * m[..., None]) * np.ones(X.shape + (3,)); C = mix(C, np.array((.26, .235, .20)) * (1 + .22 * m[..., None]), np.maximum(smooth(.08, .35, n), smooth(.5, 1.0, steep))); C = mix(C, np.array((.10, .15, .05)) * (1 + .25 * m[..., None]), smooth(.15, .45, fbm(X * .4, Y * .4, 8)) * .7)
    C = mix(C, np.array((.17, .145, .10)), smooth(1.2, .1, coast(X) - Y)); C = tint_lairs(X, Y, C, n, m); return mix(C, np.array((.40, .33, .23)) * (1 + .1 * m[..., None]), smooth(-6.6, -7.8, X) * smooth(12.5, 10.5, Y))


def dam():
    """the causeway stands in the sea on stepped courses with round breakwaters"""
    b = Build("dam"); b.box(-26, -6.05, -.42, 32, -5.45, -.12, "shell_pale", .04); b.box(-26, -6.0, -1.05, 32, -5.5, -.42, "shell.block"); b.box(-26, -6.35, -1.45, 32, -5.5, -1.05, "shell.block", .04); b.box(-26, -6.8, -3, 32, -5.5, -1.45, "wet.block", .05); x = -23.6
    while x < 32:
        with b.at(x, -6.1, 0): b.lathe([(1.45, -3), (1.35, SEA + .15), (1.12, SEA + .25), (1.02, -.95), (.95, -.55)], "shell.block", 16, math.pi, math.pi); b.lathe([(1.46, -3), (1.42, SEA + .34)], "weed", 16, math.pi, math.pi); b.lathe([(1.08, -.55), (1.08, -.40), (.10, -.12)], "shell_pale", 16, math.pi, math.pi)
        x += 5.4
    b.done(); s = Build("breakwater"); g = random.Random(8)
    for i, (x, y, _) in enumerate(spread(80, -14, -8.4, 24, -6.9, 3)): s.at(x, y, SEA + g.uniform(-.25, .1), rz=i * 40); s.boulder(g.uniform(.28, .72), "wet" if i % 3 else "shell", i, .75, .3, 2, 7); s.__exit__()
    for x, y, r in REEF:
        for k in range(6): a = k * 2.4; q = r * (.75 if k else 0); s.at(x + math.cos(a) * q, y + math.sin(a) * q, SEA - .1, rz=k * 50); s.boulder(r * (.75 if k == 0 else .42), "rock" if k % 2 else "wet", int(x * 9 + k) % 90, .75, .4, 3, 8); s.__exit__()
    s.done()


def shore_things():
    boat(-2.9, 9.6, 1.02, 64, 3.4, 1.25, "cloth_red"); boat(-3.3, -9.4, SEA + .02, 72, 3.0, 1.1, "cloth_blue"); wreck(1.8, -12.6, SEA - .35, 24, 9.4, 3.1, 14); p = Build("pier")
    for y in np.arange(-6.6, -10.6, -.36): p.box(-2.35, y - .15, -1.02, -1.05, y + .15, -.94, "wood_grey", .02)
    for y in (-6.9, -8.3, -9.7, -10.5):
        for x in (-2.4, -1.0): p.tube([(x, y, -3.2), (x, y, -.45)], .11, "wood_dark", 7); p.lathe([(.01, 0)], "wood_dark", 3) if False else None
    p.done(); a = Build("anchor")
    with a.at(-.1, 7.4, .85, rz=30, ry=-28): a.tube([(0, 0, 0), (0, 0, 1.7)], .07, "iron", 7); a.tube([(-.62, 0, .45), (-.42, 0, .10), (0, 0, -.02), (.42, 0, .10), (.62, 0, .45)], [.02, .08, .09, .08, .02], "iron", 7); a.beam((-.42, 0, 1.45), (.42, 0, 1.45), .09, .09, "wood_dark"); a.tube([(math.cos(k * TAU / 10) * .16, 0, 1.86 + math.sin(k * TAU / 10) * .16) for k in range(11)], .035, "iron", 5)
    a.done(); n = Build("stores"); crate(n, -4.6, 8.3, .85, .8, 12); crate(n, -4.0, 7.6, .75, .6, -20); barrel(n, -5.0, 9.4, .8); barrel(n, -4.7, 7.3, .75, .9, 30); n.done(); rubble(-.4, 9.2, 1.0, .5, 7, 4, "shell_pale", .22, "shells")


def build(state):
    lane("sea_paving.slab", (.50, .40, .25), .05, 47); dam(); land("water_sea", -28, -34, 42, 32, sea, sea_colour, .3, .10, lambda X, Y: (Y < -5.9) | (Y > 11.2)); land("land", -26, 5.76, 34, 16.5, reef, reef_colour, .22)
    m = dict(mat="shell.block", cap="shell_pale"); parapet("parapet_far", -6.6, 15.4, 5.42, gaps=((5.2, 1.4),), seed=12, inner=-1, **m); parapet("parapet_near", -4.6, 15.2, -5.42, gaps=((7.0, 1.7), (12.8, 1.2)), seed=15, **m); parapet("parapet_yard", -26, -8.6, -5.42, seed=18, **m)
    gate(state, "shell", "shell_pale", "roof_teal", "wood_grey", "verdigris", "verdigris", "cloth_blue", "cloth_white", tops="domes"); yard("cloth_blue", "cloth_white", "cloth_white", "cloth_blue"); outer_gate("shell", -4); lairs("rock", "shell_pale", "shell"); shore_things()
    keep = lambda x, y: clear_of_lairs(x, y, 2.7) and x > -6.8 and y < coast(x) - .5; up = lambda x, y: reef(np.array([[x]]), np.array([[y]]))[0, 0]
    for i, (x, y, h) in enumerate(((4.7, 12.0, 5.2), (5.3, 12.4, 4.2), (10.0, 12.0, 5.6), (15.6, 10.6, 5.0), (16.3, 11.2, 4.0), (19.4, 9.4, 5.4), (-5.6, 11.4, 5.0), (.2, 12.0, 4.6), (-15.4, 10.4, 5.4), (-11.4, 12.2, 5.8))): palm(x, y, up(x, y), h, 3 + i)
    b = Build("boulders")
    for i, (x, y, z) in enumerate(spread(46, -4, 6.4, 25, 13.6, 4, keep, up, .8)): b.at(x, y, z, rz=i * 40); b.boulder(.22 + .55 * (i * 13 % 10) / 10, "rock" if i % 3 else "wet", 100 + i, .7, .4, 3, 7); b.__exit__()
    for i, (x, y) in enumerate(((3.0, 17.0), (8.4, 16.8), (12.6, 15.6))): b.at(x, y, SEA - .3, rz=i * 70); b.boulder(1.5 + .4 * i, "rock", 160 + i, 1.0, .5, 4, 9); b.__exit__()
    b.done(); tufts(spread(260, -5, 5.9, 25, 13, 5, keep, up), .34, ("grass", "leaf_spring", "moss"), 9, 2); tufts(spread(26, -4, -5.0, 16, 5.0, 6, lambda x, y: abs(y) > 4.4), .2, ("grass", "moss"), 6, 3)
