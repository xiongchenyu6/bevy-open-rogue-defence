"""The skills: what is cast, what bursts, what goes on, and who is called. Every one has a colour that no other has."""
from listing import sound
from stuff import *


def magic(x, amount=4.0, wet=-18, tail=0.7, tight=2):
    return within(drive(snap(x, tight, -1), amount), "vault", wet, tail)


def deep(which, seconds, tau, speed):
    """The big drum below what is big."""
    return tap(BIG[which % 5], seconds, tau, speed, 28, 1200)


def boom(which, seconds, speed, top=6000):
    """An explosion that somebody recorded."""
    name = (434427, 271979, 251759)[which % 3]
    return fade(low(high(onset(clip(name, speed=speed)), 32), top)[: n_of(seconds)], 0, seconds * 0.5)


def thunder(which, seconds, tau, speed=1.0):
    name, start = ((128343, 0.0), (105301, 0.0), (128307, 0.0), (155147, 1.0))[which % 4]
    return die(high(onset(clip(name, start, start + seconds * max(speed, 1) + 0.5, speed)), 35), seconds, tau, 0.04)


# --- bursts by element: what is hit by something that has a size ------------------------------------


@sound("skills/blast_fire", 3)
def blast_fire(n):
    ball = die(boom(2, 1.2, (0.95, 1.1, 0.86)[n]), 1.1, 0.26, 0.08)
    first = tap((386380, 386385, 386379)[n], 0.3, 0.07, (0.9, 0.85, 0.8)[n])
    roar = flame(BURNER, 0.6 + 1.1 * n, 1.0, 5010 + n, 80, 3600) * curve([(0, 0), (0.03, 1), (0.25, 0.5), (1.0, 0)])
    return magic(mix((ball, 0, 0), (first, 0, -2), (roar, 0.01, -3), (deep(n, 0.5, 0.12, 0.95), 0, -2), (sparks(0.9, 55, 5020 + n), 0.08, -13)), 5, -20)


@sound("skills/blast_frost", 3)
def blast_frost(n):
    r, x = dice(5100 + n), blank(1.1)
    for k in range(9):
        lay(x, even(spike(r, 0.07)), 0.012 * k * (1 + 0.25 * k) + r.uniform(0, 0.01), -0.8 * k)
    glass = tap(SHARDS[n], 0.8, 0.16, (0.72, 0.8, 0.66)[n], 900)
    burst = tap((406071, 405634, 406073)[n], 0.35, 0.08, 0.72, 60)
    cold = rush(0.9, [(0, 5200), (0.12, 3000), (0.9, 1500)], [(0, 0), (0.02, 1), (0.2, 0.4), (0.9, 0)], 5110 + n, 0.8, -1)
    return magic(mix((x, 0, 0), (glass, 0.01, -5), (burst, 0, 0), (cold, 0.01, -8), (deep(n + 1, 0.4, 0.09, 1.05), 0, -2)), 4, -17)


@sound("skills/blast_storm", 3)
def blast_storm(n):
    r = dice(5200 + n)
    crack = bit((174941, 234235, 174941)[n], (0, 0, 1)[n], 0.2, 0.045, (0.8, 0.75, 0.7)[n], 400)
    weld = bit(396240, n, 0.2, 0.05, (0.75, 0.85, 0.7)[n], 300)
    roll = thunder(n, 1.1, 0.24, (1.1, 1.0, 1.25)[n])
    buzz = arc(0.5, 5210 + n, r.uniform(80, 100)) * fall(0.5, 0.12)
    return magic(mix((crack, 0, 0), (weld, 0, -1), (roll, 0.004, -1), (buzz, 0.01, -8), (fizz(0.7, 160, 5220 + n), 0.02, -12), (deep(n, 0.35, 0.08, 1.1), 0, -2)), 6, -19, tight=3)


@sound("skills/blast_tide", 3)
def blast_tide(n):
    body_ = splash(n, 1.0, (0.72, 0.8, 0.66)[n], 60)
    slap = tap((9508, 143257, 148317)[n], 0.4, 0.1, (0.8, 0.7, 0.75)[n], 90)
    spray = band(noise(0.9, 5310 + n), 1500, 7000) * curve([(0, 0), (0.05, 1), (0.25, 0.4), (0.9, 0)]) * wander(0.9, 22, 5320 + n, 0.35, 1)
    r = dice(5330 + n)
    fallen = grains(0.8, 26, 5340 + n, lambda q: drop(q) * q.uniform(0.2, 1), curve([(0, 0.2), (0.2, 1), (0.8, 0.1)]))
    return magic(mix((body_, 0, 0), (slap, 0, 0), (spray, 0.01, -8), (fallen, 0.12, -9), (deep(n, 0.4, 0.1, r.uniform(0.85, 0.95)), 0, -1)), 3, -19)


@sound("skills/blast_stone", 3)
def blast_stone(n):
    slab = tap(369981, 0.4, 0.09, (0.62, 0.7, 0.56)[n], 50)
    house = die(low(high(onset(clip(132929, 0, 1.6, (0.95, 1.05, 0.88)[n])), 40), 5000), 0.9, 0.2, 0.05)
    crumble = rubble(0.95, 48, 5410 + n, curve([(0, 1), (0.3, 0.7), (0.95, 0.05)]), 1.2)
    return magic(mix((slab, 0, 0), (house, 0, -2), (crumble, 0.03, -5), (deep(n, 0.55, 0.13, (0.8, 0.86, 0.75)[n]), 0, 1), (thump((46, 50, 43)[n], 0.5, 0.12, 2.0, 0.03), 0, -5)), 5, -20)


@sound("skills/blast_arcane", 3)
def blast_arcane(n):
    base = float(hz((50, 53, 48)[n]))
    t = np.arange(n_of(1.0)) / SR
    bend = 1 + 0.35 * np.exp(-t / 0.05)
    bell_ = sum(db(g) * tone(base * k * bend * (1 + 0.004 * np.sin(2 * np.pi * (3 + k) * t)), phase=k) * np.exp(-t / tau) for k, tau, g in ((1, 0.3, 0), (2.01, 0.25, -2), (2.74, 0.2, -4), (3.76, 0.17, -6), (5.42, 0.12, -9), (8.1, 0.08, -13)))
    suck = rush(0.5, [(0, 3500), (0.14, 500), (0.5, 180)], [(0, 1), (0.1, 0.8), (0.5, 0)], 5510 + n, 1.5)
    shards = grains(0.7, 40, 5520 + n, lambda r: glint(r.uniform(80, 100), 0.2, 0.03, int(r.integers(1 << 30))) * r.uniform(0.1, 1), curve([(0, 1), (0.7, 0.1)]))
    voices = shape(high(ghost((62, 65, 60)[n], 1.0, 5530 + n), 300), [(0, 0), (0.03, 1), (0.8, 0)])
    return magic(mix((bell_, 0, 0), (suck, 0, -2), (shards, 0.02, -13), (voices, 0.01, -10), (deep(n, 0.45, 0.1, 1.0), 0, 0)), 4, -15, 0.9)


