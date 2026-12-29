"""The score: a road, a gate, and somebody who holds it. G minor, 112.5 beats a minute.

Every piece is cut into sections of eight bars that all begin on the same chord. The game strings them together and
changes from one piece to another at any bar line; what rings on after a section lies under the next one. So a section
starts with its first beat, ends open, and never has an upbeat.
"""
import re

from listing import sound
from orchestra import Stage, drum, midi, strike, timpani
from stuff import *

BAR = 94080  # samples; the game counts them (src/game/audio/score.rs)
BEAT = BAR / 4 / SR
BARS = 8
TAIL = 2.4  # seconds that ring on

# bass and chords of the three walks through the key, one entry for each bar: (bass, low, middle, high)
OUT = ("G1 Bb3 D4 G4", "Eb2 Bb3 Eb4 G4", "Bb1 Bb3 D4 F4", "F2 A3 C4 F4", "G1 Bb3 D4 G4", "Eb2 Bb3 Eb4 G4", "C2 C4 Eb4 G4", "D2 A3 D4 F#4")
HOME = ("G1 Bb3 D4 G4", "F2 A3 C4 A4", "Eb2 Bb3 Eb4 G4", "D2 Bb3 D4 F4", "C2 C4 Eb4 G4", "Eb2 Bb3 Eb4 G4", "F2 A3 C4 A4", "D2 A3 D4 F#4")
CLIMB = ("G1 Bb3 D4 G4", "F1 Bb3 D4 G4", "Eb2 Bb3 Eb4 G4", "C2 C4 Eb4 G4", "Ab1 C4 Eb4 Ab4", "G1 Bb3 Eb4 G4", "D2 A3 D4 G4", "D2 A3 D4 F#4")
DARK = ("G1 Bb3 D4 G4", "G1 Bb3 Eb4 G4", "Ab1 C4 Eb4 Ab4", "G1 Bb3 D4 G4", "G1 Bb3 D4 G4", "Bb1 Bb3 Db4 G4", "Ab1 C4 Eb4 Ab4", "D2 A3 C4 F#4")

CALL = "G4:1 D5:2 C5:0.5 Bb4:0.5 | C5:1.5 Bb4:0.5 G4:2 , F4:1 Bb4 D5 F5 | Eb5:1 D5:1 C5:2 , D5:1 G5:2 F5:0.5 Eb5:0.5 | F5:1.5 Eb5:0.5 Bb4:2 , C5:1 D5 Eb5 C5 | D5:2 A4:1 F#4:1"
ANSWER = "Bb4:2 D5:1 G5:1 | F5:2 C5:2 , Eb5:2 G4:1 Bb4:1 | D5:3 Bb4:1 , C5:2 Eb5:1 G5:1 | Bb5:2 G5:1 Eb5:1 , F5:1 G5:1 A5:2 | F#5:2 D5:2"

BIG = "bdrum_mp_1", "bdrum_f_1", "bdrum_ff_1", "bdrum_fff_1"
WAR = "EthnicLargeMallet_hit_mf_1", "EthnicLargeMallet_hit_f_1", "EthnicLargeMallet_hit_ff_1", "EthnicLargeMallet_hit_ff_2"
STICKS = "EthnicLargeSticks_hit_mp_1", "EthnicLargeSticks_hit_mf_1", "EthnicLargeSticks_hit_f_1", "EthnicLargeSticks_hit_fff_1"
FIELD = "RopeSnare_low_ns_Main_vl1_rr2", "RopeSnare_low_ns_Main_vl2_rr1", "RopeSnare_low_ns_Main_vl3_rr1"
LOW_TOM = "TomL_HitM_v2_rr1_Mid", "TomL_HitM_v3_rr1_Mid", "TomL_HitM_v4_rr1_Mid"
HIGH_TOM = "TomH_HitM_v2_rr1_Mid", "TomH_HitM_v3_rr1_Mid", "TomH_HitM_v4_rr1_Mid"
CRASH = "cymbal_crash1_mf1", "cymbal_crash1_ff2"
HAND = "EthnicLargeHand_hit_mp_1", "EthnicLargeHand_hit_mp_2", "EthnicLargeHand_hit_f_1", "EthnicLargeHand_hit_f_2"


def piece(name):
    """The piece a file belongs to: music/fight_2 is a section of music/fight."""
    return name.rsplit("_", 1)[0] if name.startswith("music/") else name


def octave(text, up):
    """The same notes some octaves higher."""
    return re.sub(r"([A-G][#b]?)(\d)", lambda m: f"{m[1]}{int(m[2]) + up}", text)


