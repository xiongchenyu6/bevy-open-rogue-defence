# /// script
# requires-python = ">=3.13"
# dependencies = ["numba", "numpy", "scipy", "soundfile", "pillow"]
# ///
"""Shows finished files to somebody who cannot listen:  uv run tools/audio/look.py picture.jpg [pattern of names] [columns] [width]

Draws every take as wave and spectrogram (40 Hz to 18 kHz) and prints one line for each file: seconds of a take, loudness of
the loudest 0.4 s, true peak, time until the attack is there, centre of the spectrum, share of the energy in five bands, how
alike the two most similar takes are, and for loops how sharp the bend at the seam is (about 1 is as smooth as the rest).
"""
import re
import sys
from concurrent.futures import ProcessPoolExecutor

from PIL import Image, ImageDraw

import build
from dsp import *

BANDS = (20, 80), (80, 250), (250, 1000), (1000, 4000), (4000, 20000)
HIGH, WAVE = 90, 22
KEY = np.array([(0, 0, 4), (28, 16, 68), (79, 18, 123), (129, 37, 129), (181, 54, 122), (229, 80, 100), (251, 135, 97), (254, 194, 135), (252, 253, 191)], float)
COLOURS = np.stack([np.interp(np.linspace(0, 8, 256), range(9), KEY[:, c]) for c in range(3)], 1).astype(np.uint8)
ROWS = np.geomspace(40, 18000, HIGH)


def alike(a, b):
    """The highest correlation of two takes, whatever their shift."""
    a, b = a / (np.linalg.norm(a) + 1e-9), b / (np.linalg.norm(b) + 1e-9)
    return float(np.abs(signal.fftconvolve(a, b[::-1])).max())


def tile(x, title, wide):
    x = np.pad(x, (0, max(0, 6000 - len(x))))
    top = np.abs(x).max() + 1e-9
    seen = np.zeros((HIGH, wide))
    hop = max(1, len(x) // wide)
    for n, lo, hi in ((4096, 0, 300), (1024, 300, 1500), (512, 1500, 30000)):
        f, _, z = signal.stft(x / top, SR, nperseg=n, noverlap=n - min(n // 2, max(16, hop // 2)), boundary="zeros")
        power = np.abs(z) ** 2 * (n / 1024)
        at = np.clip(np.linspace(0, power.shape[1] - 1, wide + 1).astype(int), 0, power.shape[1] - 1)
        for row, hertz in enumerate(ROWS):
            if lo <= hertz < hi:
                i = np.searchsorted(f, hertz / 1.024)
                line = power[i : max(i + 1, np.searchsorted(f, hertz * 1.024))].mean(0) * hertz / 1000
                seen[row] = [line[at[k] : max(at[k] + 1, at[k + 1])].max() for k in range(wide)]
    seen = 10 * np.log10(seen + 1e-12)
    seen = np.clip((seen - seen.max() + 66) / 66, 0, 1)[::-1]
    image = Image.new("RGB", (wide + 4, HIGH + WAVE + 14), (18, 18, 22))
    image.paste(Image.fromarray(COLOURS[(seen * 255).astype(int)]), (2, 12))
    draw = ImageDraw.Draw(image)
    for hertz in (100, 1000, 10000):
        y = 12 + HIGH - 1 - int(np.searchsorted(ROWS, hertz))
        draw.line((2, y, 7, y), fill=(120, 220, 220))
    k = np.linspace(0, len(x), wide + 1).astype(int)
    middle = 12 + HIGH + WAVE // 2
    for c in range(wide):
        s = x[k[c] : max(k[c] + 1, k[c + 1])] / top
        draw.line((2 + c, middle - s.max() * WAVE / 2, 2 + c, middle - s.min() * WAVE / 2), fill=(150, 200, 150))
    draw.text((3, 0), f"{title} {len(x) / SR:.2f}", fill=(230, 230, 230))
    return image


def look(job):
    name, wide = job
    s, path = build.SOUNDS[name], build.OUT / f"{name}.ogg"
    if not path.exists():
        return f"{name:26s} is missing", []
    x = sf.read(path)[0]
    slot = len(x) // s.takes
    takes = [x[i * slot : (i + 1) * slot] for i in range(s.takes)]
    monos = [t if t.ndim == 1 else t.mean(1) for t in takes]
    long = x.ndim == 2 or s.loop
    loud = np.mean([(loudness if long else momentary)(t) for t in takes])
    rise = max(float(np.argmax(np.abs(m) > np.abs(m).max() * db(-12))) / SR * 1000 for m in monos)
    power = sum(np.abs(np.fft.rfft(m, 1 << 21))[: 1 << 20] ** 2 for m in monos)
    f = np.fft.rfftfreq(1 << 21, 1 / SR)[: 1 << 20]
    shares = " ".join(f"{power[(f >= a) & (f < b)].sum() / power.sum():.2f}" for a, b in BANDS)
    same = max((alike(a, b) for i, a in enumerate(monos) for b in monos[:i]), default=0.0)
    text = f"{name:26s} {s.takes} {slot / SR:6.2f} {loud:6.1f} {20 * np.log10(true_peak(x)):6.1f} {rise:6.1f} {(f * power).sum() / power.sum():6.0f}  {shares}  {same:.2f}"
    text += f" {seam(x):5.2f}" if s.loop else "      "
    return f"{text} {path.stat().st_size / 1000:7.1f} kB", [tile(m, f"{name.split('/')[-1]} {k + 1}" if s.takes > 1 else name, wide) for k, m in enumerate(monos)]


if __name__ == "__main__":
    picture, pattern, columns, wide = (sys.argv[1:] + [".*", "8", "220"][len(sys.argv) - 2 :])[:4]
    names = [name for name in build.SOUNDS if re.fullmatch(pattern, name)]
    print("name                    takes  secs   LUFS   peak attack centre   <80 -250  -1k  -4k  >4k alike seam")
    tiles = []
    with ProcessPoolExecutor() as pool:
        for text, images in pool.map(look, [(name, int(wide)) for name in names]):
            print(text)
            tiles += images
    if tiles:
        w, h = tiles[0].size
        sheet = Image.new("RGB", (w * int(columns), h * -(-len(tiles) // int(columns))))
        for i, image in enumerate(tiles):
            sheet.paste(image, (i % int(columns) * w, i // int(columns) * h))
        sheet.save(picture, quality=80)
    files = [p for p in build.OUT.rglob("*.ogg")]
    print(f"{len(files)} files, {sum(p.stat().st_size for p in files) / 1e6:.2f} MB")
