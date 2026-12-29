"""What is put up at the gate: a bolt thrower and an oath banner. Body, skin and moves of each in one GLB.

blender -b -P tools/cast/props.py -- <outdir> [name ..]      writes <name>.glb and <name>.png
fig.py figure <name> <outdir>/<name>.glb assets/figures --skin <outdir>/<name>.png --glow 58e6ff:26 --clips idle:loop shoot@0.17 rise fall

They face -Y, metres, Z up. Bones only turn; the root also moves.
"""
import math
import sys

import bmesh
import bpy
from mathutils import Euler, Matrix, Quaternion, Vector

STONE, WOOD, DARK, BRONZE, STEEL, BLUE, GOLD, SHINE = (0.36, 0.38, 0.44), (0.36, 0.21, 0.11), (0.13, 0.10, 0.10), (0.62, 0.38, 0.14), (0.44, 0.50, 0.58), (0.05, 0.20, 0.42), (0.90, 0.62, 0.20), (0.10, 0.79, 1.0)


class Body:
    """Parts of one thing, each hung on a bone (or shared between two)."""
    rounds = 2

    def __init__(self, bones):
        self.bones, self.parts = bones, []

    def add(self, mesh, colour, bone, bevel=0.0, share=None):
        ob = bpy.data.objects.new("part", mesh)
        bpy.context.collection.objects.link(ob)
        if bevel:
            m = ob.modifiers.new("bevel", "BEVEL"); m.width, m.segments, m.limit_method = bevel, self.rounds, "ANGLE"
            bpy.context.view_layer.objects.active = ob; bpy.ops.object.modifier_apply(modifier="bevel")
        ob.data.materials.append(paint(colour))
        for p in ob.data.polygons:
            p.use_smooth = not bevel
        for name in self.bones:
            ob.vertex_groups.new(name=name)
        for v in ob.data.vertices:
            for name, weight in (share(v.co) if share else {bone: 1.0}).items():
                if weight > 0:
                    ob.vertex_groups[name].add([v.index], weight, "REPLACE")
        self.parts.append(ob)

    def box(self, size, at, colour, bone, turn=(0, 0, 0), bevel=0.02):
        bm = bmesh.new(); bmesh.ops.create_cube(bm, size=1); m = Matrix.Translation(at) @ Euler([math.radians(a) for a in turn]).to_matrix().to_4x4() @ Matrix.Diagonal((*size, 1))
        bmesh.ops.transform(bm, matrix=m, verts=bm.verts); self.add(done(bm), colour, bone, bevel)

    def tube(self, points, radii, colour, bone, sides=8, share=None, flat=1.0, bevel=0.0):
        """a round bar through the points; `flat` squeezes it"""
        bm = bmesh.new(); rings = []; points = [Vector(p) for p in points]
        for i, p in enumerate(points):
            along = (points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)]).normalized(); side = along.cross(Vector((0, 0, 1)) if abs(along.z) < 0.9 else Vector((0, 1, 0))).normalized(); up = side.cross(along)
            rings.append([bm.verts.new(p + radii[i] * (math.cos(a) * side + flat * math.sin(a) * up)) for a in (math.tau * (k + 0.5) / sides for k in range(sides))])
        for a, b in zip(rings, rings[1:]):
            for k in range(sides):
                bm.faces.new((a[k], a[(k + 1) % sides], b[(k + 1) % sides], b[k]))
        bm.faces.new(rings[0][::-1]); bm.faces.new(rings[-1]); bmesh.ops.recalc_face_normals(bm, faces=bm.faces); self.add(done(bm), colour, bone, bevel, share)

    def drum(self, at, radius, high, colour, bone, sides=12, top=None, bevel=0.015):
        x, y, z = at; self.tube([(x, y, z), (x, y, z + high)], [radius, radius if top is None else top], colour, bone, sides, bevel=bevel)

    def gem(self, at, radius, high, bone, sides=6):
        x, y, z = at; self.tube([(x, y, z - high), (x, y, z - 0.1 * high), (x, y, z + 0.25 * high), (x, y, z + high)], [0.004, radius, radius * 0.86, 0.004], SHINE, bone, sides, bevel=0.004)


