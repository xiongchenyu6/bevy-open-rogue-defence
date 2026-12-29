"""The one fixed view of every battlefield. The game reads the same numbers from place.json."""
import math

YAW, PITCH = math.radians(30), math.radians(42)
SIZE = (33.0, 20.625)       # metres shown by the whole painting
CENTRE = (4.6, 0.9, 0.0)    # the point in its middle
S, C, SP, CP = math.sin(YAW), math.cos(YAW), math.sin(PITCH), math.cos(PITCH)
RIGHT, UP, LOOK = (C, S, 0.0), (-S * SP, C * SP, CP), (-S * CP, C * CP, -SP)


def pixel(x, y, z, w, h):
    """where a point lands in a picture of w by h pixels"""
    d = (x - CENTRE[0], y - CENTRE[1], z - CENTRE[2]); return ((sum(a * b for a, b in zip(d, RIGHT)) / SIZE[0] + .5) * w, (.5 - sum(a * b for a, b in zip(d, UP)) / SIZE[1]) * h)
