"""Beasts: a raw model gets a clean skin, bones and moves.

blender -b -P beast.py -- prep <raw.glb> <name> <work>      clean mesh ($THIN: python and thin.py), new unwrap, skin.png, and three views with a grid to place the joints by
blender -b -P beast.py -- rig <name> <work> <outdir>        joints of beasts.json, weights ($WEIGHTS: python and script), moves -> <outdir>/<name>.glb and .png

Beasts look along -Y and stand on z 0, metres; their left side is x > 0. In beasts.json: `tall` metres, `turn` degrees about z until the raw
model looks along -Y, `mirror` swaps left and right (the viewer sees the left side of those who come up the road), `faces`, `spine` the joints hips, waist, shoulders, neck, head and tip of the nose as [y, z], `jaw` hinge and tip, `tail` its joints,
`legs` name: [hip, knee, ankle, toe] as [x, y, z] of the left one, or both by themselves (`paw_l`, `paw_r`) when the model takes a step (`paw` in front, `foot` behind, so that the packer can read the pace from the hind feet; `arm` hangs free),
`wing` [root, bend, tip] of the left one, `feelers` {count, ring, top, low}, `mood` how it moves (see moves). Moves: idle, walk, run, bite@blow, roar, sleep, rise, fall."""
import json, math, os, subprocess, sys, tempfile
import bmesh, bpy
import numpy as np
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__)); FPS = 30
X = np.array([1.0, 0, 0])


# ---------------------------------------------------------------- the model

def only(o): bpy.ops.object.select_all(action="DESELECT"); o.select_set(True); bpy.context.view_layer.objects.active = o


def points(me): co = np.empty(len(me.vertices) * 3, np.float32); me.vertices.foreach_get("co", co); return co.reshape(-1, 3).astype(float)


def shine(me, build):
    """a material that only shows a picture"""
    m = bpy.data.materials.new("skin"); m.use_nodes = True; nt = m.node_tree; nt.nodes.clear(); out, em = nt.nodes.new("ShaderNodeOutputMaterial"), nt.nodes.new("ShaderNodeEmission")
    nt.links.new(em.outputs[0], out.inputs[0]); nt.links.new(build(nt), em.inputs[0]); me.materials.clear(); me.materials.append(m); return nt


def outside(tool, job):
    """a step in a Python of its own ($THIN, $WEIGHTS: python and script) that changes or answers a file of arrays"""
    subprocess.run([*os.environ[tool].split(), *job], check=True, env={k: v for k, v in os.environ.items() if k not in ("PYTHONPATH", "PYTHONHOME")})


def thin(body, faces):
    """gives the body fewer triangles (thin.py) and hands back the full one, to paint the new skin from"""
    me = body.data; full = body.copy(); full.name = "Full"; bpy.context.scene.collection.objects.link(full); me.calc_loop_triangles()
    job = os.path.join(tempfile.mkdtemp(), "thin.npz"); np.savez(job, v=points(me), f=np.array([t.vertices[:] for t in me.loop_triangles]), faces=faces)
    if len(me.polygons) > faces: outside("THIN", [job])
    d = np.load(job); new = bpy.data.meshes.new("thin"); new.from_pydata(d["v"].tolist(), [], d["f"].tolist()); new.validate(); new.update(); body.data = new; new.shade_smooth(); return full


def unwrap(me): me.uv_layers.new(name="skin"); bpy.ops.object.mode_set(mode="EDIT"); bpy.ops.mesh.select_all(action="SELECT"); bpy.ops.uv.smart_project(angle_limit=math.radians(62), island_margin=.003, area_weight=.2); bpy.ops.uv.select_all(action="SELECT"); bpy.ops.uv.average_islands_scale(); bpy.ops.uv.pack_islands(margin=.004, rotate=True); bpy.ops.object.mode_set(mode="OBJECT")


