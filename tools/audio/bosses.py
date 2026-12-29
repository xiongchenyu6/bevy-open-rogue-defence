"""Five masters of the rift and the three leaders of the camps. Each has one throat: it comes with it, winds up with it, dies with it."""
from foes import talk
from listing import sound
from skills import deep, magic
from stuff import *
from ultimates import brass


def huge(x, amount=6.0, wet=-12, tail=1.8, tight=1):
    return within(drive(snap(x, tight, -1), amount), "valley", wet, tail)


def near(x, amount=5.0, wet=-19, tail=0.7):
    return magic(x, amount, wet, tail, 1)


def call(names, long, seed, rate, speed=1.0, peak=0.15, lo=55, hi=6000, amount=8.0, depth=0.4, bend=0.7):
    """Several animals as one: each brings a register. (name, start, end, speed, level)"""
    layers = []
    for k, (name, start, end, own, gain) in enumerate(names):
        s = own * speed
        way = curve([(0, s * 0.86), (long * 0.25, s * 1.08), (long, s * bend)])
        x = voice(name, start, end, way, [(0, 0), (long * peak, 1), (long * 0.55, 0.75), (long, 0)], lo, hi)
        layers.append((throat(x, rate * (1 + 0.13 * k), seed + k, depth, amount), 0.02 * k, gain))
    return mix(*layers)


def drops(seconds, seed, low_=0.35, high_=0.7):
    return grains(seconds, 22, seed, lambda q: drop(q, q.uniform(low_, high_)) * q.uniform(0.2, 1))


# Embers in a chest of slag -------------------------------------------------------------------------

CINDER = ((410343, 1.1, 5.0, 0.72, 0), (157890, 0.05, 3.4, 0.62, -3), ("ork-argh_rr2", 0.0, None, 0.42, -4))


@sound("bosses/cinder_arrive")
def cinder_arrive(n):
    long = 2.6
    fire = flame(BURNER, 0.5, long, 17000, 50, 3500) * curve([(0, 0), (0.4, 1), (1.6, 0.6), (long, 0)])
    slag = grains(long, 18, 17010, lambda q: tap(386214, 0.3, 0.05, q.uniform(0.45, 0.7), 150) * q.uniform(0.2, 1), curve([(0, 1), (long, 0)]))
    return huge(mix((call(CINDER, 2.4, 17020, 24), 0.1, 0), (fire, 0, -4), (slag, 0, -9), (deep(3, 1.2, 0.3, 0.55), 0.0, 2), (deep(4, 1.2, 0.3, 0.5), 0.75, 1), (rumble(long, 17030, 28, 90) * curve([(0, 1), (long, 0)]), 0, -3)))


@sound("bosses/cinder_ready")
def cinder_ready(n):
    long = 1.0
    draw = rush(long, [(0, 200), (long, 1500)], [(0, 0), (0.9, 1), (long, 0)], 17040, 1.0)
    fire = flame(TORCH, 0.4, long, 17050, 80, 4000) * curve([(0, 0), (0.85, 1), (long, 0)])
    return near(mix((call(CINDER, long, 17060, 26, 1.1, 0.5), 0, 0), (draw, 0, -4), (fire, 0, -3), (bit(369981, 2, 0.4, 0.08, 0.45, 50), 0.05, -5)))


@sound("bosses/cinder_fall")
def cinder_fall(n):
    x = blank(3.4)
    for k in range(12):
        lay(x, even(bit(369981, k % 10, 0.5, 0.1, 0.42 + 0.02 * k, 40)), 0.9 + 0.11 * k * (1 + 0.05 * k), -0.8 * k)
    out_ = flame(BURNER, 1.0, 3.0, 17070, 60, 3000) * curve([(0, 0), (0.8, 0.5), (1.0, 1), (3.0, 0)])
    hiss = high(clip(334674, 0.2, 4.0), 1200)
    return huge(mix((call(CINDER, 1.8, 17080, 20, 0.92, 0.1, bend=0.45), 0, 0), (x, 0, 0), (out_, 0, -4), (shape(hiss, [(0, 0), (1.2, 0), (1.5, 1), (3.2, 0)]), 0, -12), (deep(3, 1.6, 0.4, 0.45), 0.95, 3)))


