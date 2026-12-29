"""What the figures hold. A weapon stands on +Z with the fist at the origin and its edge towards +X, in metres for somebody of 1.8 m.

blender -b -P tools/cast/weapons.py -- <outdir> [name ..]      writes <name>.glb and <name>.png
fig.py figure <who> <body.glb> .. --weapon <outdir>/<name>.glb <outdir>/<name>.png hand_r

The node of each GLB says how it lies in the hand: across the fist like a stick, along the arm like a crossbow, or on the back of the hand like a shield.
"""
import math
import os
import random
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import props
from props import BRONZE, DARK, GOLD, STEEL, STONE, WOOD, Body, done, one

IRON, BONE, MOSS, CLOTH, IVORY = (0.10, 0.10, 0.13), (0.66, 0.58, 0.42), (0.16, 0.26, 0.05), (0.34, 0.025, 0.02), (0.74, 0.70, 0.60)
EMBER, BLOOD, SEA, RIFT, VOID, SUN, LEAF, STORM, SPIRIT = (1.0, 0.30, 0.04), (0.95, 0.06, 0.03), (0.10, 0.80, 0.86), (0.86, 0.10, 0.62), (0.42, 0.12, 1.0), (1.0, 0.68, 0.14), (0.22, 0.90, 0.16), (0.30, 0.46, 1.0), (0.10, 0.79, 1.0)
props.SHINES.update((EMBER, BLOOD, SEA, RIFT, VOID, SUN, LEAF, STORM, SPIRIT))
# the hand's own axes: where the knuckles point and where the thumb is (measured on the skeleton of the shared moves)
KNUCKLES, THUMB, SIDE = Vector((0, 0.977, 0.213)), Vector((0, -0.213, 0.977)), Vector((1, 0, 0))


def hold(x, y, z, at):
    m = Matrix((x, y, z)).transposed().to_4x4(); m.translation = at; return m


STICK, OTHER = hold(KNUCKLES, -SIDE, THUMB, (-0.03, 0.085, 0.02)), hold(KNUCKLES, -SIDE, THUMB, (0.03, 0.085, 0.02))
BOW, SHIELD = hold(THUMB, SIDE, KNUCKLES, (-0.03, 0.085, 0.02)), hold(THUMB, KNUCKLES, -SIDE, (-0.05, -0.02, 0.0))


class Weapon(Body):
    rounds = 1

    def __init__(self):
        super().__init__({"it": ((0, 0, 0), None)})

    def bar(self, points, radii, colour, sides=8, flat=1.0, bevel=0.0):
        self.tube(points, radii if isinstance(radii, (list, tuple)) else [radii] * len(points), colour, "it", sides, flat=flat, bevel=bevel)

    def block(self, size, at, colour, turn=(0, 0, 0), bevel=0.012):
        self.box(size, at, colour, "it", turn, bevel)

    def ring(self, z, radius, high, colour=BRONZE, x=0.0):
        self.drum((x, 0, z - high / 2), radius, high, colour, "it", 10, bevel=0.005)

    def stone(self, at, radius, colour, high=None):
        x, y, z = at; high = high or radius * 1.3; self.tube([(x, y, z - high), (x, y, z - 0.35 * high), (x, y, z + 0.35 * high), (x, y, z + high)], [0.003, radius, radius, 0.003], colour, "it", 8)

    def blade(self, rows, thick, colour, edge, sharp=(0.34, 0.34)):
        """a flat blade: rows of (front, back), each (x, z); `sharp` is the share of the width that is ground to an edge on either side"""
        wide = max((Vector(f) - Vector(b)).length for f, b in rows); body, rim = bmesh.new(), bmesh.new(); a, c = [], []
        for f, b in rows:
            f, b = Vector(f), Vector(b); t = 0.5 * thick * min(1.0, 0.25 + 1.2 * (f - b).length / wide); inner, outer = f.lerp(b, sharp[0]), b.lerp(f, sharp[1])
            six = [(f, 0), (inner, t), (outer, t), (b, 0 if sharp[1] else t), (outer, -t), (inner, -t)]
            a.append([body.verts.new((p.x, y, p.y)) for p, y in six]); c.append([rim.verts.new((p.x, y, p.y)) for p, y in six])
        for k in range(len(rows) - 1):
            for i, bm, r in ((1, body, a), (4, body, a), (0, rim, c), (2, rim, c), (3, rim, c), (5, rim, c)):
                j = (i + 1) % 6; bm.faces.new((r[k][i], r[k][j], r[k + 1][j], r[k + 1][i]))
        for end in (0, -1): body.faces.new(a[end])
        for bm, paint in ((body, colour), (rim, edge)):
            bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5); bmesh.ops.dissolve_degenerate(bm, edges=bm.edges, dist=1e-5); bmesh.ops.recalc_face_normals(bm, faces=bm.faces); self.add(done(bm), paint, "it", 0.0001)


