"""Two fixes to stages.py's construction stages and rubble, for buildings
only (docs/look/buildings.md, "How the kit makes them").

stages.py is also in every unit set's export hash (export_all.digest), so
an edit there would make every unit set stale. Until the units are
re-exported anyway, the building modules import this module, which wraps
two of stages.py's functions in the export process; fold it into stages.py
then and drop the import.

- `palette`: the wall is the commonest colour in the picture's lower half,
  which on a glazed gate (the Ishtar gate) is the blue glaze, so its rubble
  came out blue. A strongly saturated wall colour gives way to the
  commonest earthy one when there is one.
- `apply`: in a flat set (a farm), the field's crops are cut at 35% and 70%
  of the *tallest* thing (the field shelter), which leaves them whole. Now
  every low plant on the field (anything standing on it at least 0.1 and
  at most 0.6 tall) is also squashed to 35% / 70% of its height, so the crop grows
  through the stages.
"""
import numpy as np
from mathutils import Matrix

import stages

_palette = stages.palette
_apply = stages.apply


def _sat(c):
    c = np.asarray(c, float)
    return (c.max() - c.min()) / max(c.max(), 1e-3)


def palette(rgba, mask=None):
    pal = _palette(rgba, mask)
    if _sat(pal["wall"]) < 0.5:
        return pal
    # find the commonest unsaturated colour in the lower half
    a = rgba[..., 3]
    keep = a > 0.95
    if mask is not None:
        keep &= mask < 0.05
    ys = np.nonzero(keep)[0]
    if not len(ys):
        return pal
    px = rgba[..., :3][keep]
    low = px[ys > ys.min() + 0.5 * (ys.max() - ys.min())]
    if len(low) < 50:
        return pal
    mx, mn = low.max(1), low.min(1)
    sat = (mx - mn) / np.maximum(mx, 1e-3)
    lum = low @ np.array([0.299, 0.587, 0.114])
    earthy = low[(sat < 0.45) & (lum > 0.25) & (lum < 0.95) & (low[:, 0] > low[:, 2] * 1.08)]
    if len(earthy) >= 0.03 * len(low):
        wall = np.median(earthy, axis=0) * 0.92
    else:            # glaze all over: the brick behind it
        wall = np.array(stages.DEFAULT_PALETTE["wall"])
    out = dict(pal)
    out["wall"] = tuple(float(v) for v in np.clip(wall, 0, 1))
    return out


def apply(stage, tiles, pal=None, seed=0, mode="building"):
    _apply(stage, tiles, pal, seed, mode)
    kind, index = stage
    if mode != "flat" or kind != "construction" or index == 0:
        return
    f = stages.CUTS[index - 1]
    import bpy
    dg = bpy.context.evaluated_depsgraph_get()
    for ob in stages._model_objects():
        if ob.type != "MESH" or ob.name.startswith("stage"):
            continue
        a, b = stages._world_bounds(ob, dg)
        if a[2] > 0.15 or b[2] > 0.6 or b[2] - a[2] < 0.1:
            continue
        base = a[2]
        S = Matrix.Translation((0, 0, base)) @ Matrix.Diagonal((1, 1, f, 1)) @ Matrix.Translation((0, 0, -base))
        ob.matrix_world = S @ ob.matrix_world
    bpy.context.view_layer.update()


stages.palette = palette
stages.apply = apply
