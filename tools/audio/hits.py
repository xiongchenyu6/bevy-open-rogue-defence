"""What a blow meets: flesh, armour, stone, and the elements that burn, freeze and tear. All of it is over within a quarter of a second."""
from listing import sound
from stuff import *


def dry(x, amount=5.0, tight=2):
    return within(drive(snap(x, tight, -1), amount), "road", -24, 0.2)


@sound("hits/flesh", 4)
def flesh(n):
    r = dice(3100 + n)
    skin = tap(HIDE[n], 0.17, 0.045, r.uniform(1.1, 1.3))
    fell = bit((346695, 346694, 346695, 187136)[n], 0, 0.2, 0.05, (1.15, 1.2, 0.95, 0.9)[n], 40, 1800)
    slap = bit((389999, 321810, 326954, 389999)[n], 0, 0.15, 0.032, (0.9, 0.8, 0.72, 0.75)[n], 250, 3600)
    slit = bit((389805, 415202, 389805, 133440)[n], (3, 0, 1, 1)[n], 0.1, 0.025, r.uniform(0.9, 1.1), 1800)
    return dry(mix((skin, 0, 0), (fell, 0, -2), (slap, 0.001, 0), (slit, 0.002, -5)))


@sound("hits/armour", 4)
def armour(n):
    r = dice(3200 + n)
    body_ = tap(("EthnicLargeMallet_hit_ff_1", "EthnicLargeMallet_hit_ff_2", "EthnicLargeHand_hit_ff_1", "EthnicLargeMallet_hit_f_1")[n], 0.16, 0.04, r.uniform(1.0, 1.15))
    dent = tap(("metal_hit5", "metal_hit7", "metal_hit1", "metal_hit10")[n], 0.22, 0.042, (1.25, 1.3, 1.45, 1.15)[n], 300)
    plate = tap((386114, 386113, 386214, 386219)[n], 0.22, 0.04, (0.72, 0.8, 0.65, 0.9)[n], 400, 9000)
    blade = tap(SWORDS[4 + n], 0.2, 0.032, r.uniform(0.9, 1.05), 1800, 11000)
    return dry(mix((body_, 0, 0), (dent, 0, -1), (plate, 0, -4), (blade, 0.001, -7)))


@sound("hits/stone", 4)
def stone(n):
    r = dice(3300 + n)
    body_ = tap(BIG[n % 3], 0.16, 0.04, r.uniform(1.15, 1.35), 50, 2500)
    slab = bit(369981, (0, 3, 2, 1)[n], 0.16, 0.035, r.uniform(0.95, 1.2), 110)
    chip = bit(389692, n, 0.08, 0.016, r.uniform(0.9, 1.2), 900)
    grit = rubble(0.22, 60, 3310 + n, curve([(0, 1), (0.22, 0)]), 0.5)
    return dry(mix((body_, 0, -1), (slab, 0, 0), (chip, 0, -3), (grit, 0.015, -11)))


@sound("hits/crit", 3)
def crit(n):
    """Lies on top of the blow: something gives way."""
    r = dice(3400 + n)
    split = bit((174941, 234235, 174941)[n], (0, 0, 1)[n], 0.13, 0.03, (0.9, 0.85, 0.8)[n], 900)
    whip = tap(("slapstick_rr2", "slapstick_rr1", "slapstick_rr2")[n], 0.14, 0.03, (0.85, 0.9, 0.78)[n])
    sing = tap(SWORDS[(6, 4, 2)[n]], 0.42, 0.085, (1.12, 1.2, 1.05)[n], 3000)
    deep = tap(("BDrumNew_hit_v7_rr1_Sum", "bdrum_muted_fff_rr1", "BDrumNew_hit_v7_rr2_Sum")[n], 0.32, 0.075, (1.0, 0.9, 0.95)[n])
    x = mix((deep, 0, 0), (thump(r.uniform(66, 74), 0.26, 0.065, 2.6, 0.022), 0.002, -6), (whip, 0, -1), (split, 0, -1), (sing, 0, -9))
    return within(drive(snap(x, 3, -1), 6), "road", -19, 0.45)


