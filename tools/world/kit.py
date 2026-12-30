"""Building kit of the battlefields (runs inside Blender).

Metres, Z up. The lane runs along X: the gate stands at the left, the enemy comes from the right.
Y points away from the viewer, so the game's z is -Y. See camera.py for the fixed view.
"""
import math
import random

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector, noise
from mathutils.geometry import tessellate_polygon

TAU = math.tau
LAMPS = []  # x, y, z, kind ("fire", "lamp", "glow"), colour: everything that lights its surroundings

# name: colour (linear), roughness, light it gives off
PALETTE = {
    "stone": ((0.30, 0.27, 0.235), 0.85, 0), "stone_dark": ((0.13, 0.12, 0.115), 0.85, 0), "stone_pale": ((0.46, 0.42, 0.36), 0.8, 0),
    "paving": ((0.235, 0.205, 0.17), 0.9, 0), "paving_dark": ((0.12, 0.11, 0.105), 0.85, 0), "rock": ((0.20, 0.175, 0.155), 0.95, 0),
    "basalt": ((0.045, 0.043, 0.05), 0.75, 0), "earth": ((0.17, 0.115, 0.07), 0.95, 0), "sand": ((0.42, 0.33, 0.21), 0.95, 0),
    "grass": ((0.12, 0.13, 0.04), 0.95, 0), "moss": ((0.09, 0.13, 0.035), 0.95, 0), "snow": ((0.72, 0.77, 0.84), 0.7, 0), "ice": ((0.22, 0.42, 0.55), 0.15, 0),
    "wood": ((0.17, 0.095, 0.05), 0.75, 0), "wood_dark": ((0.075, 0.043, 0.026), 0.8, 0), "wood_grey": ((0.20, 0.17, 0.14), 0.85, 0), "bark": ((0.085, 0.06, 0.045), 0.95, 0),
    "iron": ((0.055, 0.056, 0.062), 0.45, 0), "steel": ((0.30, 0.31, 0.33), 0.35, 0), "bronze": ((0.42, 0.22, 0.07), 0.4, 0), "gold": ((0.72, 0.43, 0.10), 0.35, 0),
    "cloth_red": ((0.42, 0.022, 0.025), 0.85, 0), "cloth_gold": ((0.62, 0.36, 0.06), 0.85, 0), "cloth_blue": ((0.03, 0.09, 0.25), 0.85, 0), "cloth_pale": ((0.55, 0.47, 0.35), 0.9, 0), "cloth_dark": ((0.05, 0.035, 0.045), 0.9, 0),
    "leaf": ((0.055, 0.12, 0.03), 0.8, 0), "leaf_dark": ((0.022, 0.06, 0.03), 0.8, 0), "leaf_gold": ((0.62, 0.30, 0.03), 0.8, 0), "leaf_rust": ((0.38, 0.10, 0.02), 0.8, 0), "leaf_violet": ((0.16, 0.05, 0.24), 0.8, 0),
    "bone": ((0.60, 0.53, 0.40), 0.7, 0), "roof": ((0.20, 0.055, 0.04), 0.75, 0), "roof_blue": ((0.055, 0.085, 0.14), 0.75, 0), "rope": ((0.33, 0.24, 0.13), 0.95, 0), "straw": ((0.45, 0.32, 0.12), 0.95, 0),
    "fire": ((1.0, 0.36, 0.05), 0.6, 14), "ember": ((1.0, 0.13, 0.012), 0.6, 3), "lamp": ((1.0, 0.62, 0.22), 0.6, 8), "lava": ((1.0, 0.16, 0.015), 0.5, 4),
    "tide": ((0.012, 0.23, 0.27), 0.12, 0.55), "crystal": ((0.05, 0.34, 0.55), 0.2, 0.7), "plague": ((0.13, 0.30, 0.025), 0.35, 0.6), "rift": ((0.55, 0.16, 1.0), 0.4, 7), "shard": ((0.33, 0.12, 0.62), 0.2, 0.9),
    "soot": ((0.02, 0.018, 0.018), 0.95, 0), "blood": ((0.12, 0.012, 0.010), 0.5, 0),
    # the sea fort
    "shell": ((0.50, 0.44, 0.35), 0.8, 0), "shell_pale": ((0.64, 0.59, 0.50), 0.75, 0), "sea_paving": ((0.33, 0.29, 0.23), 0.85, 0), "wet": ((0.085, 0.10, 0.10), 0.35, 0), "weed": ((0.035, 0.075, 0.02), 0.6, 0), "foam": ((0.80, 0.86, 0.87), 0.8, 0),
    "roof_teal": ((0.03, 0.19, 0.20), 0.55, 0), "verdigris": ((0.10, 0.36, 0.29), 0.5, 0), "cloth_white": ((0.66, 0.64, 0.60), 0.9, 0),
    # the foundry
    "ash_paving": ((0.225, 0.205, 0.198), 0.85, 0), "ash_pale": ((0.27, 0.245, 0.235), 0.85, 0), "clinker": ((0.085, 0.074, 0.074), 0.85, 0), "brick_red": ((0.20, 0.062, 0.038), 0.85, 0), "copper": ((0.45, 0.16, 0.065), 0.4, 0), "cloth_orange": ((0.62, 0.17, 0.015), 0.85, 0), "cloth_black": ((0.028, 0.024, 0.026), 0.9, 0),
    # the frozen bridge
    "frost": ((0.21, 0.245, 0.30), 0.85, 0), "frost_pale": ((0.42, 0.47, 0.54), 0.8, 0), "frost_paving": ((0.29, 0.325, 0.38), 0.8, 0), "roof_night": ((0.035, 0.06, 0.12), 0.7, 0), "cloth_amber": ((0.66, 0.26, 0.025), 0.85, 0), "leaf_spruce": ((0.02, 0.07, 0.055), 0.8, 0),
    # the cloister
    "marble": ((0.56, 0.54, 0.46), 0.7, 0), "marble_old": ((0.34, 0.35, 0.28), 0.8, 0), "marble_paving": ((0.33, 0.32, 0.25), 0.85, 0), "roof_copper": ((0.10, 0.28, 0.20), 0.6, 0), "cloth_green": ((0.025, 0.17, 0.065), 0.85, 0), "petal": ((0.80, 0.28, 0.40), 0.8, 0), "petal_pale": ((0.86, 0.50, 0.56), 0.8, 0), "leaf_spring": ((0.17, 0.27, 0.035), 0.8, 0), "pond": ((0.02, 0.10, 0.075), 0.08, 0),
    # the citadel
    "slate": ((0.085, 0.085, 0.125), 0.7, 0), "slate_pale": ((0.22, 0.215, 0.29), 0.7, 0), "night_paving": ((0.25, 0.235, 0.32), 0.8, 0), "rift_water": ((0.30, 0.10, 0.85), 0.2, 1.8), "amethyst": ((0.40, 0.10, 0.90), 0.2, 1.0), "silver": ((0.46, 0.48, 0.56), 0.35, 0), "roof_violet": ((0.06, 0.035, 0.115), 0.6, 0), "cloth_violet": ((0.17, 0.035, 0.32), 0.85, 0),
}
SNOW = [0.0]  # how much of everything that faces up lies under snow
# courses and joints are real structure that the painter follows: width, height, joint in metres
COURSES = {"block": (0.95, 0.42, 0.022), "brick": (0.5, 0.24, 0.016), "plank": (2.6, 0.24, 0.014), "tile": (0.34, 0.30, 0.02)}
CELLS = {"cobble": (2.1, 0.045, 0.55), "flag": (1.15, 0.022, 0.42), "slab": (0.62, 0.022, 0.8)}  # stones per metre, joint, how dark a joint is


