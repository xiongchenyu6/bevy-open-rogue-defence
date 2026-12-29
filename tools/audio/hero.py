"""The commander and the gate: what must be heard in every crowd."""
from listing import sound
from skills import deep, magic
from stuff import *
from ultimates import brass


def close(x, amount=4.0, wet=-22, tail=0.4, tight=2):
    return within(drive(snap(x, tight, -1), amount), "road", wet, tail)


# --- the commander -----------------------------------------------------------------------------------


@sound("hero/hurt", 4)
def hurt(n):
    """Dull and near, as if it were one's own chest; nothing else in the fight sounds like this."""
    r = dice(18000 + n)
    chest = mix((thump((78, 84, 74, 80)[n], 0.32, 0.08, 1.8, 0.02), 0, 0), (tap(BIG[n], 0.3, 0.07, 1.15, 40, 900), 0, 0))
    leather = bit((346695, 346694, 389999, 321810)[n], 0, 0.2, 0.045, r.uniform(0.75, 0.9), 90, 2600)
    mail = low(tap(SWORDS[2 * n], 0.25, 0.04, 0.6, 500), 3500)
    dull = sum(tone(float(hz(m)), 0.45) * fall(0.45, 0.11, 0.004) for m in ((57, 58), (55, 56), (58, 59), (56, 57))[n])
    return close(mix((chest, 0, 2), (leather, 0, 0), (mail, 0, -7), (dull, 0, -8)), 5, -24, 0.3)


@sound("hero/dodge", 3)
def dodge(n):
    """A jump to the side: cloth, air, two feet."""
    r = dice(18100 + n)
    go = air(0.34, 260, (900, 1050, 820)[n], 300, 18110 + n, q=1.1, peak=0.35)
    robe = cloth(0.34, 18120 + n, 3600) * curve([(0, 0), (0.08, 1), (0.34, 0)])
    foot = lambda s: mix((tap((13867, 13868, 13888)[n], 0.12, 0.03, s, 60, 3500), 0, 0), (bit((235470, 353799, 398778)[n], n, 0.12, 0.03, 1.0, 400), 0, -5))
    return close(mix((go, 0, 0), (robe, 0, -4), (foot(1.1), 0, -6), (foot(r.uniform(0.9, 1.0)), 0.25, -3)), 3)


@sound("hero/fall")
def fall_(n):
    """The commander goes down. The world becomes dull for a moment; the gate stands alone."""
    down = mix((bit(187136, 0, 0.4, 0.09, 0.8, 45, 2200), 0, 0), (tap(386226, 0.5, 0.09, 0.8, 200), 0.08, -5), (tap(SWORDS[1], 0.8, 0.16, 0.75, 700), 0.2, -8))
    heart = mix((thump(52, 0.4, 0.1, 1.6, 0.03), 0, 0), (thump(48, 0.4, 0.1, 1.6, 0.03), 0.34, -4))
    low_ = brass((33, 40, 45, 48), [(0, 0), (0.1, 1), (0.8, 0.7), (1.9, 0)])
    out_ = rush(1.6, [(0, 2600), (1.6, 250)], [(0, 0), (0.1, 1), (1.6, 0)], 18200, 0.8)
    return magic(mix((down, 0, 0), (heart, 0.35, 0), (low_, 0.05, -1), (out_, 0.05, -6), (deep(3, 0.9, 0.22, 0.7), 0, 1)), 3, -14, 1.3, 1)


@sound("hero/last_fall")
def last_fall(n):
    """The last life."""
    toll = mix((bronze(float(hz(43)), 3.0, 18300, 0.6), 0, 0), (bronze(float(hz(38)), 2.6, 18310, 0.5), 0.9, 0))
    low_ = brass((31, 38, 43, 46), [(0, 0), (0.1, 1), (1.4, 0.7), (3.0, 0)])
    voices = sum(shape(high(ghost(m, 2.6, 18320 + m), 140), [(0, 0), (0.6, 1), (2.6, 0)]) for m in (55, 58, 62))
    down = mix((bit(187136, 0, 0.5, 0.11, 0.7, 40, 2000), 0, 0), (tap(386226, 0.5, 0.1, 0.7, 150), 0.1, -4))
    return magic(mix((down, 0, 0), (toll, 0.1, 0), (low_, 0.1, -1), (voices, 0.2, -7), (deep(4, 1.4, 0.35, 0.55), 0, 2)), 3, -11, 1.8, 1)


@sound("hero/rise")
def rise(n):
    """Breath comes back, light, and the blade is taken up again."""
    long = 1.9
    breath_ = shape(high(clip(238494, 0.3, 2.2), 250), [(0, 0), (0.4, 1), (0.8, 0)])
    lift = rush(long, [(0, 300), (0.8, 3200), (long, 1500)], [(0, 0), (0.75, 1), (long, 0)], 18400, 0.9, -2)
    chord = brass((38, 45, 50, 54, 57), [(0, 0), (0.5, 0.6), (0.75, 1), (1.7, 0)])
    bells = blank(long)
    for k, m in enumerate((62, 66, 69, 74, 78)):
        lay(bells, even(handbell(m, 1.2, 0.4)), 0.16 * k, -5 + k)
    draw = shape(high(clip(324410, 0.3, 1.3, 1.1), 1200), [(0, 0), (0.05, 1), (0.4, 0)])
    return magic(mix((breath_, 0, -6), (lift, 0, -3), (chord, 0.1, 0), (bells, 0.05, -2), (draw, 0.72, -9), (deep(1, 0.7, 0.17, 0.9), 0.75, 1)), 3, -13, 1.4, 1)


