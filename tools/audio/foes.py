"""The horde. A foe is heard twice: his voice when he winds up, and the blow when it lands. Six kinds of throats."""
from listing import sound
from stuff import *


def outside(x, amount=3.0, wet=-21, tail=0.4, tight=1):
    return within(drive(snap(x, tight, -1), amount), "road", wet, tail)


def talk(name, start, end, speed, points, rate, seed, depth=0.35, lo=110, hi=7500, amount=7.0):
    """A voice at another size, with a throat that is not human."""
    return throat(voice(name, start, end, speed, points, lo, hi), rate, seed, depth, amount)


# --- winding up ------------------------------------------------------------------------------------


@sound("foes/ready_imp", 4)
def ready_imp(n):
    """The small ones of the rift: a mean little sound through the teeth."""
    name, start, end, speed = ((343981, 0.0, 0.4, 1.1), (202096, 0.42, 0.72, 1.35), (344992, 0.62, 1.0, 1.4), (202096, 0.72, 1.0, 1.2))[n]
    a = talk(name, start, end, curve([(0, speed * 0.9), (0.12, speed * 1.12), (0.4, speed)]), [(0, 0.3), (0.05, 1), (0.16, 0.7), (0.28, 0)], 60, 13000 + n, 0.3, 300, 9000)
    b = talk("ork-ey_rr1", 0.02, 0.5, 1.75 + 0.1 * n, [(0, 0), (0.04, 1), (0.2, 0)], 55, 13010 + n, 0.3, 350, 8000)
    return outside(mix((a, 0, 0), (b, 0.03, -7)))


@sound("foes/ready_beast", 4)
def ready_beast(n):
    """Four legs and a jaw: a growl that gets higher just before the jump."""
    name, start, end, speed = ((389638, 0.02, 0.5, 1.15), (208032, 2.1, 2.7, 0.8), (13789, 0.1, 0.9, 1.1), (208032, 0.3, 0.9, 0.75))[n]
    growl = talk(name, start, end, curve([(0, speed * 0.85), (0.35, speed * 1.2)]), [(0, 0), (0.05, 0.8), (0.25, 1), (0.36, 0)], 44, 13100 + n)
    under = talk(389617, 0.1 + 0.2 * n, 1.4, 1.25, [(0, 0), (0.06, 1), (0.34, 0)], 34, 13110 + n)
    return outside(mix((growl, 0, 0), (under, 0, -4)))


@sound("foes/ready_stalker", 3)
def ready_stalker(n):
    """What digs has no voice, only air and plates."""
    hiss = voice(154636, 0.05 + 0.2 * n, 1.1, (1.0, 1.15, 0.9)[n], [(0, 0), (0.06, 1), (0.34, 0)], 700, 9000)
    click = blank(0.4)
    r = dice(13200 + n)
    for k in range(6):
        lay(click, even(tap(CRACKS[k % 4], 0.05, 0.008, r.uniform(1.9, 2.5), 900)), 0.045 * k + r.uniform(0, 0.012), -k)
    return outside(mix((hiss, 0, 0), (click, 0, -4), (talk(320345, 0.35 + 0.02 * n, 0.8, 1.2, [(0, 0), (0.05, 1), (0.3, 0)], 50, 13210 + n), 0, -6)))


@sound("foes/ready_armour", 3)
def ready_armour(n):
    """A man in a shell: straps, a plate, and breath behind iron."""
    name = ("ork-oh_rr3", "ork-u_from_luck_rr1", "ork-ugh_rr1")[n]
    grunt = bell(band(voice(name, 0.0, None, 0.95, [(0, 0.2), (0.04, 1), (0.2, 0.6), (0.34, 0)]), 180, 1900), 640, 9, 2.2)
    straps = shape(band(weave((340552, 386172), 0.45, 13320 + n, 0.95, 0.04), 500, 7000), [(0, 0), (0.04, 1), (0.4, 0)])
    plate = tap((386226, "metal_hit7", 386214)[n], 0.25, 0.04, 0.85, 220)
    return outside(mix((throat(grunt, 36, 13300 + n, 0.3, 5), 0.02, 0), (straps, 0, -5), (plate, 0.0, -5)))