@sound("skills/blast_light", 3)
def blast_light(n):
    chord = sum(glint(m, 1.0, 0.3, 5610 + n + m) for m in ((62, 69, 74, 78), (60, 67, 72, 76), (64, 71, 76, 80))[n])
    burst = rush(0.7, [(0, 6000), (0.1, 2500), (0.7, 700)], [(0, 1), (0.08, 0.6), (0.7, 0)], 5620 + n, 0.7, -1)
    bronze_ = tap("gong_smack_low_1", 0.8, 0.2, (1.3, 1.2, 1.4)[n], 90)
    return magic(mix((burst, 0, 0), (chord, 0.002, -5), (bronze_, 0, -4), (deep(n, 0.45, 0.11, 1.0), 0, 1)), 4, -16, 0.9)


# --- skills that are thrown or called down ---------------------------------------------------------


@sound("skills/arc_chain", 3)
def arc_chain(n):
    """One lightning that jumps from one to the next: four cracks, every one higher and lighter."""
    r, x, at = dice(6000 + n), blank(0.9), 0.0
    for k in range(4):
        crack = bit(396240, (n + k) % 5, 0.16, 0.035, 0.85 + 0.14 * k, 350 + 150 * k)
        whip = tap(("slapstick_rr1", "slapstick_rr2")[k % 2], 0.1, 0.018, 1.0 + 0.16 * k, 400)
        lay(x, even(crack), at, -2.0 * k)
        lay(x, even(whip), at, -4 - 2.0 * k)
        lay(x, even(arc(0.16, 6010 + 10 * n + k, 95 + 18 * k) * fall(0.16, 0.045)), at + 0.004, -4 - 2 * k)
        at += r.uniform(0.055, 0.085)
    return magic(mix((x, 0, 0), (thunder(n + 1, 0.8, 0.13, 1.4), 0, -3), (fizz(0.6, 180, 6020 + n), 0.02, -12)), 5, -20, tight=3)


@sound("skills/ember_arrow", 2)
def ember_arrow(n):
    """An arrow that takes fire while it flies."""
    string = tap(("BKCtbss_Pizz_C1_v3_rr1", "BKCtbss_Pizz_E1_v3_rr2")[n], 0.3, 0.06, 1.35, 90)
    loose = high(event((394178, 394180)[n], 0, 0.3, 0.9), 120)
    light = onset(clip((386385, 386379)[n], speed=(1.05, 0.95)[n]), -14)[: n_of(0.5)]
    roar = flame(BURNER, 1.5 + n, 0.6, 6110 + n, 150, 4500) * curve([(0, 0), (0.04, 1), (0.2, 0.5), (0.6, 0)])
    return magic(mix((loose, 0, 0), (string, 0, -3), (light, 0.012, -2), (roar, 0.02, -1), (deep(n, 0.25, 0.06, 1.3), 0, -5), (air(0.45, 500, 1500, 350, 6120 + n, peak=0.15), 0.01, -6)), 5, -22)


@sound("skills/frost_lance", 2)
def frost_lance(n):
    """Ice grows for a moment, then it flies through everything."""
    r = dice(6200 + n)
    grow = grains(0.14, 90, 6210 + n, lambda q: ice(q, speed=q.uniform(1.2, 1.9)) * q.uniform(0.2, 1), curve([(0, 0.2), (0.14, 1)]))
    crack = die(ice(r, (0, 3)[n], 0.62), 0.3, 0.07)
    lance = air(0.55, 420, 2300, 300, 6220 + n, q=1.6, peak=0.18)
    f = (1180, 1050)[n]
    sing = ring([(f, 0.22, 0), (f * 1.5, 0.18, -3), (f * 2.76, 0.13, -5), (f * 4.1, 0.09, -9)], 0.7, 6230 + n)
    return magic(mix((grow, 0, -7), (crack, 0.09, 0), (lance, 0.08, 0), (sing, 0.095, -11), (deep(n + 1, 0.3, 0.07, 1.15), 0.09, -1)), 4, -17)


@sound("skills/tidal_fan", 2)
def tidal_fan(n):
    """The arm sweeps, and a fan of water goes with it."""
    sweep = rush(0.8, [(0, 500), (0.18, 1900), (0.8, 500)], [(0, 0), (0.12, 1), (0.35, 0.5), (0.8, 0)], 6310 + n, 0.8, -2)
    run = shape(band(clip(249911, 2.0 + n, 3.2 + n), 250, 6000), [(0, 0), (0.12, 1), (0.4, 0.5), (0.85, 0)])
    hit = splash(n + 1, 0.8, 0.95, 90)
    wave = shape(low(high(clip(425072, 3.0 + 4 * n, 4.5 + 4 * n, 1.3), 70), 2400), [(0, 0), (0.15, 1), (0.85, 0)])
    return magic(mix((sweep, 0, 0), (run, 0, -2), (hit, 0.07, -1), (wave, 0, -3), (deep(n, 0.35, 0.09, 1.0), 0.06, -4)), 3, -19)


@sound("skills/volley", 2)
def volley(n):
    """Many strings, one after the other, and a wall of arrows."""
    r, x = dice(6400 + n), blank(0.8)
    for k in range(6):
        at = 0.026 * k + r.uniform(0, 0.012)
        lay(x, even(die(high(event((394178, 394185, 394180)[k % 3], 0, 0.25, r.uniform(0.95, 1.25)), 170), 0.2, 0.045)), at, -1.2 * k)
        lay(x, even(air(0.3, 900, r.uniform(2100, 3000), 600, 6410 + 10 * n + k, q=2.0, peak=0.14)), at + 0.01, -5 - k)
    return magic(mix((x, 0, 0), (tap(TOM[n], 0.2, 0.05, 0.85), 0, -3), (tap(DOORS[n], 0.2, 0.04, 1.5, 150), 0, -6)), 4, -22)


