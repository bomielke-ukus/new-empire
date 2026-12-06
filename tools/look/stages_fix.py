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
- Palette hints: the palette is read off the idle render, and a model whose
  walls are mostly in shade (the Greek early hut's lime-washed daub under
  its deep thatch) gave the stages its shaded colour (olive-grey blocks and
  rubble). A builder may set `stage_wall` and `stage_roof` (sRGB base
  colours) on its root (`hint()`); they win over the measured ones.
- The site (construction 0) is sized to the footprint: a 3 x 3 or larger
  building gets more piles of blocks and timber and pegs along its sides,
  not one small pile in a big plot; a flat set gets material too (a farm:
  the first furrows hoed, a bundle of fence stakes and seed sacks; a dock:
  piles driven along its back, a stack of logs and planks), not a bare
  patch of earth.
"""
import math
import random

import numpy as np
from mathutils import Matrix

import lib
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


def clip_below_ground(ob):
    """Takes off what of a mesh lies under the ground (a mound's buried half)."""
    stages.clip_below_ground(ob)
    return ob


def hint(root, wall=None, roof=None):
    """Tell the stages the model's wall and roof colours (sRGB base
    colours), in place of those read off the idle render."""
    if wall is not None:
        root["stage_wall"] = [float(v) for v in wall]
    if roof is not None:
        root["stage_roof"] = [float(v) for v in roof]
    return root


def _hinted(pal):
    import bpy
    out = dict(pal or stages.DEFAULT_PALETTE)
    for ob in bpy.context.scene.objects:
        for key in ("wall", "roof"):
            v = ob.get("stage_" + key)
            if v is not None:
                out[key] = tuple(float(c) for c in v)[:3]
    return out


def _pegs(rect, tiles):
    """Pegs along the sides of a big site, between the corner pegs."""
    x0, y0, x1, y1 = rect
    wood = lib.mat(stages.TIMBER, rough=0.85)
    for (ax, ay, bx, by) in ((x0 + 0.03, y0 + 0.03, x1 - 0.03, y0 + 0.03), (x1 - 0.03, y0 + 0.03, x1 - 0.03, y1 - 0.03),
                             (x1 - 0.03, y1 - 0.03, x0 + 0.03, y1 - 0.03), (x0 + 0.03, y1 - 0.03, x0 + 0.03, y0 + 0.03)):
        n = int(math.hypot(bx - ax, by - ay) / 0.7)
        for k in range(1, n):
            t = k / n
            stages._box((0.03, 0.03, 0.2), (ax + (bx - ax) * t, ay + (by - ay) * t, 0.1), wood, name="stage_peg")


def _site_extras(rect, tiles, pal, mode, rnd):
    """More material on a site, so it reads as one at its footprint's size."""
    x0, y0, x1, y1 = rect
    w, d = x1 - x0, y1 - y0

    def at(u, v):
        return x0 + w * u, y0 + d * v
    if mode != "flat":
        if tiles < 3:
            return
        _pegs(rect, tiles)
        # stage.site's one pile grows a tower of single blocks past ten:
        # several piles of ten instead
        import bpy
        for ob in list(bpy.context.scene.objects):
            if ob.name.startswith("stage_block"):
                bpy.data.objects.remove(ob, do_unlink=True)
        big = tiles >= 4
        s = 1.25 if big else 1.0
        blocks = [(0.68, 0.3), (0.28, 0.27), (0.74, 0.76)] + ([(0.2, 0.78), (0.86, 0.5), (0.5, 0.88)] if big else [])
        timber = [(0.72, 0.56, "y")] + ([(0.42, 0.36, "x"), (0.3, 0.55, "y")] if big else [])
        for (u, v) in blocks:
            stages.block_pile(*at(u, v), 10, pal["wall"], rnd, s)
        for (u, v, ax) in timber:
            stages.timber_stack(*at(u, v), 6 if big else 5, rnd, length=0.75 if big else 0.6, axis=ax)
        return
    earth = lib.mat(tuple(v * 0.8 for v in stages.EARTH), rough=1.0)
    if tiles <= 2:
        # a farm: the first furrows hoed along the back, stakes for the
        # fence, seed in sacks
        for k in range(4):
            yy = y1 - 0.22 - k * 0.14
            stages._box((w * (0.62 - 0.1 * k), 0.06, 0.02), (x0 + 0.12 + w * (0.31 - 0.05 * k), yy, 0.012), earth,
                        name="stage_furrow")
        stages.timber_stack(*at(0.7, 0.3), 5, rnd, length=0.5, axis="y")
        linen = lib.mat((0.86, 0.80, 0.64), rough=0.95)
        for k, (u, v) in enumerate(((0.3, 0.26), (0.38, 0.22), (0.33, 0.34))):
            ob = lib.blob(0.08, loc=(*at(u, v), 0.07), m=linen, scale=(1.0, 0.9, 1.15), seed=rnd.randrange(1 << 16),
                          rough=0.12, subdiv=2, name="stage_sack")
            stages.clip_below_ground(ob)
        return
    # a dock: a row of piles driven along the back, logs and planks stacked
    dark = lib.mat(tuple(v * 0.7 for v in stages.TIMBER), rough=0.9)
    n = max(3, int(w / 0.45))
    for k in range(n + 1):
        x = x0 + 0.15 + (w - 0.3) * k / n
        stages._box((0.07, 0.07, 0.34), (x, y1 - 0.2, 0.17), dark, name="stage_pile")
    stages.timber_stack(*at(0.32, 0.58), 6, rnd, length=0.8, axis="x")
    stages.timber_stack(*at(0.68, 0.42), 5, rnd, length=0.7, axis="y")
    plank = lib.mat(tuple(min(1, v * 1.12) for v in stages.TIMBER), rough=0.8)
    for k in range(4):
        cx, cy = at(0.36, 0.3)
        stages._box((0.7, 0.12, 0.02), (cx + rnd.uniform(-0.02, 0.02), cy, 0.01 + 0.02 * k), plank,
                    rot=(0, 0, rnd.uniform(-0.05, 0.05)), name="stage_plank")


def apply(stage, tiles, pal=None, seed=0, mode="building"):
    kind, index = stage
    pal = _hinted(pal)
    rect = stages.measure(tiles)[1] if (kind, index) == ("construction", 0) else None
    _apply(stage, tiles, pal, seed, mode)
    if rect is not None:
        _site_extras(rect, tiles, pal, mode, random.Random(seed * 31 + 7))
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