def voice_of(chords, which, long=4, up=0):
    """One voice of the chords as a line; a note that stays is held."""
    out, last = [], None
    for chord in chords:
        note = octave(chord.split()[which], up)
        if note == last:
            name, beats = out[-1].split(":")
            out[-1] = f"{name}:{int(beats) + long}"
        else:
            out.append(f"{note}:{long}")
        last = note
    return " ".join(out)


def stage(seed, bars=BARS):
    return Stage(bars * 4 * BEAT, BEAT, tail=TAIL + 1.0, seed=seed)


def done(s, level, amount=1.6, light=4.0, wet=-4):
    """One room for all, a hand on the fader, some air on top; what rings on fades out."""
    x = s.mix("hall", wet, loop=False)
    x = shelf(compress(x * db(-20 - loudness(x)), -20, amount, 0.03, 0.35), 1800, light)
    end = n_of(s.seconds + TAIL)
    return fade(x[:end], 0, TAIL * 0.8) * db(level)


def pad(s, chords, force, who="violas", seat="violas", up=0, voices=(1, 2, 3), gain=-3):
    for v in voices:
        s.line(seat, who, voice_of(chords, v, up=up), 0, force, gain)


def harp(s, chords, force, figure="0 2 3 4 5 4 3 2"):
    """Broken chords in eighths: 0 is the bass, then the chord from below."""
    for bar, chord in enumerate(chords):
        bass, *upper = chord.split()
        notes = [octave(bass, 1), octave(upper[0], -1), octave(upper[1], -1), *upper, octave(upper[1], 1)]
        s.short("harp", "harp", "/2 " + " ".join(notes[int(k)] if k != "." else "." for k in figure.split()), bar, force if bar % 2 == 0 else force * 0.9)


def engine(s, chords, force, who="celli_short", seat="celli", figure="r! r f r o! r f r", up=1, gain=0.0, bars=None):
    """What drives the fight: roots, fifths and octaves in eighths or sixteenths."""
    steps = len(figure.split()) // 4
    for bar in bars or range(len(chords)):
        bass, low_, middle, high_ = chords[bar].split()
        root = octave(bass, up)
        tones = {"r": root, "o": octave(bass, up + 1), "f": near(chords[bar], root, 7), "t": near(chords[bar], root, 3)}
        s.short(seat, who, f"/{steps} " + " ".join("." if w == "." else tones[w[0]] + w[1:] for w in figure.split()), bar, force, gain=gain)


def near(chord, root, about):
    """The note of a chord that lies about so many semitones above its root."""
    base = midi(root)
    best = min((n[:-1] for n in chord.split()[1:]), key=lambda n: abs((midi(n + "4") - base) % 12 - about))
    return next(f"{best}{k}" for k in range(0, 8) if midi(f"{best}{k}") > base)


def drums(s, bars, force, war="X..x..X. X..x.xX.", big="X....... X.......", sticks="", field="", tom=""):
    for bar in bars:
        s.drums(WAR, war, bar, 4, force, 0.94)
        s.drums(BIG, big, bar, 4, force * 0.95, gain=-1)
        for name, pattern, less, gain, speed in ((STICKS, sticks, 0.78, -3, 1.05), (FIELD, field, 0.92, -1, 0.92), (LOW_TOM, tom, 0.85, -3, 1.0)):
            if pattern:
                s.drums(name, pattern, bar, 4, force * less, speed, gain=gain)


def rise_out(s, force, roll=True):
    """The last bar leads into whatever comes: toms, a roll, a cymbal that arrives on the next bar line."""
    s.drums(HIGH_TOM, "x.xxXxXX", BARS - 0.5, 4, force, gain=-3)
    s.drums(LOW_TOM, "X.xXxXXX", BARS - 0.5, 4, force, 0.95, gain=-2)
    if roll:
        s.put("timpani", timpani(50, force, 5, BEAT * 2), s.at(BARS) - BEAT * 2)
    s.swell("susCymb1_cresc_2s", BARS, force * 0.8)


# --- menu: the road at rest ---------------------------------------------------------------------------


@sound("music/menu_1")
def menu_1(n):
    """A horn from the wall, a harp, strings that hardly move."""
    s = stage(101)
    s.line("basses", "basses", voice_of(OUT, 0, up=1), 0, [(0, 0.34), (5, 0.46), (8, 0.42)])
    pad(s, OUT, [(0, 0.22), (4, 0.36), (8, 0.34)])
    harp(s, OUT, 0.42)
    s.line("horns", "horns", octave(CALL, -1), 0, [(0, 0.42), (0.6, 0.6), (2, 0.5), (3, 0.6), (4.4, 0.72), (6, 0.58), (8, 0.36)], 2)
    s.put("timpani", timpani(43, 0.34), s.at(0))
    s.put("timpani", timpani(50, 0.38, 1, 1.9), s.at(8) - 1.95)
    return done(s, -3)


