"""The weapons of the twelve commanders. They are heard hundreds of times a minute: short, dry, and every one with its own colour."""
from listing import sound
from stuff import *


def dry(x, amount=3.0, wet=-25):
    return within(drive(x, amount), "road", wet, 0.22)


def steel(notes, long, n, peak):
    """What sings along in a blade while it is fast."""
    return ring([(f, 0.09, g) for f, g in notes], long, n) * curve([(0, 0), (long * peak, 1), (long, 0)], n_of(long))


@sound("weapons/sword_stone", 4)
def sword_stone(n):
    """The broad sword of the warden: wide, with grit in it."""
    r = dice(1100 + n)
    long = r.uniform(0.29, 0.33)
    edge = air(long, 330, r.uniform(980, 1250), 420, 1110 + n)
    weight = air(long, 130, r.uniform(250, 310), 140, 1120 + n, q=1.0, slope=-5)
    real = swish((60002, 427823, 60007, 72189)[n], long, r.uniform(0.66, 0.76))
    grit = high(clip((340510, 340512, 390858, 340510)[n], 0.06 + 0.05 * n, None, 1.3), 1200)[: n_of(long)]
    grit = shape(grit, [(0, 0), (long * 0.45, 1), (long, 0)])
    return dry(mix((edge, 0, 0), (weight, 0, -3), (real, 0.02, -3), (grit, 0, -15), (steel([(1720, -4), (2790, -2), (4310, -6)], long, n, 0.45), 0, -26)))


@sound("weapons/sword_sun", 4)
def sword_sun(n):
    """The bright blade of the vanguard: quick air and a gleam that stays for a moment."""
    r = dice(1200 + n)
    long = r.uniform(0.25, 0.29)
    edge = air(long, 520, r.uniform(1900, 2400), 760, 1210 + n, q=1.5, peak=0.4)
    weight = air(long, 170, r.uniform(330, 400), 190, 1220 + n, q=1.0, peak=0.4, slope=-5)
    real = swish((60007, 60002, 72189, 427823)[n], long, r.uniform(0.92, 1.05))
    gleam = glint((86, 89, 84, 91)[n], 0.34, 0.08, 1230 + n) * curve([(0, 0), (0.06, 1), (0.34, 0.3)], n_of(0.34))
    return dry(mix((edge, 0, 0), (weight, 0, -7), (real, 0.01, -3), (gleam, 0.04, -17), (steel([(2650, -3), (4120, -2), (6600, -6)], long, n, 0.4), 0, -21)))


@sound("weapons/daggers_tide", 4)
def daggers_tide(n):
    """Two short cuts with water on them."""
    r, x = dice(1300 + n), blank(0.3)
    for k, at in enumerate((0.0, r.uniform(0.062, 0.078))):
        long = r.uniform(0.10, 0.12)
        cut = air(long, 800, r.uniform(2100, 2700) * (1 - 0.12 * k), 950, 1310 + 10 * n + k, q=1.7, peak=0.3)
        lay(x, even(cut), at, -1.5 * k)
        lay(x, even(swish((273843, 60007)[k], 0.12, r.uniform(1.25, 1.5), which=(n + k) % 2)), at, -5 - k)
        wet = band(noise(0.13, 1320 + 10 * n + k), 2200, 8500) * curve([(0, 0), (0.03, 1), (0.13, 0)]) * wander(0.13, 60, 1330 + 10 * n + k, 0.2, 1)
        lay(x, even(wet), at + 0.015, -11)
    lay(x, even(drop(r, r.uniform(2.0, 2.8))), 0.08, -13)
    return dry(x)


@sound("weapons/daggers_rift", 4)
def daggers_rift(n):
    """Two cuts that pull the air shut behind them."""
    r, x = dice(1400 + n), blank(0.3)
    for k, at in enumerate((0.0, r.uniform(0.055, 0.07))):
        long = r.uniform(0.085, 0.105)
        cut = air(long, 900, r.uniform(2600, 3300), 1500, 1410 + 10 * n + k, q=2.0, peak=0.35)
        lay(x, even(cut), at, -1.5 * k)
        lay(x, even(swish(72189, 0.1, r.uniform(1.5, 1.8))), at, -6)
        pull = rush(0.09, [(0, 700), (0.09, r.uniform(4200, 5600))], [(0, 0.05), (0.075, 1), (0.09, 0)], 1420 + 10 * n + k, 2.6)
        lay(x, even(pull), at + 0.03, -9)
    lay(x, even(shape(high(ghost((79, 82, 77, 84)[n], 0.3, 1430 + n), 500), [(0, 0), (0.04, 1), (0.2, 0)])), 0.05, -15)
    return dry(x)


