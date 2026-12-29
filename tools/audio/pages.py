"""Everything between the fights: rewards, cards, the market, buttons. Soft, short and never shrill: some of it is heard a thousand times."""
from listing import sound
from skills import deep
from stuff import *
from ultimates import HORNS, LOW, brass


def room_(x, amount=2.0, wet=-20, tail=0.6, tight=1):
    return within(drive(snap(x, tight, -1), amount), "vault", wet, tail)


# --- what falls to the commander --------------------------------------------------------------------


@sound("pages/coin", 5)
def coin_(n):
    """One coin into a pouch of coins."""
    r = dice(20000 + n)
    x = low(coin(r, (0.92, 1.0, 0.86, 1.06, 0.96)[n]), 9000)
    y = low(coin(r, r.uniform(0.7, 0.85)), 7000)
    return room_(mix((x, 0, 0), (y, r.uniform(0.03, 0.05), -5), (tap(SKIN[n % 4], 0.08, 0.018, 1.4, 120, 2500), 0, -9)), 1, -24, 0.3)


@sound("pages/wood", 4)
def wood(n):
    """A log on a pile of logs."""
    r = dice(20100 + n)
    log_ = tap(KNOCKS[n], 0.2, 0.035, r.uniform(0.72, 0.85), 120, 6000)
    pile = tap(KNOCKS[(n + 3) % 6], 0.16, 0.03, r.uniform(0.85, 1.0), 180, 6000)
    return room_(mix((log_, 0, 0), (pile, r.uniform(0.045, 0.07), -4), (tap(CRACKS[n], 0.08, 0.014, 1.0, 400, 7000), 0, -10)), 1, -24, 0.3)


# --- cards -------------------------------------------------------------------------------------------


@sound("pages/deal", 4)
def deal(n):
    """A card slides out of the pack and lies down."""
    slide = low(bit(217501, 2 * n, 0.16, 0.05, 0.85, 400), 8000)
    down = tap(TOM[n], 0.08, 0.018, 1.4, 120, 3000)
    flick = low(bit(217502, n, 0.09, 0.02, 0.95, 600), 9000)
    return room_(mix((slide, 0, 0), (flick, 0.04, -3), (down, 0.09, -5)), 1, -24, 0.3)


def taken(n):
    """The hand closes on a card: common to all four ranks."""
    return mix((low(bit(217502, 1, 0.12, 0.03, 0.85, 400), 8000), 0, 0), (tap(SKIN[n % 4], 0.2, 0.05, 0.95, 60, 2500), 0.02, 0))


def steps(midis, gap, each, tau, rise=0.8, glow=-13, seed=0):
    """Warm bars, one after the other, every one a little louder."""
    x = blank(gap * len(midis) + each + 0.4)
    for k, m in enumerate(midis):
        lay(x, even(handbell(m, each, tau)), gap * k, rise * k)
        lay(x, even(glint(m + 12, each * 0.7, tau * 0.5, seed + k)), gap * k, glow + rise * k)
    return x


@sound("pages/pick_r")
def pick_r(n):
    return room_(mix((taken(0), 0, 0), (steps((67, 74), 0.07, 0.9, 0.25, seed=20200), 0.03, 0)), 1, -16, 0.8)


@sound("pages/pick_sr")
def pick_sr(n):
    return room_(mix((taken(1), 0, 0), (steps((67, 71, 74, 79), 0.06, 1.1, 0.32, seed=20210), 0.03, 1), (rush(0.9, [(0, 900), (0.25, 3600), (0.9, 1500)], [(0, 0), (0.22, 1), (0.9, 0)], 20211, 0.9, -1), 0, -11)), 1, -15, 1.0)


@sound("pages/pick_ssr")
def pick_ssr(n):
    horn = brass((43, 50, 55, 59), [(0, 0), (0.08, 1), (0.5, 0.7), (1.5, 0)], HORNS)
    return room_(mix((taken(2), 0, 0), (steps((67, 71, 74, 79, 83), 0.055, 1.5, 0.42, seed=20220), 0.03, 1), (horn, 0.2, -1), (deep(0, 0.6, 0.15, 0.8), 0.24, 0), (rush(1.4, [(0, 700), (0.3, 4600), (1.4, 1500)], [(0, 0), (0.27, 1), (1.4, 0)], 20221, 0.9, -1), 0, -9)), 2, -13, 1.3)


@sound("pages/pick_ur")
def pick_ur(n):
    """The rarest: the light goes out for a moment, then everything at once."""
    long = 3.0
    draw = rush(0.55, [(0, 300), (0.54, 5200)], [(0, 0), (0.53, 1), (0.55, 0)], 20230, 1.2, -1)
    full = brass((31, 38, 43, 50, 55, 59, 62), [(0, 0), (0.06, 1), (1.0, 0.8), (2.4, 0)], HORNS + LOW)
    voices = sum(shape(high(ghost(m, 2.6, 20240 + m), 250), [(0, 0), (0.4, 1), (2.4, 0)]) for m in (67, 71, 74))
    shine = steps((67, 74, 79, 83, 86, 91), 0.05, 2.0, 0.6, 0.5, -10, 20250)
    return room_(mix((taken(3), 0, 0), (draw, 0, -4), (full, 0.54, 2), (shine, 0.54, -1), (voices, 0.4, -7), (tap("cymbal_crash1_mf1", 2.2, 0.6, 0.85, 400), 0.54, -9), (deep(3, 1.4, 0.35, 0.65), 0.54, 3), (thump(49, 0.8, 0.22, 2.0, 0.04), 0.54, -3), seconds=long), 3, -11, 1.8)


