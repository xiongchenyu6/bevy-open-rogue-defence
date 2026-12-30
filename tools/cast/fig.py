"""Figure files of the game: one binary with mesh, skeleton and clips, one webp skin (see src/game/figures/file.rs for the reader).

fig.py clips <library.glb>[,<another.glb>] <out.fig> name[*2][+name..][=as][:loop][@contact]...   shared clips; a + joins two, *2 makes the movement twice as large; contact is the moment of the blow in seconds, @auto finds the fastest moment of a hand
fig.py figure <name> <body.glb> <outdir> [--skin body.webp] [--size 768] [--glow ff7a20[:hue reach[:x,y,z,radius]]]... [--lift 1.3] [--seams ff6a20:.03[:.16]] [--paper] [--grade 1c1018,7d3a22,f2a65a[:.6]] [--eyes ffb040[:x,y,z,radius]] [--arms <dir of weapons.py>] [--weapon storm_rod hand_r]... [--clips name[:loop][@contact] ...]
Strong colours of that hue shine by themselves (only within the radius of a point, if one is given); the skin's alpha is 0 there.
A figure without own clips plays the shared human ones. Model axes: y up, facing +z, metres."""
import argparse, json, os, struct, sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from glb import Glb, mat
FEET = ("foot_l", "foot_r", "ball_l", "ball_r")