@sound("music/menu_2")
def menu_2(n):
    """Everybody: the violins answer, voices behind them."""
    s = stage(102)
    s.line("basses", "basses", voice_of(HOME, 0, up=1), 0, [(0, 0.5), (5, 0.7), (8, 0.55)])
    s.line("celli", "celli", voice_of(HOME, 1, up=-1), 0, [(0, 0.45), (5, 0.66), (8, 0.5)])
    pad(s, HOME, [(0, 0.4), (5, 0.6), (8, 0.45)], voices=(2, 3))
    s.line("violins", "violins", ANSWER, 0, [(0, 0.5), (1.5, 0.66), (3, 0.6), (5.2, 0.86), (6.6, 0.8), (8, 0.5)], 1)
    s.line("violins", "violins", octave(ANSWER, -1), 0, [(0, 0.45), (5.2, 0.76), (8, 0.45)], -2)
    harp(s, HOME, 0.45, "0 1 2 3 4 3 2 1")
    s.line("horns", "horns", "D4:4 C4:4 , Bb3:4 D4:4 , G3:4 Bb3:4 , C4:4 A3:4", 0, [(0, 0.35), (5, 0.62), (8, 0.45)])
    for text, sex in (("D5:4 C5:4 , Bb4:4 D5:4 , Eb5:4 G5:4 , F5:4 F#5:4", "f"), ("Bb4:4 A4:4 , G4:4 Bb4:4 , C5:4 Eb5:4 , C5:4 D5:4", "f"), ("G3:4 F3:4 , Eb3:4 D3:4 , C3:4 Eb3:4 , F3:4 D3:4", "m")):
        s.sing(text, 0, [(0, 0.2), (3, 0.36), (5.4, 0.66), (7, 0.62), (8, 0.3)], 6, sex, "ao", gain=-3)
    for bar in range(8):
        s.drums(HAND, "x...o...x.o.o...", bar, 4, 0.4 + 0.02 * bar, 0.85, gain=-3)
    s.put("timpani", timpani(43, 0.5), s.at(0))
    s.put("timpani", timpani(48, 0.6, 1, 1.6), s.at(5) - 1.65)
    s.put("timpani", timpani(51, 0.62, 2), s.at(5))
    s.swell("susCymb1_cresc_4s", 5, 0.42)
    return done(s, 0)


@sound("music/menu_3")
def menu_3(n):
    """One cello thinks it over; a bell, far away."""
    s = stage(103)
    s.line("basses", "basses", voice_of(OUT, 0, up=1), 0, [(0, 0.4), (8, 0.32)])
    pad(s, OUT, [(0, 0.32), (4, 0.36), (8, 0.24)], voices=(1, 2))
    s.line("violins", "violins_trem", voice_of(OUT, 3, up=1), 0, [(0, 0.05), (4, 0.2), (8, 0.1)], -2)
    slow = "D4:3 C4:1 | Bb3:2 G3:2 , F3:2 Bb3:2 | C4:3 A3:1 , Bb3:2 D4:2 | G4:3 F4:1 , Eb4:2 C4:2 | D4:3 -:1"
    s.line("cello", "cello", slow, 0, [(0, 0.46), (1, 0.6), (3, 0.5), (5, 0.7), (6.5, 0.6), (8, 0.34)], 1)
    harp(s, OUT, 0.36, "0 . 2 . 4 . 3 .")
    for bar, note in ((0, "D4"), (2, "F4"), (4, "G4"), (6, "Eb4")):
        s.put("bells", strike("chimes", midi(note) + 12, 0.36), s.at(bar, 2))
    return done(s, -4)


# --- calm: the road is empty, the gate is not asleep --------------------------------------------------------


@sound("music/calm_1")
def calm_1(n):
    """A pulse in the basses, a harp, long strings; the horn has only the first four notes."""
    s = stage(111)
    engine(s, OUT, 0.4, "basses_pluck", "basses", "r . . . f . . .", 1, 1)
    pad(s, OUT, [(0, 0.24), (4, 0.36), (8, 0.3)])
    harp(s, OUT, 0.4, ". 2 3 4 . 4 3 2")
    s.line("horns", "horns", "G3:1 D4:3 | -:4 , -:8 | G3:1 D4:2 C4:0.5 Bb3:0.5 | Bb3:4 , -:8", 0, [(0, 0.4), (4.4, 0.52), (6, 0.36)], 1)
    for bar in range(8):
        s.drums(HAND, "x.....o. ..o.....", bar, 4, 0.36, 0.8, gain=-4)
    return done(s, -1)


