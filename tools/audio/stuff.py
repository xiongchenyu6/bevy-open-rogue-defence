"""What the sounds are put together from: moving air, fire, sparks, stones, ice, water, coins, bells, throats."""
from dsp import *
from voices import ghost  # noqa: F401  for the families

CRACKS = 403642, 403645, 403644, 403643  # wood and bones, broken close to the microphone
KNOCKS = 422333, 422325, 422332, 422330, 422343, 422316  # hollow things
SNAPS = 13871, 13873, 13872, 13887  # short, hard blows
SWORDS = 326795, 326841, 326800, 326850, 326838, 326782, 326848, 326851
DOORS = 193826, 193827, 193834, 193837, 193841, 193852  # a fist on a big wooden door
SPLITS = (183450, 0), (183453, 0), (183453, 1), (183450, 1), (109359, 0), (351422, 0)  # wood that bursts
SHARDS = "glass_break", "glass_break3", "glass_break4", "glass_break5", "glass_break6"
GOLD = 349275, 349276, 349279, 349281, 349283  # coins that fall on coins
BURNER, TORCH = 176724, 244230  # the burner of a balloon, a big gas torch
SKIN = "EthnicLargeHand_hit_mp_1", "EthnicLargeHand_hit_mp_2", "EthnicLargeHand_hit_mp_3", "EthnicLargeHand_hit_mp_4"
DRUM = "EthnicLargeHand_hit_f_1", "EthnicLargeHand_hit_f_2", "EthnicLargeHand_hit_f_4", "EthnicLargeMallet_hit_f_1"
BIG = "bdrum_muted_ff_rr1", "bdrum_muted_fff_rr1", "bdrum_muted_fff_rr2", "bdrum_fff_rr1", "bdrum_fff_rr2"
TOM = "HDrumS_HitMuted_v3_rr1_Sum", "HDrumS_HitMuted_v3_rr2_Sum", "HDrumS_HitMuted_v2_rr1_Sum", "HDrumS_HitMuted_v2_rr2_Sum"
HIDE = "HDrumL_HitMuted_v3_rr1_Sum", "HDrumL_HitMuted_v3_rr2_Sum", "HDrumL_HitMuted_v2_rr1_Sum", "HDrumL_HitMuted_v2_rr2_Sum"


def shape(x, points):
    """Fits a sound into a curve; what is missing is silence."""
    e = curve(points)
    x = np.pad(x, (0, max(0, len(e) - len(x))))[: len(e)]
    return x * e


def reach(x, seconds):
    """Cuts or fills up to a length."""
    return np.pad(x, (0, max(0, n_of(seconds) - len(x))))[: n_of(seconds)]


def tap(name, seconds, tau, speed=1.0, lo=30, hi=16000):
    """One stroke on something, cut short and cut out of the spectrum."""
    return die(low(high(onset(clip(name, speed=speed)), lo), hi), seconds, tau)


def bit(name, which, seconds, tau, speed=1.0, lo=30, hi=16000):
    """One event of a longer recording, treated like a stroke."""
    return die(low(high(event(name, which, seconds * 1.5, speed), lo), hi), seconds, tau)


# --- air ----------------------------------------------------------------------------------