@sound("skills/arcane_star", 2)
def arcane_star(n):
    """A star is let go: a chord of glass that turns, and a pull."""
    r = dice(6500 + n)
    x = blank(0.9)
    for k, m in enumerate(((69, 76, 81, 88), (67, 74, 79, 86))[n]):
        lay(x, glint(m, 0.8, 0.2 - 0.03 * k, 6510 + 10 * n + k), 0.03 * k, -2 * k)
    x *= 1 + 0.35 * np.sin(2 * np.pi * np.cumsum(curve([(0, 7), (0.9, 15)])) / SR)
    fly = rush(0.8, [(0, 700), (0.3, 2300), (0.8, 900)], [(0, 0), (0.05, 1), (0.8, 0)], 6520 + n, 1.4)
    pull = shape(high(ghost((69, 67)[n], 0.8, 6530 + n), 250), [(0, 0), (0.08, 1), (0.7, 0)])
    return magic(mix((x, 0, -3), (fly, 0, 0), (pull, 0, -8), (deep(n, 0.3, 0.07, 1.2), 0, -3), (drop(r, 1.4), 0, -11)), 3, -15, 0.9)


@sound("skills/ground_pulse", 2)
def ground_pulse(n):
    """The heel comes down and the road rolls away from it."""
    stomp = tap((13857, 13902)[n], 0.4, 0.09, 0.8, 35, 3000)
    roll = rumble(1.0, 6610 + n, 35, 160) * curve([(0, 0.6), (0.15, 1), (1.0, 0)])
    x = blank(1.0)
    r = dice(6620 + n)
    for k in range(7):  # slab after slab lifts and falls back
        lay(x, even(bit(369981, k % 9, 0.24, 0.05, r.uniform(0.65, 0.85), 70)), 0.03 + 0.075 * k * (1 + 0.03 * k), -1.8 * k)
    return magic(mix((stomp, 0, 1), (deep(n + 3, 0.6, 0.15, 0.8), 0, 1), (x, 0, -1), (roll, 0.02, -5), (rubble(1.0, 30, 6630 + n, curve([(0, 0.5), (0.2, 1), (1.0, 0)])), 0.05, -9)), 5, -20)


@sound("skills/seal", 2)
def seal(n):
    """The fourth mark: tension that shuts, then all of it at once."""
    draw = rush(0.12, [(0, 900), (0.12, 6500)], [(0, 0.1), (0.11, 1), (0.12, 0)], 6710 + n, 2.0)
    crack = bit(396240, n, 0.24, 0.06, 0.66, 200)
    split = bit(174941, n, 0.2, 0.04, 0.72, 500)
    base = float(hz((55, 57)[n]))
    seal_ = ring([(base, 0.2, 0), (base * 2.4, 0.16, -2), (base * 3.9, 0.1, -5), (base * 6.2, 0.07, -8)], 0.6, 6720 + n)
    return magic(mix((draw, 0, -9), (crack, 0.11, 0), (split, 0.11, -1), (thunder(n, 0.7, 0.13, 1.3), 0.112, -1), (seal_, 0.11, -7), (deep(n, 0.4, 0.09, 1.0), 0.11, 0), (fizz(0.5, 200, 6730 + n), 0.13, -12)), 6, -18, tight=3)


@sound("skills/meteor_fall", 2, soft=True)
def meteor_fall(n):
    """A burning rock comes down for eight tenths of a second; its impact is another sound."""
    long = 0.84
    howl = rush(long, [(0, (1900, 1700)[n]), (long, 420)], [(0, 0.05), (long * 0.75, 0.7), (long - 0.02, 1), (long, 0)], 6810 + n, 3.0, -1)
    roar = tape(flame(BURNER, 0.8 + n, long * 1.35, 6820 + n, 60, 3800), curve([(0, 1.6), (long, 0.8)])) * 1.0
    roar = shape(roar, [(0, 0.05), (long * 0.6, 0.5), (long - 0.02, 1), (long, 0)])
    return magic(mix((roar, 0, 0), (howl, 0, -5), (rumble(long, 6830 + n, 40, 140) * curve([(0, 0), (long, 1)]), 0, -5)), 4, -22, 0.4, 0)


@sound("skills/meteor", 2)
def meteor(n):
    """The rock is down: fire, stone, and pieces of the road."""
    ball = die(boom(2, 1.7, (0.72, 0.66)[n], 7000), 1.6, 0.34, 0.12)
    crater = die(low(high(onset(clip(132929, 0, 3.0, (0.8, 0.74)[n])), 32), 6000), 1.7, 0.4, 0.05)
    slab = tap(369981, 0.6, 0.13, 0.48, 40)
    roar = flame(BURNER, 1.0 + 2 * n, 1.5, 6910 + n, 60, 3000) * curve([(0, 0), (0.03, 1), (0.4, 0.5), (1.5, 0)])
    return magic(mix((ball, 0, 0), (crater, 0, 0), (slab, 0, -2), (roar, 0.02, -6), (deep(n + 3, 0.9, 0.22, 0.68), 0, 2), (rubble(1.6, 32, 6920 + n, curve([(0, 0.6), (0.4, 1), (1.6, 0)]), 1.2), 0.1, -8), (sparks(1.4, 40, 6930 + n), 0.15, -15)), 7, -18, 1.2)


@sound("skills/storm_open")
def storm_open(n):
    """The matrix is set: rods that catch the lightning, a dome that closes."""
    x = blank(1.5)
    for k in range(4):
        lay(x, even(clank(dice(7000 + k), 0.09, 500)), 0.09 * k, -5)
        lay(x, even(bit(396240, k, 0.2, 0.045, 0.8 + 0.12 * k, 400)), 0.09 * k + 0.01, -3)
    dome = arc(1.3, 7010, 70) * curve([(0, 0), (0.4, 0.4), (0.55, 1), (1.3, 0)])
    split = bit(174941, 0, 0.2, 0.05, 0.66, 300)
    return magic(mix((x, 0, 0), (dome, 0.05, -5), (thunder(0, 1.3, 0.3, 1.0), 0.38, 1), (split, 0.38, -1), (deep(0, 0.6, 0.15, 0.9), 0.38, 0)), 5, -17, 1.0)


@sound("skills/glacier_open")
def glacier_open(n):
    """Ice shoots up out of the road, piece by piece, until a hill of it stands."""
    r, x = dice(7100), blank(1.5)
    for k in range(16):
        lay(x, even(spike(r, 0.09)), 0.028 * k + r.uniform(0, 0.015), -abs(8 - k) * 0.6)
    crust = die(low(high(event(342546, 0, 1.0, 0.45), 60), 3000), 1.0, 0.3)
    bell_ = ring([(311, 0.7, 0), (466, 0.6, -3), (740, 0.5, -5), (1244, 0.35, -8), (1865, 0.25, -11)], 1.5, 7110)
    cold = rush(1.5, [(0, 900), (0.45, 4800), (1.5, 1800)], [(0, 0), (0.45, 1), (0.7, 0.5), (1.5, 0)], 7120, 0.9, -1)
    glass = tap("glass_break", 0.9, 0.2, 0.6, 700)
    return magic(mix((x, 0, 0), (crust, 0.03, -3), (glass, 0.42, -5), (bell_, 0.02, -10), (cold, 0, -9), (deep(1, 0.6, 0.15, 0.85), 0.42, 0), (rumble(0.6, 7130) * curve([(0, 0), (0.45, 1), (0.6, 0)]), 0, -7)), 4, -14, 1.1)


