"""Chapter 6, the Rift Citadel: the last fort at the edge of a torn world, black slate under a cold moon, stone kings, floating rock and violet light out of the abyss."""
from fort import *

KEY = ((.56, -.50, .66), 3.3, (.74, .82, 1.0), .04)
SKY = ((.44, .34, .78), 1.0)
LAMP_POWER = 1.7
MIST = (-5.0, 9.0, (.34, .14, .62), .85)
STREAM = -1.7


def bank(X, Y):
    n = fbm(X * .24, Y * .24, 43); Z = -.35 + 1.25 * smooth(5.9, 7.2, Y) + .14 * n + 1.3 * smooth(11.2, 13.4, Y + .7 * n) + .25 * np.maximum(Y - 14, 0); Z = level_lairs(X, Y, Z); Z = mix(Z, -.30 + .5 * smooth(9, 12.4, Y), smooth(1.0, .45, np.abs(X - STREAM - .3 * vnoise(Y * .5, 0, 2)))); return mix(Z, .05, smooth(-6.4, -8.2, X) * smooth(12.5, 9.0, Y))


def bank_colour(X, Y, Z, steep):
    n, m = fbm(X * .35, Y * .35, 21), vnoise(X * 2.1, Y * 2.1, 5); C = np.array((.150, .140, .195)) * (1 + .2 * m[..., None]) * np.ones(X.shape + (3,)); C = mix(C, np.array((.085, .082, .125)) * (1 + .2 * m[..., None]), np.maximum(smooth(.0, .4, n), smooth(.5, 1.0, steep))); crack = np.abs(vnoise(X * .42 + .4 * vnoise(X * 1.3, Y * 1.3, 3), Y * .42 + .4 * vnoise(X * 1.3, Y * 1.3, 4), 51)); C = mix(C, np.array((.55, .20, 1.0)), smooth(.035, .008, crack) * smooth(6.8, 7.4, Y) * smooth(-6, -4, X))
    C = tint_lairs(X, Y, C, n, m); return mix(C, np.array((.185, .175, .235)) * (1 + .14 * m[..., None]), smooth(-6.6, -7.8, X) * smooth(11.5, 9.0, Y))


def abyss():
    """the road is the back of a broken cliff; islands hang in the dark beside it"""
    line = [(-28, -6.0), (-20, -6.15), (-12, -5.95), (-4, -6.2), (4, -6.0), (12, -6.25), (20, -6.0), (34, -6.1)]; b = Build("edge"); b.box(-26, -6.10, -.42, 32, -5.45, -.12, "slate_pale", .04); b.box(-26, -5.98, -1.5, 32, -5.5, -.42, "slate.block"); b.done(); g = random.Random(12); r = Build("underside")
    for i in range(150): x = g.uniform(-26, 32); d = g.random(); r.at(x, -5.7 - .55 * (1 - d) + 1.5 * d, -1.7 - 7.5 * d * (.55 + .45 * math.sin(x * .55)), rz=g.uniform(0, 360)); r.boulder(g.uniform(.7, 1.5) * (1.1 - .5 * d), "slate" if i % 4 else "slate_pale", i % 60, 1.25, .35, 3, 9); r.__exit__()
    r.done(); f = Build("floating_rocks")
    for i, (x, y, z, s) in enumerate(((-9.5, -11.0, -4.6, 1.9), (-4.4, -9.4, -3.0, .9), (1.6, -11.4, -5.0, 2.2), (6.8, -9.2, -3.2, 1.0), (11.4, -11.6, -4.2, 1.8), (4.6, -15.8, -7.0, 1.6), (-2.2, -16.0, -7.5, 1.7), (15.8, -9.8, -2.6, .9), (17.4, -13.0, -5.2, 1.5), (9.0, -13.6, -2.4, .6), (-6.4, -13.6, -2.4, .7), (-.6, -8.9, -1.9, .42), (13.4, -8.6, -1.6, .38))):
        f.at(x, y, z, rz=i * 47); f.boulder(s, "slate" if i % 3 else "slate_pale", i + 3, .55, .3, 3, 8); f.__exit__(); f.at(x, y, z - s * .45, rz=i * 31); f.boulder(s * .62, "slate", i + 23, 1.5, .4, 3, 9); f.__exit__()
        if s > 1.4: crystals(x + .2, y - .3, z + s * .42, 6, s * .75, s * .40, "amethyst", i)
    f.done(); land("rift_below", -34, -40, 40, 9.0, lambda X, Y: -12.5 + .8 * fbm(X * .2, Y * .2, 5), lambda X, Y, Z, s: np.ones(X.shape + (3,)), .4); bpy.context.scene.objects["rift_below"].data.materials[0] = rift()
    for x, y in ((-8, -13), (0, -12.5), (8, -12.8), (15, -11.5)): LAMPS.append((x, y, -6.4, "glow", (.52, .20, 1.0)))
    c = Build("chains")
    for a, e in (((-10.4, -5.9, -.6), (-9.6, -10.6, -3.6)), ((2.2, -5.9, -.6), (1.7, -10.9, -3.9)), ((12.2, -5.9, -.6), (11.4, -11.0, -3.3))): chain(c, a, e, .5, "iron", .30)
    c.done()