def paint(full, body, picture, size, tall):
    """a new skin for the thin body, taken from the full one, which goes away"""
    old = full.data.uv_layers[0].name
    def painted(nt): u, t = nt.nodes.new("ShaderNodeUVMap"), nt.nodes.new("ShaderNodeTexImage"); u.uv_map = old; t.image = picture; nt.links.new(u.outputs[0], t.inputs[0]); return t.outputs[0]
    shine(full.data, painted); skin = bpy.data.images.new("skin", size, size); held = []; nt = shine(body.data, lambda nt: (held.append(nt.nodes.new("ShaderNodeTexImage")), held[0])[1].outputs[0]); nt.links.clear(); held[0].image = skin; nt.nodes.active = held[0]
    sc = bpy.context.scene; sc.render.engine = "CYCLES"; sc.cycles.device = "CPU"; sc.cycles.samples = 8; only(body); full.select_set(True)
    bpy.ops.object.bake(type="EMIT", use_selected_to_active=True, cage_extrusion=.012 * tall, max_ray_distance=.04 * tall, margin=8, use_clear=True); bpy.data.objects.remove(full); return skin


def prep(raw, spec, work):
    bpy.ops.wm.read_factory_settings(use_empty=True); sc = bpy.context.scene; bpy.ops.import_scene.gltf(filepath=raw); parts = [o for o in sc.objects if o.type == "MESH"]
    for o in parts: o.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    if len(parts) > 1: bpy.ops.object.join()
    body = bpy.context.view_layer.objects.active; bpy.ops.object.parent_clear(type="CLEAR_KEEP_TRANSFORM"); only(body); bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    for o in list(sc.objects):
        if o != body: bpy.data.objects.remove(o)
    me = body.data; a = math.radians(spec.get("turn", 0)); co = points(me) @ np.array([[math.cos(a), math.sin(a), 0], [-math.sin(a), math.cos(a), 0], [0, 0, 1]])
    lo, hi = co.min(0), co.max(0); k = spec["tall"] / (hi[2] - lo[2]); co = (co - [(lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2, lo[2]]) * k; co *= [-1 if spec.get("mirror") else 1, 1, 1]; me.vertices.foreach_set("co", co.astype(np.float32).ravel())
    if spec.get("mirror"): me.flip_normals()
    me.update()
    # the file splits the skin along the seams of its texture; decimated like that it would tear open
    bm = bmesh.new(); bm.from_mesh(me); bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=2e-5 * spec["tall"]); bm.to_mesh(me); bm.free()
    old = next(n.image for n in me.materials[0].node_tree.nodes if n.type == "TEX_IMAGE" and any(l.to_socket.name == "Base Color" for l in n.outputs[0].links))
    full = thin(body, spec.get("faces", 5000)); me = body.data; only(body); unwrap(me); skin = paint(full, body, old, 1024, spec["tall"])
    skin.filepath_raw = f"{work}/skin.png"; skin.file_format = "PNG"; skin.save()

    def fresh(nt): t = nt.nodes.new("ShaderNodeTexImage"); t.image = skin; return t.outputs[0]
    shine(me, fresh); body.name = "Body"; skin.pack(); bpy.ops.wm.save_as_mainfile(filepath=f"{work}/prep.blend")
    # seen from its left, from the front and from above
    co = points(me); lo, hi = co.min(0), co.max(0); c = (lo + hi) / 2; wide = float((hi - lo).max() * 1.1); cam = bpy.data.objects.new("c", bpy.data.cameras.new("c")); sc.collection.objects.link(cam); sc.camera = cam; cam.data.type = "ORTHO"; cam.data.ortho_scale = wide
    sc.render.resolution_x = sc.render.resolution_y = 760; sc.world = bpy.data.worlds.new("w"); sc.world.use_nodes = True; sc.world.node_tree.nodes["Background"].inputs[0].default_value = (.5, .5, .5, 1); sc.view_settings.view_transform = "Standard"
    for n, off, rot in (("side", (20, 0, 0), (math.pi / 2, 0, math.pi / 2)), ("front", (0, -20, 0), (math.pi / 2, 0, 0)), ("top", (0, 0, 20), (0, 0, 0))): cam.location = Vector(c) + Vector(off); cam.rotation_euler = rot; sc.render.filepath = f"{work}/{n}.png"; bpy.ops.render.render(write_still=True)
    json.dump(dict(c=c.tolist(), wide=wide), open(f"{work}/views.json", "w")); print("PREP", len(me.polygons), "faces", np.round(hi - lo, 2))


