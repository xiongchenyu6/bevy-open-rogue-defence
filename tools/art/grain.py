"""grain.py <out.webp>   the noise that all effects are made of, 256 x 256, tiles: r clouds, g hairs of a brush along x, b cells"""
import sys

import cv2
import numpy as np

S = 256
rng = np.random.default_rng(7)


def smooth(noise, sx, sy):
    """blur across the borders, so that it tiles"""
    f = np.fft.fft2(noise)
    ky, kx = np.meshgrid(np.fft.fftfreq(S), np.fft.fftfreq(S), indexing="ij")
    return np.fft.ifft2(f * np.exp(-2 * np.pi**2 * ((kx * sx) ** 2 + (ky * sy) ** 2))).real


def even(a):
    """every value equally often"""
    return a.ravel().argsort().argsort().reshape(a.shape) / a.size


def clouds():
    return even(sum(smooth(rng.standard_normal((S, S)), s, s) * s**1.35 for s in (18, 9, 4.5, 2.2, 1.1)))


def hairs():
    return even(sum(smooth(rng.standard_normal((S, S)), s * 14, s) * s**1.2 for s in (6, 3, 1.5, 0.8)))


def cells(n=70):
    p = rng.random((n, 2)) * S
    y, x = np.mgrid[:S, :S]
    d = np.full((S, S), 1e9)
    for px, py in p:
        dx, dy = (np.minimum(abs(a - b), S - abs(a - b)) for a, b in ((x, px), (y, py)))
        d = np.minimum(d, np.hypot(dx, dy))
    return 1 - d / d.max()


page = np.dstack([cells(), hairs(), clouds()])
cv2.imwrite(sys.argv[1], np.round(page * 255).astype(np.uint8), [cv2.IMWRITE_WEBP_QUALITY, 101])