def straight(stations):
    return [((front, z), (-back, z)) for z, front, back in stations]


def grip(b, low, high, radius, colour, wraps=BRONZE, pommel=None):
    b.bar([(0, 0, low), (0, 0, high)], radius, colour)
    for k in range(int((high - low) / 0.07)): b.ring(low + 0.035 + 0.07 * k, radius * 1.18, 0.02, wraps)
    if pommel: b.stone((0, 0, low - 0.03), radius * 1.9, pommel, radius * 1.7)


def stone_sword():
    b = Weapon(); dice = random.Random(4); grip(b, -0.34, 0.12, 0.028, DARK, WOOD); b.block((0.12, 0.11, 0.11), (0, 0, -0.38), STONE, (0, 45, 0), 0.02); b.block((0.40, 0.12, 0.11), (0, 0, 0.17), STONE, (0, 0, 0), 0.025); b.block((0.17, 0.135, 0.135), (0, 0, 0.17), BRONZE, bevel=0.015)
    rows = [(0.2 + 1.2 * k / 11, 0.135 + dice.uniform(-0.016, 0.018), 0.135 + dice.uniform(-0.016, 0.018)) for k in range(11)] + [(1.44, 0.07, 0.02), (1.5, 0.03, 0.005)]
    b.blade(straight(rows), 0.085, (0.28, 0.29, 0.31), (0.60, 0.60, 0.56), (0.22, 0.22))
    for z, high in ((0.46, 0.13), (0.68, 0.10), (0.87, 0.13), (1.08, 0.08)): b.block((0.034, 0.1, high), (0, 0, z), EMBER, (0, 12 if z > 0.6 else -10, 0), 0.006)
    for x, y, z in ((0.09, 0.03, 0.26), (-0.1, -0.03, 0.31), (0.1, -0.03, 0.42), (-0.15, 0.02, 0.2)): b.block((0.07, 0.06, 0.06), (x, y, z), MOSS, (20, 30, 40), 0.02)
    return b, STICK


def blood_axe():
    b = Weapon(); b.bar([(0, 0, -0.62), (0, 0, 1.0)], 0.026, WOOD); grip(b, -0.18, 0.12, 0.031, DARK, CLOTH); b.ring(-0.6, 0.04, 0.09, IRON); b.bar([(0, 0, -0.64), (0, 0, -0.76)], [0.035, 0.004], IRON, 6); b.bar([(0, 0, 0.98), (0, 0, 1.04), (0, 0, 1.24)], [0.03, 0.05, 0.004], STEEL, 4)
    for side, r, low, high in ((1, 0.37, -64, 64), (-1, 0.27, -58, 58)):
        rows = [((side * (0.05 + r * math.cos(a)), 0.78 + 1.12 * r * math.sin(a)), (side * (0.045 + 0.10 * abs(math.sin(a)) ** 1.5), 0.78 + 0.42 * r * math.sin(a))) for a in (math.radians(low + (high - low) * k / 10) for k in range(11))]
        b.blade(rows, 0.075, IRON, (0.62, 0.62, 0.66), (0.30, 0.0))
        b.blade([((side * (0.05 + 0.70 * r * math.cos(a)), 0.78 + 0.80 * r * math.sin(a)), (side * (0.05 + 0.58 * r * math.cos(a)), 0.78 + 0.72 * r * math.sin(a))) for a in (math.radians(-44 + 8.8 * k) for k in range(11))], 0.09, BLOOD, BLOOD)
    b.block((0.12, 0.1, 0.24), (0, 0, 0.78), IRON, bevel=0.02); b.stone((0, 0.05, 0.78), 0.045, BLOOD); b.stone((0, -0.05, 0.78), 0.045, BLOOD); b.ring(0.92, 0.045, 0.05); b.ring(0.63, 0.045, 0.05)
    for x, turn, long in ((0.03, 14, 0.34), (-0.03, -16, 0.28)): b.block((0.055, 0.014, long), (x + 0.004 * turn, 0, 0.6 - long / 2), CLOTH, (0, -turn, 0), 0.004)
    return b, STICK