# ---------------------------------------------------------------- turning

def turn(x=0, y=0, z=0):
    """degrees: x nods (a nose that points ahead goes down), y rolls to its right, z turns to its left"""
    x, y, z = np.radians([x, y, z]); c, s = math.cos, math.sin
    return np.array([[c(z), -s(z), 0], [s(z), c(z), 0], [0, 0, 1]]) @ np.array([[c(y), 0, s(y)], [0, 1, 0], [-s(y), 0, c(y)]]) @ np.array([[1, 0, 0], [0, c(x), -s(x)], [0, s(x), c(x)]])


def arc(a, b):
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b); v, c = np.cross(a, b), float(a @ b); K = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]]); return np.eye(3) + K + K @ K / max(1 + c, 1e-6)


ease = lambda u: (lambda u: u * u * (3 - 2 * u))(min(max(u, 0.0), 1.0))
beat = lambda u, lag=0.0: math.sin(math.tau * (u - lag))


class Beast:
    """Bones from the joints of beasts.json, and one pose of them."""
    def __init__(self, s):
        P = lambda q: np.array([0, *q], float); self.bones, self.s = {}, s; put = lambda n, p, a, b: self.bones.__setitem__(n, (p, np.array(a, float), np.array(b, float)))
        if "spine" in s:
            hips, waist, chest, neck, head, nose = map(P, s["spine"]); put("root", None, hips, hips + [0, 0, .1]); put("spine", "root", hips, waist); put("chest", "spine", waist, chest); put("neck", "chest", neck, head); put("head", "neck", head, nose); self.high = hips[2]
        else: mid = P(s["middle"]); put("root", None, mid, mid + [0, 0, .1]); self.high = mid[2]
        if "jaw" in s: put("jaw", "head", *map(P, s["jaw"]))
        tail = [P(q) for q in s.get("tail", [])]
        for i, (a, b) in enumerate(zip(tail, tail[1:])): put(f"tail{i}", f"tail{i - 1}" if i else "root", a, b)
        self.tail = max(len(tail) - 1, 0); self.legs = {}
        given = s.get("legs", {}); legs = {n + side: [[x * k, y, z] for x, y, z in j] for n, j in given.items() if n[-2:] not in ("_l", "_r") for side, k in (("_l", 1), ("_r", -1))} | {n: j for n, j in given.items() if n[-2:] in ("_l", "_r")}
        for n, j in legs.items():
            up, low = n.replace("foot", "thigh").replace("paw", "upper").replace("arm", "shoulder"), n.replace("foot", "shin").replace("paw", "lower").replace("arm", "elbow"); near = "root" if n.startswith("foot") else "chest"
            put(up, near, j[0], j[1]); put(low, up, j[1], j[2]); put(n, low, j[2], j[3]); self.legs[n] = (up, low, n)
        self.wings = ["wing_l", "wing_r"] if "wing" in s else []
        for n, k in zip(self.wings, (1, -1)): a, b, c = ([x * k, y, z] for x, y, z in s["wing"]); put(n, "chest", a, b); put(n + "_tip", n, b, c)
        f = s.get("feelers", {}); self.feelers = f.get("count", 0)
        for i in range(self.feelers):
            w = math.tau * (i + .5) / self.feelers; at = lambda u, r: (math.sin(w) * r, s["middle"][0] - math.cos(w) * r, f["top"] + (f["low"] - f["top"]) * u); q = [at(0, f["ring"]), at(.35, f["ring"] * 1.25), at(.7, f["ring"] * 1.3), at(1, f["ring"] * 1.35)]
            for k in range(3): put(f"feeler{i}_{k}", f"feeler{i}_{k - 1}" if k else "root", q[k], q[k + 1])
        # where a foot stands when the beast stands straight: halfway between left and right
        self.stand = {}
        for n, (_, _, foot) in self.legs.items():
            other = n[:-1] + ("r" if n[-1] == "l" else "l"); a, b = self.bones[foot][1], self.bones[other][1] if other in self.bones else self.bones[foot][1]; self.stand[n] = np.array([a[0], (a[1] + b[1]) / 2, a[2]])

    def pose(self, p):
        """p: the numbers of a pose (see REST) -> the turn of every bone in the frame of its parent, and the way of the root"""
        g = self.high; L = {n: np.eye(3) for n in self.bones}; way = np.array([p["side"], p["y"], p["z"]]) * g; L["root"] = turn(p["pitch"], p["roll"], p["yaw"])
        if "spine" in L: L["spine"] = turn(p["back"] * .5, 0, p["bend"] * .5); L["chest"] = turn(p["back"] * .5, 0, p["bend"] * .5); L["neck"] = turn(p["neck"], 0, p["look"] * .5); L["head"] = turn(p["head"], p["tilt"], p["look"] * .5)
        if "jaw" in L: L["jaw"] = turn(p["jaw"])
        for i in range(self.tail): L[f"tail{i}"] = turn(p["tail"] / self.tail + p["wave"] * beat(p["beat"], .18 * i), 0, p["wag"] * beat(p["beat"], .16 * i) * (.5 + .5 * i))
        for n in self.wings: k = 1 if n.endswith("l") else -1; L[n] = turn(p["sweep"], -k * p["wing"], 0); L[n + "_tip"] = turn(0, -k * p["fold"], 0)
        for i in range(self.feelers):
            w = math.tau * (i + .5) / self.feelers
            for k in range(3): out = p["spread"] * (.5 + .3 * k) + p["curl"] * beat(p["beat"], .15 * k + i * .37); L[f"feeler{i}_{k}"] = turn(out * math.cos(w) + p["trail"] * .6, out * math.sin(w), p["wag"] * beat(p["beat"], .1 * k + i * .21))
        at, G = {}, {}

        def place(n):
            q, a, _ = self.bones[n]
            if q is None: at[n], G[n] = a + way, L[n]
            else: at[n], G[n] = at[q] + G[q] @ (a - self.bones[q][1]), G[q] @ L[n]

        def lay(n):
            """a tail lies on the ground and does not dive into it"""
            q, a, b = self.bones[n]; along = G[n] @ (b - a); long = np.linalg.norm(along); low = .07 * g - at[n][2]
            if along[2] < low: ahead = along[:2] / max(np.linalg.norm(along[:2]), 1e-6); G[n] = arc(along, np.array([*ahead * math.sqrt(max(long * long - low * low, 0)), low])) @ G[n]; L[n] = G[q].T @ G[n]
        for n in self.bones:
            leg = next((l for l in self.legs.values() if n in l), None)
            if leg is None:
                place(n)
                if n.startswith("tail"): lay(n)
                continue
            if n != leg[0]: continue
            hip, knee, foot = leg; H = lambda b: self.bones[b][1]; q = self.bones[hip][0]; dy, dz, tip = p["feet"].get(foot, (0, 0, 0)); limp = p["limp"]
            if foot.startswith("arm") or limp >= 1:   # hangs from the body
                bend = p["arms"] if foot.startswith("arm") else p["slack"]; L[hip], L[knee], L[foot] = turn(bend[0] + dy * 60), turn(bend[1]), turn(bend[2])
                for b in leg: place(b)
                continue
            place(hip); h = at[hip]; goal = self.stand[foot] + np.array([p["side"] * g * .0, dy * g, dz * g]); a, b = np.linalg.norm(H(knee) - H(hip)), np.linalg.norm(H(foot) - H(knee)); d = goal - h; far = min(np.linalg.norm(d), (a + b) * .998); d /= np.linalg.norm(d)
            u = (a * a - b * b + far * far) / (2 * far); e = math.sqrt(max(a * a - u * u, 0)); pole = G[q] @ (H(knee) - H(hip) - (H(foot) - H(hip)) * ((H(knee) - H(hip)) @ (H(foot) - H(hip)) / ((H(foot) - H(hip)) @ (H(foot) - H(hip))))); pole = pole - d * (pole @ d); pole /= max(np.linalg.norm(pole), 1e-6); k = h + d * u + pole * e
            G[hip] = arc(G[q] @ (H(knee) - H(hip)), k - h) @ G[q]; G[knee] = arc(G[hip] @ (H(foot) - H(knee)), h + d * far - k) @ G[hip]; G[foot] = turn(tip, 0, p["yaw"]); L[hip], L[knee], L[foot] = G[q].T @ G[hip], G[hip].T @ G[knee], G[knee].T @ G[foot]
        return L, way


