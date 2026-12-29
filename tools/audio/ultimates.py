"""The twelve ultimates: two seconds in which everything else makes room, and the blows that follow from them."""
from listing import sound
from skills import boom, deep, magic, thunder
from stuff import *

HORNS = ("MOHorn_sus_A2_v2_1", 45), ("MOHorn_sus_C3_v2_1", 48)
LOW = ("tenortbn_sus_F1_v3_1", 29), ("tenortbn_sus_A#1_v3_1", 34), ("tenortbn_sus_D2_v3_1", 38), ("tenortbn_sus_F2_v3_1", 41)


def brass(midis, points, players=LOW, spread=0.02, seed=0):
    """A chord of brass behind the magic: it says how much this counts."""
    r, out = dice(seed), blank(points[-1][0])
    for m in midis:
        name, own = min(players, key=lambda p: abs(p[1] - m))
        x = tape(clip(name, 0.03, 4.0), 2 ** ((m - own) / 12 + r.uniform(-0.004, 0.004)))
        lay(out, shape(x, points), r.uniform(0, spread))
    return out


def grand(x, amount=5.0, wet=-14, tail=1.5, tight=2):
    return magic(x, amount, wet, tail, tight)


@sound("ultimates/storm")
def storm(n):
    """Thunder Domain: four bolts around the commander, and the sky answers."""
    x = blank(2.8)
    for k, at in enumerate((0.0, 0.07, 0.13, 0.22)):
        lay(x, even(bit(396240, k, 0.3, 0.07, 0.6 + 0.1 * k, 200)), at, -1.5 * k)
        lay(x, even(bit((174941, 234235)[k % 2], 0, 0.25, 0.05, 0.65 + 0.06 * k, 300)), at, -1 - 1.5 * k)
    roll = mix((thunder(0, 2.6, 0.7, 0.85), 0, 0), (thunder(3, 2.6, 0.8, 0.95), 0.3, -2))
    dome = arc(2.4, 11010, 62) * curve([(0, 0), (0.3, 1), (2.4, 0)])
    return grand(mix((x, 0, 0), (roll, 0.02, 2), (dome, 0.1, -9), (brass((26, 33, 38, 45), [(0, 0), (0.05, 1), (0.9, 0.7), (2.2, 0)]), 0.05, -4), (deep(3, 1.0, 0.24, 0.72), 0, 3)), 7, -15, 1.5, 3)


@sound("ultimates/ember")
def ember(n):
    """Scarlet Volley: a ring of fire stands up, and the string is drawn as far as it goes."""
    creak = shape(high(clip(127555, speed=1.2), 300), [(0, 0), (0.1, 1), (0.5, 0.7), (0.6, 0)])
    ring_ = blank(1.4)
    for k in range(6):
        lay(ring_, even(tap((386380, 386385, 386379)[k % 3], 0.4, 0.09, 0.7 + 0.06 * k)), 0.05 * k, -1.2 * k)
    roar = flame(BURNER, 0.8, 1.9, 11110, 60, 4500) * curve([(0, 0), (0.2, 1), (0.7, 0.6), (1.9, 0)])
    cry = shape(high(tape(clip(154636, 0.0, 1.4), 0.9), 600), [(0, 0), (0.1, 1), (0.8, 0)])
    return grand(mix((ring_, 0, 0), (roar, 0, 0), (creak, 0.02, -11), (cry, 0.25, -11), (brass((38, 45, 50, 57), [(0, 0), (0.06, 1), (0.5, 0.8), (1.6, 0)], HORNS + LOW), 0.05, -3), (deep(0, 0.7, 0.17, 0.85), 0, 1)), 5, -15, 1.4)