def rift_blade():
    b = Weapon(); grip(b, -0.11, 0.08, 0.022, DARK, (0.30, 0.03, 0.20), RIFT); b.blade([((0.13, 0.05), (0.03, 0.09)), ((0.03, 0.12), (-0.03, 0.12)), ((-0.03, 0.09), (-0.13, 0.05))], 0.04, IRON, STEEL)
    b.blade([((x + w, z), (x - w, z)) for z, x, w in ((0.1, 0.0, 0.035), (0.18, 0.025, 0.055), (0.27, -0.02, 0.05), (0.36, 0.028, 0.055), (0.45, -0.012, 0.045), (0.54, 0.02, 0.036), (0.70, 0.0, 0.003))], 0.035, (0.09, 0.015, 0.12), RIFT, (0.36, 0.36)); return b, STICK


def tide_blade():
    b = Weapon(); grip(b, -0.11, 0.07, 0.022, (0.03, 0.09, 0.16), (0.45, 0.62, 0.62), IVORY)
    for k in range(5): a = math.radians(-60 + 30 * k); b.bar([(0, 0, 0.07), (0.115 * math.sin(a), 0, 0.075 + 0.075 * math.cos(a))], [0.018, 0.022], IVORY, 6, bevel=0.003)
    rows = []
    for k in range(9): t = k / 8; x, z, w = 0.17 * t * t - 0.02 * math.sin(math.pi * t), 0.1 + 0.55 * t - 0.03 * t * t, 0.058 * (1 - t ** 2.2) + 0.002; rows.append(((x - w, z + 0.3 * w), (x + w, z - 0.3 * w)))
    b.blade(rows, 0.036, (0.03, 0.22, 0.30), SEA, (0.18, 0.42)); return b, STICK


def sun_sword():
    b = Weapon(); grip(b, -0.2, 0.09, 0.024, IVORY, GOLD, SUN); b.bar([(-0.21, 0, 0.17), (-0.12, 0, 0.12), (0, 0, 0.13), (0.12, 0, 0.12), (0.21, 0, 0.17)], [0.012, 0.027, 0.036, 0.027, 0.012], GOLD); b.bar([(0, -0.045, 0.15), (0, 0.045, 0.15)], 0.075, GOLD, 14, bevel=0.01); b.bar([(0, -0.06, 0.15), (0, 0.06, 0.15)], 0.042, SUN, 10)
    for k in range(8): a = math.tau * (k + 0.5) / 8; b.bar([(0.07 * math.cos(a), 0, 0.15 + 0.07 * math.sin(a)), (0.13 * math.cos(a), 0, 0.15 + 0.13 * math.sin(a))], [0.022, 0.003], GOLD, 5)
    b.blade(straight([(0.2, 0.06, 0.06), (0.3, 0.075, 0.075), (0.6, 0.066, 0.066), (0.95, 0.07, 0.07), (1.1, 0.055, 0.055), (1.26, 0.002, 0.002)]), 0.05, (0.72, 0.50, 0.16), (1.0, 0.90, 0.62), (0.30, 0.30)); b.block((0.024, 0.062, 0.72), (0, 0, 0.62), SUN, bevel=0.006); return b, STICK


