"""Chapter 4, the Frozen Bridge: arches over a frozen lake in a pale winter morning, snow on everything that faces up, amber lanterns, three lairs that keep themselves warm."""
from fort import *

KEY = ((.60, -.44, .60), 3.7, (1.0, .90, .80), .04)
SKY = ((.50, .66, .98), 1.05)
LAMP_POWER = 1.25
MIST = (-4.2, 7.0, (.72, .82, .95), .72)
STREAM = -1.7
LAKE = -7.6


def bank(X, Y):
    n = fbm(X * .2, Y * .2, 13); Z = -.35 + 1.30 * smooth(5.9, 7.2, Y) + .20 * n + 1.9 * smooth(11.0, 14.5, Y + .9 * n) + .30 * np.maximum(Y - 14, 0); Z = level_lairs(X, Y, Z); Z = mix(Z, -.30 + .5 * smooth(9, 12.4, Y), smooth(1.0, .45, np.abs(X - STREAM - .3 * vnoise(Y * .5, 0, 2)))); return mix(Z, .05, smooth(-6.4, -8.2, X) * smooth(12.5, 9.0, Y))


def bank_colour(X, Y, Z, steep):
    n, m = fbm(X * .3, Y * .3, 21), vnoise(X * 1.6, Y * 1.6, 5); C = np.array((.70, .76, .84)) * (1 + .05 * m[..., None]) * np.ones(X.shape + (3,)); C = mix(C, np.array((.25, .27, .31)) * (1 + .2 * m[..., None]), smooth(.55, 1.1, steep)); C = mix(C, np.array((.42, .46, .50)), smooth(.22, .5, n) * .55)
    for (x, y), r in zip(LAIRS, (3.1, 2.7, 3.0)): C = mix(C, np.array((.20, .19, .19)) * (1 + .2 * m[..., None]), smooth(r + .5, r - .5, np.hypot((X - x) / 1.1, Y - y) + .5 * n))   # the snow has melted round them
    C = tint_lairs(X, Y, C, n, m); return mix(C, np.array((.44, .47, .53)) * (1 + .10 * m[..., None]), smooth(-6.6, -7.8, X) * smooth(11.5, 9.0, Y) * (.75 + .25 * smooth(-.2, .2, n)))


def lake(X, Y): return LAKE + .9 * smooth(-10.5, -6.5, Y) * smooth(-.3, .5, fbm(X * .2, Y * .2, 9)) + .10 * fbm(X * .4, Y * .4, 2)


def lake_colour(X, Y, Z, steep):
    """dark ice with white cracks, swept bare in places"""
    n, m = fbm(X * .16, Y * .16, 33), vnoise(X * 1.5, Y * 1.5, 4); C = mix(np.array((.035, .19, .29)), np.array((.12, .40, .50)), smooth(-.35, .4, fbm(X * .22, Y * .22, 12))) * (1 + .08 * m[..., None])
    for k, (f, w) in enumerate(((.24, .020), (.55, .026))): q = np.abs(vnoise(X * f + .5 * vnoise(X * .6, Y * .6, 20 + k), Y * f + .5 * vnoise(X * .6, Y * .6, 25 + k), 40 + k)); C = mix(C, np.array((.66, .84, .90)), smooth(w, w * .2, q) * (.9 - .35 * k))
    return mix(C, np.array((.72, .79, .88)), np.maximum(smooth(.20, .42, n), smooth(LAKE + .25, LAKE + .5, Z)))


def frozen_fall():
    """the stream has frozen where it leaves the road"""
    b = Build("ice_fall"); g = random.Random(6)
    for k in range(26): x = STREAM + g.uniform(-.55, .55); q = g.uniform(.10, .24); low = g.uniform(-7.4, -3.2); y = -6.5 - g.uniform(0, .8); b.tube([(x, -6.45, -1.0), (x + g.uniform(-.1, .1), y - .1, -1.7), (x + g.uniform(-.15, .15), y - .25, (low - 1.7) / 2), (x, y - .3, low)], [q * .7, q, q * 1.1, q * (.9 if low < -7 else .05)], "ice", 7)
    b.at(STREAM, -7.4, LAKE); b.boulder(1.2, "ice", 8, .35, .3, 3, 3); b.__exit__(); b.done()


