# /// script
# requires-python = ">=3.13"
# dependencies = ["numba", "numpy", "scipy", "soundfile"]
# ///
"""Builds the sounds of the game:  uv run tools/audio/build.py [pattern of names]

Fetches the recordings of sources.tsv once (into $SOUND_WORK, else ~/.cache/rogue-sound), makes every sound and writes
assets/audio/**.ogg. Needs curl and an ffmpeg with libvorbis.

A file holds all takes of a sound one after the other, in slots of equal length. The game measures each take when it loads
it, so the files are only made equally loud among themselves and as loud as their peaks allow. Files in stereo (places,
music) are streamed; all of them are at the same loudness. Whoever made the recordings is named in assets/audio/SOURCES.md,
which is written here too.
"""
import csv
import hashlib
import re
import subprocess
import sys
import traceback
import zlib
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))

import bosses  # noqa: F401
import foes  # noqa: F401
import hero  # noqa: F401
import hits  # noqa: F401
import music
import pages  # noqa: F401
import places  # noqa: F401
import skills  # noqa: F401
import ultimates  # noqa: F401
import weapons  # noqa: F401
from dsp import *
from listing import SOUNDS

OUT, LIST = Path(__file__).parents[2] / "assets/audio", Path(__file__).with_name("sources.tsv")
CEILING = -4.0  # dB, true peak before encoding, which adds a little
STREAMED = -20.0  # LUFS of everything that is streamed
QUIET = 0.05  # seconds between two takes, so that the encoder does not smear one into the other


def fetch():
    """Brings what is missing and checks that it is what the sounds were made from."""
    SOURCES.mkdir(parents=True, exist_ok=True)

    def one(row):
        path = SOURCES / row["name"]
        if path.exists():
            return
        part = ["-r", row["part"]] if row["part"] else []  # one packed file out of a big archive
        new = path.with_name(path.name + ".part")
        subprocess.run(["curl", "-fsSL", "--retry", "8", "--retry-all-errors", "-o", str(new), *part, row["url"]], check=True)
        if part:
            new.write_bytes(zlib.decompress(new.read_bytes(), -15))
        if hashlib.sha256(new.read_bytes()).hexdigest() != row["sha256"]:
            raise SystemExit(f"{row['name']} is not the recording it was: {row['url']}")
        new.rename(path)

    with open(LIST) as f, ThreadPoolExecutor(8) as pool:
        list(pool.map(one, csv.DictReader(f, delimiter="\t")))


def render(name, n):
    """One take: without rumble below 30 Hz, without silence at its ends."""
    s = SOUNDS[name]
    x = s.make(n)
    if s.loop:
        return around(x, lambda y: high(y, 30))
    x = high(x, 30)
    m = np.abs(x) if x.ndim == 1 else np.abs(x).max(1)
    first = 0 if s.soft or x.ndim == 2 else max(0, int(np.argmax(m > m.max() * db(-30))) - 20)
    last = len(m) - int(np.argmax(m[::-1] > m.max() * db(-48)))
    return fade(x[first:last], 0.004 if s.soft else 0.0004, 0.008 if s.soft else 0.03)


def even_out(takes, s):
    """Takes that are equally loud and stay below the ceiling."""
    if s.loop:
        measure, tame, push = loudness, lambda x, top: around(x, lambda y: limit(y, top)), 1.0
    else:  # the sharper the peaks, the more of their tips may go
        measure, tame = momentary, shave
        push = float(np.clip(max(20 * np.log10(true_peak(x)) - measure(x) for x in takes) - 13, 0, 4))
    want = min(measure(x) - 20 * np.log10(true_peak(x)) + CEILING for x in takes) + push
    out = []
    for x in takes:
        for _ in range(6):
            x = tame(x * db(want - measure(x)), CEILING)
        out.append(x)
    return out