@sound("ultimates/ember_pulse", 3)
def ember_pulse(n):
    """One of five volleys."""
    r, x = dice(11200 + n), blank(0.7)
    for k in range(5):
        at = 0.018 * k + r.uniform(0, 0.01)
        lay(x, even(die(high(event((394178, 394185, 394180)[(n + k) % 3], 0, 0.25, r.uniform(0.85, 1.1)), 140), 0.2, 0.045)), at, -1.2 * k)
    fire = flame(BURNER, 0.7 + n, 0.6, 11210 + n, 200, 5200) * curve([(0, 0), (0.03, 1), (0.15, 0.5), (0.6, 0)])
    return magic(mix((x, 0, 0), (fire, 0.01, -1), (air(0.5, 700, 2400, 500, 11220 + n, peak=0.15), 0.01, -4), (tap(HIDE[n], 0.25, 0.06, 0.85), 0, -1)), 4, -20)


@sound("ultimates/stone")
def stone(n):
    """Mountain Anchor: the mountain closes its hand."""
    x = blank(2.4)
    r = dice(11300)
    for k in range(10):
        lay(x, even(bit(369981, k % 10, 0.35, 0.07, r.uniform(0.45, 0.65), 45)), 0.12 + 0.07 * k, -abs(4 - k) * 0.8)
    grind = shape(low(high(clip(390858, speed=0.42), 40), 2200), [(0, 0), (0.15, 1), (0.9, 0.8), (1.5, 0)])
    house = die(low(high(onset(clip(132929, 0, 3.0, 0.7)), 32), 5000), 2.0, 0.45, 0.1)
    toll = bronze(float(hz(38)), 2.4, 11310, 0.35)
    return grand(mix((x, 0, -1), (grind, 0, -3), (house, 0.02, 1), (toll, 0, -4), (brass((26, 33, 38, 42), [(0, 0), (0.08, 1), (1.0, 0.7), (2.2, 0)]), 0.02, -2), (deep(4, 1.2, 0.3, 0.6), 0, 3), (rubble(2.0, 22, 11320, curve([(0, 0.3), (0.5, 1), (2.0, 0)]), 1.2), 0.2, -9)), 6, -15, 1.5)


@sound("ultimates/stone_pulse", 2)
def stone_pulse(n):
    """Once a second it presses down."""
    return magic(mix((deep(3 + n, 0.8, 0.2, 0.66), 0, 1), (tap(369981, 0.4, 0.09, (0.5, 0.55)[n], 45), 0, -2), (bronze(float(hz(38)), 0.8, 11330 + n, 0.12), 0, -7), (rumble(0.8, 11340 + n, 32, 110) * curve([(0, 1), (0.8, 0)]), 0, -4)), 4, -20)


@sound("ultimates/spirit")
def spirit(n):
    """Spirit March: six voices out of the fog, each from another place, and the drum they run to."""
    x = blank(2.8)
    for k, m in enumerate((62, 57, 65, 69, 60, 74)):
        howl_ = tape(ghost(m, 1.8, 11400 + k), curve([(0, 0.9), (0.3, 1.04), (1.5, 0.94)]))
        lay(x, even(shape(high(howl_, 220), [(0, 0), (0.2, 1), (1.3, 0)])), 0.11 * k, -abs(2 - k))
    drums = blank(1.6)
    for k, at in enumerate((0.0, 0.33, 0.5, 0.83)):
        lay(drums, even(tap(DRUM[k], 0.5, 0.12, 0.85)), at, (-1, -4, -3, 0)[k])
    wolves = shape(band(clip("yell-YELLWolves20160111T20ms2", 4.0, 7.0), 250, 3500), [(0, 0), (0.6, 1), (2.4, 0)])
    glow = rush(2.4, [(0, 400), (0.5, 1900), (2.4, 500)], [(0, 0), (0.3, 1), (2.4, 0)], 11410, 0.9)
    return grand(mix((x, 0, 0), (drums, 0, 0), (wolves, 0.1, -8), (glow, 0, -4), (deep(1, 0.9, 0.22, 0.8), 0, 1)), 4, -11, 1.5)