def done(bm):
    me = bpy.data.meshes.new("part"); bm.to_mesh(me); bm.free(); return me


PAINTS, SHINES = {}, {SHINE}


def paint(colour):
    """Flat colour with shade in the corners, light on the edges, strokes, and darker feet: what the painted figures look like."""
    if colour in PAINTS:
        return PAINTS[colour]
    m = bpy.data.materials.new("paint"); m.use_nodes = True; t = m.node_tree; t.nodes.clear(); N, L = t.nodes.new, t.links.new
    out, light = N("ShaderNodeOutputMaterial"), N("ShaderNodeEmission"); L(light.outputs[0], out.inputs[0]); shines = colour in SHINES

    def ramp(value, low, high, a, b):
        n = N("ShaderNodeMapRange"); L(value, n.inputs[0]); n.inputs[1].default_value, n.inputs[2].default_value, n.inputs[3].default_value, n.inputs[4].default_value = low, high, a, b; return n.outputs[0]

    def times(a, b):
        n = N("ShaderNodeMath"); n.operation = "MULTIPLY"; L(a, n.inputs[0]); L(b, n.inputs[1]); return n.outputs[0]
    place, form = N("ShaderNodeTexCoord"), N("ShaderNodeNewGeometry"); near = N("ShaderNodeAmbientOcclusion"); near.inputs["Distance"].default_value = 0.35; near.samples = 16
    grain = N("ShaderNodeTexNoise"); grain.inputs["Scale"].default_value = 7; grain.inputs["Detail"].default_value = 3; squeeze = N("ShaderNodeMapping"); squeeze.inputs["Scale"].default_value = (1, 1, 0.35); L(place.outputs["Object"], squeeze.inputs[0]); L(squeeze.outputs[0], grain.inputs["Vector"])
    level = times(ramp(near.outputs["AO"], 0.15, 0.95, 0.42, 1.0), ramp(form.outputs["Pointiness"], 0.47, 0.56, 0.86, 1.45)); level = times(level, ramp(grain.outputs[0], 0.35, 0.65, 0.84, 1.14))
    split = N("ShaderNodeSeparateXYZ"); L(form.outputs["Position"], split.inputs[0]); level = times(level, ramp(split.outputs["Z"], 0.0, 1.6, 0.74, 1.08))
    if shines:
        level = ramp(grain.outputs[0], 0.3, 0.7, 0.9, 1.1)
    light.inputs[0].default_value = (*colour, 1); L(level, light.inputs[1]); skin = N("ShaderNodeTexImage"); skin.name = "skin"; PAINTS[colour] = m
    return m


def one(body, name, out):
    """joins the parts and paints one skin"""
    bpy.ops.object.select_all(action="DESELECT")
    for ob in body.parts:
        ob.select_set(True)
    ob = bpy.context.view_layer.objects.active = body.parts[0]; bpy.ops.object.join(); ob.name = name
    m = ob.modifiers.new("three", "TRIANGULATE"); bpy.ops.object.modifier_apply(modifier=m.name)
    bpy.ops.object.mode_set(mode="EDIT"); bpy.ops.mesh.select_all(action="SELECT"); bpy.ops.uv.smart_project(angle_limit=math.radians(60), island_margin=0.004); bpy.ops.object.mode_set(mode="OBJECT")
    skin = bpy.data.images.new(name, 512, 512)
    for slot in ob.material_slots:
        node = slot.material.node_tree.nodes["skin"]; node.image = skin; slot.material.node_tree.nodes.active = node
    scene = bpy.context.scene; scene.render.engine = "CYCLES"; scene.cycles.device = "CPU"; scene.cycles.samples = 48; scene.view_settings.view_transform = "Standard"; bpy.ops.object.bake(type="EMIT", margin=6)
    skin.filepath_raw = f"{out}/{name}.png"; skin.file_format = "PNG"; skin.save(); return ob


