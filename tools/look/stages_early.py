"""A fix to stages.py's construction frames for the early looks only
(docs/look/buildings.md, "Stage fixes outside stages.py"), imported by
early.py, so only the early sets' export hashes cover it.

stages.cut_model drops a roof above 25% of the height, or crossing the
cut, when it mostly faces up or is the roof's colour. Steep thatch is
neither: its courses are thick slabs pitched past 55 degrees, in a
procedural straw material, so they were sliced and the cut showed each
slab's dark underside in the 70% frame. Here every early thatch roof (a
mesh named "roof" in a "thatch" material, early.py) goes with the rest of
the roof under the same rule: never half a thatch.

Wraps stages.cut_model in the export process, as stages_fix.py does for
its two functions; fold it into stages.py the next time the units are
re-exported anyway.
"""
import bpy

import stages

_cut_model = stages.cut_model


def _thatch_roof(ob):
    if ob.type != "MESH" or not ob.name.startswith("roof"):
        return False
    return any(m is not None and m.name.startswith("thatch") for m in ob.data.materials)


def cut_model(z, height, roof=None, cap=None):
    dg = bpy.context.evaluated_depsgraph_get()
    for ob in stages._model_objects():
        if not _thatch_roof(ob):
            continue
        a, b = stages._world_bounds(ob, dg)
        if a[2] >= 0.25 * height or b[2] > z + 1e-4:
            bpy.data.objects.remove(ob, do_unlink=True)
    bpy.context.view_layer.update()
    _cut_model(z, height, roof, cap)


stages.cut_model = cut_model