# ---------------------------------------------------------------- moves
# lengths in shares of the height of the hips, angles in degrees; y > 0 is backward

REST = dict(side=0, y=0, z=0, pitch=0, roll=0, yaw=0, back=0, bend=0, neck=0, head=0, tilt=0, look=0, jaw=0, tail=0, wave=0, wag=0, beat=0, wing=0, sweep=0, fold=0, spread=0, curl=0, trail=0, limp=0, slack=(0, 0, 0), arms=(0, 0, 0), feet={})


def mixed(a, b, k):
    out = {}
    for n in REST:
        u, v = a.get(n, REST[n]), b.get(n, REST[n])
        if n == "feet": out[n] = {f: tuple(p + (q - p) * k for p, q in zip(u.get(f, (0, 0, 0)), v.get(f, (0, 0, 0)))) for f in {*u, *v}}
        elif isinstance(u, tuple): out[n] = tuple(p + (q - p) * k for p, q in zip(u, v))
        elif n == "limp": out[n] = max(u, v)
        else: out[n] = u + (v - u) * k
    return out


def keyed(t, *keys):
    """poses at times; a third entry "hit" makes the way there burst out and land hard"""
    if t <= keys[0][0]: return mixed(keys[0][1], keys[0][1], 0)
    for a, b in zip(keys, keys[1:]):
        if t <= b[0]: u = (t - a[0]) / (b[0] - a[0]); return mixed(a[1], b[1], u ** 2.2 if len(b) > 2 else ease(u))
    return mixed(keys[-1][1], keys[-1][1], 0)