def finish(body, name, out, clips):
    """hangs the thing on its bones and writes the moves"""
    ob = one(body, name, out)
    rig = bpy.data.objects.new(name + "_rig", bpy.data.armatures.new(name)); bpy.context.collection.objects.link(rig); bpy.context.view_layer.objects.active = rig; bpy.ops.object.mode_set(mode="EDIT")
    for bone, (at, parent) in body.bones.items():
        b = rig.data.edit_bones.new(bone); b.head = at; b.tail = Vector(at) + Vector((0, 0, 0.2)); b.parent = rig.data.edit_bones[parent] if parent else None
    bpy.ops.object.mode_set(mode="OBJECT"); ob.parent = rig; ob.modifiers.new("rig", "ARMATURE").object = rig; rig.animation_data_create()
    for clip, (seconds, pose) in clips.items():
        act = bpy.data.actions.new(clip); rig.animation_data.action = act; n = round(seconds * 30)
        for f in range(n + 1):
            turns, place = pose(f / 30)
            for bone in body.bones:
                b = rig.pose.bones[bone]; rest = b.bone.matrix_local.to_quaternion(); b.rotation_mode = "QUATERNION"; q = Euler([math.radians(a) for a in turns.get(bone, (0, 0, 0))]).to_quaternion()
                b.rotation_quaternion = rest.inverted() @ q @ rest; b.keyframe_insert("rotation_quaternion", frame=f + 1)
                if bone == "root":
                    b.location = rest.inverted() @ Vector(place); b.keyframe_insert("location", frame=f + 1)
        act.use_fake_user = True; t = rig.animation_data.nla_tracks.new(); t.name = clip; t.strips.new(clip, 1, act); rig.animation_data.action = None
    for t in rig.animation_data.nla_tracks:
        t.mute = False
    bpy.ops.object.select_all(action="DESELECT"); rig.select_set(True); ob.select_set(True)
    bpy.ops.export_scene.gltf(filepath=f"{out}/{name}.glb", use_selection=True, export_format="GLB", export_materials="NONE", export_animation_mode="NLA_TRACKS", export_force_sampling=True, export_yup=True, export_skins=True)
    print("PROP", name, len(ob.data.polygons), "faces")


def keys(t, *ks):
    """value at t of (time, value) keys, eased"""
    if t <= ks[0][0]: return ks[0][1]
    for (a, x), (b, y) in zip(ks, ks[1:]):
        if t <= b: u = (t - a) / (b - a); return x + (y - x) * u * u * (3 - 2 * u)
    return ks[-1][1]


def ring(t, start, hertz, fade): return math.exp(-(t - start) / fade) * math.sin(math.tau * hertz * (t - start)) if t > start else 0.0