def save(path, head, arrays):
    blob, views = b"", {}
    for n, a in arrays.items(): a = np.ascontiguousarray(a); blob += b"\0" * (-len(blob) % 8); views[n] = [len(blob), int(a.size)]; blob += a.tobytes()
    j = json.dumps({**head, "views": views}, separators=(",", ":")).encode(); j += b" " * (-(len(j) + 8) % 8); open(path, "wb").write(b"RCFG" + struct.pack("<I", len(j)) + j + blob); print("WROTE", path, os.path.getsize(path) // 1024, "KB")


def forward(names, parent, rest, above, R, T, frames):
    """world matrices (frames, bones, 4, 4) of a clip on a skeleton"""
    out = np.zeros((frames, len(names), 4, 4)); out[..., 3, 3] = 1
    for i, n in enumerate(names):
        q = R.get(n, np.repeat(rest[i][0][None], frames, 0)); t = T.get(n, np.repeat(rest[i][1][None], frames, 0)); m = np.zeros((frames, 4, 4)); m[:, :3, :3] = np.array([mat(x) for x in q]); m[:, :3, 3] = t; m[:, 3, 3] = 1
        out[:, i] = (above if parent[i] < 0 else out[:, parent[i]]) @ m
    return out


def pace(names, W, rate=30):
    """ground speed of a cycle in place, read from the planted feet"""
    v = []
    for n in FEET:
        if n in names: p = W[:, names.index(n), :3, 3]; low = p[:, 1] < p[:, 1].min() + .03; d = np.diff(p[:, 2]) * rate; v += list(d[low[1:] & low[:-1]])
    return float(-np.median(v)) if v else 0.0


def blow(names, W, rate=30):
    """when the faster hand is fastest"""
    hands = [names.index(n) for n in ("hand_r", "hand_l") if n in names] or [len(names) - 1]; v = np.max([np.linalg.norm(np.diff(W[:, h, :3, 3], axis=0), axis=1) for h in hands], 0); v = np.convolve(np.pad(v, 1, "edge"), [.25, .5, .25], "valid"); a, b = int(len(v) * .12), int(len(v) * .88) + 1; return round((a + int(v[a:b].argmax()) + 1) / rate, 3)


def larger(q, k):
    """turns away from the first frame, k times as far"""
    a, b = np.repeat(q[:1] * [-1, -1, -1, 1], len(q), 0), q; mul = lambda a, b: np.concatenate([a[:, 3:] * b[:, :3] + b[:, 3:] * a[:, :3] + np.cross(a[:, :3], b[:, :3]), a[:, 3:] * b[:, 3:] - (a[:, :3] * b[:, :3]).sum(1, keepdims=True)], 1)
    d = mul(b, a); d *= np.where(d[:, 3:] < 0, -1, 1); half = np.arccos(d[:, 3:].clip(-1, 1)); axis = d[:, :3] / np.linalg.norm(d[:, :3], axis=1, keepdims=True).clip(1e-9); return mul(np.concatenate([axis * np.sin(half * k), np.cos(half * k)], 1), np.repeat(q[:1], len(q), 0))


def joined(libraries, source, names):
    """the pieces of a clip one after the other, each from the library that has it"""
    R, T, total = {}, {}, 0
    for part in source.split("+"):
        part, _, k = part.partition("*"); glb = next(g for g in libraries if any(a["name"].replace("_Armature", "") == part for a in g.j["animations"])); r, t, n = glb.clip(part, names)
        if k: r = {b: larger(q, float(k)) for b, q in r.items()}; t = {b: x[:1] + (x - x[:1]) * float(k) for b, x in t.items()}
        skip = 1 if total else 0; R = {b: np.concatenate([R[b], q[skip:]]) if total else q for b, q in r.items() if not total or b in R}; T = {b: np.concatenate([T[b], x[skip:]]) if total else x for b, x in t.items() if not total or b in T}; total += n - skip
    return R, T, total


def bake(glb, wanted, names, parent, rest, above, mover):
    """clips as one run of frames: rotations as 16 bit quaternions, the mover's position in floats"""
    Q, P, meta, first = [], [], [], 0
    for w in wanted:
        w, _, hit = w.partition("@"); loop = w.endswith(":loop"); w = w.removesuffix(":loop"); src, _, name = w.partition("="); name = name or src
        R, T, n = joined(glb, src, names); W = forward(names, parent, rest, above, R, T, n); q = np.stack([R.get(b, np.repeat(rest[i][0][None], n, 0)) for i, b in enumerate(names)], 1)
        for f in range(1, n): flip = (q[f] * q[f - 1]).sum(1) < 0; q[f][flip] *= -1
        t = T.get(names[mover], np.repeat(rest[mover][1][None], n, 0)); Q.append(np.round(q * 32767).astype(np.int16)); P.append(t.astype(np.float32)); m = dict(name=name, first=first, frames=n, loop=loop)
        if loop: m["pace"] = round(pace(names, W), 3)
        if hit: m["hit"] = blow(names, W) if hit == "auto" else float(hit)
        meta.append(m); first += n; print("CLIP", m)
    return np.concatenate(Q), np.concatenate(P), meta


def order(s):
    """bones with parents first"""
    done, todo = [], list(range(len(s["names"])))
    while todo:
        for i in list(todo):
            if s["parent"][i] < 0 or s["parent"][i] in done: done.append(i); todo.remove(i)
    return done


def clips(a):
    libraries = [Glb(x) for x in a.library.split(",")]; g = libraries[0]; s = g.skin() if any("skin" in n for n in g.nodes) else None
    if s is None:  # a library without a mesh: the skeleton comes from the nodes that the clips move
        ids = [i for i, n in enumerate(g.nodes) if n["name"] not in ("Armature",) and "mesh" not in n]; at = {k: i for i, k in enumerate(ids)}; s = dict(names=[g.nodes[i]["name"] for i in ids], parent=[at.get(g.parent.get(i, -1), -1) for i in ids], rest=[g.local(i) for i in ids]); top = next(i for i in ids if g.parent.get(i, -1) not in at); s["above"] = g.world(g.parent[top]) if top in g.parent else np.eye(4)
    o = order(s); names = [s["names"][i] for i in o]; parent = [o.index(s["parent"][i]) if s["parent"][i] >= 0 else -1 for i in o]; rest = [s["rest"][i] for i in o]; mover = names.index("pelvis")
    q, p, meta = bake(libraries, a.names, names, parent, rest, s["above"], mover); save(a.out, dict(bones=names, mover=mover, clips=meta), dict(clip_q=q, clip_p=p))


def shining(page, places, glow):
    """what is not lit but shines: colour[:hue reach[:x,y,z,radius]]"""
    import cv2
    colour, reach, near = (glow.split(":") + ["", ""])[:3]; hsv = lambda x: cv2.cvtColor(np.float32(x) / 255, cv2.COLOR_BGR2HSV); goal = hsv([[[int(colour[i:i + 2], 16) for i in (4, 2, 0)]]])[0, 0]; h, sat, v = np.moveaxis(hsv(page), 2, 0); off = np.abs((h - goal[0] + 180) % 360 - 180)
    step = lambda x, lo, hi: np.clip((x - lo) / (hi - lo), 0, 1); reach = float(reach or 20); on = step(reach + 4 - off, 0, 8) * step(sat, .45, .7) * step(v, .35, .6)
    if near: *at, r = map(float, near.split(",")); on = on * (np.linalg.norm(np.nan_to_num(places, nan=99) - at, axis=2) < r)
    on = cv2.GaussianBlur(on.astype(np.float32), (0, 0), .8); print("GLOW", round(float((on > .5).mean() * 100), 2), "% of the skin"); return on


def seams(spec, P, N, page, places, solid):
    """light in the hollows between the parts of a body, like fire between stones: colour:reach[:share of the surface], the reach as a share of its height"""
    import cv2
    from scipy.spatial import cKDTree
    colour, reach, share = (spec.split(":") + [".16"])[:3]; reach = float(reach) * float(P[:, 1].max()); seen = ~np.isnan(places).any(2); at = places[seen]; dice = np.random.default_rng(7); some = at[dice.permutation(len(at))[:120000]]; n = N[cKDTree(P).query(at)[1]]
    far, near = cKDTree(some).query(at, k=48, distance_upper_bound=reach); there = np.isfinite(far); deep = np.where(there[..., None], np.vstack([some, np.zeros(3)])[near] - at[:, None], 0).sum(1) / np.maximum(there.sum(1), 1)[:, None]; deep = (deep * n).sum(1)
    low, high = np.quantile(deep, (1 - float(share), 1 - float(share) * .35)); x, y, z = (at / P[:, 1].max() * 23).T; own = .72 + .28 * np.sin(x + 2.1 * np.sin(y)) * np.sin(z * 1.3 + y); on = np.zeros(seen.shape, np.float32); on[seen] = np.clip((deep - low) / (high - low), 0, 1) * own; on = cv2.GaussianBlur(on, (0, 0), 1.0)[..., None]
    hue = np.array([int(colour[i:i + 2], 16) for i in (4, 2, 0)], float); ramp = np.where(on < .5, hue * [.1, .25, .6] + (hue - hue * [.1, .25, .6]) * on * 2, hue + (np.array([90, 215, 255]) - hue) * (on * 2 - 1)); cover = np.clip(on * 2.6, 0, 1)
    page[:] = np.round(page * (1 - cover) + ramp * cover); solid[:] = np.minimum(solid, (1 - np.clip(on[..., 0] * 1.3, 0, 1)) * 255); print("SEAMS", round(float((on > .4).mean() * 100), 1), "% of the skin")


def paper(image):
    """the white of the reference picture that clings to leaves and other thin parts takes the colour beside it"""
    import cv2
    white = cv2.dilate(np.uint8((image.min(2) > 200) & (np.ptp(image, 2) < 36)), np.ones((5, 5))); own = white == 0
    label = cv2.distanceTransformWithLabels(white, cv2.DIST_L2, 5, labelType=cv2.DIST_LABEL_PIXEL)[1]; colour = np.zeros((label.max() + 1, 3), np.uint8); colour[label[own]] = image[own]
    print("PAPER", round(float(100 - own.mean() * 100), 2), "% of the skin"); return colour[label]


def grade(image, spec):
    """another palette for a drab skin: dark,middle,bright[:share]; what is left of its own colours gets stronger"""
    stops, share = (spec.split(":") + [".6"])[:2]; stops = np.array([[int(c[i:i + 2], 16) / 255 for i in (4, 2, 0)] for c in stops.split(",")]); x = image[..., :3] / 255; light = x @ [.11, .59, .30]; low, high = np.percentile(light, (4, 97)); t = np.clip((light - low) / (high - low), 0, 1) ** 1.25
    ramp = np.dstack([np.interp(t, (0, .45, 1), stops[:, k]) for k in range(3)]); own = (ramp @ [.11, .59, .30])[..., None] + (x - light[..., None]) * 2.2
    return np.uint8(np.round(255 * np.clip(ramp * float(share) + own * (1 - float(share)), 0, 1)))


def eyes(spec, body, head, at, front, page, places, solid):
    """two lights in the face: colour[:x,y,z,radius of the left one], else where people have them"""
    import cv2
    colour, given = (spec.split(":") + [""])[:2]
    if given: x, y, z, r = map(float, given.split(","))
    else:
        mine = body["P"][(body["W"] * (body["J"] == head)).sum(1) > .6]; wide = np.quantile(mine[:, 0], .95) - np.quantile(mine[:, 0], .05); x, y, r = .21 * wide, at[1] + .5 * wide, .17 * wide; face = mine[(np.abs(mine[:, 0]) < .4 * wide) & (np.abs(mine[:, 1] - y) < .2 * wide)]; z = front * np.quantile(front * face[:, 2], .97)
    far = np.minimum(*(np.linalg.norm((np.nan_to_num(places, nan=99) - [side * x, y, z]) * [1, 1.35, .5], axis=2) for side in (1, -1))); on = cv2.GaussianBlur(np.clip((1.25 * r - far) / (.5 * r), 0, 1).astype(np.float32), (0, 0), .8)
    page[:] = np.round(page * (1 - on[..., None]) + np.array([int(colour[i:i + 2], 16) for i in (4, 2, 0)]) * on[..., None]); solid[:] = np.minimum(solid, (1 - on) * 255); print("EYES", [round(float(v), 3) for v in (x, y, z, r)], round(float((on > .5).sum())), "texels")


def figure(a):
    import cv2
    import chart
    s = Glb(a.body).skin(); o = order(s); names = [s["names"][i] for i in o]; parent = [o.index(s["parent"][i]) if s["parent"][i] >= 0 else -1 for i in o]; rest = [s["rest"][i] for i in o]; inv = s["inv"][o]; back = np.argsort(o); tips = []; world = np.linalg.inv(inv)[:, :3, 3]
    parts = [dict(P=s["P"], N=s["N"], U=s["U"], F=s["F"], J=back[s["J"]], W=s["W"] / s["W"].sum(1, keepdims=True), image=cv2.imread(a.skin or os.path.splitext(a.body)[0] + ".webp"))]
    if a.paper: parts[0]["image"] = paper(parts[0]["image"])
    if a.grade: parts[0]["image"] = grade(parts[0]["image"], a.grade)
    for k, (weapon, hand) in enumerate(a.weapon):
        g = Glb(f"{a.arms}/{weapon}.glb"); w = g.mesh(); far = w["P"] @ g.world(next(i for i, x in enumerate(g.nodes) if "mesh" in x))[:3, 2]; h = names.index(hand); bone = len(names); names.append(f"weapon{k}"); parent.append(h); rest.append((np.array([0, 0, 0, 1.]), np.zeros(3), np.ones(3))); at = np.linalg.inv(inv[h]); inv = np.concatenate([inv, inv[h][None]]); n = len(w["P"])
        parts.append(dict(P=w["P"] @ at[:3, :3].T + at[:3, 3], N=w["N"] @ at[:3, :3].T, U=w["U"], F=w["F"], J=np.tile([bone, 0, 0, 0], (n, 1)), W=np.tile([1., 0, 0, 0], (n, 1)), image=cv2.imread(f"{a.arms}/{weapon}.png"), sharp=True)); tips.append([bone, [round(float(v), 4) for v in w["P"][far >= np.quantile(far, .985)].mean(0)]])
    if not a.weapon: tips = [[names.index(h), [0, .12, .03]] for h in ("hand_r", "hand_l") if h in names]
    m, page, places = chart.page(parts, a.size); P, N, U, J, W, F = (m[k] for k in "PNUJWF"); solid = np.full(page.shape[:2], 255, np.uint8); top = float(s["P"][:, 1].max())
    for glow in a.glow or []: solid = np.minimum(solid, ((1 - shining(page, places, glow)) * 255).astype(np.uint8))
    lit = solid[..., None] / 255; page = np.uint8(np.round(255 * (page / 255) ** (1 / a.lift) * lit + page * (1 - lit)))
    if a.seams: seams(a.seams, parts[0]["P"], parts[0]["N"], page, places, solid)
    if a.eyes: head = names.index("head"); toe, heel = (names.index(k) if k in names else head for k in ("ball_l", "foot_l")); eyes(a.eyes, parts[0], head, world[head], -1 if world[toe][2] < world[heel][2] else 1, page, places, solid)
    cv2.imwrite(f"{a.outdir}/{a.name}.mips.webp", np.dstack([page, solid]), [cv2.IMWRITE_WEBP_QUALITY, 90])
    # places as shares of the farthest coordinate; the game adds the ink line around the figure by itself
    span = float(np.abs(P).max()); w8 = np.round(W * 255).astype(int); w8[:, 0] += 255 - w8.sum(1); assert len(P) < 65536
    arrays = dict(pos=np.round(P / span * 32767).astype(np.int16), nrm=np.round(N * 127).astype(np.int8), uv=np.round(U.clip(0, 1) * 65535).astype(np.uint16), joint=J.astype(np.uint8), weight=w8.astype(np.uint8), index=F.astype(np.uint16),
                  rest_q=np.array([r[0] for r in rest], np.float32), rest_p=np.array([r[1] for r in rest], np.float32), inverse=inv[:, :3].astype(np.float32), above=s["above"][:3].astype(np.float32)); head = dict(bones=names, parent=parent, span=span, tall=round(top, 4), faces=len(F), tips=tips)
    if a.clips: mover = names.index(a.mover); q, p, meta = bake([Glb(a.body)], a.clips, names, parent, rest, s["above"], mover); arrays |= dict(clip_q=q, clip_p=p); head |= dict(mover=mover, clips=meta)
    save(f"{a.outdir}/{a.name}.fig", head, arrays)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(); sub = ap.add_subparsers(dest="do"); c = sub.add_parser("clips"); c.add_argument("library"); c.add_argument("out"); c.add_argument("names", nargs="+")
    f = sub.add_parser("figure"); f.add_argument("name"); f.add_argument("body"); f.add_argument("outdir"); f.add_argument("--skin"); f.add_argument("--paper", action="store_true"); f.add_argument("--size", type=int, default=768); f.add_argument("--glow", action="append"); f.add_argument("--lift", type=float, default=1, help="brighter (above 1) or darker (below 1) middle tones of what does not shine"); f.add_argument("--seams", help=seams.__doc__); f.add_argument("--grade", help=grade.__doc__); f.add_argument("--eyes", help=eyes.__doc__); f.add_argument("--arms", default="weapons"); f.add_argument("--weapon", nargs=2, action="append", default=[]); f.add_argument("--clips", nargs="+"); f.add_argument("--mover", default="root")
    a = ap.parse_args(); globals()[a.do](a)