@sound("skills/vortex_open")
def vortex_open(n):
    """The air begins to turn, faster and faster, and stands."""
    long = 1.5
    t = np.arange(n_of(long)) / SR
    turn = 0.55 + 0.45 * np.sin(2 * np.pi * np.cumsum(curve([(0, 2.5), (long, 7.5)])) / SR)
    x = rush(long, [(0, 240), (0.7, 900), (long, 620)], [(0, 0), (0.7, 1), (long, 0.0)], 7210, 1.1, -3) * turn[: len(t)]
    whistle = rush(long, [(0, 500), (0.7, 1700), (long, 1300)], [(0, 0), (0.6, 1), (long, 0)], 7220, 7.0, -2) * turn[: len(t)]
    leaves = shape(high(clip(390849, 0.5, 2.0), 1200), [(0, 0), (0.6, 1), (1.4, 0)])
    return magic(mix((x, 0, 0), (whistle, 0, -9), (leaves, 0.05, -11), (rumble(long, 7230, 35, 120) * curve([(0, 0), (0.7, 1), (long, 0)]), 0, -3), (deep(2, 0.5, 0.12, 0.9), 0, -3)), 4, -18, 0.9)


@sound("skills/brand", 2)
def brand(n):
    """A sign is burned into its victim: iron on the skin."""
    hiss = high(clip(341937, 0.4 + 0.5 * n, 1.0 + 0.5 * n), 1500) * curve([(0, 1), (0.1, 0.6), (0.6, 0)], n_of(0.6))
    stamp = tap(("metal_hit7", "metal_hit5")[n], 0.4, 0.09, (0.8, 0.86)[n], 150)
    toll = bronze(float(hz((52, 50)[n])), 0.8, 7310 + n, 0.12)
    return magic(mix((stamp, 0, 0), (hiss, 0.01, -5), (toll, 0, -2), (deep(n, 0.3, 0.07, 1.0), 0, -1)), 5, -18)


@sound("skills/execution", 2)
def execution(n):
    """The debt is called in: a blade falls, once."""
    drop_ = air(0.17, 700, 3200, 2600, 7410 + n, q=1.8, peak=0.92)
    edge = tap(SWORDS[(2, 6)[n]], 0.7, 0.16, (0.72, 0.78)[n], 900)
    chop = tap(DOORS[n], 0.3, 0.07, 0.95, 70)
    split = bit(174941, n, 0.2, 0.05, 0.72, 400)
    toll = bronze(float(hz((45, 43)[n])), 1.0, 7420 + n, 0.16)
    return magic(mix((drop_, 0, -5), (edge, 0.155, -4), (chop, 0.155, 0), (split, 0.155, -1), (toll, 0.155, -4), (deep(n + 3, 0.6, 0.14, 0.85), 0.155, 1)), 6, -17, 0.9)


@sound("skills/swords", 3)
def swords(n):
    """A blade without a hand: it sings and is gone."""
    sing = tap(SWORDS[(0, 3, 5)[n]], 0.6, 0.13, (1.05, 1.15, 0.98)[n], 1400)
    fly = air(0.4, 700, (2600, 2900, 2400)[n], 900, 7510 + n, q=2.0, peak=0.3)
    draw = shape(high(clip((324410, 336981, 324410)[n], 0.3 + 0.15 * n, 0.9 + 0.15 * n), 1500), [(0, 0), (0.03, 1), (0.2, 0)])
    shine = glint((84, 87, 82)[n], 0.5, 0.1, 7520 + n)
    return magic(mix((fly, 0, 0), (sing, 0, -5), (draw, 0, -8), (shine, 0.02, -12), (tap(TOM[n], 0.12, 0.03, 1.2), 0, -6)), 3, -20)


@sound("skills/echo", 2)
def echo(n):
    """What was just heard comes back through a prism: glass played backwards, then three colours of it."""
    back = tap(("glass_break4", "glass_break5")[n], 0.45, 0.14, 1.1, 900)[::-1]
    x = blank(0.95)
    for k, m in enumerate(((76, 81, 88), (74, 79, 86))[n]):
        lay(x, glint(m, 0.55, 0.14, 7610 + 10 * n + k), 0.40 + 0.045 * k, -1.5 * k)
    draw = rush(0.42, [(0, 700), (0.42, 5200)], [(0, 0), (0.4, 1), (0.42, 0)], 7620 + n, 1.6, -1)
    return magic(mix((back, 0, -4), (draw, 0, -3), (x, 0, 0), (tap(SKIN[n], 0.2, 0.05, 1.0), 0.41, -5)), 3, -14, 0.9)


@sound("skills/banner")
def banner(n):
    """The pole is driven into the road, the cloth opens, and everybody around stands a little straighter."""
    drive_in = mix((tap(369981, 0.4, 0.09, 0.8, 60), 0, 0), (tap(DOORS[2], 0.3, 0.07, 1.15, 90), 0, -1), (deep(1, 0.5, 0.12, 0.85), 0, 1))
    x = blank(1.6)
    for k, name in enumerate((244977, 244979, 244976)):
        lay(x, even(band(onset(clip(name, speed=0.9 + 0.1 * k)), 60, 5000)), 0.1 + 0.2 * k, -2.5 * k)
    chord = sum(shape(tape(clip("MOHorn_sus_C3_v2_1", 0.02, 2.2), 2 ** ((m - 48) / 12)), [(0, 0), (0.06, 1), (0.6, 0.7), (1.3, 0)]) for m in (50, 57, 62))
    glow = sum(glint(m, 1.2, 0.4, 7710 + m) for m in (74, 81))
    return magic(mix((drive_in, 0, 0), (x, 0, -3), (cloth(1.0, 7720, 2600) * curve([(0, 0), (0.2, 1), (1.0, 0)]), 0.1, -8), (chord, 0.12, -4), (glow, 0.12, -14)), 3, -15, 1.1)