def material(name):
    """"stone.block" is the colour of stone laid in block courses"""
    m = bpy.data.materials.get(name)
    if m: return m
    m = bpy.data.materials.new(name); m.use_nodes = True; nt = m.node_tree; link = nt.links.new; bsdf = nt.nodes["Principled BSDF"]
    base, _, pattern = name.partition("."); colour, rough, light = PALETTE[base]; bsdf.inputs["Roughness"].default_value = rough
    if light: bsdf.inputs["Emission Color"].default_value = (*colour, 1); bsdf.inputs["Emission Strength"].default_value = light
    node = lambda kind, **k: (lambda n: ([setattr(n, a, v) for a, v in k.items()], n)[1])(nt.nodes.new("ShaderNode" + kind)); at = node("NewGeometry").outputs["Position"]

    def spread(value, lo, hi, a, b):
        r = node("MapRange"); r.inputs["From Min"].default_value, r.inputs["From Max"].default_value, r.inputs["To Min"].default_value, r.inputs["To Max"].default_value = lo, hi, a, b; link(value, r.inputs["Value"]); return r.outputs["Result"]

    def times(a, b):
        n = node("Math", operation="MULTIPLY"); link(a, n.inputs[0]); link(b, n.inputs[1]); return n.outputs[0]
    big = node("TexNoise"); big.inputs["Scale"].default_value, big.inputs["Detail"].default_value = 0.55, 3; link(at, big.inputs["Vector"]); small = node("TexNoise"); small.inputs["Scale"].default_value, small.inputs["Detail"].default_value = 3.2, 6; link(at, small.inputs["Vector"])
    tone = times(spread(big.outputs["Fac"], .3, .7, .82, 1.18), spread(small.outputs["Fac"], .3, .7, .84, 1.16)); relief = small.outputs["Fac"]; scale = node("VectorMath", operation="SCALE")
    if pattern in COURSES:
        w, h, joint = COURSES[pattern]; brick = node("TexBrick", offset=.5); brick.inputs["Scale"].default_value = 1; brick.inputs["Brick Width"].default_value, brick.inputs["Row Height"].default_value, brick.inputs["Mortar Size"].default_value = w, h, joint
        for k, f in (("Color1", 1.16), ("Color2", .80), ("Mortar", .30)): brick.inputs[k].default_value = (*[c * f for c in colour], 1)
        sep, comb, add = node("SeparateXYZ"), node("CombineXYZ"), node("Math", operation="ADD"); link(at, sep.inputs[0]); link(sep.outputs[0], add.inputs[0]); link(sep.outputs[1], add.inputs[1]); link(add.outputs[0], comb.inputs[0]); link(sep.outputs[2], comb.inputs[1])
        link(comb.outputs[0], brick.inputs["Vector"]); link(brick.outputs["Color"], scale.inputs[0]); flat = node("Math", operation="SUBTRACT"); flat.inputs[0].default_value = 1; link(brick.outputs["Fac"], flat.inputs[1]); relief = flat.outputs[0]
    elif pattern in CELLS:
        k, joint, dark = CELLS[pattern]; bend = node("VectorMath", operation="ADD"); wob = node("TexNoise"); wob.inputs["Scale"].default_value = .8; link(at, wob.inputs["Vector"]); link(at, bend.inputs[0]); soft = node("VectorMath", operation="SCALE"); soft.inputs["Scale"].default_value = .35; link(wob.outputs["Color"], soft.inputs[0]); link(soft.outputs[0], bend.inputs[1])
        cell, edge = node("TexVoronoi", voronoi_dimensions="2D"), node("TexVoronoi", voronoi_dimensions="2D", feature="DISTANCE_TO_EDGE")
        for v in (cell, edge): v.inputs["Scale"].default_value = k; link(bend.outputs[0], v.inputs["Vector"])
        hue = node("SeparateColor"); link(cell.outputs["Color"], hue.inputs[0]); gap = spread(edge.outputs["Distance"], joint * .4, joint * 1.6, 1 - dark, 1); tone = times(times(tone, spread(hue.outputs[0], 0, 1, .86, 1.14)), gap); relief = gap; scale.inputs[0].default_value = colour
    else: scale.inputs[0].default_value = colour
    link(tone, scale.inputs["Scale"]); tint = scale.outputs[0]
    if SNOW[0] and not light and rough > .5:
        much = SNOW[0] * (.30 if pattern in CELLS else 1); up = node("SeparateXYZ"); link(node("NewGeometry").outputs["Normal"], up.inputs[0]); cover = times(spread(up.outputs[2], .45, .8, 0, 1), spread(big.outputs["Fac"], .62 - .5 * much, .72 - .5 * much, 0, 1)); rest = node("Math", operation="SUBTRACT"); rest.inputs[0].default_value = 1; link(cover, rest.inputs[1])
        bare, white, both = node("VectorMath", operation="SCALE"), node("VectorMath", operation="SCALE"), node("VectorMath", operation="ADD"); link(tint, bare.inputs[0]); link(rest.outputs[0], bare.inputs["Scale"]); white.inputs[0].default_value = PALETTE["snow"][0]; link(cover, white.inputs["Scale"]); link(bare.outputs[0], both.inputs[0]); link(white.outputs[0], both.inputs[1]); tint = both.outputs[0]
    link(tint, bsdf.inputs["Base Color"]); bump = node("Bump"); bump.inputs["Strength"].default_value, bump.inputs["Distance"].default_value = .55, .05; link(relief, bump.inputs["Height"]); link(bump.outputs[0], bsdf.inputs["Normal"]); return m


def painted(name="land", rough=.95):
    """takes its colour from the mesh"""
    m = bpy.data.materials.get(name)
    if m: return m
    m = bpy.data.materials.new(name); m.use_nodes = True; nt = m.node_tree; b = nt.nodes["Principled BSDF"]; b.inputs["Roughness"].default_value = rough; c, g, n, u = (nt.nodes.new("ShaderNode" + k) for k in ("VertexColor", "NewGeometry", "TexNoise", "Bump")); c.layer_name = "colour"
    n.inputs["Scale"].default_value, n.inputs["Detail"].default_value = 2.2, 8; u.inputs["Strength"].default_value, u.inputs["Distance"].default_value = .5, .08; nt.links.new(g.outputs["Position"], n.inputs["Vector"]); nt.links.new(n.outputs["Fac"], u.inputs["Height"]); nt.links.new(u.outputs[0], b.inputs["Normal"]); nt.links.new(c.outputs[0], b.inputs["Base Color"]); return m


