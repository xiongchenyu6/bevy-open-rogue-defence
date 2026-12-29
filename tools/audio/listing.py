"""The list of sounds. Each generator says with @sound which file it makes."""
from typing import Callable, NamedTuple

SOUNDS = {}


class Sound(NamedTuple):
    make: Callable  # make(n) returns take n = 0, 1, …
    takes: int
    loop: bool  # runs in a circle: its end leads into its start
    soft: bool  # starts softly: no attack is looked for


def sound(name, takes=1, loop=False, soft=False):
    """`name` is the file below assets/audio. A sound that returns two channels is streamed by the game, all others are
    kept in memory; how loud each is played stands in src/game/audio/cues.rs."""

    def note(make):
        assert name not in SOUNDS, f"{name} is made twice"
        SOUNDS[name] = Sound(make, takes, loop, soft)
        return make

    return note
