"""Build one battlefield and render what the painter and the game need.

blender -b -P tools/world/place.py -- <place> <outdir> [--scale 62.06] [--samples 48] [--states whole,cracked,broken,fallen] [--only beauty,data] [--draft]

beauty.<state>.png (lit picture for the painter), data.<state>.npz (height, normal and object of every pixel), place.json (view, lamps, objects)
The states are those of the gate; only what differs around it is used from the later ones. --draft: EEVEE, first state, beauty only.
"""
import argparse
import importlib.util
import json
import math
import os
import sys

import bpy
import numpy as np
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
import kit, view


def camera(scale):
    sc = bpy.context.scene; cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam")); sc.collection.objects.link(cam); sc.camera = cam; cam.data.type, cam.data.sensor_fit, cam.data.ortho_scale, cam.data.clip_end = "ORTHO", "HORIZONTAL", view.SIZE[0], 400
    look = Vector(view.LOOK); cam.location = Vector(view.CENTRE) - look * 150; cam.rotation_euler = look.to_track_quat("-Z", "Y").to_euler(); sc.render.resolution_x, sc.render.resolution_y, sc.render.resolution_percentage = round(view.SIZE[0] * scale), round(view.SIZE[1] * scale), 100


def light(place):
    """key: direction towards the light, strength, colour, size; sky: colour, strength"""
    sc = bpy.context.scene; to, power, colour, size = place.KEY; l = bpy.data.lights.new("sun", "SUN"); l.energy, l.color, l.angle = power, colour, size; o = bpy.data.objects.new("sun", l); o.rotation_euler = (-Vector(to)).to_track_quat("-Z", "Y").to_euler(); sc.collection.objects.link(o)
    w = bpy.data.worlds.new("sky"); sc.world = w; w.use_nodes = True; bg = w.node_tree.nodes["Background"]; bg.inputs[0].default_value, bg.inputs[1].default_value = (*place.SKY[0], 1), place.SKY[1]; sc.view_settings.exposure = getattr(place, "EXPOSURE", 0.0)
    for x, y, z, kind, colour in kit.LAMPS:
        p = bpy.data.lights.new("lamp", "POINT"); p.energy, p.color, p.shadow_soft_size = {"fire": 160, "lamp": 70, "glow": 220}[kind] * getattr(place, "LAMP_POWER", 1.0), colour, .25; q = bpy.data.objects.new("lamp", p); q.location = (x, y, z); sc.collection.objects.link(q)


def beauty(path, samples, draft):
    sc = bpy.context.scene; sc.view_settings.view_transform = "AgX" if draft else "Filmic"; sc.view_settings.look = "None"
    if draft: sc.render.engine = "BLENDER_EEVEE"; sc.eevee.taa_render_samples = 16
    else:
        sc.render.engine = "CYCLES"; sc.cycles.device = "CPU"
        sc.cycles.samples, sc.cycles.use_denoising, sc.cycles.max_bounces = samples, True, 5
    sc.render.image_settings.file_format = "PNG"; sc.render.filepath = path; bpy.ops.render.render(write_still=True)


