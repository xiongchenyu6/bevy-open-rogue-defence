"""thin.py <job.npz>   fewer triangles for a welded mesh: v, f and faces (how many) go in, v and f come out

Generated models have thousands of edges where three and more faces meet. Blender's decimation leaves those alone and
takes everything from the rest, which tears big holes; this one does not care how faces are joined.
"""
import sys
import fast_simplification
import numpy as np

job = np.load(sys.argv[1])
v, f, faces = job["v"].astype(np.float32), job["f"].astype(np.int32), int(job["faces"])
for force in (3, 5, 7, 9):  # gently first: that keeps the form best
    if len(f) > 1.03 * faces:
        v, f = fast_simplification.simplify(v, f, target_count=faces, agg=force)
f = f[(f[:, 0] != f[:, 1]) & (f[:, 1] != f[:, 2]) & (f[:, 0] != f[:, 2])]
np.savez(sys.argv[1], v=v, f=f)