@sound("weapons/axe_iron", 4)
def axe_iron(n):
    """A great axe in a wide circle."""
    r = dice(1500 + n)
    long = r.uniform(0.38, 0.44)
    edge = air(long, 230, r.uniform(700, 880), 300, 1510 + n, q=1.2, peak=0.5)
    weight = air(long, 85, r.uniform(170, 210), 95, 1520 + n, q=1.4, peak=0.5, slope=-6)
    foam = shape(low(tape(clip(367182, 0.12, 0.6, a=0.05), r.uniform(0.85, 1.05)), 2500), [(0, 1), (long * 0.6, 1), (long, 0)])
    real = swish((60004, 398608, 60013, 60004)[n], long, r.uniform(0.56, 0.68), 6000)
    iron = shape(high(tape(clip(324410, 0.35 + 0.1 * n, 0.9 + 0.1 * n, a=0.05), 0.5), 800), [(0, 0), (long * 0.5, 1), (long, 0)])
    return dry(mix((edge, 0, 0), (weight, 0, -1), (foam, 0.05, -5), (real, 0.05, -4), (iron, 0, -20)), 4)


@sound("weapons/axe_void", 4)
def axe_void(n):
    """The reaper's blade: the same weight, but the air sinks into it."""
    r = dice(1600 + n)
    long = r.uniform(0.36, 0.42)
    edge = air(long, 420, r.uniform(900, 1100), 160, 1610 + n, q=1.8, peak=0.35)
    weight = air(long, 110, r.uniform(180, 220), 60, 1620 + n, q=1.6, peak=0.4, slope=-6)
    hum = tone(curve([(0, 130), (long * 0.4, 98), (long, 62)])) * curve([(0, 0), (long * 0.4, 1), (long, 0)])
    sigh = shape(high(tape(ghost((57, 60, 55, 58)[n], 0.7, 1630 + n), curve([(0, 1.15), (long, 0.75)])), 220), [(0, 0), (long * 0.45, 1), (long, 0)])
    real = swish((60013, 60004, 398608, 60013)[n], long, r.uniform(0.6, 0.7), 5000)
    return dry(mix((edge, 0, 0), (weight, 0, -2), (real, 0.04, -5), (hum, 0, -8), (sigh, 0, -11)), 4, -22)


def crossbow(n, seed):
    """Nut and string: a dry knock, then the limbs."""
    r = dice(seed)
    loose = high(event((394178, 394185, 394180, 394178)[n], 0, 0.3, r.uniform(1.0, 1.15)), 140)
    limb = tap(TOM[n], 0.14, 0.032, r.uniform(1.0, 1.15))
    nut = tap(KNOCKS[n], 0.1, 0.016, r.uniform(0.85, 1.0), 220)
    string = tap(("BKCtbss_Pizz_C1_v3_rr1", "BKCtbss_Pizz_E1_v3_rr1", "BKCtbss_Pizz_C1_v3_rr2", "BKCtbss_Pizz_E1_v3_rr2")[n], 0.18, 0.04, r.uniform(1.7, 2.0), 160)
    return mix((die(loose, 0.22, 0.05), 0, 0), (limb, 0, -2), (nut, 0, -4), (string, 0.001, -5))


@sound("weapons/bow_ember", 4)
def bow_ember(n):
    r = dice(1700 + n)
    lick = flame(BURNER, 1.0 + n, 0.26, 1710 + n, 350, 5200) * curve([(0, 0), (0.015, 1), (0.08, 0.45), (0.26, 0)])
    flight = air(0.24, 1000, r.uniform(1900, 2300), 700, 1720 + n, q=1.6, peak=0.14)
    x = mix((crossbow(n, 1730 + n), 0, 0), (lick, 0.006, -5), (flight, 0.01, -9), (sparks(0.2, 60, 1740 + n), 0.02, -17))
    return dry(snap(x, 3), 4)