def data(path, key):
    """point-sampled height, normal, object and sunlight of every pixel"""
    sc = bpy.context.scene; layer = bpy.context.view_layer; sc.render.engine = "CYCLES"; sc.cycles.device = "CPU"; sc.cycles.samples, sc.cycles.use_denoising, sc.cycles.max_bounces, sc.cycles.pixel_filter_type, sc.cycles.filter_width = 1, False, 0, "BOX", .01; sc.render.film_transparent = True; keep = sc.view_settings.view_transform, sc.view_settings.exposure; sc.view_settings.view_transform, sc.view_settings.exposure = "Raw", 0; s = sc.render.image_settings; s.file_format, s.color_mode, s.color_depth = "OPEN_EXR", "RGBA", "32"; raw = {}
    for name in ("Position", "Normal", "Object Index"):
        m = bpy.data.materials.new(name); m.use_nodes = True; nt = m.node_tree; nt.nodes.clear(); out, em = nt.nodes.new("ShaderNodeOutputMaterial"), nt.nodes.new("ShaderNodeEmission"); nt.links.new(em.outputs[0], out.inputs[0]); g = nt.nodes.new("ShaderNodeObjectInfo" if name == "Object Index" else "ShaderNodeNewGeometry"); nt.links.new(g.outputs[name], em.inputs["Color"]); layer.material_override = m
        exr = f"{path}.exr"; sc.render.filepath = exr; bpy.ops.render.render(write_still=True); im = bpy.data.images.load(exr); im.colorspace_settings.name = "Non-Color"; a = np.empty(len(im.pixels), np.float32); im.pixels.foreach_get(a); raw[name] = a.reshape(im.size[1], im.size[0], 4)[::-1, :, :3]; bpy.data.images.remove(im); os.remove(exr)
    # where the key light reaches: one shadow ray from every seen point
    sun = Vector(key).normalized(); graph = bpy.context.evaluated_depsgraph_get(); P, N = raw["Position"], raw["Normal"]; step = 2; seen = np.zeros(P.shape[:2], np.float32)
    for y in range(0, P.shape[0], step):
        for x in range(0, P.shape[1], step):
            n = Vector(N[y, x]); hit = n.dot(sun) <= 0 or sc.ray_cast(graph, Vector(P[y, x]) + n * .03 + sun * .02, sun)[0]; seen[y:y + step, x:x + step] = not hit
    layer.material_override = None; sc.view_settings.view_transform, sc.view_settings.exposure = keep; s.file_format, s.color_mode, s.color_depth = "PNG", "RGB", "8"; sc.render.film_transparent = False; sc.cycles.pixel_filter_type, sc.cycles.filter_width = "BLACKMAN_HARRIS", 1.5
    np.savez_compressed(path, z=raw["Position"][..., 2].astype(np.float32), normal=np.clip(np.rint(raw["Normal"] * 127), -127, 127).astype(np.int8), ids=np.rint(raw["Object Index"][..., 0]).astype(np.uint16), sun=(seen * 255).astype(np.uint8))


def lane_light(key, x0=-8.0, y0=-6.0, step=.5, across=69, along=25):
    """where the key light reaches the chest of somebody on the road; rows run from far to near"""
    sc = bpy.context.scene; graph = bpy.context.evaluated_depsgraph_get(); sun = Vector(key).normalized(); return {"x": x0, "z": y0, "step": step, "wide": across, "lit": [[int(not sc.ray_cast(graph, Vector((x0 + i * step, -(y0 + j * step), 1.2)), sun)[0]) for i in range(across)] for j in range(along)]}


def main():
    ap = argparse.ArgumentParser(); ap.add_argument("place"); ap.add_argument("out"); ap.add_argument("--scale", type=float, default=2048 / view.SIZE[0]); ap.add_argument("--samples", type=int, default=48); ap.add_argument("--states", default="whole,cracked,broken,fallen"); ap.add_argument("--only", default="beauty,data"); ap.add_argument("--draft", action="store_true"); a = ap.parse_args(sys.argv[sys.argv.index("--") + 1:]); os.makedirs(a.out, exist_ok=True)
    spec = importlib.util.spec_from_file_location(a.place, f"{HERE}/places/{a.place}.py"); place = importlib.util.module_from_spec(spec); spec.loader.exec_module(place); states = a.states.split(",")[:1 if a.draft else None]; names, lane = {}, None
    for state in states:
        bpy.ops.wm.read_factory_settings(use_empty=True); kit.LAMPS.clear(); place.build(state); light(place); camera(a.scale); names[state] = {}
        for i, o in enumerate(o for o in bpy.context.scene.objects if o.type == "MESH"): o.pass_index = i + 1; names[state][i + 1] = o.name.split(".")[0]
        bpy.context.view_layer.update(); lane = lane or lane_light(place.KEY[0])
        if "beauty" in a.only: beauty(f"{a.out}/beauty.{state}.png", a.samples, a.draft)
        if "data" in a.only and not a.draft: data(f"{a.out}/data.{state}.npz", place.KEY[0])
        print("PLACE", a.place, state, len(names[state]), "objects", sum(len(o.data.polygons) for o in bpy.context.scene.objects if o.type == "MESH"), "faces", flush=True)
    json.dump({"size": view.SIZE, "centre": view.CENTRE, "right": view.RIGHT, "up": view.UP, "look": view.LOOK, "key": list(Vector(place.KEY[0]).normalized()), "mist": place.MIST, "lairs": place.LAIRS, "lamps": kit.LAMPS, "lane": lane, "objects": names}, open(f"{a.out}/place.json", "w"), indent=1)


main()