@sound("music/calm_2")
def calm_2(n):
    """Low strings walk; a clarinet and an oboe pass each other the answer."""
    s = stage(112)
    engine(s, HOME, 0.42, "basses_pluck", "basses", "r . f . r . f .", 1, 1)
    pad(s, HOME, [(0, 0.28), (5, 0.4), (8, 0.3)], voices=(1, 2))
    s.line("wood", "clarinet", "Bb4:2 D5:1 G5:1 | F5:2 C5:2 , Eb5:2 G4:1 Bb4:1 | D5:3 -:1", 0, [(0, 0.4), (1.5, 0.56), (4, 0.36)], 2)
    s.line("wood", "oboe", "-:16 C5:2 Eb5:1 G5:1 | Bb5:2 G5:1 Eb5:1 , F5:1 G5:1 A5:2 | F#5:3 -:1", 0, [(4, 0.4), (5.4, 0.6), (8, 0.36)], 1)
    harp(s, HOME, 0.34, "0 . 2 3 . 4 . 3")
    s.line("violins", "violins_trem", voice_of(HOME, 3, up=1), 0, [(0, 0.04), (5, 0.2), (8, 0.1)], -3)
    for bar in range(8):
        s.drums(HAND, "x...o.o. x...o...", bar, 4, 0.34, 0.8, gain=-5)
    return done(s, -1)


@sound("music/calm_3")
def calm_3(n):
    """Cello and voices; the ground begins to hum."""
    s = stage(113)
    engine(s, CLIMB, 0.4, "basses_pluck", "basses", "r . . r . . f .", 1, 1)
    pad(s, CLIMB, [(0, 0.26), (6, 0.42), (8, 0.36)], voices=(1, 3))
    s.line("cello", "cello", "D4:2 G4:2 | F4:1 D4:1 Bb3:2 , G4:2 F4:1 Eb4:1 | Eb4:1 D4:1 C4:2 , Ab4:2 G4:1 Eb4:1 | Bb3:2 Eb4:2 , D4:3 A3:1 | F#4:3 -:1", 0, [(0, 0.44), (1, 0.6), (3, 0.5), (4.5, 0.72), (6, 0.56), (8, 0.36)], 1)
    for text, sex in (("G4:8 , G4:8 , Ab4:4 G4:4 , G4:4 F#4:4", "f"), ("Bb3:8 , Bb3:4 C4:4 , C4:4 Bb3:4 , A3:8", "m")):
        s.sing(text, 0, [(0, 0.12), (4.5, 0.38), (8, 0.2)], 6, sex, "ou", gain=-3)
    harp(s, CLIMB, 0.34, "0 2 . 3 . 4 . 3")
    s.put("timpani", timpani(50, 0.36, 1, 2.6), s.at(8) - 2.65)
    return done(s, -1)


# --- fight -----------------------------------------------------------------------------------------------------


@sound("music/fight_1")
def fight_1(n):
    """Drums and bows: the road fills."""
    s = stage(121)
    engine(s, OUT, 0.72, "celli_short", "celli", "r! . r r f! . r r o! . r r f! r t r", 1)
    engine(s, OUT, 0.74, "basses_short", "basses", "r! . . . r . . . r! . . r . . r .", 1, 2)
    engine(s, OUT, 0.55, "violas_short", "violas", "o . o . f . o . o . o . f . t .", 1, -2, range(4, 8))
    drums(s, range(8), 0.72, sticks="..o...o. ..o..oo.", field="....X... ....X..o")
    s.line("brass", "trombones", "-:16 G2:1.5 D3:2.5 | Eb3:3 Bb2:1 , C3:2 Eb3:2 | D3:3 -:1", 0, [(4, 0.55), (5, 0.68), (8, 0.62)])
    s.line("violins", "violins_trem", voice_of(OUT, 3, up=1), 0, [(0, 0.12), (6, 0.42), (8, 0.36)], -1)
    s.put("metal", drum(CRASH, 0.5, 0.85), s.at(0), -2)
    s.put("timpani", timpani(43, 0.7), s.at(0))
    rise_out(s, 0.68)
    return done(s, 0, 1.8, 5)