class Build:
    """Collects primitives under a stack of transforms and emits one object."""

    def __init__(self, name): self.name, self.v, self.f, self.m, self.s, self.mats, self.stack = name, [], [], [], [], [], [Matrix()]

    def at(self, x=0, y=0, z=0, rz=0.0, scale=1.0, rx=0.0, ry=0.0):
        self.stack.append(self.stack[-1] @ Matrix.Translation((x, y, z)) @ Matrix.Rotation(math.radians(rz), 4, "Z") @ Matrix.Rotation(math.radians(ry), 4, "Y") @ Matrix.Rotation(math.radians(rx), 4, "X") @ Matrix.Diagonal((scale,) * 3 + (1,))); return self

    def __enter__(self): return self

    def __exit__(self, *_): self.stack.pop()

    def add(self, verts, faces, mat, smooth=False):
        base, top = len(self.v), self.stack[-1]; self.v += [top @ Vector(p) for p in verts]
        if mat not in self.mats: self.mats.append(mat)
        slot = self.mats.index(mat)
        for f in faces: self.f.append([base + i for i in f]); self.m.append(slot); self.s.append(smooth)

    def box(self, x0, y0, z0, x1, y1, z1, mat, bevel=0.0):
        if bevel <= 0:
            v = [(x, y, z) for z in (z0, z1) for x, y in ((x0, y0), (x1, y0), (x1, y1), (x0, y1))]; self.add(v, [(3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], mat); return
        b = min(bevel, abs(x1 - x0) / 2.01, abs(y1 - y0) / 2.01, abs(z1 - z0) / 2.01); rings = [(z0, b), (z0 + b, 0), (z1 - b, 0), (z1, b)]; v = []
        for z, i in rings: v += [(x0 + i + b * (i == 0), y0 + i, z), (x1 - i - b * (i == 0), y0 + i, z), (x1 - i, y0 + i + b * (i == 0), z), (x1 - i, y1 - i - b * (i == 0), z), (x1 - i - b * (i == 0), y1 - i, z), (x0 + i + b * (i == 0), y1 - i, z), (x0 + i, y1 - i - b * (i == 0), z), (x0 + i, y0 + i + b * (i == 0), z)]
        self.add(v, [tuple(reversed(range(8))), tuple(range(24, 32))] + [(r * 8 + k, r * 8 + (k + 1) % 8, r * 8 + 8 + (k + 1) % 8, r * 8 + 8 + k) for r in range(3) for k in range(8)], mat)

    def beam(self, a, b, w, h, mat):
        a, b = Vector(a), Vector(b); d = (b - a).normalized(); side = d.cross(Vector((0, 0, 1))); side = side.normalized() if side.length > 1e-4 else Vector((1, 0, 0)); up = side.cross(d).normalized(); ring = [side * w / 2 * i + up * h / 2 * j for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        self.add([a + r for r in ring] + [b + r for r in ring], [(3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], mat)

    def tube(self, points, radii, mat, n=8, caps=True):
        points = [Vector(p) for p in points]; radii = radii if hasattr(radii, "__len__") else [radii] * len(points); v, f = [], []; ref = Vector((0, 0, 1)) if abs((points[-1] - points[0]).normalized().z) < .95 else Vector((1, 0, 0))
        for i, (p, r) in enumerate(zip(points, radii)): d = (points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)]).normalized(); a = d.cross(ref).normalized(); b = a.cross(d); v += [p + (a * math.cos(k * TAU / n) + b * math.sin(k * TAU / n)) * r for k in range(n)]
        for i in range(len(points) - 1): f += [(i * n + k, i * n + (k + 1) % n, (i + 1) * n + (k + 1) % n, (i + 1) * n + k) for k in range(n)]
        if caps: f += [tuple(reversed(range(n))), tuple(range((len(points) - 1) * n, len(points) * n))]
        self.add(v, f, mat, n > 6)

    def lathe(self, profile, mat, n=20, start=0.0, sweep=TAU, smooth=True):
        """profile: (radius, z) from bottom to top"""
        full = sweep >= TAU - 1e-3; m = n if full else n + 1; v = [(r * math.cos(start + k * sweep / n), r * math.sin(start + k * sweep / n), z) for r, z in profile for k in range(m)]
        f = [(i * m + k, i * m + (k + 1) % m, (i + 1) * m + (k + 1) % m, (i + 1) * m + k) for i in range(len(profile) - 1) for k in range(n)]; f += [tuple(reversed(range(m))), tuple(range((len(profile) - 1) * m, len(profile) * m))]; self.add(v, f, mat, smooth)

    def prism(self, poly, z0, z1, top, side=None):
        n = len(poly)
        if sum(poly[i][0] * poly[(i + 1) % n][1] - poly[(i + 1) % n][0] * poly[i][1] for i in range(n)) < 0: poly = poly[::-1]
        up = lambda t: (poly[t[1]][0] - poly[t[0]][0]) * (poly[t[2]][1] - poly[t[0]][1]) - (poly[t[1]][1] - poly[t[0]][1]) * (poly[t[2]][0] - poly[t[0]][0]) > 0
        self.add([(x, y, z1) for x, y in poly], [t if up(t) else t[::-1] for t in tessellate_polygon([[Vector((x, y, 0)) for x, y in poly]])], top); self.add([(x, y, z0) for x, y in poly] + [(x, y, z1) for x, y in poly], [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)], side or top)

    def upright(self, outline, y0, y1, mat, side=None):
        """a slab standing on edge: outline in x, z"""
        with self.at(0, y1, 0, rx=90): self.prism(outline, 0, y1 - y0, mat, side)

    def boulder(self, r, mat, seed=0, squash=.8, rough=.35, detail=3, cut=7):
        """a rock with broken faces"""
        rng = random.Random(seed * 77 + 5); bm = bmesh.new(); bmesh.ops.create_icosphere(bm, subdivisions=detail, radius=1); off = Vector((seed * 7.3, seed * 3.1, seed * 1.7)); planes = []
        for _ in range(cut): d = Vector((rng.gauss(0, 1), rng.gauss(0, 1), rng.gauss(0, .8))).normalized(); planes.append((d, rng.uniform(.62, .88)))
        v = []
        for p in bm.verts:
            q = p.co * (1 + rough * noise.noise(p.co * 1.1 + off))
            for d, k in planes: q = q - d * max(q.dot(d) - k, 0)
            q = q * (1 + .06 * noise.noise(p.co * 4 + off)); v.append((q.x * r, q.y * r, q.z * r * squash))
        self.add(v, [[p.index for p in f.verts] for f in bm.faces], mat); bm.free()

    def leaf(self, p, direction, length, width, mat, droop=.2, roll=0.0):
        p, d = Vector(p), Vector(direction).normalized(); side = d.cross(Vector((math.sin(roll), math.cos(roll) * .3, 1))).normalized() * width / 2; mid, tip = p + d * length * .5, p + d * length + Vector((0, 0, -droop * length)); self.add([p, mid + side, tip, mid - side], [(0, 1, 2, 3)], mat)

    def done(self):
        me = bpy.data.meshes.new(self.name); me.from_pydata(self.v, [], self.f); me.validate()
        for n in self.mats: me.materials.append(material(n))
        me.polygons.foreach_set("material_index", self.m); me.polygons.foreach_set("use_smooth", self.s); me.update(); return place(self.name, me)


def place(name, me):
    o = bpy.data.objects.new(name, me); bpy.context.scene.collection.objects.link(o); return o


# ---------------------------------------------------------------- noise and land
def _hash(x, y, seed):
    h = (x * 374761393 + y * 668265263 + seed * 144269) & 0xffffffff; h = ((h ^ (h >> 13)) * 1274126177) & 0xffffffff; return ((h ^ (h >> 16)) & 0xffff) / 65535.0


def vnoise(x, y, seed=0):
    """value noise, -1..1"""
    x, y = np.broadcast_arrays(np.asarray(x, float), np.asarray(y, float)); i, j = np.floor(x).astype(np.int64), np.floor(y).astype(np.int64); u, v = x - i, y - j; u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
    return 2 * ((_hash(i, j, seed) * (1 - u) + _hash(i + 1, j, seed) * u) * (1 - v) + (_hash(i, j + 1, seed) * (1 - u) + _hash(i + 1, j + 1, seed) * u) * v) - 1


def fbm(x, y, seed=0, octaves=4): return sum(vnoise(np.asarray(x) * 2 ** k, np.asarray(y) * 2 ** k, seed + k * 17) * .5 ** k for k in range(octaves)) / (2 - .5 ** (octaves - 1))


def smooth(a, b, x): t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)


def mix(a, b, k): k = np.asarray(k)[..., None] if np.ndim(a) > np.ndim(k) or (np.ndim(a), np.ndim(k)) == (1, 2) else k; return a * (1 - k) + b * k   # numbers, or colours along the last axis


def land(name, x0, y0, x1, y1, height, colour, step=.25, rough=.95, keep=None):
    """a height field; height(X, Y) and colour(X, Y, Z, steepness) work on whole arrays, keep(X, Y) says where it exists"""
    X, Y = np.meshgrid(np.arange(x0, x1 + step / 2, step), np.arange(y0, y1 + step / 2, step)); Z = height(X, Y); gy, gx = np.gradient(Z, step); C = np.clip(colour(X, Y, Z, np.hypot(gx, gy)), 0, 1); h, w = X.shape; i = np.arange(h * w).reshape(h, w); F = np.stack([i[:-1, :-1], i[:-1, 1:], i[1:, 1:], i[1:, :-1]], -1).reshape(-1, 4)
    if keep is not None: F = F[(keep(X, Y)[:-1, :-1]).ravel()]
    me = bpy.data.meshes.new(name); me.from_pydata(np.stack([X, Y, Z], -1).reshape(-1, 3).tolist(), [], F.tolist()); a = me.color_attributes.new("colour", "FLOAT_COLOR", "POINT"); a.data.foreach_set("color", np.concatenate([C, np.ones(C.shape[:2] + (1,))], -1).astype(np.float32).ravel()); me.materials.append(painted(name, rough)); me.shade_smooth(); return place(name, me)