def air(seconds, low_f, top_f, end_f, seed, q=1.3, peak=0.45, slope=-3.0):
    """The air behind something fast: noise whose colour rises to the fastest moment and falls behind it."""
    t = np.linspace(0, 1, n_of(seconds))
    f = np.interp(t, [0, peak, 1], np.log([low_f, top_f, end_f]))
    f = np.exp(uniform_filter1d(f, max(1, len(t) // 6), mode="nearest"))
    n = noise(seconds, seed, slope)
    y = glide(n, f, q) + 0.45 * glide(n, f * 2.3, q * 1.4) + 0.12 * glide(n, f * 5.1, 1.0)
    e = np.where(t < peak, (t / peak) ** 2.2, ((1 - t) / (1 - peak)) ** 1.7)
    return y * e * (1 + 0.35 * low(noise(seconds, seed + 1), 55, 1))


def swish(number, seconds, speed, top=9000, which=0):
    """A recorded stroke through the air, slowed to the size of the weapon."""
    found = events(number, below=-14, gap=0.15)
    t = found[which % len(found)]
    x = clip(number, max(0, t - 0.09), t + 0.25, a=0.03, b=0.12)
    return fade(high(low(tape(x, speed), top), 130)[: n_of(seconds)], 0, seconds * 0.4)


def rush(seconds, colour, strength, seed, q=0.9, slope=-3.0):
    """Moving air: noise with a colour (Hz) and a strength that follow curves."""
    f = curve(colour, n_of(seconds))
    x = noise(seconds, seed, slope)
    return (glide(x, f, q) + 0.4 * glide(x, f * 2.4, q)) * curve(strength, n_of(seconds))


def cloth(seconds, seed, top=3200, speed=1.0):
    """Heavy cloth and leather against each other."""
    r = dice(seed)
    name, long = ((97167, 8.0), (396429, 1.0), (14186, 0.8))[int(r.integers(0, 3))]
    x = band(clip(name, r.uniform(0, long * 0.4), None, speed), 180, top)[: n_of(seconds)]
    x = compress(x / (np.abs(x).max() + 1e-9), -26, 4, 0.002, 0.08)  # no single flap stands out
    return np.pad(x, (0, n_of(seconds) - len(x)))


# --- fire, sparks, stones, ice, water ----------------------------------------------------------


def flame(name, start, seconds, seed, lo=70, hi=3000):
    """Burning gas, torn by the air."""
    x = band(clip(name, start, start + seconds), lo, hi)
    n = n_of(seconds)
    x = np.pad(x, (0, max(0, n - len(x))))[:n]
    return x * wander(seconds, 12, seed, 0.35, 1) * wander(seconds, 31, seed + 1, 0.6, 1)


def sparks(seconds, rate, seed, shape=None):
    """Cracks of burning wood at random moments, fewer and fewer; rounded, so that a single one is no fault."""
    shape = curve([(0, 1), (seconds * 0.4, 0.5), (seconds, 0.03)], n_of(seconds)) if shape is None else shape

    def one(r):
        return event(164471, int(r.integers(0, 45)), 0.05, r.uniform(0.5, 1.1)) * r.uniform(0.15, 1) ** 1.5

    return low(grains(seconds, rate, seed, one, shape), 6500)


def fizz(seconds, rate, seed, shape=None, lo=2500):
    """The crackle of electricity: thousands of tiny dry ticks."""
    shape = curve([(0, 1), (seconds, 0.03)], n_of(seconds)) if shape is None else shape
    tick = lambda r: die(high(noise(0.006, int(r.integers(1 << 30))), lo), 0.006, 0.001) * r.uniform(0.1, 1) ** 2
    return grains(seconds, rate, seed, tick, shape)


def arc(seconds, seed, f=95, hard=9.0):
    """A standing electric arc: a hum of the discharge with torn edges, no two periods alike."""
    n = n_of(seconds)
    rate = f * (1 + 0.12 * low(noise(seconds, seed), 25)[:n] / 0.03)
    phase = np.cumsum(rate) / SR
    beat = np.exp(-hard * (phase % 1.0))
    torn = high(noise(seconds, seed + 1), 900) * beat * wander(seconds, 28, seed + 2, 0.25, 1)
    return torn + 0.5 * band(torn, 1800, 5200)


def rubble(seconds, rate, seed, shape=None, size=1.0):
    """Falling pieces of stone, big and small."""

    def one(r):
        big = r.uniform(0, 1) ** 2
        x = event(369981, int(r.integers(0, 10)), 0.22, (1.9 - 1.0 * big) / size)
        return die(high(x, 90 / size), 0.2, 0.03 + 0.05 * big) * (0.12 + 0.88 * big)

    return grains(seconds, rate, seed, one, shape)


def splinters(seconds, rate, seed, shape=None, size=1.0):
    """Chips of wood that fly and fall."""

    def one(r):
        x = clip(KNOCKS[int(r.integers(0, 6))], speed=r.uniform(1.0, 2.2) / size)
        return die(high(x, 250 / size), 0.12, r.uniform(0.012, 0.03)) * r.uniform(0.15, 1) ** 1.5

    return grains(seconds, rate, seed, one, shape)


def ice(r, which=None, speed=None):
    """One crack in thick ice."""
    k = int(r.integers(0, 14)) if which is None else which
    return high(event(342546, k, 0.16, speed or r.uniform(0.6, 1.0)), 250)


def spike(r, long=0.09):
    """A spear of ice that shoots up: a crack, a hiss that rises, a glassy tip."""
    hiss = rush(long, [(0, 1500), (long * 0.6, r.uniform(4500, 7000)), (long, 7500)], [(0, 0.3), (long * 0.5, 1), (long, 0)], int(r.integers(1 << 30)), 1.6, 0)
    tip = r.uniform(2100, 3900)
    ping = ring([(tip, 0.05, 0), (tip * 1.51, 0.04, -3), (tip * 2.27, 0.03, -6)], 0.2, int(r.integers(1 << 30)))
    return mix((ice(r), 0, 0), (hiss, 0, -5), (ping, long * 0.5, -13))


def drop(r, speed=None):
    """A single drop, or the plop of a stone."""
    name = (164591, 164595, 164593)[int(r.integers(0, 3))]
    return bit(name, 0, 0.22, 0.05, speed or r.uniform(1.1, 1.9), 250)


def splash(n, seconds, speed=1.0, lo=120):
    """A body of water that is hit."""
    name, start = ((316744, 0.0), (404829, 0.0), (378262, 0.0), (9508, 0.0))[n % 3]
    x = onset(high(clip(name, start, start + seconds * max(speed, 1) + 0.6, speed), lo), -20)
    return fade(x[: n_of(seconds)], 0.001, seconds * 0.6)


# --- metal and bells ---------------------------------------------------------------------------------


def coin(r, speed=None):
    x = event(GOLD[int(r.integers(0, 5))], 0, 0.4, speed or r.uniform(0.75, 1.0))
    return die(low(high(x, 700), 11000), 0.35, r.uniform(0.04, 0.08))


def clank(r, tau=0.05, lo=700):
    """A blade or a buckle that touches something hard."""
    x = clip(SWORDS[int(r.integers(0, 8))], speed=r.uniform(0.7, 0.9))
    return die(low(high(x, lo), 8000), 0.4, tau)


def handbell(midi, seconds, tau):
    """A soft metal bar (hand chimes)."""
    name, own = min((("sus_D4_r01_main", 74), ("sus_A4_r01_main", 81), ("sus_F#4_r01_main", 78), ("sus_D3_r01_main", 62)), key=lambda p: abs(p[1] - 12 - midi))
    return die(onset(clip(name, speed=2 ** ((midi - own) / 12))), seconds, tau)


def glint(midi, seconds, tau, seed):
    """A small bright bell without weight: what shines."""
    f = float(hz(midi))
    return ring([(f, tau, 0), (f * 2.0, tau * 0.7, -5), (f * 3.01, tau * 0.45, -9), (f * 4.2, tau * 0.3, -13), (f * 5.4, tau * 0.2, -16)], seconds, seed)


def bronze(f, seconds, seed, tight=1.0):
    """A big bell by its partials: hum, prime, minor third, fifth, octave and what lies above."""
    parts = ((0.5, 3.4, -3), (1.0, 2.4, -4), (1.19, 2.0, 0), (1.5, 1.1, -8), (2.0, 1.5, -1), (2.52, 0.8, -7), (3.01, 0.7, -5), (4.12, 0.45, -7), (5.4, 0.3, -9), (6.8, 0.2, -11))
    return ring([(f * k, tau * tight, g) for k, tau, g in parts], seconds, seed, beat=0.003)


# --- what goes on ---------------------------------------------------------------------------------


def weave(names, seconds, seed, speed=1.0, over=2.0, stereo=False):
    """One long texture out of short recordings: pieces from random places, each crossing into the next. RMS 1."""
    r, n, k = dice(seed), n_of(seconds), n_of(over)
    out, at, turn = blank(seconds + 40, stereo), 0, int(r.integers(0, len(names)))
    up = np.sin(np.linspace(0, np.pi / 2, k))
    up = up[:, None] if stereo else up
    while at < n:
        x = clip(names[turn % len(names)], speed=speed, stereo=stereo, a=0.01, b=0.01)
        spare = len(x) - int(n_of(over * 2.6))
        x = x[int(r.uniform(0, max(1, spare * 0.5))) :]
        x = x / (np.sqrt((x**2).mean()) + 1e-9)
        x[:k] *= up
        x[-k:] *= up[::-1]
        m = min(len(x), len(out) - at)
        out[at : at + m] += x[:m]
        at, turn = at + len(x) - k, turn + 1
    return out[:n] / (np.sqrt((out[:n] ** 2).mean()) + 1e-9)


def sway(seconds, rate, seed, sharp=1.5):
    """A strength 0..1 that rises and falls; after `seconds` it begins again."""
    k = max(5, int(seconds * rate))
    v = dice(seed).uniform(0, 1, k)
    t = np.linspace(0, seconds, k + 1)
    where = np.concatenate([t[:-1] - seconds, t[:-1], t[:-1] + seconds, [2 * seconds]])
    e = PchipInterpolator(where, np.concatenate([v, v, v, v[:1]]))(np.arange(n_of(seconds + 5)) / SR)
    return ((e - e.min()) / (e.max() - e.min())) ** sharp


def bed(seconds, *layers, over=1.2):
    """A loop of layers (sound, LUFS), each a little longer than the loop; it begins where it is quietest."""
    x = np.zeros(n_of(seconds + over))
    for y, gain in layers:
        assert len(y) >= len(x), "a layer is too short"
        x += y[: len(x)] * db(gain - loudness(y))
    x = seamless(x, seconds, over)
    return np.roll(x, -int(np.argmin(uniform_filter1d(np.abs(x), n_of(0.003)))))


# --- throats --------------------------------------------------------------------------------------


def throat(x, rate, seed, depth=0.6, amount=9.0):
    """Roughness: the beat of vocal folds that are too big, and the distortion of a mouth that is not made for it."""
    t = np.arange(len(x)) / SR
    jitter = np.cumsum(1 + 0.25 * low(noise(len(x) / SR + 0.01, seed), 9)[: len(x)]) / SR
    beat = 0.5 + 0.5 * np.sin(2 * np.pi * rate * (0.5 * t + 0.5 * jitter))
    return drive(x * (1 - depth + depth * beat**0.7), amount)


def voice(name, start, end, speed, points, lo=80, hi=9000):
    """A piece of a voice at another size (a speed, or a curve of them), within a curve of strength."""
    return shape(band(tape(clip(name, start, end), speed), lo, hi), points)