@sound("pages/bond")
def bond(n):
    """Rings that lock into each other."""
    r, x = dice(20300), blank(1.0)
    for k in range(4):
        lay(x, even(tap(("metal_hit3", 386114, "metal_hit3", 386113)[k], 0.4, 0.07, 0.9 + 0.12 * k, 300)), 0.085 * k, -3 + k)
    chord = steps((62, 69, 74, 78, 81), 0.0, 1.6, 0.5, 0, -12, 20310)
    horn = brass((38, 45, 50, 54), [(0, 0), (0.05, 1), (0.6, 0.7), (1.6, 0)], HORNS + LOW)
    return room_(mix((x, 0, -2), (chord, 0.34, 0), (horn, 0.34, 0), (deep(0, 0.7, 0.17, 0.8), 0.34, 1), (clank(r, 0.15, 900), 0.34, -9)), 2, -13, 1.4)


@sound("pages/recruit")
def recruit(n):
    """A commander joins: a drum, a horn, and a hand on the hilt."""
    drums = mix((tap(DRUM[0], 0.5, 0.12, 0.85), 0, 0), (tap(DRUM[1], 0.5, 0.12, 0.9), 0.16, -2), (tap(DRUM[2], 0.6, 0.15, 0.8), 0.32, 1))
    call = blank(2.0)
    for m, at, long in ((50, 0.0, 0.26), (57, 0.16, 0.26), (62, 0.32, 1.3)):
        lay(call, even(brass((m, m - 12), [(0, 0), (0.03, 1), (long * 0.5, 0.75), (long, 0)], HORNS + LOW)), at, 0)
    draw = shape(high(clip(336981, 0.1, 1.2), 1000), [(0, 0), (0.05, 1), (0.5, 0)])
    return room_(mix((drums, 0, 0), (call, 0, 1), (draw, 0.34, -9)), 3, -14, 1.3)


# --- the smithy and the market ----------------------------------------------------------------------------


@sound("pages/forge", 2)
def forge(n):
    """Two blows on the anvil, and the piece is held up."""
    x = blank(1.6)
    for k, at in enumerate((0.0, 0.24)):
        lay(x, even(low(tap(("Anvil_Hit1_v2_rr1_Mid", "Anvil_Hit1_v3_rr1_Mid")[(n + k) % 2], 0.9, 0.12, 0.9, 200), 7500)), at, -2 + 2 * k)
        lay(x, even(tap(DRUM[(n + k) % 4], 0.3, 0.07, 0.95)), at, -1)
    lay(x, even(sparks(0.5, 40, 20400 + n)), 0.25, -16)
    return room_(mix((x, 0, 0), (steps(((62, 69, 74), (62, 66, 74))[n], 0.05, 1.1, 0.35, seed=20410 + n), 0.42, -3)), 2, -16, 1.0)


@sound("pages/buy", 2)
def buy(n):
    """Coins change hands."""
    r, x = dice(20500 + n), blank(0.7)
    for k in range(6):
        lay(x, even(low(coin(r), 8500)), 0.045 * k + r.uniform(0, 0.02), -0.8 * k)
    return room_(mix((x, 0, 0), (cloth(0.3, 20510 + n) * curve([(0, 0), (0.05, 1), (0.3, 0)]), 0, -9), (tap(DOORS[n], 0.2, 0.035, 1.5, 100, 3500), 0.02, -4)), 1, -21, 0.5)


@sound("pages/deny", 2)
def deny(n):
    """No: two dull knocks on wood, nothing more."""
    x = mix((tap(DOORS[n], 0.2, 0.04, 1.15, 70, 1800), 0, 0), (tap(DOORS[n], 0.2, 0.045, 0.98, 60, 1500), 0.12, 0))
    return room_(mix((x, 0, 0), (sum(tone(float(hz(m)), 0.3) * fall(0.3, 0.06, 0.004) for m in (50, 51)), 0.12, -10)), 1, -25, 0.3)


# --- buttons and pages ------------------------------------------------------------------------------------------


@sound("pages/tap", 4)
def tap_(n):
    """A small piece of wood in its frame. This one is heard more than anything else."""
    r = dice(20600 + n)
    x = tap(KNOCKS[(1, 3, 0, 5)[n]], 0.07, 0.012, r.uniform(1.25, 1.4), 200, 4200)
    return room_(mix((x, 0, 0), (tap(SKIN[n], 0.06, 0.014, 1.6, 120, 1800), 0, -3)), 0.5, -28, 0.15, 0)