def cliff(name, line, z0, height, lean=.35, seed=0, rough=1.0, step=.35, tint=None, ledge=1.6, mat="rock"):
    """rock face along a line of (x, y) that rises to height(t, x, y); it leans away from the viewer in broken ledges"""
    P = np.array(line, float); L = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(P, axis=0).T))]); s = np.arange(0, L[-1], step); px, py = np.interp(s, L, P[:, 0]), np.interp(s, L, P[:, 1]); tx, ty = np.gradient(px), np.gradient(py); n = np.hypot(tx, ty); nx, ny = ty / n, -tx / n
    top = np.array([height(a / L[-1], x, y) for a, x, y in zip(s, px, py)]); rows = int(max(top - z0) / step) + 2; V = np.linspace(0, 1, rows)[:, None]; Z = z0 + (top - z0) * V; S = np.broadcast_to(s, Z.shape)
    shelf = (Z / ledge + .8 * vnoise(S * .3, Z * .1, seed + 3)); step_ = np.floor(shelf) + smooth(.72, 1.0, shelf - np.floor(shelf)); back = lean * step_ * ledge
    crack = np.abs(vnoise(S * .55 + .15 * Z, Z * .22, seed + 5)); out = rough * (.9 * fbm(S * .35, Z * .35, seed) + .42 * vnoise(S * 1.3, Z * 1.1, seed + 9) - .5 * smooth(.16, 0, crack)) - back
    X, Y = px + nx * out, py + ny * out; h, w = X.shape; i = np.arange(h * w).reshape(h, w); F = np.stack([i[:-1, :-1], i[:-1, 1:], i[1:, 1:], i[1:, :-1]], -1).reshape(-1, 4); C = np.array(PALETTE[mat][0]) * (1 + .22 * vnoise(S * .7, Z * 2.4, seed + 11)[..., None]) * (1 - .45 * smooth(.14, 0, crack))[..., None]
    if tint: C = np.clip(tint(X, Y, Z, C), 0, 1)
    me = bpy.data.meshes.new(name); me.from_pydata(np.stack([X, Y, Z], -1).reshape(-1, 3).tolist(), [], F.tolist()); a = me.color_attributes.new("colour", "FLOAT_COLOR", "POINT"); a.data.foreach_set("color", np.concatenate([C, np.ones(C.shape[:2] + (1,))], -1).astype(np.float32).ravel()); me.materials.append(painted("land")); return place(name, me)


# ---------------------------------------------------------------- fortress
def crenels(b, x0, x1, y0, y1, z, mat="stone.block", size=.72, gap=.52, h=.78, thick=.38, sides="xX", cap="stone_pale"):
    """merlons round a wall top; sides: x low x edge, X high x edge, y and Y likewise"""
    for side in sides:
        along = side in "xX"; a, c = (y0, y1) if along else (x0, x1); n = max(1, round((c - a + gap) / (size + gap))); pitch = (c - a + gap) / n
        for i in range(n):
            p, q = a + i * pitch, a + i * pitch + pitch - gap
            if along: x = x0 if side == "x" else x1 - thick; b.box(x, p, z, x + thick, q, z + h, mat, .05); b.box(x - .05, p - .05, z + h, x + thick + .05, q + .05, z + h + .12, cap, .04)
            else: y = y0 if side == "y" else y1 - thick; b.box(p, y, z, q, y + thick, z + h, mat, .05); b.box(p - .05, y - .05, z + h, q + .05, y + thick + .05, z + h + .12, cap, .04)


def round_tower(name, x, y, z0, z1, r, roof=None, merlons=11, mat="stone.block", slits=(), n=28, cap="stone_pale", glow="soot"):
    b = Build(name)
    with b.at(x, y):
        b.lathe([(r * 1.16, z0), (r * 1.10, z0 + .5), (r * 1.02, z0 + 1.1), (r, z0 + 1.3), (r * .985, z1 - .95), (r * 1.14, z1 - .55), (r * 1.14, z1)], mat, n)
        for k in range(18): a = k * TAU / 18; b.box(math.cos(a) * r * 1.06 - .11, math.sin(a) * r * 1.06 - .11, z1 - 1.05, math.cos(a) * r * 1.06 + .11, math.sin(a) * r * 1.06 + .11, z1 - .5, cap)
        for k in range(merlons):
            with b.at(0, 0, 0, rz=360 * k / merlons): b.box(r * .84, -.34, z1, r * 1.16, .34, z1 + .72, mat, .05); b.box(r * .80, -.39, z1 + .72, r * 1.2, .39, z1 + .86, cap, .04)
        for a, z in slits:
            with b.at(0, 0, z, rz=a): b.box(r * .9, -.09, 0, r * 1.02, .09, .8, glow); b.box(r * .97, -.24, -.12, r * 1.05, .24, 0, cap); b.box(r * .97, -.24, .8, r * 1.05, .24, .94, cap)
        if roof: h, m = roof; b.lathe([(r * 1.34, z1 + .55), (r * .98, z1 + .55 + h * .24), (r * .5, z1 + .55 + h * .62), (.05, z1 + .55 + h)], m + ".tile", n, smooth=False); b.tube([(0, 0, z1 + .5 + h), (0, 0, z1 + 1.5 + h)], .05, "iron", 6); b.boulder(.14, "gold", 1, 1, 0, 1, 0)
    b.done()


def banner(x, y, z, h=3.6, w=.9, cloth="cloth_red", trim="cloth_gold", turn=0.0, sway=.25, pole=True, seed=0, torn=0.0):
    """a long flag hanging from a crossbar"""
    b = Build("banner"); r = random.Random(seed)
    with b.at(x, y, z, rz=turn):
        if pole: b.tube([(0, 0, 0), (0, 0, h + .3)], .055, "wood_dark", 7); b.tube([(0, 0, h + .3), (0, 0, h + .65)], [.09, .01], "gold", 6)
        b.tube([(-w * .6, -.08, h), (w * .6, -.08, h)], .035, "iron", 6); rows, cols = 9, 5; L = h * .72; v, m = [], lambda i, j: i * (cols + 1) + j
        for i in range(rows + 1):
            for j in range(cols + 1): t, u = i / rows, j / cols - .5; tail = .32 * abs(u) * 2 * (i == rows) - .30 * (i == rows); v.append((u * w * (1 - .06 * t), -.10 - sway * t * t * (.5 + .5 * math.sin(t * 5 + u * 3 + seed)), h - L * t + tail * (1 + torn * r.random())))
        f = [(m(i, j), m(i + 1, j), m(i + 1, j + 1), m(i, j + 1)) for i in range(rows) for j in range(cols)]; edge = [q for k, q in enumerate(f) if k % cols in (0, cols - 1) or k < cols]; b.add(v, [q for q in f if q not in edge], cloth); b.add(v, edge, trim)
    return b.done()


def brazier(x, y, z=0.0, s=1.0, flame="fire"):
    b = Build("brazier")
    with b.at(x, y, z, scale=s):
        for k in range(3): a = k * TAU / 3 + .4; b.tube([(math.cos(a) * .42, math.sin(a) * .42, 0), (math.cos(a) * .16, math.sin(a) * .16, .55), (math.cos(a) * .36, math.sin(a) * .36, .98)], .04, "iron", 6)
        b.lathe([(.12, .72), (.34, .80), (.46, .98), (.48, 1.08), (.40, 1.06), (.05, .95)], "iron", 14)
        for k in range(7): a = k * 2.4; b.tube([(math.cos(a) * .2, math.sin(a) * .2, 1.0), (math.cos(a) * .10, math.sin(a) * .1, 1.42 + .1 * (k % 3))], [.10, .015], flame, 6)
    b.done(); LAMPS.append((x, y, z + 1.3 * s, "fire", PALETTE[flame][0]))