@sound("foes/ready_cult", 3)
def ready_cult(n):
    """The hooded ones: a word breathed in, and something answers it."""
    word = shape(high(tape(ghost((58, 61, 56)[n], 0.9, 13400 + n, "f"), curve([(0, 0.95), (0.4, 1.1)])), 200), [(0, 0), (0.1, 1), (0.4, 0)])
    whisper = high(clip(193811, 2.0 + 2.2 * n, 2.6 + 2.2 * n, 0.9), 500) * curve([(0, 0), (0.08, 1), (0.42, 0)], n_of(0.6 / 0.9))[: n_of(0.6 / 0.9)]
    return outside(mix((word, 0, 0), (reach(whisper, 0.5), 0, -2), (rush(0.4, [(0, 600), (0.4, 2600)], [(0, 0), (0.36, 1), (0.4, 0)], 13410 + n, 2.0), 0, -5)), 2, -15, 0.6)


@sound("foes/ready_brute", 3)
def ready_brute(n):
    """Twice as high as a man, and he takes his time."""
    name, start, end, speed = (("ork-argh_rr3", 0.0, None, 0.68), (157890, 0.1, 1.2, 0.95), ("ork-a_from_car_rr2", 0.0, None, 0.66))[n]
    roar = talk(name, start, end, curve([(0, speed * 0.88), (0.35, speed * 1.08), (0.9, speed * 0.9)]), [(0, 0), (0.08, 1), (0.4, 0.7), (0.62, 0)], 29, 13500 + n, 0.4, 70, 5000, 8)
    chest = talk(389617, 0.1, 1.4, 0.8, [(0, 0), (0.1, 1), (0.6, 0)], 26, 13510 + n, 0.4, 50, 1800)
    return outside(mix((roar, 0, 0), (chest, 0, -4)), 4, -19, 0.6)


@sound("foes/ready_stone", 3)
def ready_stone(n):
    """Rock has no throat: it grinds when it lifts its arm."""
    grind = band(clip(390858, 0.05 + 0.1 * n, None, (0.5, 0.56, 0.46)[n]), 60, 3000)
    grind = shape(grind, [(0, 0), (0.1, 1), (0.45, 0.8), (0.62, 0)])
    knock = bit(369981, n + 2, 0.25, 0.05, 0.6, 60)
    return outside(mix((grind, 0, 0), (knock, 0.02, -2), (rumble(0.6, 13600 + n, 40, 160) * curve([(0, 0), (0.3, 1), (0.6, 0)]), 0, -4), (rubble(0.5, 18, 13610 + n), 0.05, -10)), 4, -20, 0.6)


@sound("foes/ready_spore", 2)
def ready_spore(n):
    """It swells: skin that is too tight, and what moves below it."""
    r = dice(13700 + n)
    wet = grains(0.45, 34, 13710 + n, lambda q: bit((148972, 159663)[int(q.integers(0, 2))], 0, 0.12, 0.03, q.uniform(0.6, 1.1), 200) * q.uniform(0.2, 1), curve([(0, 0.2), (0.35, 1), (0.45, 0)]))
    skin = band(clip(127555, 0.1 + 0.3 * n, 0.8 + 0.3 * n, 0.8), 200, 2500) * curve([(0, 0), (0.3, 1), (0.45, 0)], n_of(0.7 / 0.8))[: n_of(0.7 / 0.8)]
    swell_ = tone(curve([(0, 70), (0.4, r.uniform(130, 150)), (0.5, 120)])) * curve([(0, 0), (0.35, 1), (0.5, 0)])
    return outside(mix((wet, 0, 0), (reach(skin, 0.5), 0, -7), (swell_, 0, -5)))