def steps(b, u, phase, way, duty, lift, roll=38):
    """feet of a gait at share u of its stride"""
    feet = {}
    for n in b.legs:
        ph = (u + phase.get(n, 0)) % 1
        if n.startswith("arm"): feet[n] = (.10 * beat(u, phase.get(n, 0)), 0, 0); continue
        if ph < duty: k = ph / duty; feet[n] = (way * (k - .5), 0, roll * .6 * ease((k - .75) / .25))
        else: k = (ph - duty) / (1 - duty); feet[n] = (way * (.5 - ease(k)), lift * math.sin(math.pi * k), roll * (math.sin(math.pi * min(k * 1.5, 1)) * .9 + .6 * (1 - ease(k * 3))) - 12 * math.sin(math.pi * max(k * 2 - 1, 0)))
    return feet


def moves(b):
    s = b.s; k = math.sqrt(b.high / .6); m = s.get("mood", {}); heavy = m.get("heavy", 0.0); two = not any(n.startswith("paw") for n in b.legs) and b.legs; swim = not b.legs; many = sum(n.startswith("paw") for n in b.legs) > 2; fly = m.get("fly", 0)
    flap = lambda u, w=26: dict(wing=w * beat(u) if fly else m.get("wing", 0) + 2 * beat(u), fold=w * .7 * beat(u, .14) if fly else m.get("fold", 0))
    side = lambda n: 0 if n.endswith("l") else .5
    if two: walk = {n: side(n) + (.5 if n.startswith("arm") else 0) for n in b.legs}
    elif many: order = sorted(b.legs); walk = {n: (side(n) + .5 * (int(n[-3]) if n[-3].isdigit() else 0)) % 1 for n in order}
    else: walk = {n: (side(n) + (.25 if n.startswith("paw") else 0)) % 1 for n in b.legs}
    gallop = {"foot_l": 0, "foot_r": .10, "paw_l": .50, "paw_r": .62} if not (two or many) else walk
    T = dict(idle=2.8 * k, walk=.92 * k, run=(.52 if not two else .66) * k * (1 + .25 * heavy), bite=.82 * k, roar=1.5 * k, sleep=3.6 * k, rise=1.1 * k, fall=1.05 * k)

    def idle(u): return dict(z=-.012 - .012 * beat(u), side=.018 * beat(u, .1), back=1.5 * beat(u), neck=-3 + 3 * beat(u, .12), head=2 + 3 * beat(u, .3), look=7 * beat(u, .55), jaw=m.get("pant", 5) * (1 + beat(2 * u)), tail=2 * beat(u, .2), wag=m.get("wag", 5), beat=u, curl=9, spread=6, arms=(4 * beat(u, .2), 5 * beat(u, .3), 0), **flap(2 * u if fly else u))

    def going(u, ph, way, duty, lift, bob, sway, lean, more={}):
        way *= m.get("stride", 1); two_a_stride = beat(2 * u, .10); p = dict(z=-.03 + bob * two_a_stride, bend=sway * beat(u, .15), side=.03 * beat(u, .30) * (2.4 if two else 1), roll=2.0 * beat(u, .30) * (1.8 if two else 1), pitch=lean, neck=-lean * .7 + 4 * beat(2 * u, .22), head=-lean * .3 + 3 * beat(2 * u, .35), look=-sway * .6 * beat(u, .15), jaw=m.get("pant", 5) * 1.4, tail=m.get("tail_up", 0) + 4 * two_a_stride, wag=m.get("wag", 5) * 1.6, beat=u, curl=12, spread=10, trail=26, arms=(-6, -8, 0), feet=steps(b, u, ph, way, duty, lift), **flap(2 * u if fly else u))
        return {**p, **more}
    amble = lambda u: going(u, walk, .92 if not many else .7, .62, .17, .022, 5, 0) if not swim else {**idle(u), "pitch": 10, "trail": 24, "y": 0}

    def rush(u):
        if swim: return {**idle(2 * u), "pitch": 22, "trail": 46, "beat": 2 * u}
        if two or many: return going(u, walk, 1.15 if two else .85, .44, .26, .05, 7, 9 if two else 3)
        flex = beat(u, .02); return going(u, gallop, 1.15 - .2 * heavy, .34 + .06 * heavy, .30, 0, 0, 0, dict(z=-.05 + .07 * beat(u, .60), pitch=(8 - 3 * heavy) * beat(u, .36), back=(17 - 9 * heavy) * flex, neck=-9 * flex - 6, head=-4 * flex + 4, tail=m.get("tail_up", 0) + 14 * flex, bend=0, side=0, roll=0))
    stay = lambda **kw: {n: kw["paws"] if n.startswith("paw") else kw.get("hind", (0, 0, 0)) for n in b.legs}

    def bite(t):
        a = t / k
        if swim: return keyed(a, (0, dict(spread=6)), (.24, dict(y=.16, pitch=-16, spread=34, z=.06)), (.34, dict(y=-.34, pitch=22, spread=-16, trail=40), "hit"), (.48, dict(y=-.26, pitch=14, trail=26)), (.82, dict(spread=6)))
        if two: return keyed(a, (0, {}), (.25, dict(y=.14, z=-.07, back=-9, neck=-16, head=-10, jaw=34, look=8, tail=8, arms=(-30, -20, 0))), (.35, dict(y=-.30, z=-.06, back=15, neck=17, head=8, jaw=0, tail=-10, arms=(20, -30, 0)), "hit"), (.47, dict(y=-.27, z=-.06, back=13, neck=14, head=12, jaw=2, tail=-6, arms=(16, -24, 0))), (.82, {}))
        if m.get("ram"): return keyed(a, (0, {}), (.26, dict(y=.20, z=-.12, pitch=5, neck=30, head=16, tail=10, feet=stay(paws=(.06, 0, 0)))), (.37, dict(y=-.36, z=.02, pitch=-7, neck=-26, head=-22, feet=stay(paws=(-.30, .10, 16))), "hit"), (.50, dict(y=-.32, z=-.01, pitch=-3, neck=-14, head=-12, feet=stay(paws=(-.32, 0, 0)))), (.82, {}))
        return keyed(a, (0, {}), (.24, dict(y=.24, z=-.15, pitch=3, back=-10, neck=-20, head=-8, jaw=36, tail=14, feet=stay(paws=(.02, 0, 0)))), (.34, dict(y=-.42, z=.03, pitch=-4, back=9, neck=16, head=4, jaw=0, tail=-12, feet=stay(paws=(-.42, .14, 20), hind=(.08, 0, 24))), "hit"), (.46, dict(y=-.36, z=-.03, pitch=1, back=6, neck=20, head=14, jaw=0, tail=-6, tilt=10, feet=stay(paws=(-.42, 0, 0), hind=(.05, 0, 8)))), (.82, {}))

    def roar(t):
        a = t / k; shake = beat(a * 7) * (1 if .42 < a < 1.0 else 0)
        if swim: return {**keyed(a, (0, {}), (.35, dict(z=.12, pitch=-14, spread=44)), (1.0, dict(z=.14, pitch=-16, spread=50)), (1.5, {})), "yaw": 5 * shake}
        up = dict(y=.10, z=-.02, pitch=-5, back=-12, neck=-22, head=-20, jaw=38, tail=16, wing=20, arms=(-34, -30, 0)); p = keyed(a, (0, {}), (.28, dict(y=.05, z=-.10, back=8, neck=18, head=10)), (.46, up), (1.02, {**up, "head": -24}), (1.5, {})); p["look"] = 7 * shake; p["jaw"] += 3 * abs(shake); return p
    lie = dict(y=.05, z=-.60, pitch=0, back=4, neck=26, head=-14, tail=-14, wag=0, wing=m.get("wing", 0) - 12, arms=(20, -30, 0), feet=stay(paws=(-.34, 0, 0), hind=(-.16, 0, 0))) if b.legs else dict(z=-.55, spread=30)
    if two: lie = {**lie, "z": -.52, "pitch": 4, "neck": 22}

    def sleep(u): return {**lie, "z": lie["z"] + .012 * beat(u), "back": lie.get("back", 0) + 2 * beat(u), "head": lie.get("head", 0) + 1.5 * beat(u, .2), "beat": u, "curl": 3}

    def rise(t): a = t / k; p = keyed(a, (0, lie), (.42, dict(y=.06, z=-.24, pitch=6, neck=6, head=-6)), (.66, dict(z=.02, neck=-14, head=-8, jaw=16)), (1.1, {})); p["look"] += 12 * beat(a * 5) * ease((a - .55) / .1) * (1 - ease((a - .8) / .3)); return p
    girth = s.get("girth", .28)

    def fall(t):
        a = t / k; down = -(b.high - girth) / b.high
        if swim: return keyed(a, (0, {}), (.16, dict(z=.10, pitch=-26, spread=40)), (.62, dict(z=down, pitch=-60, roll=22, spread=70), "hit"), (.74, dict(z=down + .05, pitch=-66, roll=28, spread=62)), (1.05, dict(z=down, pitch=-70, roll=30, spread=74)))
        flat = dict(limp=1, z=down, y=.05, roll=84, neck=14, head=10, look=-14, jaw=14, tail=-8, slack=(-22, 34, 14), arms=(-20, -20, 0)); return keyed(a, (0, dict(limp=1)), (.14, dict(limp=1, z=.04, pitch=-8, roll=6, neck=-24, head=-14, jaw=30, slack=(6, 0, 0), arms=(-30, -20, 0))), (.56, {**flat, "roll": 86, "z": down}, "hit"), (.68, {**flat, "roll": 78, "z": down + .05, "neck": 4}), (.84, flat), (1.05, flat))
    loop = lambda f, n: (T[n], True, lambda t: f(t / T[n]))
    return dict(idle=loop(idle, "idle"), walk=loop(amble, "walk"), run=loop(rush, "run"), bite=(T["bite"], False, bite), roar=(T["roar"], False, roar), sleep=loop(sleep, "sleep"), rise=(T["rise"], False, rise), fall=(T["fall"], False, fall)), dict(bite=round((.34 if not m.get("ram") else .37) * k, 3))