@sound("music/fight_2")
def fight_2(n):
    """The call in the horns, everything below it runs."""
    s = stage(122)
    engine(s, OUT, 0.72, "celli_short", "celli", "r! . r r f! . r r o! . r r f! r t r", 1)
    engine(s, OUT, 0.76, "basses_short", "basses", "r! . . r . . r . r! . . r . . r .", 1, 2)
    engine(s, OUT, 0.55, "violas_short", "violas", "o! . f o . f o . o! . f o . f t .", 1, -2)
    drums(s, range(8), 0.76, "X..x..X. X..x.xX.", "X....... X.....x.", "o.oxo.ox o.oxoxox", "....X... ....X..o")
    call = [(0, 0.68), (0.5, 0.78), (2, 0.7), (4.4, 0.88), (6, 0.76), (8, 0.62)]
    s.line("horns", "horns", octave(CALL, -1), 0, call, 3)
    s.line("violas", "violas", octave(CALL, -1), 0, call, -1)
    s.line("brass", "tuba", voice_of(OUT, 0, up=1), 0, [(0, 0.5), (4, 0.6), (8, 0.55)], -2)
    s.line("violins", "violins", voice_of(OUT, 3, up=1), 0, [(0, 0.36), (4.5, 0.6), (8, 0.5)], -2)
    s.put("metal", drum(CRASH, 0.6, 0.85), s.at(0), -2)
    s.put("metal", drum(CRASH, 0.55, 0.9), s.at(4), -3)
    for bar, note in enumerate((43, 51, 46, 41, 43, 51, 48, 50)):
        s.put("timpani", timpani(note, 0.68, bar), s.at(bar))
    rise_out(s, 0.7)
    return done(s, 0, 1.8, 5)


@sound("music/fight_3")
def fight_3(n):
    """The answer, high in the violins; short brass between."""
    s = stage(123)
    engine(s, HOME, 0.7, "celli_short", "celli", "r! r f r o! r f r r! r f r o! f t r", 1)
    engine(s, HOME, 0.76, "basses_short", "basses", "r! . . . f . . . r! . . . f . r .", 1, 2)
    drums(s, range(8), 0.74, "X..x.xX. X..x..Xx", "X....... ..X.....", "..o.x.o. ..o.x.oo", "....X... ....X.oo", "......x. ......xx")
    s.line("violins", "violins", ANSWER, 0, [(0, 0.66), (1.5, 0.76), (3, 0.7), (5.2, 0.92), (6.6, 0.88), (8, 0.7)], 2)
    s.line("violins", "violins", octave(ANSWER, -1), 0, [(0, 0.6), (5.2, 0.84), (8, 0.6)], 0)
    pad(s, HOME, [(0, 0.42), (5, 0.6), (8, 0.5)], voices=(1, 2), gain=-2)
    for bar, chord in enumerate(HOME):
        bass, *upper = chord.split()
        stab = f"{octave(bass, 1)}+{octave(upper[0], -1)}+{octave(upper[1], -1)}"
        s.short("brass", "trombones_short", f"/2 {stab}! . . {stab} . . {stab} .", bar, 0.62, gain=-1)
        s.short("horns", "horns_short", f"/2 {upper[0]}! . . {upper[1]} . . {upper[0]} .", bar, 0.58)
    s.put("metal", drum(CRASH, 0.55, 0.85), s.at(0), -2)
    rise_out(s, 0.7)
    return done(s, 0, 1.8, 5)


@sound("music/fight_4")
def fight_4(n):
    """Up a stair that has no end, voices and brass on every step."""
    s = stage(124)
    engine(s, CLIMB, 0.74, "celli_short", "celli", "r! r r f! r r o! r r f! r r t! r f r", 1)
    engine(s, CLIMB, 0.78, "basses_short", "basses", "r! . . r! . . r! . . r! . . r! . r .", 1, 2)
    engine(s, CLIMB, 0.58, "violas_short", "violas", "o! . . f! . . o! . . f! . . t! . f .", 1, -1)
    drums(s, range(8), 0.76, "X..X..X. .X..X.X.", "X....... X.......", "o.xo.xo. xo.xo.xx", "....x... ....X...")
    s.line("brass", "trombones", "G2:4 F2:4 , Eb3:4 C3:4 , Ab2:4 Eb3:4 , D3:4 F#3:4", 0, [(0, 0.55), (4, 0.72), (7, 0.86), (8, 0.8)], 1)
    s.line("horns", "horns", "D4:2 G3:2 | D4:2 Bb3:2 , Eb4:2 Bb3:2 | Eb4:2 G3:2 , C4:2 Eb4:2 | Bb3:2 Eb4:2 , D4:4 | F#4:4", 0, [(0, 0.55), (4, 0.72), (7, 0.86), (8, 0.75)], 2)
    s.line("violins", "violins", "G5:8 , G5:4 Eb5:4 , Ab5:4 G5:4 , A5:4 D6:4", 0, [(0, 0.45), (4, 0.66), (7, 0.86), (8, 0.8)], 0)
    for text, sex in (("G4:8 , G4:4 Eb5:4 , Eb5:4 Eb5:4 , D5:4 F#5:4", "f"), ("D4:4 D4:4 , Bb3:4 C4:4 , C4:4 Bb3:4 , A3:4 D4:4", "mf"), ("G3:4 F3:4 , Eb3:4 C3:4 , Ab3:4 G3:4 , D3:8", "m")):
        s.sing(text, 0, [(0, 0.4), (4, 0.62), (7, 0.84), (8, 0.7)], 6, sex, "ao", gain=-1)
    s.line("brass", "tuba", voice_of(CLIMB, 0, up=1), 0, [(0, 0.5), (8, 0.75)], -1)
    s.put("metal", drum(CRASH, 0.6, 0.85), s.at(0), -2)
    s.put("metal", drum(CRASH, 0.66, 0.8), s.at(4), -2)
    s.put("timpani", timpani(50, 0.8, 3, BEAT * 8), s.at(8) - BEAT * 8 - 0.05)
    rise_out(s, 0.76, False)
    return done(s, 0, 1.8, 5)