def torch(x, y, z, turn=0.0):
    b = Build("torch")
    with b.at(x, y, z, rz=turn): b.box(-.06, -.06, -.1, .06, .1, .12, "iron"); b.tube([(0, 0, 0), (.22, 0, .5)], .045, "wood_dark", 6); b.tube([(.22, 0, .46), (.27, 0, .62)], [.09, .11], "iron", 7); b.tube([(.27, 0, .6), (.29, 0, 1.05)], [.12, .01], "fire", 7); flame = b.stack[-1] @ Vector((.28, 0, .8))
    b.done(); LAMPS.append((*flame, "fire", PALETTE["fire"][0]))


def crate(b, x, y, z, s, turn=0.0):
    with b.at(x, y, z, rz=turn):
        b.box(-s / 2, -s / 2, 0, s / 2, s / 2, s, "wood", .02)
        for a in (-1, 1):
            for k in (-1, 1): b.box(a * s * .5 - .05, k * s * .5 - .05, -.01, a * s * .5 + .05, k * s * .5 + .05, s + .02, "wood_dark"); b.box(-s / 2 - .03, k * s * .5 - .04, (0 if a < 0 else s - .1), s / 2 + .03, k * s * .5 + .04, (.1 if a < 0 else s + .02), "wood_dark")
            b.box(a * s * .5 - .03, -s / 2, s - .1, a * s * .5 + .03, s / 2, s + .02, "wood_dark")


def barrel(b, x, y, z=0.0, s=1.0, lying=None):
    with b.at(x, y, z + (.34 * s if lying is not None else 0), rz=lying or 0, scale=s, rx=90 if lying is not None else 0):
        b.lathe([(.27, 0), (.34, .22), (.36, .45), (.34, .68), (.27, .9)], "wood", 14); [b.lathe([(r, z_), (r, z_ + .07)], "iron", 14) for r, z_ in ((.315, .1), (.368, .30), (.368, .55), (.315, .74))]


def spears(x, y, z=0.0, turn=0.0, n=6):
    b = Build("spear_rack")
    with b.at(x, y, z, rz=turn):
        for s in (-1, 1): b.beam((s * .9, -.25, 0), (s * .9, .05, 1.15), .09, .09, "wood_dark"); b.beam((s * .9, .35, 0), (s * .9, .05, 1.15), .09, .09, "wood_dark")
        b.beam((-1.05, .05, 1.12), (1.05, .05, 1.12), .09, .09, "wood")
        for i in range(n): u = -.75 + 1.5 * i / (n - 1); b.tube([(u, -.34, 0), (u + .03, .12, 2.0)], .028, "wood_grey", 6); b.tube([(u + .03, .12, 2.0), (u + .035, .15, 2.14), (u + .04, .19, 2.42)], [.028, .07, .004], "steel", 5)
    b.done()