@sound("foes/ready_eye", 2)
def ready_eye(n):
    """The eye opens: everything else becomes a little quieter."""
    base = (196, 185)[n]
    sing = sum(db(-3 * k) * tone(curve([(0, base * f * 0.7), (0.5, base * f)])) for k, f in enumerate((1, 1.06, 2.13, 3.3, 5.1))) * curve([(0, 0), (0.45, 1), (0.5, 0)])
    return outside(mix((sing, 0, -2), (arc(0.5, 13800 + n, 140) * curve([(0, 0), (0.46, 1), (0.5, 0)]), 0, -5), (rush(0.5, [(0, 400), (0.5, 3000)], [(0, 0), (0.46, 1), (0.5, 0)], 13810 + n, 2.0), 0, 0)), 3, -15, 0.6)


# --- the blow ----------------------------------------------------------------------------------------


@sound("foes/claw", 4)
def claw(n):
    """Claws or a short blade on leather."""
    r = dice(13900 + n)
    rip = bit((389805, 415202, 389805, 133440)[n], (3, 0, 1, 1)[n], 0.14, 0.035, r.uniform(0.75, 0.9), 700)
    fast = air(0.12, 500, (1900, 2200, 1700, 2000)[n], 700, 13910 + n, q=1.6, peak=0.7)
    return outside(mix((fast, 0, -4), (rip, 0.06, -1), (tap(HIDE[n], 0.16, 0.04, r.uniform(1.05, 1.2)), 0.065, 0), (bit((321810, 389999, 326954, 389999)[n], 0, 0.12, 0.028, 0.8, 250), 0.065, -3)), 4, -24, 0.25, 2)


@sound("foes/smash", 3)
def smash(n):
    """A club, a fist, a shell with a man behind it."""
    r = dice(14000 + n)
    wide = air(0.2, 130, 420, 150, 14010 + n, q=1.2, peak=0.8, slope=-5)
    body_ = tap(BIG[n], 0.35, 0.08, r.uniform(0.9, 1.05), 38, 1800)
    fell = bit((346693, 187136, 346694)[n], 0, 0.3, 0.07, 0.85, 45, 2500)
    plate = tap((386219, 386214, "metal_hit5")[n], 0.25, 0.045, 0.75, 250)
    return outside(mix((wide, 0, -4), (body_, 0.13, 1), (fell, 0.13, 0), (plate, 0.13, -6), (tap(SNAPS[n], 0.15, 0.035, 0.8, 200), 0.13, -2)), 6, -22, 0.35, 2)


@sound("foes/bow", 3)
def bow(n):
    r = dice(14100 + n)
    loose = high(event((394181, 394185, 394178)[n], 0, 0.3, r.uniform(0.86, 0.98)), 160)
    return outside(mix((die(loose, 0.22, 0.05), 0, 0), (tap(TOM[n], 0.12, 0.03, 1.0), 0, -5), (air(0.25, 900, 2100, 800, 14110 + n, q=1.9, peak=0.15), 0.006, -8)), 3, -23, 0.3)


@sound("foes/orb", 3)
def orb(n):
    """A handful of the rift is thrown."""
    spit = shape(high(ghost((64, 67, 62)[n], 0.6, 14200 + n), 300), [(0, 0), (0.015, 1), (0.25, 0)])
    out = rush(0.35, [(0, 2600), (0.06, 1500), (0.35, 600)], [(0, 0), (0.015, 1), (0.1, 0.5), (0.35, 0)], 14210 + n, 1.6)
    knock = tap(SKIN[n], 0.14, 0.035, 0.95)
    return outside(mix((out, 0, 0), (spit, 0, -3), (knock, 0, -2), (drop(dice(14220 + n), 1.3), 0, -9)), 3, -18, 0.4)


@sound("foes/lob", 3)
def lob(n):
    """The arm of the catapult hits its bar, and a rock is in the air."""
    creak = band(clip(402464, 0.2 + 0.4 * n, 0.7 + 0.4 * n, 1.2), 250, 3500) * curve([(0, 0), (0.08, 1), (0.14, 0)], n_of(0.5 / 1.2))[: n_of(0.5 / 1.2)]
    bar = tap(DOORS[n], 0.35, 0.08, 0.9, 55)
    rope = tap(("BKCtbss_Pizz_E0_v3_rr1", "BKCtbss_Pizz_G0_v3_rr1", "BKCtbss_Pizz_E0_v3_rr1")[n], 0.4, 0.09, 1.2, 60)
    return outside(mix((reach(creak, 0.2), 0, -8), (bar, 0.11, 0), (rope, 0.11, -3), (air(0.6, 200, 700, 180, 14310 + n, q=1.2, peak=0.35, slope=-4), 0.11, -3), (deep_(n), 0.11, -2)), 4, -20, 0.5)