@sound("skills/transmute", 2)
def transmute(n):
    """A spark goes into iron and comes out as gold."""
    x = blank(0.8)
    r = dice(7800 + n)
    for k in range(6):
        lay(x, even(coin(r, 0.8 + 0.09 * k)), 0.1 + 0.05 * k + r.uniform(0, 0.02), -1.5 * abs(2 - k))
    up = tone(curve([(0, 700), (0.16, 1900), (0.3, 2100)])) * curve([(0, 0), (0.05, 1), (0.3, 0)])
    return magic(mix((bit(396240, n + 1, 0.16, 0.035, 1.0, 500), 0, 0), (arc(0.2, 7810 + n, 120) * fall(0.2, 0.05), 0, -5), (up, 0.01, -12), (x, 0, -2), (tap("metal_hit3", 0.25, 0.05, 1.1, 300), 0, -5)), 3, -18)


@sound("skills/judgment", 2)
def judgment(n):
    """The sky opens: a breath of voices, then one bolt as thick as a tower."""
    voices = shape(high(ghost((74, 72)[n], 1.0, 7910 + n) + ghost((67, 65)[n], 1.0, 7920 + n), 250), [(0, 0), (0.24, 1), (0.3, 0.8), (0.95, 0)])
    draw = rush(0.27, [(0, 500), (0.27, 5200)], [(0, 0.05), (0.26, 1), (0.27, 0)], 7930 + n, 1.4)
    crack = bit((234235, 174941)[n], 0, 0.3, 0.07, 0.6, 250)
    weld = bit(396240, (3, 0)[n], 0.3, 0.08, 0.55, 150)
    roll = thunder((0, 3)[n], 2.0, 0.5, (0.9, 1.0)[n])
    toll = bronze(float(hz((50, 48)[n])), 1.8, 7940 + n, 0.25)
    return magic(mix((voices, 0, -8), (draw, 0, -6), (crack, 0.26, 0), (weld, 0.26, -1), (roll, 0.265, 2), (toll, 0.26, -5), (deep(n + 3, 0.9, 0.2, 0.75), 0.26, 2), (fizz(1.0, 130, 7950 + n), 0.3, -13)), 7, -15, 1.3, 3)


@sound("skills/rebirth")
def rebirth(n):
    """Ash, a first spark, then the bird of fire is there."""
    light = onset(clip(386385, speed=0.72), -14)[: n_of(0.9)]
    long = 2.2
    roar = flame(BURNER, 0.4, long, 8010, 60, 4200) * curve([(0, 0), (0.35, 0.25), (0.7, 1), (1.2, 0.6), (long, 0)])
    cry = shape(high(tape(clip(154636, 0.0, 1.6), curve([(0, 0.8), (0.3, 1.25), (1.2, 0.95)])), 500), [(0, 0), (0.1, 1), (0.9, 0)])
    wings = blank(long)
    for k, at in enumerate((0.55, 0.95, 1.4)):
        lay(wings, even(band(onset(clip((244977, 244979, 244976)[k], speed=0.62)), 40, 2500)), at, -2 * k)
    chord = sum(shape(tape(clip("MOHorn_sus_C3_v2_1", 0.02, 3.0), 2 ** ((m - 48) / 12)), [(0, 0), (0.3, 1), (0.8, 0.6), (1.6, 0)]) for m in (50, 57, 62, 66))
    glow = sum(glint(m, 1.6, 0.5, 8020 + m) for m in (78, 86, 90))
    return magic(mix((light, 0, -6), (roar, 0, 0), (boom(2, 1.4, 0.8), 0.6, 1), (cry, 0.62, -9), (wings, 0, -2), (chord, 0.5, -3), (glow, 0.6, -13), (deep(3, 0.8, 0.2, 0.8), 0.6, 1)), 5, -14, 1.4, 1)


@sound("skills/mine", 2)
def mine(n):
    """Something round is wedged between two stones, and its fuse is lit."""
    r = dice(8100 + n)
    put = tap(KNOCKS[n], 0.2, 0.04, 0.8, 150)
    tin = tap((118073, "metal_hit1")[n], 0.25, 0.04, 0.9, 400)
    click = clank(r, 0.012, 1800)
    fuse = high(clip(341937, 2.0 + n, 2.6 + n), 2500) * curve([(0, 0), (0.05, 1), (0.4, 0.6), (0.6, 0)], n_of(0.6))
    return magic(mix((put, 0, 0), (tin, 0.005, -3), (click, 0.12, -6), (fuse, 0.13, -8), (tap(369981, 0.15, 0.03, 1.1, 100), 0, -4)), 3, -24)


@sound("skills/ray_open")
def ray_open(n):
    """The flame is let out of its cage."""
    light = onset(clip(386379, speed=0.8), -14)[: n_of(0.8)]
    jet = flame(TORCH, 0.4, 0.9, 8210, 120, 5200) * curve([(0, 0), (0.05, 1), (0.3, 0.6), (0.9, 0)])
    return magic(mix((light, 0, 0), (jet, 0, -1), (boom(2, 0.7, 1.3), 0.02, -1), (deep(0, 0.35, 0.08, 1.0), 0.02, -2)), 5, -20)


@sound("skills/triune", 2)
def triune(n):
    """Three elements lock into one another: spark, ice, flame, and then a tone that none of them has."""
    x = blank(1.4)
    lay(x, even(bit(396240, n, 0.2, 0.05, 0.85, 350)), 0.0, -2)
    lay(x, even(spike(dice(8300 + n), 0.1)), 0.09, -2)
    lay(x, even(tap(386380, 0.3, 0.07, 0.95)), 0.18, -2)
    lock = tap(("metal_hit3", "metal_hit5")[n], 0.7, 0.16, 0.85, 150)
    chord = sum(glint(m, 1.0, 0.32, 8310 + n + m) for m in ((62, 69, 74, 81), (60, 67, 72, 79))[n])
    return magic(mix((x, 0, 0), (lock, 0.27, 0), (chord, 0.27, -4), (rush(0.7, [(0, 400), (0.27, 3600), (0.7, 900)], [(0, 0), (0.26, 1), (0.7, 0)], 8320 + n, 1.0), 0, -6), (deep(n, 0.6, 0.14, 0.95), 0.27, 1)), 4, -15, 1.0)


@sound("skills/dice", 2)
def dice_(n):
    """The cube is thrown: it rolls over stone and lies still."""
    r, x, at, step = dice(8400 + n), blank(1.1), 0.0, 0.05
    for k in range(9):
        hit = mix((tap(KNOCKS[int(r.integers(0, 6))], 0.08, 0.012, r.uniform(1.7, 2.3), 700), 0, 0), (bit(369981, int(r.integers(0, 9)), 0.06, 0.01, r.uniform(1.8, 2.3), 900), 0, -4))
        lay(x, even(hit), at, -10 * (1 - np.exp(-k / 6)) - r.uniform(0, 3))
        step *= r.uniform(1.02, 1.28)
        at += step
    shine = sum(glint(m, 0.8, 0.22, 8410 + n + m) for m in ((79, 86), (77, 84))[n])
    return magic(mix((x, 0, 0), (shine, min(at, 0.75), -9), (rush(0.7, [(0, 500), (0.7, 2600)], [(0, 0), (0.6, 1), (0.7, 0)], 8420 + n, 1.6), 0.05, -14)), 2, -16, 0.8)