@sound("ultimates/tide")
def tide(n):
    """Still Sea: the water draws back, rears up, and stands above the road."""
    back = shape(band(clip(425072, 2.0, 4.0), 200, 6000), [(0, 0.2), (0.35, 1), (0.6, 0)])[::-1]
    sea = shape(low(high(clip(425074, 3.0, 7.0, 0.85), 40), 4500), [(0, 0), (0.5, 1), (1.2, 0.8), (2.6, 0)])
    crash = splash(0, 1.6, 0.55, 45)
    low_ = low(high(clip(333923, 4.0, 7.0, 0.7), 35), 700)
    return grand(mix((back, 0, -5), (sea, 0.1, 1), (crash, 0.5, 0), (shape(low_, [(0, 0), (0.6, 1), (2.2, 0)]), 0.1, -1), (brass((29, 36, 41, 45), [(0, 0), (0.45, 1), (1.0, 0.7), (2.2, 0)]), 0.1, -3), (deep(3, 1.0, 0.24, 0.7), 0.5, 2)), 4, -15, 1.4, 1)


@sound("ultimates/tide_pulse", 3)
def tide_pulse(n):
    """A wave breaks over them."""
    run = shape(low(high(clip(425073, 2.0 + 3 * n, 4.0 + 3 * n, 0.9), 45), 5000), [(0, 0), (0.12, 1), (0.6, 0.6), (1.3, 0)])
    return magic(mix((run, 0, 0), (splash(n, 1.1, 0.62, 50), 0.05, 0), (tap(9508, 0.5, 0.12, 0.6, 50), 0.05, -2), (deep(n, 0.6, 0.15, 0.78), 0.05, 1)), 4, -18, 0.9)


@sound("ultimates/star")
def star(n):
    """Loaded Fate: the wheel spins up, every card falls at once, and all of them are good."""
    x, at, step = blank(2.4), 0.0, 0.085
    r = dice(11500)
    for k in range(13):
        lay(x, even(bit(217501, k % 5, 0.06, 0.012, 1.3 + 0.03 * k, 900)), at, -7 + 0.4 * k)
        at += step
        step *= 0.93
    fan = band(clip(217502, 0.3, 1.3), 700, 9000) * curve([(0, 0), (0.7, 1), (0.8, 0)], n_of(1.0))[: n_of(1.0)]
    stars = blank(2.4)
    for k, m in enumerate((74, 78, 81, 86, 90, 93, 98)):
        lay(stars, even(glint(m, 1.4, 0.3, 11510 + k)), 0.82 + 0.035 * k, -0.8 * k)
    money = blank(2.4)
    for k in range(9):
        lay(money, even(coin(r)), 0.86 + 0.06 * k + r.uniform(0, 0.03), -1.0 * k)
    lift = rush(0.85, [(0, 400), (0.84, 4800)], [(0, 0), (0.83, 1), (0.85, 0)], 11520, 1.3)
    return grand(mix((x, 0, -3), (reach(fan, 1.0), 0, -6), (lift, 0, -5), (stars, 0, 0), (money, 0, -7), (brass((38, 45, 50, 54, 57), [(0, 0), (0.04, 1), (0.6, 0.7), (1.4, 0)], HORNS + LOW), 0.83, -1), (deep(0, 0.8, 0.18, 0.85), 0.83, 2)), 4, -13, 1.4)