def deep_(n, speed=1.0, seconds=0.35, tau=0.08):
    return tap(BIG[n % 3], seconds, tau, speed, 32, 1200)


@sound("foes/whistle", 2, soft=True)
def whistle(n):
    """A rock on its way: the note falls, and everybody looks up."""
    long = 1.1
    f = curve([(0, (980, 900)[n]), (long, (430, 400)[n])])
    x = glide(noise(long, 14400 + n, -1), f, 9) + 0.5 * glide(noise(long, 14410 + n, -2), f * 0.5, 3)
    return outside(x * curve([(0, 0), (0.25, 0.4), (long - 0.06, 1), (long, 0)]) * wander(long, 13, 14420 + n, 0.6, 1), 2, -20, 0.3, 0)


@sound("foes/arrow_lands", 3)
def arrow_lands(n):
    r = dice(14500 + n)
    thud = tap(DOORS[n + 2], 0.18, 0.035, r.uniform(1.5, 1.8), 130)
    shaft = ring([(f, 0.05, g) for f, g in ((r.uniform(210, 250), 0), (610, -4), (1180, -9))], 0.2, 14510 + n) * (1 + 0.6 * np.sin(np.arange(n_of(0.2)) / SR * 2 * np.pi * 38))
    return outside(mix((thud, 0, 0), (tap(KNOCKS[n], 0.1, 0.018, 1.2, 300), 0, -2), (shaft, 0.004, -7)), 4, -25, 0.25, 2)


@sound("foes/orb_lands", 3)
def orb_lands(n):
    """It bursts and eats."""
    burst = tap((159663, 148972, 159663)[n], 0.25, 0.05, (0.8, 0.75, 0.68)[n], 150)
    fizzle = high(clip(334674, 0.5 + 0.9 * n, 1.2 + 0.9 * n), 1800) * curve([(0, 1), (0.1, 0.5), (0.5, 0)], n_of(0.7))
    return outside(mix((burst, 0, 0), (tap(SKIN[n], 0.16, 0.04, 0.9), 0, -1), (fizzle, 0.01, -8), (shape(high(ghost((57, 60, 55)[n], 0.5, 14610 + n), 250), [(0, 0), (0.01, 1), (0.3, 0)]), 0, -7)), 4, -20, 0.4, 2)


@sound("foes/beam", 2)
def beam(n):
    """The eye strikes: a straight line of nothing."""
    base = float(hz((55, 53)[n]))
    t = np.arange(n_of(0.5)) / SR
    line = sum(db(-3 * k) * np.sign(np.sin(2 * np.pi * base * f * t)) * 0.5 for k, f in enumerate((1, 1.007, 2.01, 3.02))) * curve([(0, 1), (0.1, 0.7), (0.5, 0)])
    line = glide(line, curve([(0, 5200), (0.5, 500)]), 1.2, "low")
    return outside(mix((line, 0, -1), (bit(396240, n, 0.2, 0.05, 0.8, 400), 0, -2), (arc(0.5, 14700 + n, 110) * fall(0.5, 0.13), 0, -4), (tap(SKIN[n], 0.2, 0.05, 0.8), 0, -1)), 4, -18, 0.6, 2)


