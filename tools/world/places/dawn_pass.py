"""Chapter 1, the Dawn Gate: a road on a viaduct along a mountain flank at sunrise, golden larches, three lairs in the rock."""
from fort import *

KEY = ((.62, -.52, .60), 4.6, (1.0, .80, .56), .035)
SKY = ((.40, .50, .78), .85)
LAMP_POWER = .8
MIST = (-3.0, 9.0, (.62, .70, .86), .80)         # it starts this high, is this deep, has this colour and covers this much
STREAM = -1.7


def bank(X, Y):
    """the ledge behind the lane, stepping up to the mountain"""
    n = fbm(X * .22, Y * .22, 3); Z = -.35 + 1.25 * smooth(5.9, 7.2, Y) + .16 * n + 2.6 * smooth(11.2, 14.3, Y + .9 * n) + .32 * np.maximum(Y - 14, 0)
    Z = level_lairs(X, Y, Z)
    Z = mix(Z, -.30 + .5 * smooth(9, 12.4, Y), smooth(1.0, .45, np.abs(X - STREAM - .3 * vnoise(Y * .5, 0, 2)))); return mix(Z, .05, smooth(-6.4, -8.2, X) * smooth(12.5, 9.0, Y))


def bank_colour(X, Y, Z, steep):
    n, m = fbm(X * .35, Y * .35, 21), vnoise(X * 2.1, Y * 2.1, 5); C = np.array((.135, .125, .05)) * (1 + .22 * m[..., None]) * np.ones(X.shape + (3,)); C = mix(C, np.array((.30, .19, .05)), smooth(-.1, .45, n) * .75); C = mix(C, np.array((.20, .175, .15)) * (1 + .2 * m[..., None]), smooth(.55, 1.1, steep))
    C = tint_lairs(X, Y, C, n, m)
    yard = smooth(-6.6, -7.8, X) * smooth(11.5, 9.0, Y); return mix(C, np.array((.21, .165, .12)) * (1 + .14 * m[..., None]), yard)


def valley(X, Y): n = fbm(X * .12, Y * .12, 8); return -11.5 + 2.6 * n + .5 * vnoise(X * .6, Y * .6, 2) - .28 * np.maximum(-Y - 10, 0) + 1.4 * smooth(-9, -6, Y) - 1.2 * smooth(0, 16, X)


def valley_colour(X, Y, Z, steep): m = vnoise(X * 1.4, Y * 1.4, 15); C = np.array((.085, .095, .06)) * (1 + .25 * m[..., None]) * np.ones(X.shape + (3,)); C = mix(C, np.array((.16, .15, .145)), smooth(.5, 1.0, steep)); return mix(C, np.array((.20, .14, .05)), smooth(.1, .5, fbm(X * .3, Y * .3, 31)) * .6)


def build(state):
    lane(); viaduct(); stream(STREAM, bank); land("land", -26, 5.76, 34, 32, bank, bank_colour, .22); land("valley", -28, -34, 42, 6, valley, valley_colour, .45); parapet("parapet_far", -6.6, 15.4, 5.42, gaps=((10.0, 1.5),), seed=2, inner=-1); parapet("parapet_near", -4.6, 15.2, -5.42, gaps=((3.0, 1.8), (11.6, 1.3)), seed=5); parapet("parapet_yard", -26, -8.6, -5.42, seed=8)
    gate(state); yard(); outer_gate(); lairs()
    cliff("mountain", [(-26, 17.5), (-14, 15.6), (-6, 15.0), (2, 14.4), (8, 14.6), (14, 13.8), (22, 12.0), (36, 11.5)], .6, lambda t, x, y: 11 + 2.5 * math.sin(x * .4), .35, 2, 1.5, .4)
    keep = lambda x, y: clear_of_lairs(x, y) and x > -7.2 and abs(x - STREAM) > 1.3; up = lambda x, y: bank(np.array([[x]]), np.array([[y]]))[0, 0]
    for i, (x, y, h, s) in enumerate(((4.8, 11.6, 6.0, 1), (9.9, 11.5, 6.6, 2), (15.4, 10.4, 6.2, 3), (19.6, 9.6, 6.8, 4), (21.8, 11.4, 7.2, 5), (-3.9, 10.6, 6.6, 6), (-5.4, 12.6, 7.0, 7), (17.2, 12.4, 7.6, 8), (-17.6, 10.6, 7.4, 9), (-16.0, 12.6, 6.6, 10), (-11.0, 13.4, 7.2, 11), (.3, 12.4, 6.2, 12))): larch(x, y, up(x, y), h, 1.25 + .05 * (i % 4), s)
    down = lambda x, y: valley(np.array([[x]]), np.array([[y]]))[0, 0]
    for i, (x, y, _) in enumerate(spread(52, -16, -26, 18, -8.8, 12, lambda x, y: abs(x - STREAM) > 1.6, gap=2.1)): larch(x, y, down(x, y), 6.4 + (i * 37 % 10) * .25, 1.5, 20 + i, "leaf_gold" if i % 3 else "leaf_dark")
    b = Build("boulders")
    for i, (x, y, z) in enumerate(spread(28, -4, 6.2, 24, 11.5, 4, keep, up, 1.0)): b.at(x, y, z + .05, rz=i * 40); b.boulder(.28 + .5 * (i * 13 % 10) / 10, "rock", 100 + i, .8, .4, 3, 7); b.__exit__()
    b.done(); tufts(spread(620, -5, 5.9, 26, 14, 5, keep, up), .30, ("grass", "leaf_gold", "moss"), 8, 2); tufts(spread(46, -4, -5.0, 16, 5.0, 6, lambda x, y: abs(y) > 4.3), .2, ("grass", "moss"), 6, 3); ground_leaves(spread(260, -5, -5, 19, 5, 7, lambda x, y: abs(y) > 2.4 + 2 * vnoise(x * .4, y * .4, 3)), seed=1); ground_leaves(spread(500, -5, 6, 24, 13, 8, keep, up), seed=2)