def streams(done):
    """Brings what is streamed to one loudness: a place by itself, all sections of a piece of music together."""
    groups = {}
    for name, takes in done.items():
        if takes[0].ndim == 2:
            groups.setdefault(music.piece(name), []).append(name)
    for names in groups.values():
        whole = np.concatenate([done[name][0] for name in names])
        gain = STREAMED - loudness(whole)
        for name in names:
            x, loop = done[name][0] * db(gain), SOUNDS[name].loop
            done[name] = [around(x, lambda y: limit(y, CEILING)) if loop else limit(x, CEILING)]


def encode(x, path):
    """Ogg Vorbis without any remarks inside, so that the same sound is the same file. All files together have to stay below
    7 MB; a rate of 50k is a quality of about -0.7, which ffmpeg does not take as such."""
    quality = ["-q:a", "0.5"] if x.ndim == 1 else ["-b:a", "50k"] if path.parent.name == "places" else ["-q:a", "0"]
    args = ["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(SR), "-ac", str(1 if x.ndim == 1 else 2), "-i", "-"]
    args += ["-c:a", "libvorbis", *quality, "-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact"]
    subprocess.run([*args, str(path)], input=x.astype(np.float32).tobytes(), check=True)


def write(name, takes, folder):
    path = folder / f"{name}.ogg"
    path.parent.mkdir(parents=True, exist_ok=True)
    slot = max(len(x) for x in takes) + (n_of(QUIET) if len(takes) > 1 else 0)
    x = np.concatenate([np.pad(x, [(0, slot - len(x))] + [(0, 0)] * (x.ndim - 1)) for x in takes])
    if not SOUNDS[name].loop:
        return encode(x, path)

    def cut(turn):
        encode(np.roll(x, -len(x) * turn // 12, axis=0), path)
        return seam(sf.read(path)[0])

    # the noise of the encoder is not the same at both ends: the circle is cut open where that is heard least
    cut(min(range(12), key=cut))


def make(names, folder):
    """Renders, levels and writes the named sounds. What fails does not keep the others from being made."""
    done, failed = {}, []
    with ProcessPoolExecutor() as pool:
        jobs = {name: [pool.submit(render, name, n) for n in range(SOUNDS[name].takes)] for name in names}
        for name in names:
            try:
                takes = [job.result() for job in jobs[name]]
                done[name] = takes if takes[0].ndim == 2 else even_out(takes, SOUNDS[name])
            except Exception as error:
                where = traceback.extract_tb((error.__cause__ or error).__traceback__)
                failed.append(f"{name}: {type(error).__name__}: {error}\n{error.__cause__ or where}")
    streams(done)
    for name, takes in done.items():
        write(name, takes, folder)
    if failed:
        raise SystemExit("\n".join(failed))


CREDITS = """# Sources of the sounds

Written by `tools/audio/build.py` from `tools/audio/sources.tsv`, which names every single recording with its address and
its checksum. All effects, places and pieces of music in this folder were made for this game by the programs in
`tools/audio`: synthesis, and layers of the recordings below, cut, tuned, filtered and mixed. The music is an original
score, played by the programs on the notes of the instrument libraries.

CC BY 4.0 (<https://creativecommons.org/licenses/by/4.0/>) asks to name the authors and to say that the material was
changed: it was.
"""


def credits(folder):
    """Names everybody whose recordings are in the sounds."""
    with open(LIST) as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    text = CREDITS
    for licence in sorted({row["licence"] for row in rows}):
        text += f"\n## {licence}\n\n"
        authors = [row["author"] for row in rows if row["licence"] == licence]
        for author in sorted(set(authors), key=str.lower):
            many = authors.count(author)
            text += f"- {author}" + (f": {many} recordings" if many > 1 else "") + "\n"
    (folder / "SOURCES.md").write_text(text)


def wanted(pattern):
    """The names that fit; of a piece of music always all sections, for they are levelled together."""
    found = [name for name in SOUNDS if re.fullmatch(pattern, name)]
    pieces = {music.piece(name) for name in found if name.startswith("music/")}
    return [name for name in SOUNDS if name in found or music.piece(name) in pieces]


if __name__ == "__main__":
    fetch()
    make(wanted(sys.argv[1] if len(sys.argv) > 1 else ".*"), OUT)
    credits(OUT)