@sound("foes/mend", 2)
def mend(n):
    """Their healer: the same warmth as ours, but it is not for us."""
    x = sum(shape(tape(ghost(m, 1.4, 14800 + m + n), 1.0), [(0, 0), (0.2, 1), (0.9, 0)]) for m in ((58, 61, 65), (56, 59, 63))[n])
    drip = grains(0.7, 14, 14810 + n, lambda q: drop(q, q.uniform(0.6, 0.9)) * q.uniform(0.3, 1))
    return outside(mix((high(x, 220), 0, 0), (drip, 0, -6), (rush(0.9, [(0, 400), (0.3, 1100), (0.9, 500)], [(0, 0), (0.2, 1), (0.9, 0)], 14820 + n, 1.0), 0, -4)), 2, -14, 0.8)


@sound("foes/drum", 3)
def drum(n):
    """The chanter beats time for the others."""
    x = blank(0.8)
    for k, at in enumerate(((0, 0.22), (0, 0.15, 0.30), (0, 0.3))[n]):
        lay(x, even(tap(DRUM[(n + k) % 4], 0.4, 0.1, (0.95, 0.88, 1.0)[k])), at, -2 * (k % 2))
        lay(x, even(tap(HIDE[(n + k) % 4], 0.3, 0.07, 0.9)), at, -3)
    call = talk("ork-hey_rr2", 0.0, None, 1.0, [(0, 0), (0.05, 1), (0.3, 0)], 40, 14910 + n, 0.3, 200, 5000)
    return outside(mix((x, 0, 0), (call, 0.0, -8)), 3, -17, 0.6)


# --- below the road -------------------------------------------------------------------------------------


@sound("foes/dig_loop", loop=True)
def dig_loop(n):
    """Something moves under the paving: earth is pushed aside, stones ride on it."""
    more = 5.2
    earth = band(noise(more, 15000, -5), 60, 420) * (0.35 + 0.65 * wander(more, 7, 15001)[: n_of(more)])
    grit = band(noise(more, 15010, -2), 700, 3500) * wander(more, 11, 15011, 0, 1)[: n_of(more)] ** 2.5
    stones = rubble(more, 16, 15020, np.ones(n_of(more)), 0.9)
    x = bed(4.0, (earth, 0), (grit, -10), (stones, -7))
    return around(x * db(-20 - loudness(x)), lambda y: compress(y, -18, 4, 0.0005, 0.05))


@sound("foes/burst_out", 2)
def burst_out(n):
    """It is up."""
    slab = tap(369981, 0.4, 0.08, (0.75, 0.82)[n], 60)
    earth = shape(band(clip(132929, 0.4 + n, 2.0 + n, 1.1), 90, 6000), [(0, 1), (0.1, 0.8), (0.5, 0)])
    shriek = talk((154636, 320345)[n], (0.05, 2.75)[n], (1.0, 3.6)[n], (0.85, 1.2)[n], [(0, 0), (0.04, 1), (0.4, 0)], 46, 15100 + n, 0.3, 300, 9000)
    return outside(mix((slab, 0, 0), (earth, 0, -3), (rubble(0.7, 50, 15110 + n), 0.02, -5), (shriek, 0.05, -3), (deep_(n, 1.0), 0, 0)), 5, -20, 0.5, 2)


# --- the end of them --------------------------------------------------------------------------------------


@sound("foes/end_imp", 4)
def end_imp(n):
    name, start, end, speed = ((233149, 0.05, 0.6, 1.35), ("ork-ow_from_cow_rr1", 0.0, None, 1.75), (233149, 0.3, 0.9, 1.6), ("ork-ow_from_cow_rr3", 0.0, None, 1.9))[n]
    cry = talk(name, start, end, curve([(0, speed * 1.08), (0.4, speed * 0.72)]), [(0, 0.4), (0.02, 1), (0.14, 0.6), (0.34, 0)], 58, 15200 + n, 0.3, 300, 8000)
    fell = bit((346694, 346695)[n % 2], 0, 0.25, 0.05, 1.1, 60, 2500)
    return outside(mix((cry, 0, 0), (fell, 0.16, -4), (tap(CRACKS[n], 0.1, 0.02, 1.2, 300), 0, -6)))