# The snake of the deep ------------------------------------------------------------------------------

DEEP = ((276577, 0.8, 5.6, 0.62, 0), ("nri-AlligatorEVER1", 0.0, 5.0, 0.75, -2), (202072, 0.0, 4.0, 0.55, -5))


@sound("bosses/leviathan_arrive")
def leviathan_arrive(n):
    long = 2.8
    sea = shape(low(high(clip(425074, 2.0, 7.0, 0.7), 35), 3500), [(0, 0), (0.5, 1), (long, 0)])
    return huge(mix((call(DEEP, 2.5, 17100, 22, lo=45), 0.2, 0), (sea, 0, -2), (splash(0, 1.8, 0.45, 40), 0.1, 0), (drops(long, 17110), 0.2, -10), (deep(4, 1.2, 0.3, 0.5), 0.12, 2)), wet=-11)


@sound("bosses/leviathan_ready")
def leviathan_ready(n):
    long = 1.05
    draw = shape(band(clip(425073, 3.0, 5.0), 180, 4000)[::-1], [(0, 0), (0.95, 1), (long, 0)])
    return near(mix((call(DEEP, long, 17120, 25, 1.15, 0.6, lo=60), 0, 0), (draw, 0, -2), (drops(long, 17130), 0, -8)))


@sound("bosses/leviathan_fall")
def leviathan_fall(n):
    return huge(mix((call(DEEP, 2.6, 17140, 18, 0.95, 0.08, lo=45, bend=0.45), 0, 0), (splash(1, 2.0, 0.4, 35), 1.3, 1), (shape(low(high(clip(425072, 1.0, 6.0, 0.7), 35), 3000), [(0, 0), (1.4, 1), (3.4, 0)]), 0, -3), (deep(4, 1.6, 0.4, 0.45), 1.32, 3), (drops(2.0, 17150), 1.4, -9)))


# The veil: no throat at all ----------------------------------------------------------------------------


def wail(long, seed, notes, down=0.6, peak=0.3):
    way = curve([(0, 0.92), (long * 0.3, 1.06), (long, down)])
    return sum(shape(high(tape(ghost(m, long * 1.7 + 0.4, seed + m, start=0.0), way), 140), [(0, 0), (long * peak, 1), (long, 0)]) for m in notes)


@sound("bosses/veil_arrive")
def veil_arrive(n):
    long = 2.8
    strings = shape(high(clip(10347, 0.6, 3.7, 0.62), 160), [(0, 0), (1.2, 1), (long, 0)])
    whisper = shape(band(clip(193811, 4.0, 7.0, 0.7), 300, 5000), [(0, 0), (0.6, 1), (long, 0)])
    return huge(mix((wail(long, 17200, (50, 56, 57, 63)), 0, 0), (strings, 0, -3), (whisper, 0, -7), (brass((26, 32), [(0, 0), (0.4, 1), (2.4, 0)]), 0.1, -5), (tap("gong_mf", 2.6, 0.8, 0.5, 35), 0.1, -3), (deep(3, 1.2, 0.3, 0.5), 0.1, 1)), 4, -9)


@sound("bosses/veil_ready")
def veil_ready(n):
    long = 0.95
    back = shape(high(clip(10360, 0.0, 2.0, 1.1), 250)[::-1], [(0, 0), (0.85, 1), (long, 0)])
    return near(mix((wail(long, 17210, (57, 63, 69), 1.25, 0.85), 0, 0), (back, 0, -4), (rush(long, [(0, 300), (long, 2600)], [(0, 0), (0.88, 1), (long, 0)], 17220, 2.0), 0, -3)), 4, -14, 1.0)