# --- boss --------------------------------------------------------------------------------------------------------

STEP = "G2:1.5 Ab2:0.5 G2:2 | D3:1.5 Eb3:0.5 D3:2 , Ab2:1.5 Bb2:0.5 C3:2 | Bb2:2 G2:2 , G2:1.5 Ab2:0.5 G2:2 | Db3:1.5 D3:0.5 Bb2:2 , C3:2 Eb3:2 | D3:2 F#2:2"


@sound("music/boss_1")
def boss_1(n):
    """Its step: half a tone up, half a tone down, in the lowest brass."""
    s = stage(131)
    engine(s, DARK, 0.78, "celli_short", "celli", "r! r . r r! . r r r! r . r r! r f r", 1)
    engine(s, DARK, 0.82, "basses_short", "basses", "r! . . r r! . . . r! . . r r! . r .", 1, 2)
    drums(s, range(8), 0.82, "X.xX..X. X.xX.xXx", "X...X... X...X...", "..o...o. ..o...oo", "....X... ....X.xx", "x.....x. x...x.xx")
    s.line("brass", "trombones", STEP, 0, [(0, 0.72), (3, 0.8), (7, 0.9), (8, 0.8)], 3)
    s.line("brass", "tuba", octave(STEP, -1).replace("F#1", "F#2"), 0, [(0, 0.7), (8, 0.8)], 1)
    s.line("violins", "violins_trem", "G5:8 , Ab5:4 G5:4 , G5:4 G5:4 , Ab5:4 F#5:4", 0, [(0, 0.3), (7, 0.7), (8, 0.6)], 0)
    s.line("violas", "violas_trem", "D4:4 Eb4:4 , Eb4:4 D4:4 , D4:4 Db4:4 , Eb4:4 C4:4", 0, [(0, 0.35), (7, 0.7), (8, 0.6)], -1)
    s.put("metal", drum("gong_f", 0.7, 0.8, 3.5), s.at(0), 0)
    for bar, note in enumerate((43, 43, 44, 43, 43, 46, 44, 50)):
        s.put("timpani", timpani(note, 0.8, bar), s.at(bar))
        s.put("timpani", timpani(note, 0.62, bar + 1), s.at(bar, 1.5))
    rise_out(s, 0.78)
    return done(s, 0, 2.0, 5)


@sound("music/boss_2")
def boss_2(n):
    """The call again, but the road under it has turned dark; voices of many."""
    s = stage(132)
    engine(s, DARK, 0.76, "celli_short", "celli", "r! r r r f! r r r o! r r r f! r t r", 1)
    engine(s, DARK, 0.82, "basses_short", "basses", "r! . r . r! . r . r! . r . r! . r .", 1, 2)
    drums(s, range(8), 0.82, "X..x..X. X.xx.xX.", "X....... X...X...", "oxoooxoo oxoooxox", "....X... ....X..x", "......x. ..x...xx")
    dark = "G3:1 D4:2 C4:0.5 Bb3:0.5 | Eb4:1.5 D4:0.5 Bb3:2 , Ab3:1 C4 Eb4 Ab3 | D4:2 Bb3:2 , G3:1 D4:2 F4:0.5 Eb4:0.5 | Db4:1.5 Bb3:0.5 G3:2 , Ab3:1 Bb3 C4 Eb4 | D4:2 F#3:2"
    s.line("horns", "horns", dark, 0, [(0, 0.76), (3, 0.8), (5, 0.9), (8, 0.8)], 4)
    s.line("brass", "trombones", octave(dark, -1), 0, [(0, 0.66), (5, 0.8), (8, 0.7)], 0)
    for text, sex in (("G4:4 G4:4 , Ab4:4 G4:4 , D5:4 Db5:4 , C5:4 C5:4", "f"), ("D4:4 Eb4:4 , Eb4:4 D4:4 , G4:4 G4:4 , Ab4:4 F#4:4", "mf"), ("G3:8 , Ab3:4 G3:4 , G3:4 Bb3:4 , Ab3:4 A3:4", "m")):
        s.sing(text, 0, [(0, 0.6), (4, 0.72), (7, 0.88), (8, 0.7)], 7, sex, "ao", gain=0)
    s.line("violins", "violins", "D5:4 Eb5:4 , Eb5:4 D5:4 , G5:4 Bb5:4 , Ab5:4 A5:4", 0, [(0, 0.5), (4, 0.62), (7, 0.84), (8, 0.7)], -1)
    s.put("metal", drum(CRASH, 0.7, 0.8), s.at(0), -1)
    s.put("metal", drum(CRASH, 0.66, 0.85), s.at(4), -2)
    for bar, note in enumerate((43, 43, 44, 43, 43, 46, 44, 50)):
        s.put("timpani", timpani(note, 0.78, bar), s.at(bar))
    rise_out(s, 0.8)
    return done(s, 0, 2.0, 5)