@sound("foes/end_beast", 4)
def end_beast(n):
    name, start, end, speed = ((112068, 0.4, 1.4, 1.35), (270590, 1.0, 1.45, 0.8), (146972, 0.35, 1.4, 0.7), (233149, 0.1, 1.0, 0.8))[n]
    cry = talk(name, start, end, curve([(0, speed * 1.05), (0.5, speed * 0.62)]), [(0, 0.3), (0.02, 1), (0.18, 0.6), (0.45, 0)], 46, 15300 + n, 0.35, 160, 7000)
    fell = bit((187136, 346693, 346694, 187136)[n], 0, 0.3, 0.07, 0.95, 45, 2200)
    return outside(mix((cry, 0, 0), (talk(389617, 0.1, 1.0, 1.1, [(0, 1), (0.3, 0)], 32, 15310 + n), 0, -7), (fell, 0.2, -2)))


@sound("foes/end_armour", 3)
def end_armour(n):
    """A shell full of man falls over."""
    grunt = band(voice(("ork-ugh_rr2", "ork-ugh_rr3", "ork-argh_rr2")[n], 0.0, 0.7, 0.88, [(0, 0.3), (0.02, 1), (0.16, 0.6), (0.4, 0)]), 170, 2600)
    r, x = dice(15400 + n), blank(0.75)
    for k in range(6):
        lay(x, even(tap((386214, "metal_hit7", 386219, 386226, 386113, "metal_hit5")[(k + n) % 6], 0.25, 0.045, r.uniform(0.7, 1.0), 200)), 0.14 + 0.05 * k * (1 + 0.15 * k) + r.uniform(0, 0.02), -1.6 * k)
    return outside(mix((throat(grunt, 34, 15410 + n, 0.3, 6), 0, -1), (x, 0, 0), (deep_(n, 1.1), 0.16, -2)), 4, -21, 0.45)


@sound("foes/end_cult", 3)
def end_cult(n):
    """The hood is empty."""
    sigh = shape(high(tape(ghost((66, 62, 69)[n], 1.6, 15500 + n), curve([(0, 1.12), (0.6, 0.6)])), 200), [(0, 0), (0.02, 1), (0.25, 0.5), (0.6, 0)])
    robe = cloth(0.5, 15510 + n, 3000) * curve([(0, 0), (0.1, 1), (0.5, 0)])
    gone = rush(0.6, [(0, 3000), (0.6, 400)], [(0, 1), (0.1, 0.6), (0.6, 0)], 15520 + n, 1.3)
    return outside(mix((sigh, 0, 0), (gone, 0, -4), (robe, 0.08, -5), (tap(HIDE[n], 0.2, 0.05, 0.95), 0.2, -5)), 3, -15, 0.7)


@sound("foes/end_brute", 3)
def end_brute(n):
    """He does not believe it, then the road shakes."""
    name, start, end, speed = (("ork-argh_rr2", 0.0, None, 0.66), (410343, 1.2, 3.4, 1.1), (157890, 2.0, 3.2, 0.9))[n]
    cry = talk(name, start, end, curve([(0, speed * 1.05), (0.9, speed * 0.7)]), [(0, 0.2), (0.04, 1), (0.4, 0.6), (0.9, 0)], 28, 15600 + n, 0.4, 70, 5000, 8)
    fell = mix((bit((187136, 346693, 187136)[n], 0, 0.45, 0.11, 0.62, 35, 1800), 0, 0), (deep_(n, 0.75, 0.6, 0.14), 0, 1), (rubble(0.5, 24, 15610 + n), 0.02, -10))
    return outside(mix((cry, 0, 0), (fell, 0.52, 1)), 5, -18, 0.6)


@sound("foes/end_stone", 3)
def end_stone(n):
    """It comes apart."""
    r, x = dice(15700 + n), blank(1.2)
    for k in range(9):
        lay(x, even(bit(369981, (k + 3 * n) % 10, 0.35, 0.07, r.uniform(0.45, 0.75), 45)), 0.055 * k * (1 + 0.1 * k) + r.uniform(0, 0.03), -1.1 * k)
    house = die(low(high(onset(clip(132929, 0, 2.4, (0.95, 0.85, 1.05)[n])), 38), 5000), 1.2, 0.3, 0.05)
    return outside(mix((x, 0, 0), (house, 0, -2), (deep_(n, 0.7, 0.6, 0.14), 0, 1), (rubble(1.2, 34, 15710 + n, curve([(0, 0.6), (0.3, 1), (1.2, 0)]), 1.1), 0.05, -7)), 5, -19, 0.6, 2)