def sun_shield():
    b = Weapon(); disc = lambda low, high, r, top, colour, sides=20: b.drum((0, 0, low), r, high - low, colour, "it", sides, top, 0.008); disc(-0.03, 0.02, 0.36, 0.38, GOLD); disc(0.02, 0.045, 0.335, 0.31, IVORY); disc(0.045, 0.075, 0.15, 0.12, GOLD, 14); disc(0.07, 0.11, 0.09, 0.05, SUN, 12)
    for k in range(12): a = math.tau * k / 12; long = 0.29 if k % 2 == 0 else 0.23; b.bar([(0.13 * math.cos(a), 0.13 * math.sin(a), 0.05), (long * math.cos(a), long * math.sin(a), 0.045)], [0.034, 0.003], GOLD, 4)
    for k in range(12): a = math.tau * (k + 0.5) / 12; b.stone((0.355 * math.cos(a), 0.355 * math.sin(a), 0.025), 0.018, BRONZE)
    return b, SHIELD


def void_scythe():
    b = Weapon(); b.bar([(0.03, 0, -0.95), (0.05, 0, -0.55), (0.0, 0, 0.0), (-0.03, 0, 0.5), (0.0, 0, 1.0), (0.02, 0, 1.12)], [0.02, 0.025, 0.027, 0.027, 0.027, 0.02], (0.07, 0.04, 0.09)); grip(b, -0.12, 0.12, 0.031, DARK, (0.20, 0.10, 0.30)); b.bar([(0.03, 0, -0.93), (0.02, 0, -1.08)], [0.035, 0.004], IRON, 5)
    rows = []
    for k in range(13): a = math.radians(104 - 112 * k / 12); t = k / 12; back = Vector((0.13 + 0.68 * math.cos(a), 0.40 + 0.66 * math.sin(a))); rows.append((tuple(back + (Vector((0.13, 0.36)) - back).normalized() * 0.2 * (1 - t ** 1.8)), tuple(back)))
    b.blade(rows, 0.05, (0.10, 0.08, 0.15), VOID, (0.30, 0.0)); b.block((0.13, 0.1, 0.2), (0, 0, 0.99), IRON, (0, -8, 0), 0.025); b.stone((0, 0.05, 0.99), 0.045, VOID); b.stone((0, -0.05, 0.99), 0.045, VOID)
    for x, z, dx, dz in ((-0.06, 1.05, -0.17, 0.09), (-0.06, 0.95, -0.15, 0.0), (0.02, 1.09, -0.03, 0.2)): b.bar([(x, 0, z), (x + 0.6 * dx, 0, z + 0.75 * dz), (x + dx, 0, z + dz)], [0.028, 0.02, 0.003], BONE, 6)
    return b, STICK


def storm_rod():
    b = Weapon(); b.bar([(0, 0, -0.95), (0, 0, 0.8)], 0.023, (0.16, 0.06, 0.20)); grip(b, -0.12, 0.12, 0.028, DARK, GOLD); b.ring(-0.93, 0.034, 0.08); b.ring(0.3, 0.032, 0.03); b.ring(0.52, 0.04, 0.05, GOLD)
    turns = 5; b.bar([(0.047 * math.cos(math.tau * k / 9), 0.047 * math.sin(math.tau * k / 9), 0.56 + 0.2 * k / (9 * turns)) for k in range(9 * turns + 1)], 0.0125, (0.72, 0.30, 0.10), 5)
    b.ring(0.79, 0.055, 0.05, GOLD); b.stone((0, 0, 1.03), 0.085, STORM, 0.1)
    for k in range(3): a = math.tau * k / 3; c, s = math.cos(a), math.sin(a); b.bar([(0.03 * c, 0.03 * s, 0.8), (0.15 * c, 0.15 * s, 0.92), (0.155 * c, 0.155 * s, 1.08), (0.07 * c, 0.07 * s, 1.28)], [0.024, 0.024, 0.02, 0.004], GOLD, 6, bevel=0.003)
    return b, STICK