@sound("bosses/veil_fall")
def veil_fall(n):
    long = 3.2
    return huge(mix((wail(long, 17230, (74, 69, 63, 57), 0.35, 0.08), 0, 0), (shape(high(clip(10347, 0.3, 3.7, 0.9), 200)[::-1], [(0, 0), (1.0, 1), (1.05, 0)]), 0, -4), (rush(2.4, [(0, 3500), (2.4, 250)], [(0, 0), (0.1, 1), (2.4, 0)], 17240, 1.0), 1.0, -2), (cloth(1.4, 17250), 1.0, -9), (deep(4, 1.6, 0.4, 0.5), 1.0, 2)), 4, -8, 2.2)


# The crown of the sun: a judge who never raises his voice ----------------------------------------------------


@sound("bosses/magus_arrive")
def magus_arrive(n):
    toll = mix((bronze(float(hz(38)), 3.0, 17300, 0.5), 0, 0), (bronze(float(hz(45)), 2.2, 17310, 0.35), 0.6, -4))
    chord = brass((38, 39, 45, 50, 57), [(0, 0), (0.06, 1), (1.4, 0.7), (2.6, 0)])
    light = sum(glint(m, 2.4, 0.7, 17320 + m) for m in (74, 75, 81, 87))
    word = sum(shape(high(ghost(m, 2.6, 17330 + m), 120), [(0, 0), (0.6, 1), (2.6, 0)]) for m in (57, 58))
    return huge(mix((toll, 0, 0), (chord, 0.02, 0), (light, 0.05, -10), (word, 0, -6), (thunder_(1.4), 0, -2), (deep(3, 1.4, 0.35, 0.6), 0, 2)), 4, -11)


def thunder_(seconds):
    return die(high(onset(clip(105301)), 40), seconds, 0.35, 0.05)


@sound("bosses/magus_ready")
def magus_ready(n):
    long = 1.05
    beam = sum(db(-2 * k) * tone(curve([(0, 220 * f), (long, 440 * f)])) for k, f in enumerate((1, 1.006, 2.0, 3.01, 4.02))) * curve([(0, 0), (0.95, 1), (long, 0)])
    return near(mix((beam, 0, -5), (rush(long, [(0, 700), (long, 6500)], [(0, 0), (0.95, 1), (long, 0)], 17340, 1.4, -1), 0, 0), (bronze(float(hz(50)), 1.0, 17350, 0.25), 0, -4), (arc(long, 17360, 130) * curve([(0, 0), (0.95, 1), (long, 0)]), 0, -6)), 4, -16, 0.9)


@sound("bosses/magus_fall")
def magus_fall(n):
    crack = mix((tap("glass_break", 1.4, 0.3, 0.45, 300), 0, 0), (tap("metal_hit3", 1.0, 0.25, 0.6, 120), 0, -1))
    crown = blank(1.8)
    r, at = dice(17400), 0.0
    for k in range(9):  # it rolls down the road
        lay(crown, even(clank(r, 0.12, 500)), at, -1.2 * k)
        at += 0.24 * 0.86**k
    return huge(mix((crack, 0, 0), (crown, 1.0, -3), (bronze(float(hz(34)), 3.0, 17410, 0.55), 0, 0), (shape(high(tape(ghost(62, 4.0, 17420), curve([(0, 1.1), (2.5, 0.5)])), 120), [(0, 0), (0.05, 1), (2.4, 0)]), 0, -4), (thunder_(2.0), 0, 0), (deep(4, 1.6, 0.4, 0.5), 0, 3)), 5, -10)


# The regent of the green ---------------------------------------------------------------------------------------


def timber(long, seed, rate=26, size=0.6):
    """A forest that bends: trunks creak, fibres tear."""
    groan = shape(band(np.concatenate([clip(402464, speed=0.5 * size / 0.6), clip(127555, speed=0.5 * size / 0.6), clip(104096, speed=0.55)]), 60, 2600), [(0, 0), (long * 0.3, 1), (long, 0)])
    tear = grains(long, rate, seed, lambda q: bit(SPLITS[int(q.integers(0, 6))][0], int(q.integers(0, 2)), 0.3, 0.05, q.uniform(0.4, 0.8), 90) * q.uniform(0.2, 1), curve([(0, 0.3), (long * 0.5, 1), (long, 0)]))
    return mix((groan, 0, 0), (tear, 0, -3))