@sound("foes/end_spore", 2)
def end_spore(n):
    """A bag full of water and seeds."""
    burst = mix((tap(159663, 0.35, 0.08, (0.55, 0.62)[n], 80), 0, 0), (tap(148972, 0.3, 0.07, (0.7, 0.62)[n], 120), 0.01, -1), (splash(n + 1, 0.5, 1.2, 150), 0.01, -5))
    puff = rush(0.7, [(0, 900), (0.1, 2600), (0.7, 700)], [(0, 0), (0.03, 1), (0.7, 0)], 15800 + n, 0.8)
    seeds = grains(0.6, 40, 15810 + n, lambda q: drop(q, q.uniform(1.8, 3)) * q.uniform(0.1, 1), curve([(0, 1), (0.6, 0)]))
    return outside(mix((burst, 0, 0), (puff, 0, -6), (seeds, 0.05, -9), (tap(HIDE[n], 0.2, 0.05, 0.8), 0, -1)), 4, -20, 0.5, 2)


@sound("foes/end_eye", 2)
def end_eye(n):
    """The hum drops out of tune and goes out; glass falls."""
    base = (330, 294)[n]
    hum = sum(db(-3 * k) * tone(curve([(0, base * f), (0.45, base * f * 0.25)])) for k, f in enumerate((1, 1.06, 2.13, 3.3))) * curve([(0, 1), (0.3, 0.6), (0.45, 0)])
    return outside(mix((hum, 0, -2), (tap(SHARDS[n + 1], 0.6, 0.13, 0.75, 500), 0.0, 0), (tap(159663, 0.25, 0.05, 0.7, 100), 0, -2), (bit(396240, n, 0.2, 0.05, 0.75, 350), 0, -3)), 4, -17, 0.6, 2)


@sound("foes/end_elite", 2)
def end_elite(n):
    """Lies below the end of everything that is bigger than its kind: something leaves the body and goes up."""
    up = rush(0.9, [(0, 300), (0.9, 2600)], [(0, 0), (0.06, 1), (0.9, 0)], 15900 + n, 1.4)
    toll = bronze(float(hz((50, 48)[n])), 1.1, 15910 + n, 0.17)
    return outside(mix((deep_(n, 0.75, 0.7, 0.17), 0, 1), (toll, 0, -4), (up, 0.02, -4), (shape(high(ghost((62, 60)[n], 1.2, 15920 + n), 250), [(0, 0), (0.05, 1), (0.9, 0)]), 0, -8)), 4, -15, 0.9)


@sound("foes/horde", 2, soft=True)
def horde(n):
    """A new wave comes out of the lairs: many throats, far down the road."""
    r, x = dice(16000 + n), blank(2.2)
    names = ("ork-argh_rr2", "ork-a_from_car_rr1", "ork-oh_rr3", "ork-hey_rr2", "ork-a_from_car_rr2", "ork-argh_rr3", "ork-ow_from_cow_rr2")
    for k in range(18):
        one = voice(names[int(r.integers(0, len(names)))], 0.0, None, r.uniform(0.62, 1.05), [(0, 0), (0.08, 1), (0.5, 0.6), (0.9, 0)], 120, 3200)
        lay(x, even(one), r.uniform(0, 1.0), r.uniform(-8, 0))
    beasts = talk(157890, 0.05, 3.4, 0.8, [(0, 0), (0.4, 1), (2.0, 0)], 30, 16010 + n)
    feet = rumble(2.2, 16020 + n, 40, 150) * curve([(0, 0), (0.6, 1), (2.2, 0)])
    return within(low(drive(mix((x, 0, 0), (beasts, 0.1, -5), (feet, 0, -5)), 5), 2600), "valley", -8, 1.6)