@sound("skills/heal", 2, soft=True)
def heal(n):
    """Warmth: a breath and four soft bars of a handbell going up."""
    x = blank(1.5)
    for k, m in enumerate(((62, 69, 74, 78), (60, 67, 72, 76))[n]):
        lay(x, even(handbell(m, 1.2, 0.35)), 0.07 * k, -1.5 * k)
    breath_ = rush(1.3, [(0, 500), (0.3, 1500), (1.3, 700)], [(0, 0), (0.25, 1), (1.3, 0)], 8510 + n, 0.8)
    voices = shape(ghost((74, 72)[n], 1.2, 8520 + n), [(0, 0), (0.3, 1), (1.1, 0)])
    return magic(mix((x, 0.02, 0), (breath_, 0, -5), (voices, 0, -10)), 1, -13, 1.1, 0)


# --- who is called -------------------------------------------------------------------------------------


@sound("skills/sentry")
def sentry(n):
    """Bones that were lying in the dust stand up and put themselves together."""
    r = dice(8600)
    rattle = grains(0.8, 26, 8610, lambda q: bit(CRACKS[int(q.integers(0, 4))], 0, 0.1, 0.02, q.uniform(0.9, 1.7), 250) * q.uniform(0.3, 1), curve([(0, 0.5), (0.5, 1), (0.8, 0.2)]))
    knit = grains(0.6, 22, 8620, lambda q: tap(KNOCKS[int(q.integers(0, 6))], 0.1, 0.018, q.uniform(1.0, 1.6), 250) * q.uniform(0.3, 1), curve([(0, 0.2), (0.45, 1), (0.6, 0.3)]))
    lock = bit(174941, 1, 0.3, 0.06, 0.8, 150)
    sigh = shape(high(ghost(57, 1.2, 8630), 200), [(0, 0), (0.5, 1), (1.1, 0)])
    return magic(mix((rattle, 0, 0), (knit, 0.12, -1), (lock, 0.68, 1), (sigh, 0, -9), (rubble(0.6, 25, 8640), 0, -8), (deep(1, 0.4, 0.1, 1.0), 0.68, r.uniform(-1, 0))), 4, -16, 1.0)


def throat_of(name, start, end, speed, points, seed, rate=34, depth=0.5, lo=70, hi=7000, amount=9.0):
    """An animal at another size, with a rough throat."""
    return throat(voice(name, start, end, speed, points, lo, hi), rate, seed, depth, amount)


@sound("skills/hound")
def hound(n):
    """A wolf that is mostly light: a short howl, and the bark that ends it."""
    howl_ = sum(shape(high(ghost(m, 1.2, 8710 + m), 250), [(0, 0), (0.2, 1), (0.9, 0)]) for m in (62, 65))
    growl = throat_of(389617, 0.1, 1.5, 0.95, [(0, 0), (0.1, 1), (0.5, 0.7), (0.8, 0)], 8720, 30, 0.4)
    bark = throat_of(270590, 0.95, 1.4, 0.72, [(0, 0.2), (0.03, 1), (0.25, 0)], 8730, 42, 0.35, 90, 6500)
    glow = rush(1.1, [(0, 500), (0.3, 1900), (1.1, 600)], [(0, 0), (0.2, 1), (1.1, 0)], 8740, 1.0)
    return magic(mix((howl_, 0, -5), (growl, 0.1, -3), (bark, 0.55, 0), (glow, 0, -5), (tap(SKIN[0], 0.2, 0.05, 0.9), 0.55, -3)), 3, -14, 1.0)


@sound("skills/elemental")
def elemental(n):
    """Water stands up."""
    up = tape(shape(high(clip(316744), 100), [(0, 0.2), (0.2, 1), (1.4, 0)]), curve([(0, 0.6), (0.6, 1.1), (1.2, 0.8)]))
    bubbles = grains(0.9, 40, 8810, lambda q: drop(q, q.uniform(0.7, 1.4)) * q.uniform(0.2, 1), curve([(0, 1), (0.9, 0.1)]))
    swell = shape(low(high(clip(425073, 2.0, 4.0), 70), 3000), [(0, 0), (0.5, 1), (1.3, 0)])
    hum = tone(curve([(0, 90), (0.6, 160), (1.2, 140)])) * curve([(0, 0), (0.4, 1), (1.2, 0)])
    return magic(mix((up, 0, 0), (bubbles, 0, -3), (swell, 0, -2), (hum, 0, -8), (splash(1, 0.8, 0.8, 80), 0.5, 0), (deep(2, 0.4, 0.1, 0.9), 0.5, -2)), 3, -17, 1.0)


@sound("skills/turret")
def turret(n):
    """A machine unfolds: ratchet, plates, a latch, and a hum that says it is awake."""
    r = dice(8900)
    ratchet = blank(0.6)
    for k in range(9):
        lay(ratchet, even(tap(KNOCKS[k % 6], 0.06, 0.01, 1.9 + 0.05 * k, 900)), 0.05 * k + r.uniform(0, 0.006), r.uniform(-4, 0))
    plate = lambda name, speed, tau: tap(name, 0.35, tau, speed, 200)
    hum = arc(0.7, 8910, 110) * curve([(0, 0), (0.3, 1), (0.7, 0)])
    return magic(mix((ratchet, 0, -6), (plate(386196, 1.0, 0.06), 0.02, -3), (plate("metal_hit7", 1.0, 0.05), 0.22, -3), (plate(386226, 0.9, 0.07), 0.46, 0), (hum, 0.44, -8), (bit(396240, 1, 0.12, 0.03, 1.1, 600), 0.5, -7), (tap(TOM[0], 0.2, 0.05, 0.8), 0.46, -1)), 3, -19, 0.8)