@sound("bosses/regent_arrive")
def regent_arrive(n):
    bull = call(((202072, 0.0, 4.0, 0.62, 0), ("yell-YELLMM8K2005918Bison", 1.0, 6.0, 0.6, -2)), 2.4, 17500, 20, lo=45, hi=3500)
    leaves = shape(high(weave((390849,), 2.8, 17510), 900), [(0, 0), (0.5, 1), (2.8, 0)])
    return huge(mix((timber(2.8, 17520), 0, 0), (bull, 0.15, 0), (leaves, 0, -9), (brass((29, 36, 41, 44), [(0, 0), (0.2, 1), (2.0, 0)]), 0.1, -4), (deep(3, 1.3, 0.32, 0.55), 0.05, 2)))


@sound("bosses/regent_ready")
def regent_ready(n):
    long = 1.0
    bull = call(((202072, 0.2, 3.0, 0.78, 0),), long, 17530, 24, peak=0.6, lo=60, hi=4000)
    return near(mix((timber(long, 17540, 34, 0.9), 0, 0), (bull, 0, -2), (rush(long, [(0, 250), (long, 1300)], [(0, 0), (0.9, 1), (long, 0)], 17550, 0.9), 0, -5)))


@sound("bosses/regent_fall")
def regent_fall(n):
    x = blank(3.2)
    for k, at in enumerate((0.0, 0.35, 0.62, 0.84, 1.0, 1.12)):
        lay(x, even(bit(SPLITS[k][0], SPLITS[k][1], 0.6, 0.12, 0.5, 60)), at, -4 + 0.6 * k)
    crash = mix((tap(DOORS[1], 0.9, 0.2, 0.5, 35), 0, 0), (deep(4, 1.6, 0.4, 0.48), 0, 3), (splinters(1.6, 40, 17560, curve([(0, 1), (1.6, 0)]), 1.6), 0.02, -7), (shape(high(clip(390849, 0.5, 4.0), 800), [(0, 1), (1.6, 0)]), 0.05, -9))
    bull = call(((202072, 0.0, 4.0, 0.6, 0), ("yell-YELLMM8K2005918Bison", 2.0, 7.0, 0.55, -2)), 2.0, 17570, 18, lo=45, hi=3000, peak=0.08, bend=0.45)
    return huge(mix((x, 0, 0), (bull, 0, -1), (crash, 1.2, 2)))


# The leaders of the camps ------------------------------------------------------------------------------------------

ALPHA = (("yell-YELLGrizzlyBearVocalizations20160520Android1", 2.0, 8.0, 0.85, 0), (223978, 0.2, 3.0, 0.9, -1), (208032, 4.6, 6.4, 0.6, -5))
HORNED = ((202072, 0.0, 4.0, 0.75, 0), ("yell-YELLMM8K2005918Bison", 0.5, 6.0, 0.8, -1), (112068, 0.3, 2.3, 0.6, -6))
TOAD = (("nri-AlligatorEVER1", 0.0, 5.0, 0.95, 0), (345731, 0.95, 1.8, 0.7, 0), (253945, 0.0, 6.0, 0.8, -5))


@sound("bosses/alpha_arrive")
def alpha_arrive(n):
    return huge(mix((call(ALPHA, 1.9, 17600, 28, lo=70), 0, 0), (flame(BURNER, 0.8, 1.8, 17610, 80, 3500) * curve([(0, 0), (0.3, 1), (1.8, 0)]), 0.05, -7), (deep(3, 0.9, 0.22, 0.7), 0, 0)), wet=-14, tail=1.4)


@sound("bosses/alpha_ready")
def alpha_ready(n):
    return near(call(ALPHA, 0.8, 17620, 32, 1.12, 0.5, lo=80))