def build(state):
    from kit import SNOW, material as kit_material
    SNOW[0] = .22; kit_material("leaf_spruce"); SNOW[0] = .8   # snow lies on the branches, not on every needle
    lane("frost_paving.flag", (.60, .67, .78), .10, 59); viaduct("frost", "frost_pale", "frost"); stream(STREAM, bank, "ice", "ice", "frost_pale", "frost", "rock", -3); frozen_fall()
    land("land", -26, 5.76, 34, 32, bank, bank_colour, .22); land("frozen_lake", -28, -34, 42, -5.0, lake, lake_colour, .25, .22); m = dict(mat="frost.block", cap="frost_pale")
    parapet("parapet_far", -6.6, 15.4, 5.42, gaps=((8.7, 1.5),), seed=32, inner=-1, **m); parapet("parapet_near", -4.6, 15.2, -5.42, gaps=((1.6, 1.6), (10.4, 1.7)), seed=35, **m); parapet("parapet_yard", -26, -8.6, -5.42, seed=38, **m)
    gate(state, "frost", "frost_pale", "roof_night", "wood_dark", "iron", "silver", "cloth_amber", "cloth_white", tops="cones", slit="lamp"); yard("cloth_amber", "cloth_white", "cloth_dark", "cloth_amber"); outer_gate("frost", -8); lairs("rock", "frost_pale", "frost")
    icicles(-26, 32, -6.12, -1.84, 190, .95, 5); icicles(-26, 32, -6.1, -.42, 60, .35, 7)
    for x, y in ((-.9, 5.42), (6.3, 5.42), (13.5, 5.42), (3.55, -5.42), (13.2, -5.42)): lantern(x, y, 1.28, "iron", 1.25)
    cliff("mountain", [(-26, 17.5), (-14, 15.8), (-6, 15.2), (2, 14.6), (8, 14.8), (14, 14.0), (22, 12.2), (36, 11.5)], .8, lambda t, x, y: 10 + 2.5 * math.sin(x * .45), .38, 9, 1.4, .4, lambda X, Y, Z, C: C)
    keep = lambda x, y: clear_of_lairs(x, y) and x > -7.2 and abs(x - STREAM) > 1; up = lambda x, y: bank(np.array([[x]]), np.array([[y]]))[0, 0]
    for i, (x, y, h, r) in enumerate(((4.7, 11.6, 6.6, 1.6), (9.9, 11.8, 7.2, 1.7), (-3.9, 9.8, 5.8, 1.5), (-4.9, 12.4, 7.0, 1.7), (.1, 12.2, 6.2, 1.5), (14.8, 11.4, 6.6, 1.6), (17.6, 9.6, 6.0, 1.5), (20.6, 9.2, 7.0, 1.7), (19.2, 11.6, 7.4, 1.7), (-13.0, 12.4, 6.6, 1.6), (-17.4, 11.6, 6.4, 1.5))): larch(x, y, up(x, y), h, r, 40 + i, "leaf_spruce", True)
    for i, (x, y, h) in enumerate(((-9.4, -11.2, 5.2), (-6.6, -9.0, 4.4), (9.6, -12.0, 5.0), (15.4, -10.4, 5.6))): larch(x, y, LAKE + .3, h, 1.4, 60 + i, "leaf_spruce", True)
    b = Build("boulders")
    for i, (x, y, z) in enumerate(spread(44, -6, 6.3, 25, 12.6, 14, keep, up, .8)): b.at(x, y, z, rz=i * 40); b.boulder(.22 + .55 * (i * 13 % 10) / 10, "rock", 100 + i, .75, .35, 3, 7); b.__exit__()
    for i, (x, y, z) in enumerate(spread(26, -12, -16, 20, -8.2, 15, None, lambda x, y: LAKE, 1.6)): b.at(x, y, z - .1, rz=i * 40); b.boulder(.4 + .8 * (i * 13 % 10) / 10, "ice" if i % 2 else "frost", 30 + i, .55, .35, 3, 8); b.__exit__()
    b.done(); tufts(spread(120, -5, 5.9, 25, 12, 15, keep, up), .30, ("straw", "wood_grey"), 6, 12); SNOW[0] = 0.0