@sound("music/boss_3")
def boss_3(n):
    """Hammer blows, and between them somebody who does not give way."""
    s = stage(133)
    engine(s, CLIMB, 0.8, "celli_short", "celli", "r! . r r r! . r r r! . r r o! r f r", 1)
    engine(s, CLIMB, 0.84, "basses_short", "basses", "r! . . . r! . . . r! . . . r! . r .", 1, 2)
    engine(s, CLIMB, 0.62, "violas_short", "violas", "o! f t f o! f t f o! f t f o! f t f", 1, -1)
    drums(s, range(8), 0.84, "X...X... X...X.xx", "X...X... X...X...", "..xo..xo ..xo.xxo", "....X... ....X...", "..x...x. ..x.x.xx")
    for bar, chord in enumerate(CLIMB):
        bass, *upper = chord.split()
        blow = f"{octave(bass, 1)}+{octave(upper[0], -1)}+{octave(upper[1], -1)}"
        s.short("brass", "trombones_short", f"/1 {blow}! {blow} {blow}! {blow}", bar, 0.76, gain=1)
    line = "D5:1 G5:2 F5:0.5 Eb5:0.5 | D5:1.5 Bb4:0.5 G4:2 , G5:1 Bb5:2 Ab5:0.5 G5:0.5 | G5:1.5 Eb5:0.5 C5:2 , Ab5:1 C6:2 Bb5:0.5 Ab5:0.5 | Bb5:1.5 G5:0.5 Eb5:2 , D5:1 G5 A5 Bb5 | A5:2 F#5:2"
    push = [(0, 0.74), (2, 0.8), (4.4, 0.94), (7, 0.92), (8, 0.8)]
    s.line("violins", "violins", line, 0, push, 3)
    s.line("violins", "violins", octave(line, -1), 0, push, 1)
    s.line("horns", "horns", octave(line, -1).replace("C5", "C4").replace("Bb4", "Bb3").replace("Ab4", "Ab3").replace("A4", "A3"), 0, [(0, 0.66), (8, 0.8)], 1)
    s.put("metal", drum("gong_f", 0.7, 0.85, 3.0), s.at(0), -1)
    s.put("metal", drum(CRASH, 0.74, 0.8), s.at(4), -1)
    for bar, note in enumerate((43, 41, 51, 48, 44, 43, 50, 50)):
        for half in range(2):
            s.put("timpani", timpani(note, 0.8 - 0.1 * half, bar + half), s.at(bar, 2 * half))
    rise_out(s, 0.82)
    return done(s, 0, 2.0, 5)


# --- how it ends ----------------------------------------------------------------------------------------------------