@sound("ultimates/frost")
def frost(n):
    """Absolute Zero: a wall of cold runs over the field; then a silence in which only the ice speaks."""
    r = dice(11600)
    front = rush(1.0, [(0, 6500), (0.25, 2600), (1.0, 500)], [(0, 0), (0.05, 1), (0.4, 0.6), (1.0, 0)], 11610, 0.8, -1)
    x = blank(2.6)
    for k in range(18):
        lay(x, even(spike(r, 0.08)), 0.02 * k + r.uniform(0, 0.02), -0.6 * k)
    crust = die(low(high(event(342546, 1, 1.2, 0.35), 45), 2600), 1.6, 0.4)
    after = grains(2.0, 9, 11620, lambda q: ice(q, speed=q.uniform(0.4, 0.8)) * q.uniform(0.2, 1), curve([(0, 0), (0.6, 1), (2.0, 0.2)]))
    choir_ = sum(shape(high(ghost(m, 1.9, 11630 + m), 250), [(0, 0), (0.3, 1), (1.9, 0)]) for m in (62, 69, 77))
    bell_ = ring([(233, 1.2, 0), (349, 1.0, -3), (554, 0.8, -5), (932, 0.6, -8), (1397, 0.4, -10), (2217, 0.25, -14)], 2.4, 11640)
    return grand(mix((front, 0, -2), (x, 0, 0), (crust, 0.05, -1), (after, 0.4, -9), (choir_, 0.05, -7), (bell_, 0, -7), (deep(1, 0.9, 0.22, 0.75), 0, 2), (tap("glass_break", 1.0, 0.22, 0.5, 500), 0.02, -4)), 5, -12, 1.5)


@sound("ultimates/iron")
def iron(n):
    """Iron Rampage: a man roars, and the axe begins to turn."""
    roar = throat(voice("ork-argh_rr2", 0.0, None, 0.86, [(0, 0.2), (0.05, 1), (0.6, 0.8), (1.0, 0)], 90, 6500), 38, 11710, 0.35, 8)
    second = throat(voice("ork-a_from_car_rr1", 0.0, None, 0.74, [(0, 0.2), (0.06, 1), (0.6, 0.8), (1.0, 0)], 80, 5000), 33, 11720, 0.4, 9)
    circle = mix((air(0.7, 120, 620, 150, 11730, q=1.2, peak=0.6, slope=-5), 0, 0), (air(0.6, 300, 1100, 300, 11740, q=1.4, peak=0.6), 0.1, -3))
    clang = tap(386214, 0.9, 0.2, 0.62, 150)
    return grand(mix((roar, 0, 0), (second, 0.01, -3), (clang, 0, -4), (circle, 0.35, -1), (brass((26, 33, 38), [(0, 0), (0.05, 1), (0.6, 0.8), (1.5, 0)]), 0.02, -3), (deep(4, 0.9, 0.2, 0.75), 0, 2)), 7, -17, 1.2)


@sound("ultimates/iron_pulse", 3)
def iron_pulse(n):
    """One turn of the great axe, three a second."""
    wide = air(0.4, 130, (520, 580, 480)[n], 160, 11750 + n, q=1.1, peak=0.45, slope=-5)
    edge = air(0.36, 330, (1250, 1400, 1150)[n], 420, 11760 + n, q=1.4, peak=0.45)
    steel_ = shape(high(tap(SWORDS[n], 0.5, 0.15, 0.6, 700), 700)[::-1], [(0, 0), (0.18, 1), (0.36, 0)])
    return magic(mix((wide, 0, 0), (edge, 0.01, -2), (steel_, 0, -12), (swish((60004, 398608, 60013)[n], 0.4, 0.5, 5000), 0.02, -3)), 5, -21, 0.4)


@sound("ultimates/rift")
def rift(n):
    """Phase Tempest: one step sideways out of the world."""
    tear = rush(0.5, [(0, 300), (0.4, 6500), (0.5, 7000)], [(0, 0.1), (0.42, 1), (0.5, 0)], 11810, 2.2, -1)
    snap_ = bit(174941, 1, 0.3, 0.06, 0.8, 500)
    x = blank(2.0)
    for k, m in enumerate((86, 81, 89, 93, 79)):
        lay(x, even(glint(m, 0.8, 0.14, 11820 + k)), 0.46 + 0.05 * k, -1.5 * k)
        lay(x, even(tap(SWORDS[k], 0.5, 0.11, 1.1 + 0.08 * k, 1800)), 0.46 + 0.05 * k, -3 - 1.2 * k)
    pull = shape(high(tape(ghost(69, 2.4, 11830), curve([(0, 1.3), (0.4, 0.7), (1.5, 0.9)])), 250), [(0, 0), (0.3, 1), (1.3, 0)])
    return grand(mix((tear, 0, -1), (snap_, 0.44, 1), (x, 0, -3), (pull, 0.1, -6), (brass((33, 40, 45, 52), [(0, 0), (0.03, 1), (0.5, 0.6), (1.2, 0)], HORNS + LOW), 0.45, -4), (deep(0, 0.8, 0.17, 0.9), 0.45, 2)), 5, -13, 1.3)