def cart(x, y, z=0.0, turn=0.0, load="crates"):
    b = Build("cart")
    with b.at(x, y, z, rz=turn):
        b.box(-1.2, -.62, .62, 1.2, .62, .74, "wood", .02)
        for s in (-1, 1):
            b.box(-1.2, s * .62 - .04, .74, 1.2, s * .62 + .04, 1.12, "wood", .02); b.beam((1.2, s * .4, .68), (2.6, s * .3, .35), .08, .08, "wood_dark")
            with b.at(0, s * .82, .56, rx=90):
                b.lathe([(.56, -.05), (.60, 0), (.56, .05)], "wood_dark", 20); b.lathe([(.44, -.055), (.44, .055)], "soot", 20); b.lathe([(.10, -.09), (.10, .09)], "iron", 10)
                for k in range(8): a = k * TAU / 8; b.beam((0, 0, 0), (math.cos(a) * .52, math.sin(a) * .52, 0), .07, .13, "wood")
        if load == "crates": crate(b, -.6, 0, .74, .62, 8); crate(b, .2, .1, .74, .52, -12); barrel(b, .85, -.1, .74, .8)
        else:
            for k in range(14): b.tube([(-1.0, -.4 + .8 * (k % 5) / 4, .86 + .14 * (k // 5)), (1.1, -.4 + .8 * (k % 5) / 4, .88 + .14 * (k // 5))], .07, "bark", 7)
    b.done()


def tent(x, y, z=0.0, turn=0.0, w=3.0, d=3.6, h=2.3, cloth="cloth_red", trim="cloth_gold"):
    b = Build("tent")
    with b.at(x, y, z, rz=turn):
        n = 8
        for i in range(n):
            y0, y1 = -d / 2 + d * i / n, -d / 2 + d * (i + 1) / n; sag = lambda q: -.10 * math.sin(math.pi * (q + d / 2) / d); c = cloth if i % 2 == 0 else trim
            for s in (-1, 1): b.add([(0, y0, h + sag(y0)), (0, y1, h + sag(y1)), (s * w * .36, y1, h * .52), (s * w * .36, y0, h * .52), (s * w / 2, y1, 0), (s * w / 2, y0, 0)], [(0, 1, 2, 3), (3, 2, 4, 5)], c)
        b.add([(-w / 2, -d / 2, 0), (-w * .36, -d / 2, h * .52), (0, -d / 2, h), (-.12, -d / 2 - .02, 0)], [(0, 1, 2, 3)], "cloth_pale"); b.add([(w / 2, -d / 2, 0), (w * .36, -d / 2, h * .52), (0, -d / 2, h), (.55, -d / 2 - .4, 0)], [(3, 2, 1, 0)], "cloth_pale"); b.add([(-.1, -d / 2 + .3, 0), (.55, -d / 2 + .3, 0), (0, -d / 2 + .3, h * .95)], [(0, 1, 2)], "soot")
        for q in (-d / 2, d / 2): b.tube([(0, q, 0), (0, q, h + .35)], .05, "wood_dark", 6)
    b.done()


def stakes(points, z=0.0, seed=0, length=1.9, lean=(-.9, 0), mat="wood"):
    """sharpened logs pointing at the enemy or away from him"""
    b = Build("stakes"); r = random.Random(seed)
    for x, y in points: q = (x + lean[0] * r.uniform(.8, 1.2), y + lean[1] + r.uniform(-.2, .2), z + length * r.uniform(.72, .92)); b.tube([(x, y, z - .2), tuple(.75 * q[k] + .25 * (x, y, z)[k] for k in range(3)), q], [.12, .11, .01], mat, 7)
    b.done()


def rubble(x, y, z=0.0, r=1.4, n=26, seed=0, mat="stone", big=.42, name="rubble"):
    b = Build(name); g = random.Random(seed)
    for i in range(n):
        d, a = r * math.sqrt(g.random()), g.random() * TAU; s = big * (g.uniform(.3, 1.0) ** 1.4) * (1.15 - .5 * d / r); lift = max(0, (1 - d / r)) * big * 1.1
        with b.at(x + math.cos(a) * d, y + math.sin(a) * d, z + lift + s * .28, rz=g.uniform(0, 360), rx=g.uniform(-28, 28), ry=g.uniform(-28, 28)):
            if g.random() < .55: b.box(-s * .7, -s * .45, -s * .4, s * .7, s * .45, s * .4, mat, s * .09)
            else: b.boulder(s * .62, mat, seed * 31 + i, .8, .3, 2, 5)
    b.done()


def bones(x, y, z=0.0, r=1.2, n=9, seed=0):
    b = Build("bones"); g = random.Random(seed)
    for i in range(n):
        d, a, L = r * math.sqrt(g.random()), g.random() * TAU, g.uniform(.35, .8); px, py = x + math.cos(a) * d, y + math.sin(a) * d; q = g.random() * TAU; e = (math.cos(q) * L, math.sin(q) * L)
        b.tube([(px, py, z + .06), (px + e[0] * .5, py + e[1] * .5, z + .10), (px + e[0], py + e[1], z + .06)], [.065, .035, .065], "bone", 7)
    for i in range(3): d, a = r * .7, i * 2.3 + seed; b.at(x + math.cos(a) * d, y + math.sin(a) * d, z + .14, rz=g.uniform(0, 360)); b.boulder(.20, "bone", i, .85, .15, 2, 2); b.box(.10, -.10, -.14, .27, .10, -.02, "bone", .03); b.__exit__()
    b.done()


# ---------------------------------------------------------------- pieces of single places
def column(b, x, y, z, h, r=.3, mat="marble", broken=False):
    with b.at(x, y, z):
        b.box(-r * 1.55, -r * 1.55, 0, r * 1.55, r * 1.55, r * .55, mat, .03); b.lathe([(r * 1.35, r * .55), (r * 1.4, r * .8), (r * 1.08, r * 1.1)], mat, 18); top = h if broken else h - r * 1.5; b.lathe([(r * (1.0 - .05 * (k % 2)), r * 1.1 + (top - r * 1.1) * t) for k, t in ((0, 0), (0, .5), (0, 1))], mat, 18)
        for k in range(12): a = k * TAU / 12; b.box(math.cos(a) * r * .99 - .02, math.sin(a) * r * .99 - .02, r * 1.2, math.cos(a) * r * .99 + .02, math.sin(a) * r * .99 + .02, top - .05, mat)
        if not broken: b.lathe([(r * 1.0, top), (r * 1.15, top + r * .3), (r * 1.5, top + r * .9)], mat, 18); b.box(-r * 1.65, -r * 1.65, top + r * .9, r * 1.65, r * 1.65, h, mat, .03)


def arcade(name, x0, x1, y, z=0.0, h=3.0, bay=2.2, mat="marble", cap="marble_old", gone=(), roof=None, thick=.5, pointed=True, turn=0.0):
    """columns carrying arches along a line; gone: bays that have fallen"""
    b = Build(name); n = max(1, round((x1 - x0) / bay)); w = (x1 - x0) / n
    with b.at(x0, y, z, rz=turn):
        for i in range(n + 1): lost = i in gone or i - 1 in gone; column(b, i * w, 0, 0, h * (.45 + .4 * ((i * 7) % 3) / 3) if lost else h, .26, mat, lost)
        for i in range(n):
            if i in gone: continue
            k = 12; half = w / 2 - .2; mid = i * w + w / 2; rise = half * (1.25 if pointed else 1.0); arch = [(mid - half * math.cos(math.pi * q / k) , h + rise * (math.sin(math.pi * q / k) ** (.72 if pointed else 1.0))) for q in range(k + 1)]; top = h + rise + .45
            b.upright([(i * w, h), *arch, ((i + 1) * w, h), ((i + 1) * w, top), (i * w, top)], -thick / 2, thick / 2, mat); b.box(i * w - .04, -thick / 2 - .1, top, (i + 1) * w + .04, thick / 2 + .1, top + .2, cap, .03)
            if roof: b.add([(i * w - .05, -thick / 2 - .5, top + .2), ((i + 1) * w + .05, -thick / 2 - .5, top + .2), ((i + 1) * w + .05, 1.1, top + 1.3), (i * w - .05, 1.1, top + 1.3)], [(0, 1, 2, 3)], roof + ".tile")
    b.done()


def king(x, y, z=0.0, h=5.0, turn=0.0, mat="slate_pale", crown="silver", broken=False):
    """a stone king leaning on his sword; broken: from the chest down"""
    b = Build("statue"); u = h / 5.0
    with b.at(x, y, z, rz=turn, scale=u):
        b.box(-.95, -.95, 0, .95, .95, .7, mat + ".block", .06); b.box(-.8, -.8, .7, .8, .8, .85, mat, .04); b.lathe([(.66, .85), (.58, 1.3), (.46, 2.4), (.42, 2.9), (.55, 3.5)], mat, 12, smooth=False)
        for k in range(9): a = k * TAU / 9; b.tube([(math.cos(a) * .62, math.sin(a) * .62, .86), (math.cos(a) * .45, math.sin(a) * .45, 2.7)], [.09, .05], mat, 6)
        b.beam((0, -.62, .85), (0, -.62, 2.75), .16, .05, crown); b.beam((-.34, -.62, 2.35), (.34, -.62, 2.35), .10, .10, crown)
        if broken: b.at(0, 0, 3.1, rz=25); b.boulder(.5, mat, 5, .6, .4, 2, 6); b.__exit__()
        else:
            for q in (-1, 1): b.tube([(q * .58, 0, 3.55), (q * .66, -.30, 2.95), (q * .10, -.62, 2.75)], [.20, .16, .11], mat, 8); b.at(q * .50, 0, 3.55); b.boulder(.27, mat, 3, .8, .05, 2, 2); b.__exit__()
            b.lathe([(.55, 3.5), (.34, 3.78), (.15, 3.9), (.16, 4.0)], mat, 12); b.at(0, -.04, 4.22); b.boulder(.27, mat, 2, 1.15, .05, 2, 2); b.__exit__(); b.lathe([(.26, 4.36), (.30, 4.52), (.26, 4.5)], crown, 14)
            for k in range(7): a = k * TAU / 7; b.tube([(math.cos(a) * .28, math.sin(a) * .28, 4.48), (math.cos(a) * .33, math.sin(a) * .33, 4.78)], [.06, .005], crown, 4)
    b.done()


def crystals(x, y, z=0.0, n=6, h=1.6, r=.7, mat="shard", seed=0, name="crystals"):
    b = Build(name); g = random.Random(seed)
    for k in range(n): a, d = g.random() * TAU, r * math.sqrt(g.random()); s = h * g.uniform(.35, 1.0) * (1.1 - .5 * d / r); w = s * .16 + .05; b.at(x + math.cos(a) * d, y + math.sin(a) * d, z - .1, rz=g.uniform(0, 60), ry=math.cos(a) * d / r * 24, rx=-math.sin(a) * d / r * 24); b.lathe([(w * .7, 0), (w, s * .25), (w * .85, s * .72), (.005, s)], mat, 6, smooth=False); b.__exit__()
    b.done()


def hexes(name, points, r=.55, mat="basalt", seed=0):
    """broken basalt columns: points (x, y, top, bottom)"""
    b = Build(name); g = random.Random(seed)
    for x, y, top, low in points: b.at(x, y, 0, rz=g.uniform(-6, 6)); b.lathe([(r, low), (r, top - .06), (r * .9, top)], mat, 6, smooth=False); b.__exit__()
    b.done()


def gear(b, r=1.0, thick=.24, teeth=14, mat="iron", hub="bronze"):
    """lies flat in the present frame"""
    b.lathe([(r * .74, -thick / 2), (r * .92, -thick / 2), (r * .92, thick / 2), (r * .74, thick / 2)], mat, 36, smooth=False); b.lathe([(r * .24, -thick * .7), (r * .24, thick * .7), (.02, thick * .8)], hub, 16)
    for k in range(teeth): b.at(0, 0, 0, rz=360 * k / teeth); b.box(r * .88, -r * .09, -thick / 2, r * 1.06, r * .09, thick / 2, mat, .02); b.__exit__()
    for k in range(6): b.at(0, 0, 0, rz=60 * k); b.box(r * .2, -r * .06, -thick * .35, r * .8, r * .06, thick * .35, mat); b.__exit__()


def chain(b, a, c, sag=.6, mat="iron", link=.22):
    a, c = Vector(a), Vector(c); n = max(3, int((c - a).length / link)); at = lambda t: a + (c - a) * t - Vector((0, 0, sag * 4 * t * (1 - t)))
    for k in range(n): p, q = at(k / n), at((k + 1) / n); b.beam(p, q, *((.10, .045) if k % 2 else (.045, .10)), mat)


def wreck(x, y, z, turn=0.0, L=9.0, w=3.0, tilt=12.0):
    """half a ship: ribs, some planking, a broken mast"""
    b = Build("wreck"); half = lambda t: w / 2 * (1 - abs(t) ** 2.6) + .06; keel = lambda t: .9 * abs(t) ** 3
    with b.at(x, y, z, rz=turn, rx=tilt):
        b.tube([(L / 2 * t, 0, keel(t)) for t in np.linspace(-1, 1, 11)], .14, "wood_dark", 7)
        for i in range(15):
            t = -.93 + 1.86 * i / 14; high = 2.1 if i % 4 else 1.4
            for s in (-1, 1):
                if s > 0 and i in (3, 4, 9): continue
                b.tube([(L / 2 * t, s * half(t) * math.sin(q), keel(t) + high * (1 - math.cos(q))) for q in np.linspace(0, math.pi / 2, 6)], .085, "wood_grey", 6)
        for k in range(9):
            q0, q1 = .28 + .13 * k, .28 + .13 * k + .115
            for s in (-1, 1):
                for i in range(12):
                    if (i * 5 + k * 3 + (s > 0) * 4) % 7 < (3 if s > 0 else 1) + (k > 6): continue
                    t0, t1 = -.95 + 1.9 * i / 12, -.95 + 1.9 * (i + 1) / 12; p = lambda t, q: (L / 2 * t, s * (half(t) + .07) * math.sin(q), keel(t) + 2.0 * (1 - math.cos(q))); b.add([p(t0, q0), p(t1, q0), p(t1, q1), p(t0, q1)], [(0, 1, 2, 3) if s < 0 else (3, 2, 1, 0)], "wood" if (i + k) % 3 else "wood_grey")
        b.tube([(-.4, 0, .3), (.3, .2, 3.2), (.5, .3, 4.0)], [.17, .13, .04], "wood_dark", 8); b.beam((-1.1, .1, 3.0), (1.6, .3, 3.1), .10, .10, "wood_dark")
    b.done()


def boat(x, y, z, turn=0.0, L=3.2, w=1.15, paint="cloth_blue"):
    b = Build("boat"); n = 10; half = lambda t: w / 2 * (1 - max(t, 0) ** 2.4) * (1 - .35 * max(-t, 0) ** 3)
    with b.at(x, y, z, rz=turn):
        rows = [[(L / 2 * t, s * half(t) * k, .55 * k ** 2.2 + .16 * abs(t) ** 2) for k in (1, .8, .45, 0)] + [(L / 2 * t, -s * half(t) * k, .55 * k ** 2.2 + .16 * abs(t) ** 2) for k in (.45, .8, 1)] for t in np.linspace(-1, 1, n + 1) for s in (1,)]; v = [p for row in rows for p in row]
        b.add(v, [(i * 7 + j, i * 7 + j + 1, i * 7 + j + 8, i * 7 + j + 7) for i in range(n) for j in range(6)], "wood"); b.add([(px, py * 1.04, pz - .03) for px, py, pz in v], [(i * 7 + j + 7, i * 7 + j + 8, i * 7 + j + 1, i * 7 + j) for i in range(n) for j in range(6)], paint)
        for s in (0, 6): b.tube([rows[i][s] for i in range(n + 1)], .05, "wood_dark", 6)
        for t in (-.45, .15): b.box(L / 2 * t - .13, -half(t) * .92, .34, L / 2 * t + .13, half(t) * .92, .40, "wood_grey")
        b.tube([(-.9, .75, .5), (1.2, -.1, .62)], .035, "wood_grey", 6)
    b.done()


def furnace(x, y, z=0.0, turn=0.0, w=2.6, h=4.2, mat="brick_red.brick", seed=0):
    """a great brick oven with a glowing mouth and a chimney"""
    b = Build("furnace")
    with b.at(x, y, z, rz=turn):
        b.box(-w / 2, -.9, -.4, w / 2, 1.4, h * .55, mat, .05); b.box(-w / 2 - .1, -1.0, h * .55, w / 2 + .1, 1.5, h * .55 + .22, "clinker", .04); b.lathe([(.95, h * .55 + .2), (.62, h * .8), (.55, h * 1.35), (.70, h * 1.4), (.70, h * 1.48)], mat, 14)
        n = 12; arch = lambda r: [(-r * math.cos(math.pi * k / n), .55 + r * math.sin(math.pi * k / n)) for k in range(n + 1)]; b.upright([(-.72, 0), *arch(.72), (.72, 0)], -.96, -.90, "lava"); b.upright([(-.40, 0), *arch(.40), (.40, 0)], -.985, -.95, "lamp")
        for k in range(9): a = math.pi * k / 8; b.at(-.88 * math.cos(a), -.98, .55 + .88 * math.sin(a), ry=-math.degrees(math.pi / 2 - a)); b.box(-.13, -.12, -.16, .13, .14, .16, "ash_pale", .03); b.__exit__()
        for q in (-1, 1): b.box(q * w / 2 - .14, -1.04, -.1, q * w / 2 + .14, -.8, h * .55, "iron", .02); b.box(-w / 2, -1.03, h * .40 + q * .3, w / 2, -.92, h * .40 + q * .3 + .1, "iron")
    b.done(); a = math.radians(turn); LAMPS.append((x + math.sin(a) * 1.9, y - math.cos(a) * 1.9, z + 1.0, "glow", (1.0, .34, .07)))


def icicles(x0, x1, y, z, n=40, length=.8, seed=0):
    b = Build("icicles"); g = random.Random(seed)
    for k in range(n): x = x0 + (x1 - x0) * g.random(); q = length * (.25 + .75 * g.random() ** 2); b.tube([(x, y, z), (x, y, z - q * .5), (x, y, z - q)], [.05 + .05 * q, .035 + .03 * q, .003], "ice", 6)
    b.done()


def lantern(x, y, z, metal="iron", s=1.0):
    b = Build("lantern")
    with b.at(x, y, z, scale=s):
        b.box(-.16, -.16, 0, .16, .16, .06, metal, .02); b.box(-.11, -.11, .06, .11, .11, .40, "lamp"); b.lathe([(.27, .40), (.10, .56), (.02, .68)], metal, 4, math.pi / 4, smooth=False)
        for k in range(4): a = math.pi / 4 + k * math.pi / 2; b.tube([(math.cos(a) * .18, math.sin(a) * .18, .05), (math.cos(a) * .18, math.sin(a) * .18, .42)], .02, metal, 4)
    b.done(); LAMPS.append((x, y, z + .25 * s, "lamp", PALETTE["lamp"][0]))


def ivy(points, size=.2, mats=("leaf", "leaf_dark", "leaf_spring"), seed=0):
    """leaves on a wall: points (x, y, z, nx, ny, nz) with the direction the wall faces"""
    b = Build("ivy"); g = random.Random(seed)
    for x, y, z, nx, ny, nz in points:
        for _ in range(3): d = Vector((nx * .5 + g.uniform(-.6, .6), ny * .5 + g.uniform(-.6, .6), nz * .5 - g.uniform(.1, .9))); b.leaf((x + nx * .03 + g.uniform(-.1, .1), y + ny * .03 + g.uniform(-.1, .1), z + nz * .03 + g.uniform(-.1, .1)), d, size * g.uniform(.7, 1.4), size * g.uniform(.6, 1.0), g.choice(mats), .1, g.uniform(-1, 1))
    b.done()


def curtain(n, a, c, high, normal, seed=0, hang=.8):
    """points for ivy that hangs down from a wall's edge a-c by up to `high`"""
    g = random.Random(seed); a, c = Vector(a), Vector(c); out = []
    for _ in range(n): t = g.random(); drop = high * (.35 + .65 * (.5 + .5 * math.sin(t * 17 + seed))) * g.random() ** hang; p = a + (c - a) * t; out.append((p.x, p.y, p.z - drop, *normal))
    return out


# ---------------------------------------------------------------- plants
def larch(x, y, z=0.0, h=6.5, r=1.5, seed=0, leaf="leaf_gold", snow=False):
    """a slender conifer: whorls of drooping branches carrying tufts"""
    b = Build("tree"); g = random.Random(seed); lean = g.uniform(-.25, .25); b.tube([(x, y, z - .3), (x + lean * .4, y, z + h * .5), (x + lean, y, z + h)], [.17 * h / 6, .10 * h / 6, .01], "bark", 8); rings = int(h * 2.6); other = "leaf_rust" if leaf == "leaf_gold" else "leaf"
    for i in range(rings):
        t = i / (rings - 1); zz = z + h * (.16 + .82 * t); reach = r * (1 - t) ** .8 * g.uniform(.75, 1.12) + .10; n = max(5, int(9 * (1 - t) + 4))
        for k in range(n):
            a = k * TAU / n + i * .9 + g.uniform(-.2, .2); d = Vector((math.cos(a), math.sin(a), -.30 + .25 * t)); base = Vector((x + lean * t, y, zz)); m = leaf if g.random() < .85 else other
            for q in range(5): p = base + d * reach * (.12 + .19 * q); b.leaf(p, d + Vector((g.uniform(-.5, .5), g.uniform(-.5, .5), .15)), reach * .36 + .06, reach * .26 + .05, m, .35, g.uniform(-.9, .9))
            if snow: p = base + d * reach * .5 + Vector((0, 0, .09)); b.leaf(p, d, reach * .6, reach * .4, "snow", .2)
    b.done()


def broadleaf(x, y, z=0.0, h=5.0, r=2.2, seed=0, leaf="leaf", bright="leaf_gold", share=.12):
    b = Build("tree"); g = random.Random(seed); tips = []
    trunk = [(x, y, z - .3), (x + g.uniform(-.3, .3), y, z + h * .35), (x + g.uniform(-.5, .5), y + g.uniform(-.3, .3), z + h * .62)]; b.tube(trunk, [.32 * h / 5, .22 * h / 5, .15 * h / 5], "bark", 9)
    for k in range(6): a = k * TAU / 6 + g.uniform(-.3, .3); q = Vector(trunk[-1]) + Vector((math.cos(a) * r * .55, math.sin(a) * r * .55, h * g.uniform(.05, .28))); b.tube([trunk[-1], tuple((Vector(trunk[-1]) + q) / 2 + Vector((0, 0, .15))), tuple(q)], [.12, .08, .04], "bark", 6); tips.append(q)
    tips.append(Vector(trunk[-1]) + Vector((0, 0, h * .32)))
    for q in tips:
        b.at(q.x, q.y, q.z); b.boulder(r * .40, leaf, seed + len(b.f) % 50, .85, .5, 2, 0); b.__exit__()
        for _ in range(230):
            d = Vector((g.gauss(0, 1), g.gauss(0, 1), g.gauss(0, .75))).normalized(); p = q + d * r * .5 * g.random() ** .35; b.leaf(p, d + Vector((g.uniform(-.6, .6), g.uniform(-.6, .6), g.uniform(-.2, .5))), .34, .24, bright if g.random() < share else leaf, .15, g.uniform(-1.5, 1.5))
    b.done()


def palm(x, y, z=0.0, h=5.0, seed=0):
    b = Build("tree"); g = random.Random(seed); a = g.uniform(-.8, .8); lean = h * g.uniform(.12, .3); at = lambda t: Vector((x + math.cos(a) * lean * t * t, y + math.sin(a) * lean * t * t, z - .3 + (h + .3) * t)); b.tube([at(t / 8) for t in range(9)], [.24 - .10 * t / 8 + .02 * (t % 2) for t in range(9)], "bark", 9); top = at(1)
    for k in range(13):
        q = k * TAU / 13 + g.uniform(-.2, .2); L, up = h * g.uniform(.42, .54), g.uniform(.15, .75); rib = [top + Vector((math.cos(q) * L * t, math.sin(q) * L * t, L * (up * t - (.55 + up) * t * t))) for t in np.linspace(0, 1, 9)]; b.tube(rib, [.05, .045, .04, .035, .03, .025, .02, .015, .01], "leaf_spring", 5)
        for i in range(1, 9):
            for m in (0, .5):
                p = rib[i] + (rib[max(i - 1, 0)] - rib[i]) * m; d = (rib[i] - rib[i - 1]).normalized(); side = d.cross(Vector((0, 0, 1))).normalized()
                for s in (-1, 1): b.leaf(p, side * s + d * .75 + Vector((0, 0, -.35)), L * .34 * (1.15 - .75 * abs(i / 8 - .42)), .15, "leaf" if (i + k) % 3 else "leaf_spring", .25, .2 * s)
    for k in range(3): b.at(top.x + math.cos(k * 2) * .2, top.y + math.sin(k * 2) * .2, top.z - .15); b.boulder(.15, "bark", k, 1, .05, 2, 0); b.__exit__()
    b.done()


def dead_tree(x, y, z=0.0, h=5.0, seed=0, mat="bark"):
    b = Build("dead_tree"); g = random.Random(seed)
    def grow(p, d, L, r, depth):
        pts = [p]
        for _ in range(3): d = (d + Vector((g.uniform(-.28, .28), g.uniform(-.28, .28), g.uniform(-.05, .18)))).normalized(); pts.append(pts[-1] + d * L / 3)
        b.tube(pts, [r, r * .85, r * .7, r * .55], mat, max(5, 9 - depth * 2))
        if depth < 4:
            for _ in range(2 + (depth < 2)): grow(pts[g.choice((2, 3))], (d + Vector((g.uniform(-.9, .9), g.uniform(-.9, .9), g.uniform(0, .5)))).normalized(), L * g.uniform(.55, .75), r * .55, depth + 1)
    grow(Vector((x, y, z - .3)), Vector((g.uniform(-.15, .15), 0, 1)), h * .45, .24 * h / 5, 0); b.done()


def tufts(points, size=.3, mats=("grass", "moss"), blades=9, seed=0, name="grass"):
    b = Build(name); g = random.Random(seed)
    for x, y, z in points:
        m = g.choice(mats); s = size * g.uniform(.6, 1.3)
        for _ in range(blades): a = g.random() * TAU; b.leaf((x + math.cos(a) * s * .25, y + math.sin(a) * s * .25, z - .02), (math.cos(a) * .55, math.sin(a) * .55, 1), s, s * .17, m, .25, g.uniform(-1, 1))
    b.done()


def ground_leaves(points, mats=("leaf_gold", "leaf_rust"), size=.13, seed=0, name="fallen_leaves"):
    b = Build(name); g = random.Random(seed)
    for x, y, z in points: a = g.random() * TAU; s = size * g.uniform(.6, 1.3); c, d = math.cos(a) * s, math.sin(a) * s; b.add([(x - c, y - d, z + .012), (x + d * .5, y - c * .5, z + .018), (x + c, y + d, z + .014), (x - d * .5, y + c * .5, z + .02)], [(0, 1, 2, 3)], g.choice(mats))
    b.done()


def spread(n, x0, y0, x1, y1, seed=0, keep=None, z=lambda x, y: 0.0, gap=0.0):
    """random points in a box: (x, y, z(x, y)), at least gap apart"""
    g = random.Random(seed); out = []
    for _ in range(n * 12):
        x, y = g.uniform(x0, x1), g.uniform(y0, y1)
        if (keep is None or keep(x, y)) and (gap <= 0 or all((x - a) ** 2 + (y - c) ** 2 > gap * gap for a, c, _ in out)): out.append((x, y, float(z(x, y))))
        if len(out) == n: break
    return out
