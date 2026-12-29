"""Reads what the figure files need from a GLB: skinned mesh, skeleton, clips (numpy only)."""
import json, struct
import numpy as np

TYPE = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


class Glb:
    def __init__(self, path):
        raw = open(path, "rb").read(); n = struct.unpack("<I", raw[12:16])[0]; self.j = json.loads(raw[20:20 + n]); self.bin = raw[28 + n:]
        self.nodes = self.j["nodes"]; self.parent = {c: i for i, x in enumerate(self.nodes) for c in x.get("children", [])}

    def read(self, i, unit=True):
        a = self.j["accessors"][i]; v = self.j["bufferViews"][a["bufferView"]]; t, w = TYPE[a["componentType"]], WIDTH[a["type"]]; at = v.get("byteOffset", 0) + a.get("byteOffset", 0); size = np.dtype(t).itemsize * w; step = v.get("byteStride", size)
        x = np.frombuffer(self.bin, np.uint8, count=step * (a["count"] - 1) + size, offset=at); x = np.lib.stride_tricks.as_strided(x, (a["count"], size), (step, 1)).copy().view(t).reshape(a["count"], w)
        return x.astype(np.float64) / np.iinfo(t).max if unit and a.get("normalized") else x

    def local(self, i):
        """rest transform of a node: rotation (xyzw), translation, scale"""
        x = self.nodes[i]
        if "matrix" in x:
            m = np.array(x["matrix"], float).reshape(4, 4).T; s = np.linalg.norm(m[:3, :3], axis=0); return quat(m[:3, :3] / s), m[:3, 3], s
        return np.array(x.get("rotation", [0, 0, 0, 1]), float), np.array(x.get("translation", [0, 0, 0]), float), np.array(x.get("scale", [1, 1, 1]), float)

    def world(self, i):
        q, t, s = self.local(i); m = np.eye(4); m[:3, :3] = mat(q) * s; m[:3, 3] = t; return self.world(self.parent[i]) @ m if i in self.parent else m

    def skin(self):
        """one mesh from every skinned part: positions, normals, uv, joints, weights, triangles and the joint names with their parents and rest transforms"""
        s = self.j["skins"][0]; joints = s["joints"]; P, N, U, J, W, F = [], [], [], [], [], []; base = 0
        for i, x in enumerate(self.nodes):
            if "mesh" not in x or "skin" not in x: continue
            for p in self.j["meshes"][x["mesh"]]["primitives"]:
                a = p["attributes"]; v = self.read(a["POSITION"]).astype(float); P.append(v); N.append(self.read(a["NORMAL"]).astype(float)); U.append(self.read(a["TEXCOORD_0"]).astype(float)); J.append(self.read(a["JOINTS_0"], False).astype(int)); W.append(self.read(a["WEIGHTS_0"]).astype(float)); F.append(self.read(p["indices"]).astype(np.int64).reshape(-1, 3) + base); base += len(v)
        inv = self.read(s["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1).astype(float); names = [self.nodes[k]["name"] for k in joints]; at = {k: n for n, k in enumerate(joints)}
        up = [at.get(self.parent.get(k, -1), -1) for k in joints]; rest = [self.local(k) for k in joints]; tops = [k for k, u in zip(joints, up) if u < 0]
        above = self.world(self.parent[tops[0]]) if tops and tops[0] in self.parent else np.eye(4)
        return dict(P=np.vstack(P), N=np.vstack(N), U=np.vstack(U), J=np.vstack(J), W=np.vstack(W), F=np.vstack(F), inv=inv, names=names, parent=up, rest=rest, above=above)

    def mesh(self):
        """unskinned: every mesh in world space, with uv"""
        P, N, U, F = [], [], [], []; base = 0
        for i, x in enumerate(self.nodes):
            if "mesh" not in x: continue
            m = self.world(i); r = np.linalg.inv(m[:3, :3]).T
            for p in self.j["meshes"][x["mesh"]]["primitives"]:
                a = p["attributes"]; v = self.read(a["POSITION"]).astype(float) @ m[:3, :3].T + m[:3, 3]; n = self.read(a["NORMAL"]).astype(float) @ r.T; P.append(v); N.append(n / np.linalg.norm(n, axis=1, keepdims=True).clip(1e-9)); U.append(self.read(a["TEXCOORD_0"]).astype(float) if "TEXCOORD_0" in a else np.zeros((len(v), 2))); F.append(self.read(p["indices"]).astype(np.int64).reshape(-1, 3) + base); base += len(v)
        return dict(P=np.vstack(P), N=np.vstack(N), U=np.vstack(U), F=np.vstack(F))

    def clip(self, name, bones, rate=30):
        """rotations (frames, bones, xyzw) and translations (frames, bones, 3) at a fixed rate; bones without a track keep None"""
        an = next(a for a in self.j["animations"] if a["name"].replace("_Armature", "") == name); end = 0; tracks = {}
        for c in an["channels"]:
            s = an["samplers"][c["sampler"]]; t = self.read(s["input"]).ravel().astype(float); v = self.read(s["output"]).astype(float); end = max(end, t[-1]); tracks[self.nodes[c["target"]["node"]]["name"], c["target"]["path"]] = (t, v, s.get("interpolation", "LINEAR"))
        n = max(1, round(end * rate)); at = np.arange(n + 1) / rate; R, T = {}, {}
        for (bone, path), (t, v, kind) in tracks.items():
            if bone not in bones or path == "scale": continue
            if kind == "CUBICSPLINE": v = v.reshape(len(t), 3, -1)[:, 1]
            k = np.clip(np.searchsorted(t, at, "right") - 1, 0, max(len(t) - 2, 0)); u = np.zeros(len(at)) if len(t) == 1 else np.clip((at - t[k]) / (t[k + 1] - t[k]), 0, 1)
            if kind == "STEP": u = (u >= 1).astype(float)
            a, b = v[k], v[np.minimum(k + 1, len(v) - 1)]
            if path == "rotation": b = np.where((a * b).sum(1, keepdims=True) < 0, -b, b)
            x = a + (b - a) * u[:, None]
            if path == "rotation": R[bone] = x / np.linalg.norm(x, axis=1, keepdims=True)
            else: T[bone] = x
        return R, T, n + 1


def mat(q):
    x, y, z, w = q; return np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)], [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])


def quat(m):
    t = np.trace(m)
    if t > 0: s = 2 * np.sqrt(t + 1); return np.array([(m[2, 1] - m[1, 2]) / s, (m[0, 2] - m[2, 0]) / s, (m[1, 0] - m[0, 1]) / s, s / 4])
    i = int(np.argmax(np.diag(m))); j, k = (i + 1) % 3, (i + 2) % 3; s = 2 * np.sqrt(max(1 + m[i, i] - m[j, j] - m[k, k], 1e-12)); q = np.zeros(4); q[i] = s / 4; q[j] = (m[j, i] + m[i, j]) / s; q[k] = (m[k, i] + m[i, k]) / s; q[3] = (m[k, j] - m[j, k]) / s; return q