@sound("ultimates/rift_pulse", 4)
def rift_pulse(n):
    """A cut that is over before it can be seen."""
    cut = air(0.16, 1200, (3400, 3900, 3100, 4300)[n], 1500, 11850 + n, q=2.0, peak=0.35)
    edge = tap(SWORDS[(1, 4, 6, 0)[n]], 0.3, 0.05, (1.25, 1.1, 1.35, 1.2)[n], 2200)
    pop = rush(0.1, [(0, 5200), (0.1, 700)], [(0, 1), (0.1, 0)], 11860 + n, 2.4)
    return magic(mix((cut, 0, 0), (edge, 0.03, -7), (pop, 0.03, -5), (tap(TOM[n], 0.12, 0.028, 1.25), 0.03, -3)), 3, -21, 0.4)


@sound("ultimates/grove")
def grove(n):
    """Overdrive Citadel: wheels bite, the great bow above the gate wakes, and leaves shoot out of its wood."""
    r = dice(11900)
    ratchet = blank(1.0)
    at, step = 0.0, 0.1
    for k in range(12):
        lay(ratchet, even(tap(KNOCKS[k % 6], 0.08, 0.014, 1.2 + 0.05 * k, 400)), at, -4 + 0.35 * k)
        at += step
        step *= 0.9
    chain = shape(band(weave((386172,), 1.1, 11905, 1.0, 0.05), 300, 6000), [(0, 0), (0.7, 1), (1.0, 0)])
    gear = die(high(clip(386196, speed=0.62), 120), 0.9, 0.2)
    wood = shape(band(clip(402464, 0.1, 1.6, 0.8), 150, 4000), [(0, 0), (0.3, 1), (0.8, 0)])
    leaves = shape(high(weave((390849,), 1.3, 11910, 1.2), 1200), [(0, 0.1), (0.6, 1), (1.2, 0)])
    hum = tone(curve([(0, 60), (0.75, 110), (2.0, 110)])) * curve([(0, 0), (0.75, 1), (2.0, 0)])
    return grand(mix((ratchet, 0, -2), (chain, 0, -7), (wood, 0, -7), (gear, 0.7, 0), (hum, 0, -6), (leaves, 0.3, -9), (brass((29, 36, 41, 45), [(0, 0), (0.05, 1), (0.6, 0.7), (1.4, 0)]), 0.7, -3), (deep(3, 0.9, 0.2, 0.75), 0.7, 2), (clank(r, 0.1, 400), 0.72, -7)), 5, -16, 1.3)


@sound("ultimates/grove_pulse", 3)
def grove_pulse(n):
    """The great bow above the gate: a beam as thick as a trunk."""
    string = tap(("BKCtbss_Pizz_E0_v3_rr1", "BKCtbss_Pizz_G0_v3_rr1", "BKCtbss_Pizz_A#0_v3_rr1")[n], 0.5, 0.1, 1.0, 45)
    beam = rush(0.6, [(0, 3800), (0.08, 1300), (0.6, 500)], [(0, 1), (0.1, 0.8), (0.6, 0)], 11950 + n, 1.0, -2)
    return magic(mix((string, 0, 0), (beam, 0, 0), (tap(DOORS[n], 0.4, 0.08, 0.75, 60), 0, -1), (tap("metal_hit5", 0.3, 0.05, 0.8, 200), 0, -6), (deep(n, 0.5, 0.12, 0.85), 0, 1), (tap(369981, 0.3, 0.06, 0.8, 80), 0.07, -4)), 5, -19)