@sound("pages/tap_gold", 3)
def tap_gold(n):
    """The big golden one: a seal is pressed."""
    x = tap(KNOCKS[(1, 3, 0)[n]], 0.1, 0.02, 0.95, 130, 4500)
    bar = low(handbell((74, 74, 74)[n], 0.6, 0.12), 5000)
    return room_(mix((x, 0, 0), (tap(HIDE[n], 0.12, 0.03, 1.1, 60, 1800), 0, -1), (bar, 0.005, -6), (low(clank(dice(20700 + n), 0.02, 900), 5000), 0.002, -13)), 1, -22, 0.4, 0)


@sound("pages/open", 2)
def open_(n):
    """A page is unrolled."""
    sheet_ = low(high(clip((82380, 82381)[n], 0.1, 0.7), 350), 6500)
    return room_(mix((reach(sheet_, 0.5) * curve([(0, 0), (0.06, 1), (0.5, 0)]), 0, 0), (rush(0.4, [(0, 500), (0.4, 1500)], [(0, 0), (0.1, 1), (0.4, 0)], 20800 + n, 0.9), 0, -3), (tap(SKIN[n], 0.1, 0.025, 1.1, 60, 1500), 0, -7)), 0.5, -24, 0.4, 0)


@sound("pages/close", 2)
def close_(n):
    sheet_ = low(high(clip((82381, 82380)[n], 0.15, 0.6, 1.1), 300), 5000)
    return room_(mix((reach(sheet_, 0.35) * curve([(0, 0), (0.04, 1), (0.35, 0)]), 0, 0), (rush(0.35, [(0, 1400), (0.35, 400)], [(0, 0), (0.05, 1), (0.35, 0)], 20810 + n, 0.9), 0, -3), (tap(SKIN[n + 1], 0.14, 0.035, 0.95, 60, 1500), 0.08, -3)), 0.5, -25, 0.35, 0)


# --- announcements ------------------------------------------------------------------------------------------------


def blown(notes, long):
    """The horn on the wall: two men, one of them a little late."""
    x = blank(long)
    for m, at, hold in notes:
        for k, late in enumerate((0.0, 0.025)):
            name, own = min(HORNS, key=lambda p: abs(p[1] - m))
            y = tape(clip(name, 0.02, 4.0), 2 ** ((m - own + 0.06 * k) / 12))
            lay(x, even(shape(y, [(0, 0), (0.05, 0.8), (hold * 0.3, 1), (hold * 0.8, 0.8), (hold, 0)])), at + late, -4 * k)
        lay(x, even(shape(tape(clip("tenortbn_sus_A#1_v2_1", 0.02, 4.0), 2 ** ((m - 12 - 34) / 12)), [(0, 0), (0.08, 1), (hold, 0)])), at, -6)
    return x


@sound("pages/wave")
def wave_(n):
    """The horn on the wall: they are coming."""
    return within(drive(mix((blown(((45, 0.0, 0.42), (52, 0.4, 1.5)), 2.1), 0, 0), (tap(DRUM[0], 0.7, 0.16, 0.75), 0.4, -4)), 2), "valley", -10, 2.0)


@sound("pages/raid")
def raid(n):
    """Alarm: the camp behind us is attacked. Three times the same note, and a bell."""
    x = blown(((50, 0.0, 0.3), (50, 0.32, 0.3), (50, 0.64, 1.0)), 1.8)
    bell_ = blank(1.8)
    for k in range(5):
        lay(bell_, even(bronze(float(hz(69)), 0.8, 20900 + k, 0.16)), 0.18 * k, -2 * (k % 2))
    return within(drive(mix((x, 0, 0), (bell_, 0.0, -7)), 2), "valley", -11, 1.6)


@sound("pages/boss")
def boss(n):
    """A master of the rift is near: one deep note, everything else stops."""
    low_ = brass((26, 27, 33, 38), [(0, 0), (0.5, 0.7), (1.0, 1), (2.6, 0)])
    return within(drive(mix((low_, 0, 0), (tap("gong_mf", 3.0, 0.9, 0.55, 35), 0.02, -1), (deep(3, 1.6, 0.4, 0.5), 0, 2), (deep(4, 1.6, 0.4, 0.5), 0.9, 1), (rumble(2.6, 20950, 28, 80) * curve([(0, 0), (1.0, 1), (2.6, 0)]), 0, -3)), 5), "valley", -11, 2.2)


@sound("pages/done", 2)
def done(n):
    """A camp is taken, a trial is won, a merit is carved: short and glad."""
    horn = brass(((43, 50, 55), (45, 52, 57))[n], [(0, 0), (0.05, 1), (0.4, 0.7), (1.1, 0)], HORNS + LOW)
    return room_(mix((steps(((62, 67, 71, 74), (64, 69, 73, 76))[n], 0.08, 1.1, 0.32, seed=20960 + 10 * n), 0, 0), (horn, 0.24, 0), (tap(DRUM[n], 0.4, 0.1, 0.9), 0.24, -2)), 2, -14, 1.1)