@sound("hero/level")
def level_(n):
    """Four steps up, the last one held: warm bars, a horn below them."""
    x = blank(1.9)
    for k, (m, at) in enumerate(((62, 0.0), (67, 0.09), (71, 0.18), (74, 0.27))):
        lay(x, even(handbell(m, 1.4, 0.45)), at, -4 + 1.4 * k)
        lay(x, even(glint(m + 12, 1.0, 0.2, 18500 + k)), at, -14 + 1.2 * k)
    horn = brass((43, 50, 55, 59), [(0, 0), (0.05, 1), (0.5, 0.6), (1.4, 0)], (("MOHorn_sus_A2_v2_1", 45), ("MOHorn_sus_C3_v2_1", 48)))
    return magic(mix((x, 0, 0), (horn, 0.27, -2), (rush(1.2, [(0, 900), (0.3, 4200), (1.2, 1800)], [(0, 0), (0.28, 1), (1.2, 0)], 18510, 0.9, -1), 0, -10), (tap(TOM[0], 0.3, 0.08, 0.7), 0.27, -3)), 2, -13, 1.2, 1)


@sound("hero/step", 6)
def step(n):
    """A boot on paving stones."""
    r = dice(18600 + n)
    heel = tap((13857, 13867, 13868, 13888, 13889, 13891)[n], 0.09, 0.02, r.uniform(1.1, 1.3), 80, 2600)
    sole = bit((235470, 353799)[n % 2], n, 0.12, 0.028, r.uniform(0.9, 1.1), 500, 7000)
    return close(mix((heel, 0, 0), (sole, 0.004, -2), (cloth(0.12, 18610 + n) * curve([(0, 0), (0.04, 1), (0.12, 0)]), 0, -9)), 1, -26, 0.2, 0)


@sound("hero/heart_loop", loop=True)
def heart_loop(n):
    """Little life is left: the own heart, felt more than heard."""
    x = blank(3.6)
    for k in range(4):
        lay(x, even(thump(56, 0.3, 0.07, 1.5, 0.025)), 0.05 + 0.9 * k, 0)
        lay(x, even(thump(49, 0.3, 0.08, 1.5, 0.03)), 0.05 + 0.9 * k + 0.27, -4)
        lay(x, even(low(tap(SKIN[k % 4], 0.2, 0.04, 0.7, 40), 500)), 0.05 + 0.9 * k, -8)
    return x


# --- the gate: oak as thick as an arm, iron bands, a wall of stone around it -----------------------------------


@sound("gate/blow", 4)
def blow(n):
    """A small one scratches and beats on it."""
    r = dice(19000 + n)
    wood = tap(DOORS[n], 0.35, 0.07, r.uniform(0.9, 1.05), 60)
    band_ = tap((386108, 386119, 386114, 386113)[n], 0.3, 0.045, r.uniform(0.6, 0.7), 300, 5000)
    chip = splinters(0.3, 34, 19010 + n, curve([(0, 1), (0.3, 0)]), 1.2)
    return close(mix((wood, 0, 0), (band_, 0, -8), (chip, 0.02, -9), (tap(144510, 0.25, 0.05, r.uniform(0.8, 0.95), 80), 0, -3)), 4, -20, 0.5)


@sound("gate/heavy", 3)
def heavy(n):
    """A rock or a giant against it: the whole wall answers."""
    wood = tap(DOORS[3 + n], 0.7, 0.14, (0.62, 0.68, 0.58)[n], 40)
    split = bit(SPLITS[n][0], SPLITS[n][1], 0.4, 0.08, 0.75, 200)
    bars = tap((386196, 386214, 386219)[n], 0.6, 0.1, 0.6, 150, 5000)
    dust = rubble(0.8, 34, 19100 + n, curve([(0, 1), (0.8, 0)]))
    return within(close(mix((wood, 0, 1), (deep(3 + n, 0.8, 0.2, 0.7), 0, 2), (split, 0.005, -4), (bars, 0, -7), (dust, 0.03, -9), (tap(369981, 0.4, 0.08, 0.6, 50), 0, -3)), 5, -19, 0.6), "valley", -21, 1.0)


def groan(long, speed, seed, peak=0.5):
    """Beams under a load they do not carry any more."""
    x = np.concatenate([clip(402464, speed=speed), clip(104096, speed=speed), clip(127555, speed=speed)])
    return shape(band(x, 70, 3500), [(0, 0), (long * peak, 1), (long, 0)]) * wander(long, 6, seed, 0.5, 1)