def chant_staff():
    b = Weapon(); b.bar([(0, 0, -0.95), (0.015, 0, -0.3), (-0.01, 0, 0.4), (0, 0, 1.0)], 0.025, WOOD); b.ring(0.2, 0.035, 0.05, IRON); b.ring(-0.9, 0.035, 0.07, IRON); b.bar([(-0.24, 0, 0.84), (0.24, 0, 0.84)], 0.018, IRON, 6)
    b.blade([((0.2, 0.83), (-0.2, 0.83)), ((0.21, 0.6), (-0.2, 0.6)), ((0.19, 0.36), (-0.19, 0.36)), ((0.17, 0.18), (0.06, 0.18))], 0.024, CLOTH, (0.50, 0.05, 0.02), (0.12, 0.12)); b.blade([((-0.06, 0.37), (-0.19, 0.37)), ((-0.1, 0.2), (-0.17, 0.2))], 0.022, CLOTH, (0.50, 0.05, 0.02), (0.2, 0.2)); b.stone((0, -0.012, 0.6), 0.07, EMBER, 0.1); b.stone((0, 0.012, 0.6), 0.07, EMBER, 0.1)
    b.ring(1.0, 0.06, 0.09, IRON); b.stone((0, 0, 1.12), 0.075, EMBER, 0.1)
    for s in (1, -1): b.bar([(0.04 * s, 0, 1.02), (0.17 * s, 0, 1.08), (0.22 * s, 0, 1.24), (0.13 * s, 0, 1.42)], [0.036, 0.034, 0.024, 0.003], BONE, 7)
    return b, STICK


def crown_staff():
    b = Weapon(); b.bar([(0, 0, -0.95), (0, 0, 0.9)], 0.026, (0.12, 0.07, 0.04)); grip(b, -0.12, 0.12, 0.031, DARK, GOLD); [b.ring(z, 0.038, 0.05, GOLD) for z in (-0.92, -0.4, 0.45, 0.8)]; b.stone((0, 0, 1.16), 0.11, EMBER, 0.13)
    b.bar([(0.21 * math.cos(math.tau * k / 24), 0, 1.16 + 0.21 * math.sin(math.tau * k / 24)) for k in range(25)], 0.024, GOLD, 6)
    for k in range(12): a = math.tau * k / 12; long = 0.4 if k % 2 == 0 else 0.31; b.bar([(0.21 * math.cos(a), 0, 1.16 + 0.21 * math.sin(a)), (long * math.cos(a), 0, 1.16 + long * math.sin(a))], [0.03, 0.003], GOLD, 5)
    return b, STICK


def bone_sword():
    b = Weapon(); grip(b, -0.12, 0.09, 0.023, DARK, BONE, BONE); b.bar([(-0.15, 0, 0.13), (0, 0, 0.1), (0.15, 0, 0.13)], [0.026, 0.02, 0.026], BONE, 7)
    b.blade(straight([(0.12, 0.045, 0.045), (0.25, 0.07, 0.05), (0.3, 0.055, 0.05), (0.46, 0.08, 0.05), (0.52, 0.06, 0.05), (0.68, 0.078, 0.045), (0.74, 0.058, 0.04), (0.95, 0.004, 0.02)]), 0.045, BONE, (0.86, 0.82, 0.68), (0.3, 0.2)); b.block((0.02, 0.056, 0.4), (0, 0, 0.42), SPIRIT, (0, 3, 0), 0.004); return b, STICK


def iron_maul():
    b = Weapon(); b.bar([(0, 0, -0.55), (0, 0, 0.72)], 0.032, IRON); grip(b, -0.2, 0.12, 0.037, DARK, BRONZE); b.ring(-0.53, 0.05, 0.1); b.block((0.60, 0.27, 0.29), (0, 0, 0.78), (0.17, 0.17, 0.20), bevel=0.035)
    for x in (-0.26, 0.26): b.block((0.1, 0.32, 0.34), (x, 0, 0.78), IRON, bevel=0.025)
    b.block((0.2, 0.29, 0.13), (0, 0, 0.78), EMBER, bevel=0.01); b.block((0.06, 0.31, 0.31), (0, 0, 0.78), BRONZE, bevel=0.012); b.bar([(0, 0, 0.92), (0, 0, 1.06)], [0.05, 0.005], IRON, 5); return b, STICK