def rift():
    m = bpy.data.materials.get("rift_deep")
    if m: return m
    m = bpy.data.materials.new("rift_deep"); m.use_nodes = True; nt = m.node_tree; b = nt.nodes["Principled BSDF"]; at, wob, vor, ramp = (nt.nodes.new("ShaderNode" + k) for k in ("NewGeometry", "TexNoise", "TexVoronoi", "ValToRGB")); vor.feature = "DISTANCE_TO_EDGE"; vor.inputs["Scale"].default_value = .22; wob.inputs["Scale"].default_value = .35; add = nt.nodes.new("ShaderNodeVectorMath"); link = nt.links.new
    link(at.outputs["Position"], wob.inputs["Vector"]); link(at.outputs["Position"], add.inputs[0]); link(wob.outputs["Color"], add.inputs[1]); link(add.outputs[0], vor.inputs["Vector"]); link(vor.outputs["Distance"], ramp.inputs["Fac"]); e = ramp.color_ramp.elements; e[0].position, e[0].color = 0, (.72, .42, 1.0, 1); e[1].position, e[1].color = .5, (.022, .008, .055, 1); q = e.new(.13); q.color = (.26, .06, .70, 1); link(ramp.outputs[0], b.inputs["Base Color"]); link(ramp.outputs[0], b.inputs["Emission Color"]); b.inputs["Emission Strength"].default_value = .8; return m


def build(state):
    lane("night_paving.slab", (.105, .095, .145), .12, 67); abyss(); stream(STREAM, bank, "rift_water", "rift", "slate_pale", "slate", "slate", -11); land("land", -26, 5.76, 34, 32, bank, bank_colour, .22); m = dict(mat="slate.block", cap="slate_pale"); LAMPS.append((STREAM, 8.6, 1.4, "glow", (.52, .20, 1.0))); LAMPS.append((STREAM, -7.8, -2.4, "glow", (.52, .20, 1.0)))
    parapet("parapet_far", -6.6, 15.4, 5.42, gaps=((3.9, 1.5), (13.0, 1.3)), seed=52, inner=-1, **m); parapet("parapet_near", -4.6, 15.2, -5.42, gaps=((5.4, 2.0), (11.9, 1.4)), seed=55, **m); parapet("parapet_yard", -26, -8.6, -5.42, seed=58, **m)
    gate(state, "slate", "slate_pale", "roof_violet", "wood_dark", "iron", "silver", "cloth_violet", "silver", tops="thorns", slit="rift"); yard("cloth_violet", "silver", "cloth_dark", "cloth_violet"); outer_gate("slate", -5); lairs("slate", "slate_pale", "slate"); up = lambda x, y: float(bank(np.array([[x]]), np.array([[y]]))[0, 0])
    for i, (x, y, h, broken) in enumerate(((4.75, 11.7, 5.2, False), (9.9, 11.7, 5.2, True), (15.4, 11.4, 5.2, False), (-4.1, 9.6, 4.6, False))): king(x, y, up(x, y) - .05, h, (0, -6, 8, 10)[i], broken=broken)
    for i, (x, y, n, h, r) in enumerate(((-4.6, 7.3, 5, 1.2, .5), (4.75, 7.2, 4, .8, .35), (17.8, 8.2, 8, 2.2, .8), (.3, 11.6, 7, 2.0, .7), (20.4, 10.4, 9, 2.8, 1.0), (12.6, 12.4, 6, 1.5, .6))): crystals(x, y, up(x, y), n, h, r, "amethyst", 30 + i); LAMPS.append((x, y - .5, up(x, y) + .8, "lamp", (.55, .25, 1.0)))
    cliff("mountain", [(-26, 17.5), (-14, 16.0), (-6, 15.4), (2, 14.8), (8, 15.0), (14, 14.4), (22, 12.6), (36, 11.5)], 1.0, lambda t, x, y: 11 + 3 * math.sin(x * .6), .28, 15, 1.8, .4, mat="slate")
    keep = lambda x, y: clear_of_lairs(x, y, 2.9) and x > -7.2 and abs(x - STREAM) > 1.2; b = Build("boulders")
    for i, (x, y, z) in enumerate(spread(40, -6, 6.3, 25, 12.6, 34, keep, up, .9)): b.at(x, y, z, rz=i * 40); b.boulder(.2 + .5 * (i * 13 % 10) / 10, "slate" if i % 3 else "slate_pale", 100 + i, .85, .4, 3, 8); b.__exit__()
    b.done(); dead_tree(-5.4, 11.8, 1.6, 5.4, 17, "wood_grey"); dead_tree(12.0, 14.2, 2.0, 5.6, 19, "wood_grey"); dead_tree(19.4, 8.0, .9, 4.4, 23, "wood_grey"); tufts(spread(150, -5, 5.9, 25, 12, 35, keep, up), .28, ("leaf_violet", "wood_grey"), 7, 32)