@sound("bosses/alpha_fall")
def alpha_fall(n):
    return huge(mix((call(ALPHA, 1.8, 17630, 24, 1.0, 0.06, lo=60, bend=0.42), 0, 0), (deep(3, 1.0, 0.25, 0.62), 1.15, 2), (bit(187136, 0, 0.5, 0.12, 0.6, 35, 1800), 1.15, 0), (rubble(0.8, 24, 17640), 1.18, -9)), wet=-14, tail=1.4)


@sound("bosses/tidehorn_arrive")
def tidehorn_arrive(n):
    return huge(mix((call(HORNED, 2.0, 17700, 24, lo=60, hi=4500), 0, 0), (splash(1, 1.4, 0.6, 50), 0.05, -4), (deep(4, 0.9, 0.22, 0.68), 0, 0)), wet=-14, tail=1.4)


@sound("bosses/tidehorn_ready")
def tidehorn_ready(n):
    hoof = mix((bit(369981, 1, 0.3, 0.05, 0.8, 70), 0, 0), (bit(369981, 3, 0.3, 0.05, 0.75, 70), 0.28, 0), (bit(369981, 5, 0.3, 0.05, 0.7, 70), 0.52, 1))
    return near(mix((call(HORNED, 0.85, 17710, 28, 1.15, 0.5, lo=70), 0, 0), (hoof, 0, -3)))


@sound("bosses/tidehorn_fall")
def tidehorn_fall(n):
    return huge(mix((call(HORNED, 1.9, 17720, 20, 0.95, 0.06, lo=55, hi=4000, bend=0.42), 0, 0), (deep(4, 1.0, 0.25, 0.6), 1.2, 2), (bit(187136, 0, 0.5, 0.12, 0.55, 35, 1800), 1.2, 0), (splash(2, 1.0, 0.7, 60), 1.2, -4)), wet=-14, tail=1.4)


@sound("bosses/plaguejaw_arrive")
def plaguejaw_arrive(n):
    return huge(mix((call(TOAD, 2.0, 17800, 18, lo=50, hi=4500, depth=0.55), 0, 0), (drops(1.8, 17810, 0.4, 0.8), 0, -6), (deep(3, 0.9, 0.22, 0.66), 0, 0)), wet=-14, tail=1.4)


@sound("bosses/plaguejaw_ready")
def plaguejaw_ready(n):
    wet = grains(0.85, 30, 17820, lambda q: bit((148972, 159663)[int(q.integers(0, 2))], 0, 0.15, 0.04, q.uniform(0.45, 0.8), 120) * q.uniform(0.2, 1), curve([(0, 0.2), (0.75, 1), (0.85, 0)]))
    return near(mix((call(TOAD, 0.85, 17830, 22, 1.15, 0.55, lo=60, depth=0.5), 0, 0), (wet, 0, -3)))


@sound("bosses/plaguejaw_fall")
def plaguejaw_fall(n):
    burst = mix((tap(159663, 0.6, 0.14, 0.4, 50), 0, 0), (splash(0, 1.2, 0.6, 60), 0, -1), (rush(1.2, [(0, 700), (0.1, 2000), (1.2, 400)], [(0, 0), (0.04, 1), (1.2, 0)], 17840, 0.8), 0, -5))
    return huge(mix((call(TOAD, 1.7, 17850, 15, 0.9, 0.06, lo=45, hi=4000, depth=0.55, bend=0.42), 0, 0), (burst, 1.1, 1), (deep(3, 1.0, 0.25, 0.6), 1.1, 2)), wet=-14, tail=1.4)


@sound("bosses/weight", 3)
def weight(n):
    """Lies below every blow of a master: the road gives way."""
    return near(mix((deep(3 + n, 1.0, 0.26, (0.58, 0.52, 0.62)[n]), 0, 2), (thump((40, 37, 43)[n], 0.8, 0.2, 2.2, 0.04), 0, -4), (die(low(high(onset(clip(132929, 0, 2.6, 0.75)), 32), 3500), 1.2, 0.26, 0.05), 0, 0), (rubble(1.0, 26, 17900 + n, curve([(0, 1), (1.0, 0)]), 1.3), 0.04, -9)), 6, -19, 0.8)