# ---------------------------------------------------------------- bones into the model

def rig(name, spec, work, outdir):
    bpy.ops.wm.open_mainfile(filepath=f"{work}/prep.blend"); sc = bpy.context.scene; body = bpy.data.objects["Body"]; me = body.data; b = Beast(spec); names = list(b.bones); co = points(me); size = float(np.ptp(co, 0).max())
    me.calc_loop_triangles(); tri = np.array([t.vertices[:] for t in me.loop_triangles]); hold = [n for n in names if n != "root" or not spec.get("spine")]; job = f"{work}/weights.npz"
    np.savez(job, v=co, f=tri, a=np.array([b.bones[n][1] for n in hold]), b=np.array([b.bones[n][2] for n in hold]), voxel=size * spec.get("voxel", .009), power=spec.get("power", 4.0), smooth=spec.get("smooth", 3), cap=-1, cap_z=0)
    outside("WEIGHTS", [job, job + ".out.npz"]); W = np.load(job + ".out.npz")["w"]
    keep = np.argsort(-W, 1)[:, :4]; Z = np.zeros_like(W); np.put_along_axis(Z, keep, np.take_along_axis(W, keep, 1), 1); W = Z / Z.sum(1, keepdims=True)
    arm = bpy.data.armatures.new("Armature"); ob = bpy.data.objects.new("Armature", arm); sc.collection.objects.link(ob); only(ob); bpy.ops.object.mode_set(mode="EDIT")
    for n, (p, a, z) in b.bones.items():
        e = arm.edit_bones.new(n); e.head, e.tail = a, z
        if p: e.parent = arm.edit_bones[p]
    bpy.ops.object.mode_set(mode="OBJECT"); body.vertex_groups.clear()
    for i, n in enumerate(hold):
        g = body.vertex_groups.new(name=n)
        for v in np.nonzero(W[:, i] > .004)[0]: g.add([int(v)], float(W[v, i]), "REPLACE")
    body.parent = ob; body.modifiers.new("Armature", "ARMATURE").object = ob; ob.animation_data_create(); sc.render.fps = FPS; M = {n: np.array(arm.bones[n].matrix_local.to_3x3()) for n in names}
    for pb in ob.pose.bones: pb.rotation_mode = "QUATERNION"
    clips, blows = moves(b)
    for clip, (secs, loop, f) in clips.items():
        N = max(1, round(secs * FPS)); act = bpy.data.actions.new(clip); ob.animation_data.action = act; last = {}
        for i in range(N + 1):
            L, way = b.pose({**REST, **f(i / N * secs)})
            for n in names:
                pb = ob.pose.bones[n]; q = Matrix(M[n].T @ L[n] @ M[n]).to_quaternion()
                if n in last and last[n].dot(q) < 0: q.negate()
                last[n] = q; pb.rotation_quaternion = q; pb.keyframe_insert("rotation_quaternion", frame=i)
                if n == "root": pb.location = Vector(M[n].T @ way); pb.keyframe_insert("location", frame=i)
        t = ob.animation_data.nla_tracks.new(); t.name = clip; t.strips.new(clip, 0, act); ob.animation_data.action = None
    out = f"{outdir}/{name}.glb"; bpy.ops.object.select_all(action="DESELECT"); ob.select_set(True); body.select_set(True)
    bpy.ops.export_scene.gltf(filepath=out, use_selection=True, export_format="GLB", export_materials="NONE", export_animation_mode="NLA_TRACKS", export_force_sampling=True, export_yup=True, export_skins=True)
    print("RIG", name, len(names), "bones, blow", blows)


if __name__ == "__main__":
    what, *rest = sys.argv[sys.argv.index("--") + 1:]; name = rest[1] if what == "prep" else rest[0]; spec = json.load(open(f"{HERE}/beasts.json"))[name]; work = rest[2] if what == "prep" else rest[1]; os.makedirs(work, exist_ok=True)
    prep(rest[0], spec, work) if what == "prep" else rig(name, spec, work, rest[2])