def crossbow(wood, metal, trim, shine):
    """barrel along +Z, upwards +X, the fist around the grip below"""
    b = Weapon(); up = 0.09; b.block((0.062, 0.056, 0.62), (up, 0, 0.05), wood); b.block((0.13, 0.05, 0.17), (up - 0.035, 0, -0.32), wood, (0, 10, 0), 0.02); b.block((0.02, 0.03, 0.5), (up + 0.04, 0, 0.1), metal, bevel=0.004); b.bar([(up - 0.02, 0, -0.01), (-0.07, 0, -0.045)], [0.028, 0.024], wood, 7); b.block((0.075, 0.07, 0.05), (up, 0, -0.18), trim); b.block((0.08, 0.075, 0.07), (up, 0, 0.31), trim)
    for s in (1, -1):
        limb = [(up + 0.02, 0, 0.36), (up + 0.02, 0.18 * s, 0.36), (up + 0.02, 0.35 * s, 0.29), (up + 0.02, 0.46 * s, 0.17)]; b.bar(limb, [0.038, 0.034, 0.027, 0.012], metal, 6, bevel=0.004); b.bar(limb[1:3], [0.041, 0.033], trim, 6); b.bar([limb[3], (up + 0.045, 0, 0.0)], 0.008, IVORY, 4)
    b.bar([(up + 0.06, 0, 0.0), (up + 0.06, 0, 0.5)], 0.011, IVORY, 6); b.bar([(up + 0.06, 0, 0.46), (up + 0.06, 0, 0.5), (up + 0.06, 0, 0.64)], [0.012, 0.04, 0.003], shine, 4); return b, up


def ember_crossbow():
    b, up = crossbow((0.10, 0.045, 0.03), IRON, BRONZE, EMBER); b.stone((up + 0.03, 0, 0.375), 0.05, EMBER)
    for s in (1, -1): b.bar([(up, 0.05 * s, 0.33), (up + 0.06, 0.1 * s, 0.45), (up + 0.04, 0.055 * s, 0.58)], [0.022, 0.018, 0.003], IRON, 6); b.block((0.02, 0.066, 0.05), (up, 0, 0.02 + 0.09 * s), EMBER, bevel=0.003)
    return b, BOW


def gear_crossbow():
    b, up = crossbow((0.24, 0.13, 0.05), STEEL, BRONZE, LEAF)
    for s in (1, -1):
        b.bar([(up, 0.03 * s, 0.09), (up, 0.055 * s, 0.09)], 0.085, GOLD, 16, bevel=0.004); b.bar([(up, 0.03 * s, 0.09), (up, 0.066 * s, 0.09)], 0.03, IRON, 8)
        for k in range(8): b.block((0.034, 0.024, 0.034), (up + 0.095 * math.cos(math.tau * k / 8), 0.043 * s, 0.09 + 0.095 * math.sin(math.tau * k / 8)), GOLD, (0, -45 * k, 0), 0.004)
    b.bar([(up - 0.035, 0, 0.22), (up - 0.14, 0, 0.22)], 0.04, LEAF, 8); b.ring(0.22, 0.02, 0.09, BRONZE, up - 0.09); return b, BOW


ALL = {f.__name__: f for f in (stone_sword, blood_axe, rift_blade, tide_blade, sun_sword, sun_shield, void_scythe, storm_rod, chant_staff, crown_staff, bone_sword, iron_maul, ember_crossbow, gear_crossbow)}
ALL.update({f.__name__ + "_left": lambda f=f: (f()[0], OTHER) for f in (rift_blade, tide_blade)})

if __name__ == "__main__":
    out, *names = sys.argv[sys.argv.index("--") + 1:]
    for name in names or ALL:
        bpy.ops.wm.read_factory_settings(use_empty=True); props.PAINTS.clear(); weapon, way = ALL[name](); ob = one(weapon, name, out); ob.vertex_groups.clear(); ob.matrix_world = way
        bpy.ops.object.select_all(action="DESELECT"); ob.select_set(True); bpy.ops.export_scene.gltf(filepath=f"{out}/{name}.glb", use_selection=True, export_format="GLB", export_materials="NONE", export_yup=False); print("WEAPON", name, len(ob.data.polygons), "faces")