@sound("ultimates/sun")
def sun(n):
    """Dawn Bastion: the first light over the wall, with every horn of the garrison."""
    lift = rush(0.6, [(0, 500), (0.6, 5000)], [(0, 0), (0.58, 1), (0.6, 0)], 12010, 0.9, -1)
    chord = brass((38, 45, 50, 54, 57, 62), [(0, 0), (0.05, 1), (0.9, 0.8), (2.0, 0)], HORNS + LOW)
    light = sum(glint(m, 2.0, 0.6, 12020 + m) for m in (74, 78, 81, 86, 93))
    voices = sum(shape(high(ghost(m, 1.9, 12030 + m), 250), [(0, 0), (0.5, 1), (1.9, 0)]) for m in (69, 74, 78))
    burst = rush(1.4, [(0, 7000), (0.2, 3000), (1.4, 900)], [(0, 1), (0.15, 0.5), (1.4, 0)], 12040, 0.7, -1)
    return grand(mix((lift, 0, -5), (chord, 0.55, 1), (light, 0.56, -7), (voices, 0.3, -6), (burst, 0.56, -5), (tap("gong_smack_low_1", 1.6, 0.4, 0.9, 50), 0.55, -3), (deep(3, 1.0, 0.24, 0.78), 0.55, 2)), 4, -12, 1.5)


@sound("ultimates/void")
def void(n):
    """Event Horizon: everything is pulled in, and what comes out again is only the lowest part of it."""
    long = 2.6
    pull = rush(0.7, [(0, 260), (0.68, 3600)], [(0, 0.1), (0.66, 1), (0.7, 0)], 12110, 1.8)
    base = curve([(0, 74), (0.7, 74), (1.0, 49), (long, 41)])
    hole = (tone(base) + 0.5 * tone(base * 1.5, phase=1) + 0.35 * tone(base * 2.02, phase=2)) * curve([(0, 0), (0.6, 0.3), (0.72, 1), (long, 0)])
    voices = shape(high(tape(ghost(57, 4.0, 12120) , curve([(0, 1.1), (0.7, 1.3), (1.0, 0.62), (2.4, 0.55)])), 90), [(0, 0), (0.6, 1), (2.3, 0)])
    gasp = shape(low(clip("ork-inhale_rr4", speed=0.55), 3500), [(0, 0), (0.55, 1), (0.7, 0)])
    return grand(mix((pull, 0, -2), (gasp, 0, -6), (hole, 0, 1), (voices, 0, -4), (tap("gong_mf", 2.0, 0.5, 0.55, 40), 0.68, -2), (brass((26, 27, 33), [(0, 0), (0.05, 1), (0.8, 0.7), (1.8, 0)]), 0.68, -4), (deep(4, 1.2, 0.3, 0.55), 0.68, 3)), 6, -12, 1.5, 1)


@sound("ultimates/void_pulse", 3)
def void_pulse(n):
    """What stands around it is drawn in."""
    pull = rush(0.42, [(0, 380), (0.4, (2600, 3000, 2300)[n])], [(0, 0.1), (0.39, 1), (0.42, 0)], 12150 + n, 1.9)
    sink = tone(curve([(0, 150), (0.12, 62), (0.5, 46)])) * fall(0.5, 0.13)
    return magic(mix((pull, 0, 0), (sink, 0.39, 2), (deep(3 + n, 0.5, 0.12, 0.8), 0.39, 0), (shape(high(ghost((57, 60, 55)[n], 0.8, 12160 + n), 200), [(0, 0), (0.38, 1), (0.6, 0)]), 0, -7)), 4, -17, 0.8)
