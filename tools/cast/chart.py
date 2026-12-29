"""Lays the surface of a figure out anew on one square page: few large pieces instead of thousands of crumbs, so that the skin stays clean when it is drawn small."""
import cv2
import numpy as np
import xatlas


def weld(P, N, sharp):
    """one vertex per place (and per direction where edges are to stay hard): first use of each, new number of each old one"""
    key = np.round(P / 1e-4)
    if sharp: key = np.hstack([key, np.round(N * 8)])
    _, first, number = np.unique(key.astype(np.int64), axis=0, return_index=True, return_inverse=True); return first, number.ravel()


def page(parts, size, padding=3):
    """parts: dicts with P, N, U, F, image and any other values per vertex; sharp keeps hard edges. Returns the merged part, its page and where every texel lies on the figure (nan between the pieces)."""
    atlas, sources = xatlas.Atlas(), []
    for part in parts:
        first, number = weld(part["P"], part["N"], part.get("sharp")); F = number[part["F"]]; whole = (F[:, 0] != F[:, 1]) & (F[:, 1] != F[:, 2]) & (F[:, 2] != F[:, 0]); N = np.zeros((len(first), 3)); np.add.at(N, number, part["N"]); N /= np.linalg.norm(N, axis=1, keepdims=True).clip(1e-9)
        atlas.add_mesh(part["P"][first].astype(np.float32), F[whole].astype(np.uint32), N.astype(np.float32)); sources.append((part, first, part["F"][whole], N))
    charts, pack = xatlas.ChartOptions(), xatlas.PackOptions(); charts.max_cost = 6.0; charts.normal_deviation_weight = 1.2; pack.padding = padding; pack.resolution = size; pack.bruteForce = True; density = 0.0
    while True:
        pack.texels_per_unit = density; atlas.generate(charts, pack)
        if atlas.atlas_count == 1: break
        density = atlas.texels_per_unit * .97
    B = 2 * size; ids = np.full((B, B), -1, np.int32); old, new, places, merged, base, faces = [], [], [], {}, 0, 0; keys = [k for k in parts[0] if k not in ("F", "image", "sharp")]
    for k, (part, first, F, N) in enumerate(sources):
        back, index, uv = atlas[k]; index = index.astype(np.int64); take = first[back]
        for name in keys: merged.setdefault(name, []).append(uv if name == "U" else N[back] if name == "N" else part[name][take])
        merged.setdefault("F", []).append(index + base); base += len(uv)
        for i, corner in enumerate(np.round(uv[index] * B * 256).astype(np.int32)): cv2.fillConvexPoly(ids, corner, faces + i, shift=8)
        old.append(part["U"][F]); new.append(uv[index]); places.append(part["P"][F]); faces += len(F)
    owner = np.concatenate([np.full(len(o), k) for k, o in enumerate(old)]); old, new, places = map(np.concatenate, (old, new, places)); y, x = np.nonzero(ids >= 0); f = ids[y, x]; p = np.stack([x + .5, y + .5], 1) / B
    a, b, c = new[f, 0], new[f, 1], new[f, 2]; e1, e2, d = b - a, c - a, p - a; area = e1[:, 0] * e2[:, 1] - e1[:, 1] * e2[:, 0]; area[np.abs(area) < 1e-12] = 1e-12
    v = (d[:, 0] * e2[:, 1] - d[:, 1] * e2[:, 0]) / area; w = (e1[:, 0] * d[:, 1] - e1[:, 1] * d[:, 0]) / area; share = np.clip(np.stack([1 - v - w, v, w], 1), 0, 1); share /= share.sum(1, keepdims=True)
    skin = np.zeros((B, B, 3), np.uint8); at = np.full((B, B, 3), np.nan, np.float32); at[y, x] = (places[f] * share[..., None]).sum(1); uv = (old[f] * share[..., None]).sum(1)
    for k, (part, *_) in enumerate(sources):
        image = part["image"]; mine = owner[f] == k; h, width = image.shape[:2]; mx, my = np.full((B, B), -9, np.float32), np.full((B, B), -9, np.float32); mx[y[mine], x[mine]] = uv[mine, 0] * width - .5; my[y[mine], x[mine]] = uv[mine, 1] * h - .5; got = cv2.remap(image, mx, my, cv2.INTER_LINEAR, borderMode=cv2.BORDER_REPLICATE); skin[y[mine], x[mine]] = got[y[mine], x[mine]]
    # between the pieces the colour of the nearest one goes on
    _, near = cv2.distanceTransformWithLabels((ids < 0).astype(np.uint8), cv2.DIST_L2, 5, labelType=cv2.DIST_LABEL_PIXEL); colour = np.zeros((near.max() + 1, 3), np.uint8); colour[near[y, x]] = skin[y, x]; skin = colour[near]
    print("CHARTS", atlas.chart_count, "use", round(float((ids >= 0).mean() * 100)), "% of the page,", round(atlas.texels_per_unit), "texels a metre,", base, "corners")
    return {k: np.concatenate(v) for k, v in merged.items()}, cv2.resize(skin, (size, size), interpolation=cv2.INTER_AREA), at[::2, ::2]