@sound("music/victory_1")
def victory_1(n):
    """The call in major, once, by everybody; then the light holds."""
    s = stage(141, 6)
    s.line("horns", "horns", "G3:1 D4:2 C4:0.5 B3:0.5 | C4:1.5 D4:0.5 E4:2 , D4:1 G4:3 | -:4 , G4:1 F#4:1 E4:1 D4:1 | G4:4", 0, [(0, 0.8), (2.4, 0.92), (4, 0.7), (6, 0.45)], 3)
    s.line("violins", "violins", "G4:1 D5:2 C5:0.5 B4:0.5 | C5:1.5 D5:0.5 E5:2 , D5:1 G5:7 | G5:1 A5:1 B5:1 D6:1 | D6:4", 0, [(0, 0.74), (2.4, 0.9), (4, 0.7), (6, 0.4)], 1)
    s.line("brass", "trombones", "G2:4 C3:4 , D3:4 G2:4 , C3:2 D3:2 | G2:4", 0, [(0, 0.74), (2.4, 0.86), (6, 0.45)], 1)
    s.line("brass", "tuba", "G2:4 C2:4 , D2:4 G2:4 , C2:2 D2:2 | G1:4", 0, [(0, 0.7), (2.4, 0.8), (6, 0.45)])
    s.line("basses", "basses", "G2:4 C2:4 , D2:4 G2:4 , C2:2 D2:2 | G1:4", 0, [(0, 0.66), (6, 0.45)])
    s.line("celli", "celli", "B2:4 G3:4 , A3:4 B3:4 , G3:2 A3:2 | B3:4", 0, [(0, 0.6), (2.4, 0.76), (6, 0.42)])
    s.line("violas", "violas", "D4:4 E4:4 , F#4:4 G4:4 , E4:2 F#4:2 | G4:4", 0, [(0, 0.6), (2.4, 0.76), (6, 0.42)])
    for text, sex in (("D5:4 E5:4 , F#5:4 G5:4 , E5:2 F#5:2 | G5:4", "f"), ("B3:4 C4:4 , A3:4 D4:4 , C4:2 D4:2 | D4:4", "m")):
        s.sing(text, 0, [(0, 0.55), (2.4, 0.8), (4.5, 0.6), (6, 0.35)], 7, sex, "ao")
    s.drums(WAR, "X..x..X.X.x.x.X.", 0, 4, 0.76, 0.94)
    s.drums(WAR, "X..x..X.X.xxxxXX", 1, 4, 0.8, 0.94)
    s.drums(FIELD, "x.xxx.xxx.xxxxXX", 1, 4, 0.7, 0.92)
    for bar, note, force in ((0, 43, 0.74), (1, 48, 0.76), (2, 50, 0.84), (3, 43, 0.8), (5, 43, 0.6)):
        s.put("timpani", timpani(note, force, bar), s.at(bar))
        s.drums(BIG, "X", bar, 1, force)
    s.put("timpani", timpani(50, 0.8, 7, BEAT * 1.9), s.at(3) - BEAT * 1.95)
    s.put("metal", drum(CRASH, 0.7, 0.85), s.at(0), -1)
    s.put("metal", drum(CRASH, 0.8, 0.8), s.at(3), 0)
    for k, note in enumerate("G4 B4 D5 G5 B5 D6".split()):
        s.short("harp", "harp", f"/4 {note}", 3 + k / 16, 0.6)
        s.put("bells", strike("chimes", midi(note), 0.42), s.at(5, 0.25 * k))
    return done(s, 0, 1.8, 5)


@sound("music/defeat_1")
def defeat_1(n):
    """What the call becomes when nobody answers."""
    s = stage(142, 6)
    s.line("celli", "celli", "D3:3 C3:1 | Bb2:3 A2:1 , G2:4 | Eb3:3 D3:1 , D3:2 C3:2 | G2:4", 0, [(0, 0.66), (2, 0.56), (3.3, 0.64), (6, 0.3)], 2)
    s.line("cello", "cello", "D4:3 C4:1 | Bb3:3 A3:1 , G3:4 | Eb4:3 D4:1 , D4:2 C4:1 A3:1 | G3:4", 0, [(0, 0.7), (2, 0.56), (3.3, 0.68), (6, 0.3)], 2)
    s.line("basses", "basses", "G1:8 , Eb2:4 C2:4 , D2:4 | G1:4", 0, [(0, 0.6), (6, 0.36)])
    s.line("violas", "violas", "Bb3:4 D4:4 , Bb3:4 G3:4 , F#3:4 | G3:4", 0, [(0, 0.5), (3.3, 0.5), (6, 0.25)])
    s.line("horns", "horns", "G3:8 , G3:4 Eb3:4 , D3:4 | D3:4", 0, [(0, 0.56), (3, 0.46), (6, 0.25)])
    s.line("brass", "trombones", "G2:4 -:4 , -:8 , D2:4 | G2:4", 0, [(0, 0.62), (0.9, 0.3), (4, 0.36), (6, 0.24)])
    s.sing("D4:8 , Eb4:4 Eb4:4 , D4:4 | D4:4", 0, [(0, 0.12), (3, 0.36), (6, 0.16)], 7, "m", "ou", gain=-1)
    s.put("drums", drum(BIG, 0.74, 0.85), s.at(0))
    s.put("metal", drum("gong_f", 0.62, 0.7, 5.0), s.at(0), 0)
    for bar, force in ((0, 0.6), (2, 0.46), (4, 0.4)):
        s.put("bells", strike("tubes", midi("D4"), force), s.at(bar))
        s.put("bells", low(tape(strike("tubes", midi("D4"), force), 0.5), 1600), s.at(bar), 1)
    s.put("timpani", timpani(43, 0.5, 1), s.at(5))
    return done(s, -2, 1.6, 3)