@sound("weapons/bow_grove", 4)
def bow_grove(n):
    r = dice(1800 + n)
    wood = tap(DOORS[n], 0.12, 0.022, r.uniform(1.9, 2.3), 180, 6000)
    ratchet = fade(high(clip(422325, speed=2.4), 1200), 0, 0.02)
    leaf = band(clip(390849, 1.0 + n, 1.3 + n), 1400, 7000) * curve([(0, 0), (0.02, 1), (0.3, 0)], n_of(0.3))
    x = mix((crossbow((n + 1) % 4, 1810 + n), 0, 0), (wood, 0, -3), (leaf, 0.02, -15), (air(0.22, 1300, 2500, 1000, 1820 + n, q=1.9, peak=0.12), 0.01, -11), (ratchet, 0.09, -20))
    return dry(snap(x, 3), 3)


@sound("weapons/spark", 4)
def spark(n):
    """A small lightning leaves the staff."""
    r = dice(1900 + n)
    crack = bit(396240, n, 0.12, 0.028, (1.0, 0.88, 1.12, 0.95)[n], 600)
    whip = tap(("slapstick_rr2", "slapstick_rr1", "slapstick_rr2", "slapstick_rr1")[n], 0.08, 0.014, r.uniform(1.15, 1.35), 500)
    zip_ = rush(0.12, [(0, 5200), (0.12, 1300)], [(0, 1), (0.03, 0.7), (0.12, 0)], 1910 + n, 2.2)
    hum = arc(0.16, 1920 + n, r.uniform(105, 135)) * fall(0.16, 0.045)
    knock = tap(TOM[n], 0.09, 0.02, 1.25)
    return dry(snap(mix((crack, 0, 0), (whip, 0, -4), (zip_, 0, -5), (hum, 0, -5), (knock, 0, -6), (fizz(0.16, 260, 1930 + n), 0.004, -9)), 2), 4)


@sound("weapons/orb_spirit", 4)
def orb_spirit(n):
    """The keeper lets a drop of light go: round, wet, a tone that bends up."""
    r = dice(2000 + n)
    base = float(hz((74, 77, 72, 79)[n]))
    bend = tone(curve([(0, base * 0.72), (0.06, base), (0.24, base * 1.06)])) * curve([(0, 0), (0.012, 1), (0.09, 0.4), (0.24, 0)])
    glass = glint((86, 89, 84, 91)[n], 0.26, 0.05, 2010 + n)
    puff = tap(SKIN[n], 0.12, 0.03, 1.15, 60, 2500)
    breath = rush(0.26, [(0, 700), (0.06, 1700), (0.26, 700)], [(0, 0), (0.02, 1), (0.1, 0.5), (0.26, 0)], 2020 + n, 1.3)
    return dry(mix((bend, 0, -4), (breath, 0, 0), (puff, 0, -4), (glass, 0.01, -17), (drop(r, r.uniform(1.6, 2.0)), 0.004, -7)), 2, -22)


@sound("weapons/card", 4)
def card(n):
    """A card is flicked from the hand and shines."""
    r = dice(2100 + n)
    flick = bit(217502, n, 0.09, 0.02, r.uniform(1.05, 1.25), 700)
    snap_ = bit(217501, n + 1, 0.07, 0.012, r.uniform(1.2, 1.5), 1500)
    flight = air(0.2, 1500, r.uniform(2900, 3500), 1300, 2110 + n, q=2.2, peak=0.2) * (1 + 0.7 * np.sin(np.arange(n_of(0.2)) / SR * 2 * np.pi * 44))
    star = glint((91, 94, 89, 96)[n], 0.3, 0.06, 2120 + n)
    body_ = tap(TOM[n], 0.07, 0.014, 1.5)
    return dry(mix((flick, 0, 0), (snap_, 0.004, -4), (flight, 0.006, -2), (star, 0.012, -15), (body_, 0, -7)), 2)


@sound("weapons/shard", 4)
def shard(n):
    """A splinter of ice breaks off and flies."""
    r = dice(2200 + n)
    crack = die(ice(r, n, r.uniform(0.95, 1.15)), 0.12, 0.025)
    flight = air(0.22, 1700, r.uniform(3200, 4200), 1500, 2210 + n, q=2.0, peak=0.16)
    tip = r.uniform(2300, 3000)
    ping = ring([(tip, 0.05, 0), (tip * 1.51, 0.04, -3), (tip * 2.27, 0.03, -6)], 0.2, 2220 + n)
    puff = tap(TOM[n], 0.09, 0.02, 1.15)
    return dry(mix((crack, 0, 0), (flight, 0.004, -2), (ping, 0.003, -14), (puff, 0, -4)), 2, -23)