@sound("hits/fire", 3)
def fire(n):
    burst = tap(386380, 0.26, 0.05, (1.15, 1.0, 1.3)[n])
    lick = flame(BURNER, 0.5 + n, 0.32, 3510 + n, 220, 5000) * curve([(0, 0), (0.01, 1), (0.09, 0.45), (0.32, 0)])
    drum = tap(TOM[n], 0.12, 0.028, 0.95)
    return dry(mix((burst, 0, 0), (lick, 0.003, -2), (drum, 0, -3), (sparks(0.28, 70, 3520 + n), 0.03, -12)), 4)


@sound("hits/frost", 3)
def frost(n):
    r = dice(3600 + n)
    crack = die(ice(r, (0, 5, 1)[n], (0.85, 0.95, 0.8)[n]), 0.14, 0.035)
    glass = tap(SHARDS[(0, 2, 4)[n]], 0.28, 0.05, r.uniform(0.85, 1.0), 1400)
    lump = tap((406071, 406073, 406071)[n], 0.14, 0.03, (1.1, 1.2, 1.0)[n])
    drum = tap(TOM[n], 0.11, 0.025, 1.0)
    return dry(mix((crack, 0, 0), (lump, 0, -3), (glass, 0.002, -5), (drum, 0, -3)), 4)


@sound("hits/storm", 3)
def storm(n):
    snap_ = bit(396240, (0, 2, 3)[n], 0.13, 0.03, (0.95, 1.1, 0.85)[n], 500)
    tear = bit((174941, 234235, 174941)[n], 0, 0.09, 0.018, (1.0, 1.1, 0.85)[n], 700)
    hum = arc(0.18, 3710 + n, (90, 110, 100)[n]) * fall(0.18, 0.045)
    knock = tap(TOM[n], 0.1, 0.024, 0.9)
    return dry(mix((snap_, 0, 0), (tear, 0, -3), (hum, 0.002, -4), (knock, 0, -3), (fizz(0.18, 220, 3720 + n), 0.004, -9)), 5, 3)


@sound("hits/tide", 3)
def tide(n):
    r = dice(3800 + n)
    slap = splash(n, 0.24, 1.25 + 0.1 * n, 160) * fall(0.24, 0.07)[: n_of(0.24)]
    drum = tap(SKIN[n], 0.12, 0.032, 1.05, 50, 2600)
    wet = band(noise(0.2, 3810 + n), 1800, 7500) * curve([(0, 0), (0.012, 1), (0.2, 0)]) * wander(0.2, 50, 3820 + n, 0.2, 1)
    return dry(mix((slap, 0, 0), (drum, 0, -1), (wet, 0, -9), (drop(r), 0.03, -8)), 3)


@sound("hits/arcane", 3)
def arcane(n):
    """A hollow bell under tension: its partials bend down after the blow."""
    r = dice(3900 + n)
    base = float(hz((67, 70, 65)[n]))
    bend = lambda f: tone(f * (1 + 0.06 * np.exp(-np.arange(n_of(0.3)) / SR / 0.04)), phase=r.uniform(0, 6))
    shell = sum(db(g) * bend(base * k) * fall(0.3, tau) for k, tau, g in ((1, 0.07, 0), (2.32, 0.06, -2), (3.86, 0.05, -4), (5.13, 0.04, -7), (7.9, 0.03, -10)))
    drum = tap(DRUM[n], 0.14, 0.036, 1.1)
    gasp = rush(0.16, [(0, 700), (0.16, 2600)], [(0, 0.2), (0.1, 1), (0.16, 0)], 3910 + n, 1.6)
    return dry(mix((fade(shell, 0.001, 0.1), 0, -2), (drum, 0, 0), (gasp, 0.01, -10)), 3)


@sound("hits/light", 3)
def light(n):
    """Pure power: clean and bright, nothing burns."""
    r = dice(4000 + n)
    chime = glint((79, 82, 77)[n], 0.34, 0.075, 4010 + n)
    drum = tap(DRUM[n], 0.13, 0.034, 1.2)
    burst = rush(0.2, [(0, 2600), (0.2, 900)], [(0, 1), (0.04, 0.5), (0.2, 0)], 4020 + n, 0.9)
    return dry(mix((drum, 0, 0), (burst, 0, -3), (chime, 0.001, -7), (clank(r, 0.02, 2500), 0, -10)), 3)