@sound("gate/crack_1")
def crack_1(n):
    """Two thirds are left: the first beam breaks."""
    x = mix((bit(SPLITS[0][0], 0, 0.5, 0.1, 0.72, 90), 0, 0), (bit(SPLITS[1][0], 0, 0.5, 0.1, 0.65, 90), 0.09, -1), (bit(SPLITS[3][0], 1, 0.4, 0.08, 0.8, 120), 0.2, -4))
    return within(close(mix((x, 0, 0), (groan(1.3, 0.75, 19200), 0.05, -4), (tap(DOORS[0], 0.8, 0.16, 0.55, 40), 0, 1), (deep(3, 0.9, 0.22, 0.68), 0, 1), (splinters(1.1, 34, 19210, curve([(0, 1), (1.1, 0)]), 1.4), 0.04, -8), (bronze(float(hz(43)), 1.4, 19220, 0.25), 0, -8)), 5, -18, 0.6), "valley", -17, 1.4)


@sound("gate/crack_2")
def crack_2(n):
    """One third: the bars bend, stones fall out of the arch."""
    x = blank(1.6)
    for k, at in enumerate((0.0, 0.07, 0.19, 0.34, 0.42)):
        lay(x, even(bit(SPLITS[k][0], SPLITS[k][1], 0.6, 0.11, 0.6 + 0.04 * k, 70)), at, (0, -1, 0, -2, -3)[k])
    chain = shape(band(weave((340534, 386172), 1.5, 19330, 0.8, 0.05), 200, 5000), [(0, 0), (0.1, 1), (1.4, 0)])
    return within(close(mix((x, 0, 1), (groan(1.8, 0.6, 19300, 0.35), 0.05, -2), (tap(DOORS[1], 0.9, 0.2, 0.48, 35), 0, 1), (chain, 0.1, -9), (deep(4, 1.1, 0.28, 0.6), 0, 2), (rubble(1.7, 36, 19310, curve([(0, 0.4), (0.4, 1), (1.7, 0)]), 1.2), 0.1, -5), (mix((bronze(float(hz(43)), 1.6, 19320, 0.25), 0, 0), (bronze(float(hz(43)), 1.4, 19321, 0.25), 0.42, 0)), 0, -6)), 5, -18, 0.6), "valley", -16, 1.6)


@sound("gate/fall")
def gate_fall(n):
    """It is down."""
    x = blank(3.4)
    for k, at in enumerate((0.0, 0.12, 0.3, 0.42, 0.55, 0.62)):
        lay(x, even(bit(SPLITS[k][0], SPLITS[k][1], 0.6, 0.12, 0.5 + 0.03 * k, 60)), at, -3 + 0.5 * k)
    crash = mix((tap(DOORS[1], 1.2, 0.28, 0.42, 32), 0, 0), (die(low(high(onset(clip(132929, 0, 6.0, 0.8)), 32), 6000), 2.6, 0.6, 0.15), 0, 1), (deep(4, 1.8, 0.45, 0.48), 0, 3), (tap(386196, 1.2, 0.25, 0.5, 100), 0.02, -6), (splinters(2.0, 44, 19400, curve([(0, 1), (2.0, 0)]), 1.6), 0.05, -8), (rubble(2.4, 40, 19410, curve([(0, 0.6), (0.4, 1), (2.4, 0)]), 1.3), 0.05, -4))
    return within(close(mix((x, 0, 0), (groan(1.0, 0.55, 19420, 0.7), 0, -4), (crash, 0.72, 2)), 6, -18, 0.8), "valley", -13, 2.2)


@sound("gate/rebuild")
def rebuild(n):
    """Beams are lifted, hammers fall, the bar drops into its irons: it stands again."""
    x = blank(2.8)
    for k, at in enumerate((0.25, 0.47, 0.69, 0.86, 1.03, 1.2)):
        lay(x, even(tap(KNOCKS[k % 6], 0.2, 0.035, 0.85, 150)), at, -3 + 0.4 * k)
        lay(x, even(tap((386113, 386114, 386119)[k % 3], 0.4, 0.06, 0.95, 500)), at + 0.005, -7)
    lift = groan(1.2, 0.95, 19500, 0.4)
    chain = shape(band(weave((386172,), 1.6, 19510, over=0.1), 250, 6000), [(0, 0), (0.1, 1), (1.3, 1), (1.5, 0)])
    lock = mix((tap(DOORS[2], 0.9, 0.18, 0.6, 40), 0, 0), (tap(386196, 0.8, 0.14, 0.7, 150), 0.01, -4), (deep(3, 0.9, 0.22, 0.75), 0, 1))
    chord = brass((38, 45, 50, 57), [(0, 0), (0.06, 1), (0.6, 0.7), (1.3, 0)])
    return within(close(mix((lift, 0, -4), (chain, 0, -8), (x, 0, -2), (lock, 1.42, 2), (chord, 1.44, -2)), 4, -18, 0.6), "valley", -17, 1.5)
