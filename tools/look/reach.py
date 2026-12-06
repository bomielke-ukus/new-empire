"""Ground-level reach of every building set, as export.py's check computes
it (the idle model's vertices at z <= 0.1, the largest |x| or |y|), without
rendering: a second or so a set (docs/look/buildings.md, "Inside the
footprint").

    /usr/bin/python3.13 tools/look/reach.py [--only NAME ...] [--mods greek ...] [--detail]

--detail lists, for a set within 0.005 of its edge or past it, the meshes
that reach furthest (name, parents, materials, the farthest vertex).
"""
import argparse
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import bpy  # noqa: E402,F401
import numpy as np  # noqa: E402
import export  # noqa: E402
import export_all  # noqa: E402

BUILDING_MODS = ("greek", "egyptian", "mesopotamian", "asian", "greek_early",
                 "egyptian_early", "mesopotamian_early", "asian_early")


def offenders(half, top=8):
    """Objects with ground-level vertices outside half."""
    dg = bpy.context.evaluated_depsgraph_get()
    out = []
    for ob in bpy.context.scene.objects:
        if ob.type != "MESH" or ob.get("export_ground"):
            continue
        ev = ob.evaluated_get(dg)
        me = ev.data
        n = len(me.vertices)
        if not n:
            continue
        co = np.empty(n * 3)
        me.vertices.foreach_get("co", co)
        co = co.reshape(-1, 3)
        M = np.array(ev.matrix_world)
        w = co @ M[:3, :3].T + M[:3, 3]
        w = w[w[:, 2] <= 0.1]
        if not len(w):
            continue
        r = max(np.abs(w[:, 0]).max(), np.abs(w[:, 1]).max())
        if r > half - 0.005:
            i = np.argmax(np.maximum(np.abs(w[:, 0]), np.abs(w[:, 1])))
            chain = []
            q = ob.parent
            while q is not None and len(chain) < 3:
                chain.append(q.name)
                q = q.parent
            mats = ",".join(m.name for m in ob.data.materials if m)[:30]
            out.append((r, ob.name + " <" + "/".join(chain) + "> [" + mats + "]",
                        tuple(float(v) for v in np.round(w[i], 3))))
    out.sort(reverse=True)
    return out[:top]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--only", nargs="+")
    ap.add_argument("--mods", nargs="+", default=BUILDING_MODS)
    ap.add_argument("--detail", action="store_true")
    a = ap.parse_args()
    sets = export_all.load_sets()
    rows = []
    for name in sorted(sets):
        mod, e = sets[name]
        if mod not in a.mods or (a.only and name not in a.only):
            continue
        t = time.time()
        builder = export.load_builder(e["func"])
        kwargs = e.get("kwargs") or {}
        tiles = e.get("tiles") or export.CLASSES[e["cls"]][0]
        scale = 1.0
        if e.get("fit"):
            export.build(builder, kwargs, export.GREY)
            model = e.get("model_tiles") or export.model_tiles_estimate()
            scale = e["fit"] / model
        export.build(builder, kwargs, export.GREY, scale, 0.0)
        base = export.subject_points(max_z=0.1)
        reach = max(np.abs(base[:, 0]).max(), np.abs(base[:, 1]).max()) if len(base) else 0
        half = tiles / 2
        flag = "OUTSIDE" if reach > half + 1e-3 else ""
        rows.append((name, reach, half, reach / half, flag))
        print("%-32s %6.3f / %4.2f  %5.3fx %s (%.1fs)" % (name, reach, half, reach / half, flag,
                                                          time.time() - t), flush=True)
        if a.detail and reach > half - 0.005:
            for r, obn, p in offenders(half):
                print("      %6.3f %-60s %s" % (r, obn, p), flush=True)
    print("outside: %d of %d" % (sum(1 for r in rows if r[4]), len(rows)))


if __name__ == "__main__":
    main()
