"""Chapter 3, the Ember Foundry: ovens and chimneys in a gorge of black basalt at dusk, molten metal under the road, low red sun and a cold sky."""
from fort import *

KEY = ((.78, -.36, .52), 4.4, (1.0, .70, .50), .04)
SKY = ((.36, .44, .68), .85)
LAMP_POWER = 1.5
MIST = (-5.4, 7.0, (.62, .22, .09), .75)
STREAM = -1.7
RIVER = -4.4


def bank(X, Y):
    n = fbm(X * .25, Y * .25, 5); Z = -.35 + 1.25 * smooth(5.9, 7.2, Y) + .14 * n + .75 * smooth(10.8, 12.6, Y + .5 * n) + .2 * np.maximum(Y - 14, 0); Z = level_lairs(X, Y, Z); Z = mix(Z, -.30 + .5 * smooth(9, 12.4, Y), smooth(1.0, .45, np.abs(X - STREAM - .3 * vnoise(Y * .5, 0, 2)))); return mix(Z, .05, smooth(-6.4, -8.2, X) * smooth(12.5, 9.0, Y))


def bank_colour(X, Y, Z, steep):
    n, m = fbm(X * .35, Y * .35, 21), vnoise(X * 2.1, Y * 2.1, 5); C = np.array((.155, .135, .130)) * (1 + .22 * m[..., None]) * np.ones(X.shape + (3,)); C = mix(C, np.array((.075, .066, .068)) * (1 + .2 * m[..., None]), np.maximum(smooth(.0, .4, n), smooth(.5, 1.0, steep))); C = mix(C, np.array((.21, .10, .055)), smooth(.2, .5, fbm(X * .3, Y * .3, 9)) * .6)
    C = tint_lairs(X, Y, C, n, m); return mix(C, np.array((.19, .165, .15)) * (1 + .14 * m[..., None]), smooth(-6.6, -7.8, X) * smooth(11.5, 9.0, Y))


def river(X, Y): return RIVER + .10 * fbm(X * .5, Y * .5, 3)


def gorge():
    """basalt columns step down from the road to the molten river"""
    g = random.Random(3); points = []
    for j in range(14):
        for i in range(48):
            x, y = -13 + i * .93 + (j % 2) * .465, -6.35 - j * .80; top = -1.25 - .30 * j + 1.0 * float(fbm(x * .22, y * .22, 6)) + g.uniform(-.25, .25); edge = -10.6 + 1.8 * math.sin(x * .33 + 1) + 5.0 * max(0, min(1, (x - 9) / 9)); top = min(top, RIVER + .6) if math.hypot(x - 9.2, y + 8.6) < 1.7 else top   # room for the crucible
            if y > edge - .8 or (g.random() < .3 and y > edge - 2): points.append((x, y, round(max(top, RIVER + .15) / .22) * .22, RIVER - 2.5))
    hexes("basalt_steps", points, .535, "basalt", 4); land("lava_river", -28, -30, 30, -7.5, river, lambda X, Y, Z, s: np.ones(X.shape + (3,)), .4); bpy.context.scene.objects["lava_river"].data.materials[0] = molten()
    for x, y in ((-4, -14), (1, -13.5), (-1, -18), (-8, -11.5), (5.5, -13)): LAMPS.append((x, y, RIVER + 1.6, "glow", (1.0, .30, .05)))
    b = Build("retaining_wall"); b.box(-26, -6.05, -.42, 32, -5.45, -.12, "ash_pale", .04); b.box(-26, -5.95, -7, 32, -5.5, -.42, "clinker.block"); x = -24.5
    while x < 32: b.box(x - .2, -6.12, -3.4, x + .2, -5.9, -.42, "iron", .03); [b.box(x - .07, -6.2, z - .07, x + .07, -6.1, z + .07, "copper", .02) for z in (-.8, -1.5, -2.2, -2.9)]; x += 2.7
    for z, r, m in ((-1.05, .17, "copper"), (-1.55, .11, "iron")): b.tube([(-26, -6.22, z), (32, -6.22, z)], r, m, 10)
    b.done()


def molten():
    """bright veins between dark skins"""
    m = bpy.data.materials.get("molten")
    if m: return m
    m = bpy.data.materials.new("molten"); m.use_nodes = True; nt = m.node_tree; b = nt.nodes["Principled BSDF"]; at, wob, vor, ramp = (nt.nodes.new("ShaderNode" + k) for k in ("NewGeometry", "TexNoise", "TexVoronoi", "ValToRGB")); vor.feature = "DISTANCE_TO_EDGE"; vor.inputs["Scale"].default_value = .55; wob.inputs["Scale"].default_value = .7; add = nt.nodes.new("ShaderNodeVectorMath"); link = nt.links.new
    link(at.outputs["Position"], wob.inputs["Vector"]); link(at.outputs["Position"], add.inputs[0]); link(wob.outputs["Color"], add.inputs[1]); link(add.outputs[0], vor.inputs["Vector"]); link(vor.outputs["Distance"], ramp.inputs["Fac"]); e = ramp.color_ramp.elements; e[0].position, e[0].color = 0, (1.0, .46, .08, 1); e[1].position, e[1].color = .32, (.16, .012, .004, 1); q = e.new(.12); q.color = (1.0, .15, .012, 1); link(ramp.outputs[0], b.inputs["Base Color"]); link(ramp.outputs[0], b.inputs["Emission Color"]); b.inputs["Emission Strength"].default_value = 3.2; return m