def bolt_turret(out):
    LEVER = 2.4
    b = Body({"root": ((0, 0, 0), None), "base": ((0, 0, 0), "root"), "head": ((0, 0, 1.0), "base"), "arm_l": ((0.2, -0.46, 1.2), "head"), "arm_r": ((-0.2, -0.46, 1.2), "head"), "nock": ((0, 0.3, 1.24 - LEVER), "head"), "crank": ((-0.24, 0.32, 1.12), "head")})
    b.drum((0, 0, 0), 0.62, 0.12, STONE, "base", 6, 0.58); b.drum((0, 0, 0.12), 0.5, 0.1, STONE, "base", 6, 0.46); b.drum((0, 0, 0.22), 0.42, 0.04, BRONZE, "base", 18)
    for k in range(3):
        a = math.tau * k / 3 + math.pi / 2; c, s = math.cos(a), math.sin(a)
        b.tube([(0.44 * c, 0.44 * s, 0.2), (0.12 * c, 0.12 * s, 0.9)], [0.075, 0.06], WOOD, "base", 6, bevel=0.012); b.tube([(0.44 * c, 0.44 * s, 0.17), (0.38 * c, 0.38 * s, 0.33)], [0.1, 0.09], BRONZE, "base", 6, bevel=0.012); b.tube([(0.3 * c, 0.3 * s, 0.52), (0.0, 0.0, 0.52)], [0.03, 0.03], DARK, "base", 6)
    b.drum((0, 0, 0.42), 0.1, 0.5, DARK, "base", 10); b.drum((0, 0, 0.84), 0.19, 0.12, BRONZE, "base", 14)
    b.box((0.2, 1.35, 0.16), (0, -0.05, 1.1), WOOD, "head"); b.box((0.23, 0.12, 0.2), (0, 0.54, 1.1), BRONZE, "head"); b.box((0.23, 0.1, 0.2), (0, 0.1, 1.1), BRONZE, "head"); b.box((0.05, 1.2, 0.05), (0.075, -0.08, 1.2), STEEL, "head", bevel=0.01); b.box((0.05, 1.2, 0.05), (-0.075, -0.08, 1.2), STEEL, "head", bevel=0.01)
    b.box((0.52, 0.2, 0.3), (0, -0.46, 1.2), DARK, "head", bevel=0.035); b.box((0.56, 0.06, 0.08), (0, -0.46, 1.34), BRONZE, "head"); b.box((0.56, 0.06, 0.08), (0, -0.46, 1.06), BRONZE, "head")
    for side, arm in ((1, "arm_l"), (-1, "arm_r")):
        b.box((0.36, 0.05, 0.62), (0.27 * side, -0.66, 1.2), BLUE, "head", (12, 0, 24 * side), 0.025); b.box((0.4, 0.035, 0.09), (0.27 * side, -0.69, 1.5), GOLD, "head", (12, 0, 24 * side), 0.012); b.box((0.4, 0.035, 0.09), (0.27 * side, -0.645, 0.92), GOLD, "head", (12, 0, 24 * side), 0.012); b.gem((0.275 * side, -0.72, 1.22), 0.05, 0.1, "head", 4)
        limb = [(0.2 * side, -0.46, 1.2), (0.46 * side, -0.5, 1.22), (0.74 * side, -0.4, 1.25), (0.95 * side, -0.2, 1.27)]
        b.tube(limb, [0.08, 0.075, 0.06, 0.035], STEEL, arm, 8, flat=1.5, bevel=0.012); b.tube([limb[1], limb[2]], [0.095, 0.075], BRONZE, arm, 8, flat=1.4, bevel=0.012); b.drum((0.95 * side, -0.2, 1.21), 0.055, 0.12, GOLD, arm, 8)
        tip = Vector((0.95 * side, -0.2, 1.27)); b.tube([tip, (0, 0.3, 1.25)], [0.017, 0.017], SHINE, "nock", 5, share=lambda p, tip=tip, arm=arm: {arm: 1.0} if (p - tip).length < 0.3 else {"nock": 1.0})
    b.tube([(0, 0.3, 1.25), (0, -0.82, 1.25)], [0.032, 0.032], SHINE, "nock", 6); b.tube([(0, -0.78, 1.25), (0, -0.84, 1.25), (0, -1.08, 1.25)], [0.03, 0.085, 0.004], SHINE, "nock", 4)
    b.gem((0, 0.32, 1.62), 0.13, 0.28, "head")
    for k in range(3):
        a = math.tau * k / 3 + 0.5; c, s = math.cos(a), math.sin(a); b.tube([(0.08 * c, 0.32 + 0.08 * s, 1.18), (0.19 * c, 0.32 + 0.19 * s, 1.42), (0.12 * c, 0.32 + 0.12 * s, 1.66)], [0.035, 0.03, 0.01], BRONZE, "head", 6)
    b.tube([(-0.1, 0.32, 1.12), (-0.34, 0.32, 1.12)], [0.035, 0.035], STEEL, "crank", 8)
    for k in range(6):
        a = math.tau * k / 6; b.tube([(-0.32, 0.32, 1.12), (-0.32, 0.32 + 0.2 * math.cos(a), 1.12 + 0.2 * math.sin(a))], [0.022, 0.028], BRONZE, "crank", 6)
    b.tube([(-0.32, 0.32 + 0.17 * math.cos(math.tau * k / 14), 1.12 + 0.17 * math.sin(math.tau * k / 14)) for k in range(15)], [0.024] * 15, BRONZE, "crank", 6)

    def pose(head=(0, 0, 0), loose=0.0, crank=0.0, base=(0, 0, 0), at=(0, 0, 0)):
        """`loose` 0: drawn, 1: let go"""
        return {"head": head, "base": base, "arm_l": (0, 0, -30 * loose), "arm_r": (0, 0, 30 * loose), "nock": (math.degrees(math.asin(0.62 / LEVER)) * loose, 0, 0), "crank": (crank, 0, 0)}, at

    def idle(t): w = math.tau * t / 3; return pose((1.2 * math.sin(w), 0, 2.5 * math.sin(w + 1)), 0.03 * math.sin(w), 0)

    def shoot(t):
        loose = keys(t, (0, 0), (0.12, -0.12), (0.17, 1.0), (0.3, 1.0), (0.85, 0)) + 0.13 * ring(t, 0.17, 14, 0.06); kick = keys(t, (0.12, 0), (0.2, 1), (0.6, 0)) + 0.3 * ring(t, 0.2, 5, 0.12)
        return pose((-9 * kick, 0, 0), loose, keys(t, (0.3, 0), (0.85, -720)), (-3 * kick, 0, 0), (0, 0.07 * kick, 0))

    def rise(t):
        up = keys(t, (0, -2.1), (0.42, 0.1), (0.56, 0.0)) + 0.05 * ring(t, 0.42, 5, 0.12); return pose((keys(t, (0.3, 38), (0.75, 0)), 0, keys(t, (0, -130), (0.75, 0))), keys(t, (0, 1), (0.6, 1), (1.0, 0)), keys(t, (0.6, 0), (1.0, -540)), at=(0, 0, up))

    def fall(t): return pose((keys(t, (0, 0), (0.45, 52)) + 6 * ring(t, 0.45, 4, 0.15), keys(t, (0, 0), (0.45, 16)), 0), keys(t, (0, 0), (0.12, 1)), 0, (keys(t, (0.1, 0), (0.6, 9)), keys(t, (0.1, 0), (0.6, 7)), 0), (0, 0, keys(t, (0.2, 0), (0.7, -0.08))))
    finish(b, "bolt_turret", out, {"idle": (3, idle), "shoot": (0.9, shoot), "rise": (1.05, rise), "fall": (0.9, fall)})


