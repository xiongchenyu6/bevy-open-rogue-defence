# /// script
# requires-python = ">=3.13"
# dependencies = ["numba", "numpy", "scipy", "soundfile"]
# ///
"""Measures a recorded fight:  uv run tools/audio/mix.py out/fight

The capture tool records it, with everything the game itself plays (see its step `sound`):
capture out 'hero storm_savant; auto; skip 60; sound fight; wait 90'

Prints how loud the mix is and how high its peaks go; the same for every bus while it can be heard; how far effects and music
lie apart in each part of the spectrum; and what was played how often.
"""
import sys
from collections import Counter

import soundfile as sf

from dsp import *
from dsp import _windows

BANDS = (30, 120), (120, 500), (500, 2000), (2000, 6000), (6000, 16000)
BUSES = "crowd", "skills", "key", "pages", "air", "music"


def moments(x):
    """Loudness of every 0.4 seconds, in LUFS."""
    return -0.691 + 10 * np.log10(_windows(x, 0.4, 0.1) + 1e-12)


def spectrum(x):
    """Decibels in each band."""
    f, power = signal.welch(x.mean(1), SR, nperseg=8192)
    return np.array([10 * np.log10(power[(f >= a) & (f < b)].sum() + 1e-15) for a, b in BANDS])


if __name__ == "__main__":
    name = sys.argv[1]
    whole = sf.read(f"{name}.wav")[0]
    seconds = len(whole) / SR
    loud = moments(whole)
    print(f"{seconds:.0f} s, {loudness(whole):.1f} LUFS, true peak {20 * np.log10(true_peak(whole)):.1f} dBTP, ", end="")
    print(f"loudest moment {loud.max():.1f}, range {np.percentile(loud, 95) - np.percentile(loud, 10):.0f} dB")
    buses = {bus: sf.read(f"{name}.{bus}.wav")[0] for bus in BUSES}
    print("bus      LUFS  loudest  heard")
    for bus, x in buses.items():
        loud = moments(x)
        print(f"{bus:7s} {loudness(x):5.1f}   {loud.max():6.1f}   {(loud > -60).mean():4.0%}")
    effects = spectrum(buses["crowd"] + buses["skills"] + buses["key"])
    print("effects over music, dB:", ", ".join(f"{a}-{b} Hz {e - m:+.0f}" for (a, b), e, m in zip(BANDS, effects, spectrum(buses["music"]))))
    with open(f"{name}.tsv") as f:
        cues = Counter(line.rstrip("\n").split("\t")[1] for line in f)
    print(f"{sum(cues.values()) / seconds * 60:.0f} sounds a minute, {len(cues)} different ones")
    print(", ".join(f"{cue} {many}" for cue, many in cues.most_common()))