def works():
    """the ovens behind the lairs and what lies about between them"""
    for i, (x, y, t) in enumerate(((4.75, 12.9, 0), (9.95, 12.9, 0), (15.6, 11.6, -12), (-4.6, 11.6, 14))): furnace(x, y, float(bank(np.array([[x]]), np.array([[y - 1]]))[0, 0]), t, 2.7, 4.4, seed=i)
    b = Build("gears")
    for x, y, z, r, rx, rz in ((-3.9, 7.5, 1.35, 1.25, 72, 20), (4.75, 7.15, 1.05, .85, 66, -14), (9.9, 7.25, .95, .7, 15, 0), (17.2, 8.8, 1.2, 1.1, 60, -30)): b.at(x, y, z, rz=rz, rx=rx); gear(b, r, .26, int(12 + r * 4), "iron" if r > 1 else "bronze"); b.__exit__()
    b.done(); c = Build("rails")
    for y in (10.75, 11.35): c.box(3.6, y - .04, 1.02, 22, y + .04, 1.12, "iron")
    for k in range(30): c.box(3.7 + k * .6, 10.55, .96, 3.9 + k * .6, 11.55, 1.04, "wood_dark", .02)
    for k, (x, y) in enumerate(((-3.0, 9.6), (-3.4, 10.3), (-2.9, 8.9))): crate(c, x, y, .85, .6 - .05 * k, k * 25)
    for k in range(12): c.box(-5.9 + .5 * (k % 4), 8.4, .85 + .16 * (k // 4), -5.5 + .5 * (k % 4), 9.3, .99 + .16 * (k // 4), "copper", .03)
    c.done(); pot = Build("crucible")
    with pot.at(9.2, -8.6, -2.9): pot.lathe([(.35, 0), (.72, .15), (.92, .7), (.98, 1.15), (1.05, 1.2), (.95, 1.25), (.86, 1.1), (.80, .95)], "iron", 20); pot.lathe([(.86, 1.02), (.02, 1.05)], "lava", 20); [chain(pot, (math.cos(a) * .95, math.sin(a) * .95, 1.2), (0, 0, 3.2), 0) for a in (0, 2.1, 4.2)]
    pot.beam((9.2, -5.5, -.05), (9.2, -9.0, .32), .26, .30, "iron"); pot.beam((9.2, -5.9, -2.2), (9.2, -8.0, .15), .20, .20, "iron"); pot.done(); LAMPS.append((9.2, -8.9, -.9, "glow", (1.0, .36, .08)))


def build(state):
    lane("ash_paving.slab", (.11, .095, .092), .10, 53); gorge(); stream(STREAM, bank, "lava", "lava", "ash_pale", "clinker", "basalt", RIVER); land("land", -26, 5.76, 34, 32, bank, bank_colour, .22)
    for y, z in ((7.6, 1.2), (10.4, 1.3), (-7.6, -2.0)): LAMPS.append((STREAM, y, z, "glow", (1.0, .30, .05)))
    m = dict(mat="clinker.block", cap="ash_pale"); parapet("parapet_far", -6.6, 15.4, 5.42, gaps=((7.4, 1.5),), seed=22, inner=-1, **m); parapet("parapet_near", -4.6, 15.2, -5.42, gaps=((4.4, 1.6), (13.0, 1.2)), seed=25, **m); parapet("parapet_yard", -26, -8.6, -5.42, seed=28, **m)
    gate(state, "clinker", "ash_pale", "iron", "wood_dark", "copper", "copper", "cloth_orange", "cloth_black", tops="stacks", slit="lava"); yard("cloth_orange", "cloth_black", "cloth_black", "cloth_orange"); outer_gate("clinker", -6); lairs("basalt", "ash_pale", "clinker"); works()
    cliff("mountain", [(-26, 17.5), (-14, 16.0), (-6, 15.6), (2, 15.6), (8, 15.8), (14, 15.0), (22, 12.6), (36, 11.5)], 1.2, lambda t, x, y: 10 + 2.5 * math.sin(x * .5), .30, 6, 1.6, .4, mat="basalt")
    keep = lambda x, y: clear_of_lairs(x, y, 2.8) and x > -7.2 and abs(x - STREAM) > 1.3 and not (y > 10.2 and x > 3); up = lambda x, y: bank(np.array([[x]]), np.array([[y]]))[0, 0]; b = Build("boulders")
    for i, (x, y, z) in enumerate(spread(40, -6, 6.3, 25, 12, 4, keep, up, .8)): b.at(x, y, z + .02, rz=i * 40); b.boulder(.2 + .5 * (i * 13 % 10) / 10, "basalt" if i % 3 else "clinker", 100 + i, .8, .4, 3, 8); b.__exit__()
    b.done(); rubble(14.6, 7.0, .8, 1.0, 26, 31, "basalt", .3, "coal"); rubble(-5.2, 6.7, .5, .8, 22, 33, "basalt", .28, "coal"); dead_tree(19.6, 10.4, 1.0, 5.2, 7, "soot"); dead_tree(.4, 11.6, 1.0, 4.4, 9, "soot")