def oath_banner(out):
    rows = 14; top, low = 2.86, 1.02; part = (top - low) / 4
    bones = {"root": ((0, 0, 0), None), "pole": ((0, 0, 0.3), "root"), "cloth1": ((0, -0.1, top), "pole")}
    for k in range(2, 5): bones[f"cloth{k}"] = ((0, -0.1, top - part * (k - 1)), f"cloth{k - 1}")
    for side in "lr": bones[f"tail_{side}1"] = ((0.72 if side == "l" else -0.72, 0, 2.9), "pole"); bones[f"tail_{side}2"] = ((0.72 if side == "l" else -0.72, 0, 2.45), f"tail_{side}1")
    b = Body(bones); b.drum((0, 0, 0), 0.46, 0.13, STONE, "root", 8, 0.42); b.drum((0, 0, 0.13), 0.33, 0.14, STONE, "root", 8, 0.28); b.drum((0, 0, 0.27), 0.17, 0.08, BRONZE, "root", 12)
    for k in range(4):
        a = math.tau * k / 4 + 0.4; c, s = math.cos(a), math.sin(a); b.tube([(0.36 * c, 0.36 * s, 0.1), (0.1 * c, 0.1 * s, 0.5)], [0.05, 0.03], BRONZE, "root", 5, bevel=0.01)
    b.drum((0, 0, 0.3), 0.06, 2.75, WOOD, "pole", 8, 0.05); [b.drum((0, 0, z), 0.078, 0.07, GOLD, "pole", 10) for z in (0.75, 1.5, 2.3, 2.98)]
    b.tube([(-0.78, 0, 2.92), (0, 0, 2.95), (0.78, 0, 2.92)], [0.035, 0.05, 0.035], BRONZE, "pole", 8); [b.tube([(x, 0, 2.92), (x * 1.09, 0, 2.92), (x * 1.16, 0, 2.92)], [0.05, 0.075, 0.01], GOLD, "pole", 8) for x in (-0.76, 0.76)]
    b.tube([(0, 0, 3.05), (0, 0, 3.12), (0, 0, 3.22)], [0.05, 0.11, 0.05], GOLD, "pole", 10); b.gem((0, 0, 3.34), 0.085, 0.2, "pole"); [b.tube([(0.05 * s, 0, 3.14), (0.2 * s, 0, 3.24), (0.17 * s, 0, 3.42)], [0.035, 0.03, 0.006], GOLD, "pole", 6) for s in (1, -1)]

    def shares(p):
        """the cloth hangs on its four bones, each row between two of them"""
        u = max(0.0, min(3.0, (top - p.z) / part - 0.5)); k = int(min(u, 2.999)); f = u - k; return {f"cloth{k + 1}": 1 - f, f"cloth{k + 2}": f}

    def sheet(x0, x1, colour, y, thick, bottom):
        bm = bmesh.new(); n = 8; grid = {}
        for side in (0, 1):
            for i in range(n + 1):
                for j in range(rows + 1):
                    x = x0 + (x1 - x0) * i / n; z = top - (top - bottom(x)) * j / rows; fold = 0.022 * math.sin(x * 13) * (0.3 + j / rows); grid[side, i, j] = bm.verts.new((x, y + fold - (thick if side else 0), z))
        for i in range(n):
            for j in range(rows): bm.faces.new([grid[0, i, j], grid[0, i + 1, j], grid[0, i + 1, j + 1], grid[0, i, j + 1]]); bm.faces.new([grid[1, i, j], grid[1, i, j + 1], grid[1, i + 1, j + 1], grid[1, i + 1, j]])
        for j in range(rows): bm.faces.new([grid[0, 0, j], grid[0, 0, j + 1], grid[1, 0, j + 1], grid[1, 0, j]]); bm.faces.new([grid[0, n, j + 1], grid[0, n, j], grid[1, n, j], grid[1, n, j + 1]])
        for i in range(n): bm.faces.new([grid[0, i, rows], grid[0, i + 1, rows], grid[1, i + 1, rows], grid[1, i, rows]]); bm.faces.new([grid[0, i + 1, 0], grid[0, i, 0], grid[1, i, 0], grid[1, i + 1, 0]])
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces); b.add(done(bm), colour, None, share=shares)
    tail = lambda x: low + 0.02 + 0.3 * (1 - abs(x) / 0.6)
    sheet(-0.6, 0.6, GOLD, -0.075, 0.02, tail); sheet(-0.53, 0.53, BLUE, -0.09, 0.03, lambda x: tail(x) + 0.09)
    centre = (0, -0.135, 2.12)
    for r, thick, colour in ((0.3, 0.026, GOLD), (0.23, 0.016, SHINE)):
        b.tube([(centre[0] + r * math.sin(math.tau * k / 24), centre[1], centre[2] + r * math.cos(math.tau * k / 24)) for k in range(25)], [thick] * 25, colour, None, 6, share=shares)
    for k in range(8):  # a sun over a gate
        a = math.tau * k / 8; long = 0.2 if k % 2 == 0 else 0.13; b.tube([(0.05 * math.sin(a), centre[1], centre[2] + 0.05 * math.cos(a)), (long * math.sin(a), centre[1], centre[2] + long * math.cos(a))], [0.035, 0.006], SHINE, None, 4, share=shares)
    for x in (-0.36, -0.12, 0.12, 0.36): b.box((0.07, 0.07, 0.12), (x, -0.07, 2.88), GOLD, "pole", bevel=0.01)
    for side, x in (("l", 0.72), ("r", -0.72)):
        hang = lambda p, side=side: (lambda f: {f"tail_{side}1": 1 - f, f"tail_{side}2": f})(max(0.0, min(1.0, (2.6 - p.z) / 0.3)))
        b.tube([(x, 0, 2.9 - 0.95 * j / 7) for j in range(8)], [0.05, 0.055, 0.055, 0.05, 0.05, 0.045, 0.04, 0.012], BLUE, None, 4, share=hang, flat=0.25); b.tube([(x, 0, 2.02), (x, 0, 1.9)], [0.03, 0.045], GOLD, f"tail_{side}2", 6)

    def pose(swing, t, wind=5.0, pole=(0, 0, 0), root=(0, 0, 0), at=(0, 0, 0), pace=4.0):
        w = math.tau * t / pace; turns = {"root": root, "pole": pole}
        for k in range(1, 5): turns[f"cloth{k}"] = (swing * (1.0 if k == 1 else 0.55) + wind * math.sin(2 * w - 0.9 * k), 0, 0.8 * wind * math.sin(w - 0.7 * k))
        for side, lag in (("l", 0.4), ("r", 1.7)): turns[f"tail_{side}1"] = (swing + 1.6 * wind * math.sin(2 * w - lag), 1.4 * wind * math.sin(w - lag), 0); turns[f"tail_{side}2"] = (swing + 2.2 * wind * math.sin(2 * w - lag - 1), 0, 0)
        return turns, at

    def idle(t): return pose(-4, t)

    def wave(t): p = keys(t, (0, 0), (0.18, 9), (0.36, -11), (0.62, 3), (0.9, 0)); return pose(-4 + keys(t, (0, 0), (0.2, 16), (0.42, -34), (0.7, 10), (0.9, 0)), t, pole=(p, 0, 0), pace=0.9 * 4)

    def rise(t):
        up = keys(t, (0, -3.5), (0.4, 0.14), (0.52, 0)) + 0.05 * ring(t, 0.4, 5, 0.12); return pose(-4 + keys(t, (0, 40), (0.36, 46), (0.62, -16), (0.95, 0)), t, pole=(0, 0, keys(t, (0, 90), (0.45, 0))), at=(0, 0, up), pace=1.0 * 4)

    def fall(t): lie = keys(t, (0, 0), (0.12, -4), (0.62, 78)) + 5 * ring(t, 0.62, 4, 0.12); return pose(-4 + keys(t, (0, 0), (0.6, 24), (0.9, 6)), t, 3, pole=(0, lie, 0), root=(0, keys(t, (0.1, 0), (0.6, 6)), 0), pace=1.2 * 4)
    finish(b, "oath_banner", out, {"idle": (4, idle), "wave": (0.9, wave), "rise": (1.0, rise), "fall": (1.2, fall)})


if __name__ == "__main__":
    out, *names = sys.argv[sys.argv.index("--") + 1:]
    for name in names or ["bolt_turret", "oath_banner"]:
        bpy.ops.wm.read_factory_settings(use_empty=True); bpy.context.scene.render.fps = 30; PAINTS.clear(); globals()[name](out)
