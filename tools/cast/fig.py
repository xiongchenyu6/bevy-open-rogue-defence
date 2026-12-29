"""Figure files of the game: one binary with mesh, skeleton and clips, one webp skin (see src/game/figures/file.rs for the reader).

fig.py clips <library.glb> <out.fig> name[=as][:loop][@contact]...   shared clips; contact is the moment of the blow in seconds
fig.py figure <name> <body.glb> <outdir> [--skin body.webp] [--size 768] [--weapon w.glb w.webp hand_r]... [--clips name[:loop][@contact] ...]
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


def bake(glb, wanted, names, parent, rest, above, mover):
    """clips as one run of frames: rotations as 16 bit quaternions, the mover's position in floats"""
    Q, P, meta, first = [], [], [], 0
    for w in wanted:
        w, _, hit = w.partition("@"); loop = w.endswith(":loop"); w = w.removesuffix(":loop"); src, _, name = w.partition("="); name = name or src
        R, T, n = glb.clip(src, names); W = forward(names, parent, rest, above, R, T, n); q = np.stack([R.get(b, np.repeat(rest[i][0][None], n, 0)) for i, b in enumerate(names)], 1)
        for f in range(1, n): flip = (q[f] * q[f - 1]).sum(1) < 0; q[f][flip] *= -1
        t = T.get(names[mover], np.repeat(rest[mover][1][None], n, 0)); Q.append(np.round(q * 32767).astype(np.int16)); P.append(t.astype(np.float32)); m = dict(name=name, first=first, frames=n, loop=loop)
        if loop: m["pace"] = round(pace(names, W), 3)
        if hit: m["hit"] = float(hit)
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
    g = Glb(a.library); s = g.skin() if any("skin" in n for n in g.nodes) else None
    if s is None:  # a library without a mesh: the skeleton comes from the nodes that the clips move
        ids = [i for i, n in enumerate(g.nodes) if n["name"] not in ("Armature",) and "mesh" not in n]; at = {k: i for i, k in enumerate(ids)}; s = dict(names=[g.nodes[i]["name"] for i in ids], parent=[at.get(g.parent.get(i, -1), -1) for i in ids], rest=[g.local(i) for i in ids]); top = next(i for i in ids if g.parent.get(i, -1) not in at); s["above"] = g.world(g.parent[top]) if top in g.parent else np.eye(4)
    o = order(s); names = [s["names"][i] for i in o]; parent = [o.index(s["parent"][i]) if s["parent"][i] >= 0 else -1 for i in o]; rest = [s["rest"][i] for i in o]; mover = names.index("pelvis")
    q, p, meta = bake(g, a.names, names, parent, rest, s["above"], mover); save(a.out, dict(bones=names, mover=mover, clips=meta), dict(clip_q=q, clip_p=p))


def figure(a):
    import cv2
    s = Glb(a.body).skin(); o = order(s); names = [s["names"][i] for i in o]; parent = [o.index(s["parent"][i]) if s["parent"][i] >= 0 else -1 for i in o]; rest = [s["rest"][i] for i in o]; inv = s["inv"][o]; back = np.argsort(o)
    P, N, U, J, W, F = s["P"], s["N"], s["U"], back[s["J"]], s["W"], s["F"]; W = W / W.sum(1, keepdims=True); skin = cv2.imread(a.skin or os.path.splitext(a.body)[0] + ".webp"); S = a.size; page = [cv2.resize(skin, (S, S), interpolation=cv2.INTER_AREA)]; extra = len(a.weapon)
    if extra: H = S + S // 2; U = U * [1, S / H]; page.append(np.zeros((S // 2, S, 3), np.uint8))
    for k, (path, tex, hand) in enumerate(a.weapon):
        w = Glb(path).mesh(); h = names.index(hand); bone = len(names); names.append(f"weapon{k}"); parent.append(h); rest.append((np.array([0, 0, 0, 1.]), np.zeros(3), np.ones(3))); at = np.linalg.inv(inv[h]); inv = np.concatenate([inv, inv[h][None]])
        P = np.vstack([P, w["P"] @ at[:3, :3].T + at[:3, 3]]); N = np.vstack([N, w["N"] @ at[:3, :3].T]); U = np.vstack([U, w["U"] * [.5, S / 2 / H] + [.5 * k, S / H]]); F = np.vstack([F, w["F"] + len(J)]); n = len(w["P"]); J = np.vstack([J, np.tile([bone, 0, 0, 0], (n, 1))]); W = np.vstack([W, np.tile([1., 0, 0, 0], (n, 1))]); page[1][:, k * S // 2:(k + 1) * S // 2] = cv2.resize(cv2.imread(tex), (S // 2, S // 2), interpolation=cv2.INTER_AREA)
    cv2.imwrite(f"{a.outdir}/{a.name}.webp", np.vstack(page), [cv2.IMWRITE_WEBP_QUALITY, 90])
    # ink line: the same surface again, inside out, pushed along normals that are shared by all corners at one place
    _, one = np.unique(np.round(P / 1e-4).astype(np.int64), axis=0, return_inverse=True); one = one.ravel(); soft = np.zeros((one.max() + 1, 3)); np.add.at(soft, one, N); soft = soft[one]; soft /= np.linalg.norm(soft, axis=1, keepdims=True).clip(1e-6)
    i8 = lambda n, w: np.hstack([np.round(n * 127), np.full((len(n), 1), w)]).astype(np.int8); w8 = np.round(W * 255).astype(int); w8[:, 0] += 255 - w8.sum(1); n = len(P); shell = F[:, ::-1] + n
    arrays = dict(pos=np.vstack([P, P]).astype(np.float32), nrm=np.vstack([i8(N, 0), i8(soft, 127)]), uv=np.round(np.vstack([U, U]).clip(0, 1) * 65535).astype(np.uint16), joint=np.vstack([J, J]).astype(np.uint8), weight=np.vstack([w8, w8]).astype(np.uint8), index=np.vstack([F, shell]).astype(np.uint32),
                  rest_q=np.array([r[0] for r in rest], np.float32), rest_p=np.array([r[1] for r in rest], np.float32), inverse=inv[:, :3].astype(np.float32), above=s["above"][:3].astype(np.float32)); head = dict(bones=names, parent=parent, tall=round(float(P[:len(s["P"]), 1].max()), 4), faces=len(F))
    if a.clips: mover = names.index(a.mover); q, p, meta = bake(Glb(a.body), a.clips, names, parent, rest, s["above"], mover); arrays |= dict(clip_q=q, clip_p=p); head |= dict(mover=mover, clips=meta)
    save(f"{a.outdir}/{a.name}.fig", head, arrays)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(); sub = ap.add_subparsers(dest="do"); c = sub.add_parser("clips"); c.add_argument("library"); c.add_argument("out"); c.add_argument("names", nargs="+")
    f = sub.add_parser("figure"); f.add_argument("name"); f.add_argument("body"); f.add_argument("outdir"); f.add_argument("--skin"); f.add_argument("--size", type=int, default=768); f.add_argument("--weapon", nargs=3, action="append", default=[]); f.add_argument("--clips", nargs="+"); f.add_argument("--mover", default="root")
    a = ap.parse_args(); globals()[a.do](a)