@sound("skills/wyrm")
def wyrm(n):
    """The ice dragon: wings in cold air, and a cry with frost on it."""
    wings = blank(2.0)
    for k, at in enumerate((0.0, 0.42, 0.9)):
        lay(wings, even(band(onset(clip((244979, 244977, 244976)[k], speed=0.5)), 35, 2200)), at, -1.5 * k)
    cry = throat_of(276577, 0.9, 3.6, 1.0, [(0, 0), (0.12, 1), (0.7, 0.7), (1.7, 0)], 9010, 38, 0.4, 130, 8000, 7)
    hiss = shape(high(clip(320345, 2.8, 5.0), 900), [(0, 0), (0.2, 1), (1.6, 0)])
    cold = rush(1.8, [(0, 1500), (0.5, 4500), (1.8, 1500)], [(0, 0), (0.4, 1), (1.8, 0)], 9020, 0.8, -1)
    glass = grains(1.3, 24, 9030, lambda q: ice(q) * q.uniform(0.1, 1), curve([(0, 0.3), (0.3, 1), (1.3, 0)]))
    return magic(mix((wings, 0, 0), (cry, 0.15, 0), (hiss, 0.2, -7), (cold, 0.1, -9), (glass, 0.1, -9)), 4, -13, 1.4, 1)


@sound("skills/colossus")
def colossus(n):
    """Something as high as the gate steps out of the rock."""
    grind = shape(low(high(clip(390858, speed=0.5), 45), 2600), [(0, 0), (0.2, 1), (0.9, 0.8), (1.2, 0)])
    foot = lambda s: mix((deep(3, 0.9, 0.24, 0.62 * s), 0, 2), (tap(369981, 0.5, 0.12, 0.5 * s, 40), 0, 0), (rubble(0.8, 32, int(9100 + 10 * s), size=1.3), 0.03, -8))
    hum = sum(shape(tape(clip("tenortbn_sus_F1_v3_1", 0.05, 2.6), 2 ** ((m - 29) / 12)), [(0, 0), (0.25, 1), (1.6, 0)]) for m in (26, 33, 38))
    return magic(mix((grind, 0, -1), (foot(1.0), 0.45, 0), (foot(0.92), 1.15, 1), (hum, 0.4, -5), (rumble(1.9, 9110, 28, 90) * curve([(0, 0), (1.1, 1), (1.9, 0)]), 0, -4)), 6, -15, 1.4, 1)


@sound("skills/depart", 2, soft=True)
def depart(n):
    """A helper goes back to where it came from."""
    breath_ = rush(1.0, [(0, 1700), (1.0, 380)], [(0, 0), (0.12, 1), (1.0, 0)], 9210 + n, 1.0)
    dust = shape(high(clip(390849, 2.0 + n, 3.2 + n), 900), [(0, 0), (0.1, 1), (0.9, 0)])
    voices = shape(high(tape(ghost((69, 67)[n], 1.6, 9220 + n), curve([(0, 1.05), (1.0, 0.7)])), 250), [(0, 0), (0.1, 1), (0.95, 0)])
    return magic(mix((breath_, 0, 0), (dust, 0, -9), (voices, 0, -6)), 2, -14, 0.9, 0)


# --- what they do -----------------------------------------------------------------------------------------


@sound("skills/bone_shot", 3)
def bone_shot(n):
    loose = die(high(event((394180, 394178, 394185)[n], 0, 0.25, 1.25), 200), 0.16, 0.035)
    rattle = bit(CRACKS[n], 0, 0.1, 0.02, (1.3, 1.5, 1.4)[n], 500)
    return magic(mix((loose, 0, 0), (rattle, 0, -4), (air(0.2, 1400, 2700, 1200, 9310 + n, q=2.0, peak=0.15), 0.004, -7)), 3, -25, 0.25)


@sound("skills/bite", 3)
def bite(n):
    """Teeth that close."""
    snarl = throat_of((270590, 389638, 270590)[n], (0.95, 0.05, 1.0)[n], (1.4, 0.4, 1.4)[n], (0.95, 1.3, 1.1)[n], [(0, 0.3), (0.03, 1), (0.2, 0)], 9410 + n, 45, 0.4, 150, 7000)
    jaw = bit(CRACKS[n], 0, 0.1, 0.02, 0.95, 300)
    meat = tap(HIDE[n], 0.14, 0.035, 1.35)
    return magic(mix((snarl, 0, 0), (jaw, 0.05, -2), (meat, 0.05, -2)), 3, -24, 0.25)


@sound("skills/wave", 2)
def wave(n):
    return magic(mix((splash(n, 0.6, 1.05, 130), 0, 0), (rush(0.5, [(0, 500), (0.12, 1500), (0.5, 500)], [(0, 0), (0.1, 1), (0.5, 0)], 9510 + n, 0.8), 0, -3), (tap(SKIN[n], 0.2, 0.05, 0.85), 0.03, -2)), 3, -22, 0.4)


@sound("skills/bolt", 3)
def bolt(n):
    """The turret shoots: a spring, iron, a small spark behind it."""
    spring = tap(TOM[n], 0.14, 0.03, 1.1)
    iron = tap(("metal_hit1", "metal_hit7", "metal_hit1")[n], 0.12, 0.02, (1.6, 1.8, 1.5)[n], 500)
    fly = air(0.2, 1500, (3000, 3300, 2800)[n], 1200, 9610 + n, q=2.2, peak=0.12)
    return magic(mix((spring, 0, 0), (iron, 0, -2), (fly, 0.003, -5), (bit(396240, n + 1, 0.08, 0.015, 1.3, 1200), 0, -7)), 3, -25, 0.25)


@sound("skills/wyrm_breath", 2, soft=True)
def wyrm_breath(n):
    cold = rush(1.1, [(0, 1100), (0.25, 3600), (1.1, 1300)], [(0, 0), (0.12, 1), (0.6, 0.7), (1.1, 0)], 9710 + n, 0.8, -2)
    throat_ = shape(high(clip(320345, 2.9 + 0.7 * n, 4.6 + 0.7 * n, 0.85), 300), [(0, 0), (0.1, 1), (0.6, 0.6), (1.1, 0)])
    glass = grains(1.0, 30, 9720 + n, lambda q: ice(q) * q.uniform(0.1, 1), curve([(0, 0.2), (0.3, 1), (1.0, 0.1)]))
    return magic(mix((cold, 0, 0), (throat_, 0, -4), (glass, 0.05, -8)), 3, -17, 0.8, 0)


@sound("skills/slam", 2)
def slam(n):
    """The fist of the colossus."""
    return magic(mix((deep(3 + n, 0.8, 0.2, 0.7), 0, 2), (tap(369981, 0.5, 0.11, (0.55, 0.6)[n], 45), 0, 0), (die(low(high(onset(clip(132929, 0, 2.0, 0.9)), 40), 4500), 0.9, 0.2, 0.03), 0, -2), (rubble(0.9, 36, 9810 + n, curve([(0, 1), (0.9, 0)]), 1.2), 0.03, -8)), 6, -20, 0.8)


# --- what goes on as long as the skill does -------------------------------------------------------------------


@sound("skills/storm_loop", loop=True)
def storm_loop(n):
    """Under the dome: a hum with torn edges, small discharges, thunder that never quite comes."""
    more = 7.4
    hum = band(arc(more, 9900, 72, 7.0), 60, 2600)
    crackle = fizz(more, 70, 9910, np.clip(sway(6.0, 1.6, 9911, 2)[: n_of(more)], 0.05, 1), 1800)
    far = low(high(weave((128343, 155147), more, 9920, 0.8), 40), 500) * (0.35 + 0.65 * sway(6.0, 0.8, 9921)[: n_of(more)])
    air_ = band(noise(more, 9930, -3), 250, 1400) * (0.4 + 0.6 * sway(6.0, 1.1, 9931)[: n_of(more)])
    x = bed(6.0, (hum, 0), (crackle, -7), (far, -3), (air_, -6))
    r, y = dice(9940), blank(8.0)
    for k in range(7):
        snap_ = bit(396240, int(r.integers(0, 6)), 0.2, 0.04, r.uniform(0.8, 1.3), 350)
        lay(y, even(snap_), 0.4 + 0.8 * k + r.uniform(0, 0.4), r.uniform(-14, -8))
    y = wrap(within(y, "vault", -16, 0.6), 6.0)
    return around(x * db(-20 - loudness(x)) + y * db(-18), lambda v: compress(v, -20, 3, 0.002, 0.1))


@sound("skills/glacier_loop", loop=True)
def glacier_loop(n):
    """A hill of ice at work: cold that falls off it, and cracks deep inside."""
    more = 7.4
    cold = band(noise(more, 10000, -2), 900, 5200) * (0.45 + 0.55 * sway(6.0, 0.9, 10001)[: n_of(more)])
    deep_ = band(noise(more, 10010, -5), 60, 300) * (0.5 + 0.5 * sway(6.0, 0.7, 10011)[: n_of(more)])
    sing = sum(tone(f * (1 + 0.003 * wander(more, 0.8, 10020 + k, -1, 1)[: n_of(more)])) * wander(more, 0.7, 10030 + k, 0.1, 1)[: n_of(more)] * db(-4 * k) for k, f in enumerate((466, 699, 1109, 1661)))
    x = bed(6.0, (cold, 0), (deep_, -2), (sing, -10))
    y, r = blank(8.0), dice(10040)
    for k in range(9):
        lay(y, even(ice(r, speed=r.uniform(0.4, 0.9))), 0.2 + 0.63 * k + r.uniform(0, 0.4), r.uniform(-16, -8))
    y = wrap(within(y, "vault", -12, 0.9), 6.0)
    return x * db(-20 - loudness(x)) + y * db(-18)


@sound("skills/vortex_loop", loop=True)
def vortex_loop(n):
    """A column of wind: it turns two and a half times a second, and what it holds turns with it."""
    more, turns = 7.2, 2.5
    t = np.arange(n_of(more)) / SR
    spin = 0.5 + 0.5 * np.sin(2 * np.pi * turns * t)
    body_ = glide(noise(more, 10100, -4), 220 + 260 * spin, 0.8) * (0.45 + 0.55 * spin)
    top = glide(noise(more, 10110, -2), 900 + 900 * spin, 1.6) * (0.25 + 0.75 * spin**1.5)
    whistle = glide(noise(more, 10120, -2), 1250 + 420 * spin, 12) * spin
    leaves = high(weave((390849,), more, 10130), 1500) * (0.3 + 0.7 * np.roll(spin, 3000))
    return bed(6.0, (body_, 0), (top, -5), (whistle, -13), (leaves, -13))


@sound("skills/ray_loop", loop=True)
def ray_loop(n):
    """A jet of flame that does not stop."""
    more = 5.4
    gas = np.concatenate([flame(TORCH, 0.3, 2.9, 10200, 90, 5200), flame(TORCH, 0.5, 2.9, 10201, 90, 5200)])[: n_of(more)]
    roar = band(noise(more, 10210, -4), 70, 700) * (0.6 + 0.4 * wander(more, 14, 10211)[: n_of(more)])
    hiss = band(noise(more, 10220, -1), 1800, 7500) * (0.5 + 0.5 * wander(more, 22, 10221)[: n_of(more)])
    return bed(4.0, (gas, 0), (roar, -1), (hiss, -11))


@sound("skills/aura_loop", loop=True)
def aura_loop(n):
    """Embers around a body: a low flutter and dry little cracks."""
    more = 7.4
    flap = np.clip(0.55 + 0.45 * low(noise(more, 10300), 9)[: n_of(more)] / 0.02, 0.15, 1.6)
    low_ = band(noise(more, 10310, -5), 70, 480) * flap
    wood = band(weave((370938,), more, 10320), 300, 6000)
    x = bed(6.0, (low_, 0), (wood, -3), (sparks(more, 14, 10330, np.ones(n_of(more))), -12))
    return around(x * db(-20 - loudness(x)), lambda y: compress(y, -17, 4, 0.0005, 0.05))


def turning(seconds, rate, seed, lo, hi, q):
    """Something flat that flies in a circle: it is heard best when it comes towards us."""
    t = np.arange(n_of(seconds)) / SR
    near = (0.5 + 0.5 * np.sin(2 * np.pi * rate * t)) ** 2.2
    return glide(noise(seconds, seed, -2), lo + (hi - lo) * near, q) * (0.12 + 0.88 * near)


@sound("skills/blades_loop", loop=True)
def blades_loop(n):
    """Three blades in orbit."""
    more = 5.2
    a, b = turning(more, 3.0, 10400, 500, 2100, 1.8), turning(more, 3.0, 10410, 900, 3600, 3.0)
    steel_ = turning(more, 3.0, 10420, 2400, 5200, 14.0)
    return bed(4.0, (a, 0), (b, -7), (steel_, -14))


@sound("skills/wheel_loop", loop=True)
def wheel_loop(n):
    """A heavy wheel with teeth, wet."""
    more = 5.2
    a, b = turning(more, 4.0, 10500, 130, 620, 1.2), turning(more, 4.0, 10510, 600, 1900, 1.8)
    wet = band(weave(("433589_jackthemurray_stream-river-water-up-close",), more, 10520, 0.7), 300, 2500) * (0.3 + 0.7 * wander(more, 8, 10521)[: n_of(more)])
    saw = turning(more, 4.0, 10530, 1500, 3200, 9.0)
    return bed(4.0, (a, 0), (b, -4), (wet, -8), (saw, -13))
