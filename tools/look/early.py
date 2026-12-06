"""The shared kit for the early looks (docs/look/buildings.md, "Which look"):
what a town is built of before the Bronze Age, in every architecture.

The early looks are the Stone and Tool Ages' buildings: the same kinds,
footprints, props and attachment points as the late ones (greek.py,
egyptian.py, mesopotamian.py, asian.py), in humble materials. They live in
modules of their own (greek_early.py, ...), so the late sets keep their
export hashes; this kit holds what they share: thatch, wattle, daub,
fieldstone, rough logs.

Everything here builds into a `parent` in its frame, as the architecture
modules' helpers do. Roof meshes are named "roof" (place_fires and the
stages treat them as roofs).
"""
import math
import random
from math import atan2, cos, hypot, pi, sin

import bpy  # noqa: F401  (before bmesh)
import bmesh  # noqa: F401
from mathutils import Vector

import lib
from lib import blob, box, cyl, empty, mat, mesh, sphere
import greek
import stages_early  # noqa: F401  (construction stages: never half a thatch, see its docstring)
from greek import noisy, rod, tint

# --- materials ------------------------------------------------------------

THATCH = (0.78, 0.61, 0.32)        # golden thatch
THATCH_OLD = (0.66, 0.54, 0.32)    # weathered, greyer
THATCH_DK = (0.50, 0.38, 0.20)     # ridge rolls, bindings
DAUB = (0.82, 0.68, 0.50)          # clay daub over wattle
DAUB_LT = (0.90, 0.82, 0.66)       # lime-washed daub
FIELDSTONE = (0.62, 0.59, 0.54)
LOG = (0.47, 0.33, 0.21)
LOG_DK = (0.34, 0.24, 0.15)
HIDE = (0.70, 0.56, 0.40)          # undyed leather and hide
WATTLE = (0.52, 0.38, 0.24)


def _streak(rgb, axis, amt, scale, key):
    """A colour streaked along `axis` (the straws' direction): noise squashed
    along it, so it varies across the straws and little along them."""
    def build(nt, bsdf):
        tc = nt.nodes.new("ShaderNodeTexCoord")
        mp = nt.nodes.new("ShaderNodeMapping")
        sx = {"x": (1.0, 9.0, 9.0), "y": (9.0, 1.0, 9.0), "z": (9.0, 9.0, 1.0)}[axis]
        mp.inputs["Scale"].default_value = sx
        n = nt.nodes.new("ShaderNodeTexNoise")
        n.inputs["Scale"].default_value = scale
        n.inputs["Detail"].default_value = 4.0
        ramp = nt.nodes.new("ShaderNodeValToRGB")
        ramp.color_ramp.elements[0].position = 0.30
        ramp.color_ramp.elements[1].position = 0.70
        ramp.color_ramp.elements[0].color = (*lib._lin(tint(rgb, 1 - amt, (0.0, -0.01, -0.02))), 1)
        ramp.color_ramp.elements[1].color = (*lib._lin(tint(rgb, 1 + amt * 0.5)), 1)
        nt.links.new(tc.outputs["Object"], mp.inputs["Vector"])
        nt.links.new(mp.outputs["Vector"], n.inputs["Vector"])
        nt.links.new(n.outputs["Fac"], ramp.inputs["Fac"])
        nt.links.new(ramp.outputs["Color"], bsdf.inputs["Base Color"])
        bsdf.inputs["Roughness"].default_value = 0.95
    return greek._node_mat(("streak", key, rgb, axis, amt, scale), build)


# A thatch's straws run down its slope: the shader takes the surface's
# horizontal tangent (across the straws) from its normal and stretches its
# noise along the slope, so the straw shows as streaks on any roof (gable,
# hip, cone, lean-to) without UVs. The roof builders also darken each
# course's lowest edge (the "thatch_dk" point attribute, 1 at the eave):
# the courses read as steps, the eave as a dark line. Named "thatch" (the
# early stage fix, stages_early.py, finds the roofs by it).
THATCH_ATTR = "thatch_dk"


def _thatch_mat(rgb, amt, scale, key):
    def build(nt, bsdf):
        tc = nt.nodes.new("ShaderNodeTexCoord")
        cr = nt.nodes.new("ShaderNodeVectorMath")
        cr.operation = "CROSS_PRODUCT"
        cr.inputs[1].default_value = (0.0, 0.0, 1.0)
        nt.links.new(tc.outputs["Normal"], cr.inputs[0])
        nm = nt.nodes.new("ShaderNodeVectorMath")
        nm.operation = "NORMALIZE"
        nt.links.new(cr.outputs["Vector"], nm.inputs[0])
        dot = nt.nodes.new("ShaderNodeVectorMath")
        dot.operation = "DOT_PRODUCT"
        nt.links.new(tc.outputs["Object"], dot.inputs[0])
        nt.links.new(nm.outputs["Vector"], dot.inputs[1])
        sep = nt.nodes.new("ShaderNodeSeparateXYZ")
        nt.links.new(tc.outputs["Object"], sep.inputs[0])
        zs = nt.nodes.new("ShaderNodeMath")
        zs.operation = "MULTIPLY"
        zs.inputs[1].default_value = 0.07          # slow along the straws
        nt.links.new(sep.outputs["Z"], zs.inputs[0])
        comb = nt.nodes.new("ShaderNodeCombineXYZ")
        nt.links.new(dot.outputs["Value"], comb.inputs["X"])
        nt.links.new(zs.outputs["Value"], comb.inputs["Y"])
        straw = nt.nodes.new("ShaderNodeTexNoise")
        straw.inputs["Scale"].default_value = scale
        straw.inputs["Detail"].default_value = 3.0
        nt.links.new(comb.outputs["Vector"], straw.inputs["Vector"])
        ramp = nt.nodes.new("ShaderNodeValToRGB")
        ramp.color_ramp.elements[0].position = 0.36
        ramp.color_ramp.elements[1].position = 0.64
        ramp.color_ramp.elements[0].color = (*lib._lin(tint(rgb, 1 - amt, (0.0, -0.01, -0.02))), 1)
        ramp.color_ramp.elements[1].color = (*lib._lin(tint(rgb, 1 + amt * 0.45)), 1)
        nt.links.new(straw.outputs["Fac"], ramp.inputs["Fac"])
        # weathered patches, a few per roof
        patch = nt.nodes.new("ShaderNodeTexNoise")
        patch.inputs["Scale"].default_value = 2.2
        patch.inputs["Detail"].default_value = 1.0
        nt.links.new(tc.outputs["Object"], patch.inputs["Vector"])
        pm = nt.nodes.new("ShaderNodeMapRange")
        pm.inputs["To Min"].default_value = 0.84
        pm.inputs["To Max"].default_value = 1.08
        nt.links.new(patch.outputs["Fac"], pm.inputs["Value"])
        # the courses' dark eaves: 1 - 0.58 * thatch_dk
        at = nt.nodes.new("ShaderNodeAttribute")
        at.attribute_name = THATCH_ATTR
        dk = nt.nodes.new("ShaderNodeMapRange")
        dk.inputs["To Min"].default_value = 1.0
        dk.inputs["To Max"].default_value = 0.42
        nt.links.new(at.outputs["Fac"], dk.inputs["Value"])
        f = nt.nodes.new("ShaderNodeMath")
        f.operation = "MULTIPLY"
        nt.links.new(pm.outputs["Result"], f.inputs[0])
        nt.links.new(dk.outputs["Result"], f.inputs[1])
        sc = nt.nodes.new("ShaderNodeVectorMath")
        sc.operation = "SCALE"
        nt.links.new(ramp.outputs["Color"], sc.inputs[0])
        nt.links.new(f.outputs["Value"], sc.inputs["Scale"])
        nt.links.new(sc.outputs["Vector"], bsdf.inputs["Base Color"])
        bsdf.inputs["Roughness"].default_value = 0.95
    return greek._node_mat(("thatch", key, rgb, amt, scale), build)


def thatch(c=THATCH, axis="z", amt=0.26, scale=34.0):
    """Thatch: straw streaked down the slope (whatever the slope; `axis` is
    kept for the callers and only keys the material)."""
    return _thatch_mat(c, amt, scale, axis)


def _eave_shade(ob, dark):
    """Marks the mesh's vertices `dark` (indices) as a course's eave."""
    me = ob.data
    at = me.attributes.new(THATCH_ATTR, "FLOAT", "POINT")
    vals = [0.0] * len(me.vertices)
    for i in dark:
        vals[i] = 1.0
    at.data.foreach_set("value", vals)


def daub(c=DAUB, amt=0.12, scale=4.0):
    """Clay daub or mud plaster, blotchy."""
    return noisy(c, amt, scale, 0.95)


def fieldstone(c=FIELDSTONE, scale=12.0):
    """Rough coursed fieldstone: irregular light and dark stones, dark joints."""
    return greek.courses(c, scale, 0.55, 0.28)


def logwood(c=LOG):
    return _streak(c, "z", 0.18, 5.0, "log")


# --- roofs ------------------------------------------------------------------


def _slab(parent, a0, a1, b0, b1, th, m, name="roof", band=0.09):
    """A thick quad: the top face a0 a1 b1 b0 (eave a, ridge b), pushed down
    along its normal by `th`; a strip `band` wide along the eave is shaded
    dark (thatch_dk)."""
    p = [Vector(v) for v in (a0, a1, b1, b0)]
    nrm = (p[1] - p[0]).cross(p[3] - p[0]).normalized()
    if nrm.z < 0:
        nrm = -nrm
    f = min(0.45, band / max((p[3] - p[0]).length, 1e-6))
    e0, e1 = p[0] + (p[3] - p[0]) * f, p[1] + (p[2] - p[1]) * f
    ring = [p[0], p[1], e1, p[2], p[3], e0]
    q = [v - nrm * th for v in ring]
    vs = [tuple(v) for v in ring + q]
    fs = [(0, 1, 2, 5), (5, 2, 3, 4), (11, 8, 7, 6), (10, 9, 8, 11)]
    fs += [(i, 6 + i, 6 + (i + 1) % 6, (i + 1) % 6) for i in range(6)]
    ob = mesh(vs, fs, m, parent=parent, name=name)
    _eave_shade(ob, (0, 1, 6, 7))
    return ob


def thatch_gable(length, span, h, loc, parent, axis="x", over=0.16, th=0.09, c=THATCH, layers=3,
                 ridge=True, gable=None, seed=0):
    """A thick thatched gable roof, its eaves' wall line at loc.z: each slope
    built of `layers` overlapping courses, each a little proud of the one
    below, so the thatch steps; a ridge roll along the top. `gable` fills
    the end triangles at the wall line (daub, wattle or boards)."""
    e = empty("roof", loc, 0.0 if axis == "x" else pi / 2, parent)
    rnd = random.Random(seed)
    Y = span / 2
    a = h / Y
    L = length / 2 + over * 0.7
    for sg in (-1, 1):
        for k in range(layers):
            t = k / layers
            y0 = sg * (Y + over) * (1 - t)
            z0 = -over * a * (1 - t) + h * t + k * 0.022
            f = 1.0 - 0.05 * k + rnd.uniform(-0.02, 0.02)
            Lk = L + 0.014 * k      # each course a little longer: no two end faces coplanar
            _slab(e, (-Lk, y0, z0), (Lk, y0, z0), (-Lk, 0.0, h + 0.03), (Lk, 0.0, h + 0.03), th,
                  thatch(tint(c, f)))
    # the gable ends: the courses' cut ends, where the two slopes cross
    # under the ridge, read black; a chevron of thatch closes them
    d = th * 1.25 + layers * 0.022
    for sx in (-1, 1):
        x = sx * (L + 0.014 * (layers - 1) + 0.004)
        ye, ze = Y + over, -over * a
        vs = [(x, -ye, ze), (x, 0.0, h + 0.03), (x, ye, ze), (x, ye, ze - d), (x, 0.0, h + 0.03 - d * 1.4),
              (x, -ye, ze - d)]
        mesh(vs, [(0, 1, 4, 5), (1, 2, 3, 4)], thatch(tint(c, 0.8)), parent=e, name="roof")
    if ridge:
        cyl(0.075, 2 * L + 0.08, (0, 0, h + 0.06), thatch(tint(c, 0.72), "x"), rot=(0, pi / 2, 0),
            parent=e, segs=10, name="roof")
        for i in range(max(2, int(2 * L / 0.32))):
            x = -L + 0.12 + i * 0.32
            if x > L - 0.08:
                break
            cyl(0.079, 0.035, (x, 0, h + 0.06), THATCH_DK, rot=(0, pi / 2, 0), parent=e, segs=10)
    if gable is not None:
        for sgn in (-1, 1):
            x = sgn * length / 2
            mesh([(x, -Y, 0), (x, Y, 0), (x, 0, h)], [(0, 1, 2)], gable, parent=e)
    return e


def thatch_hip(sx, sy, h, loc, parent, over=0.16, ridge_frac=0.4, th=0.08, c=THATCH, layers=2, rot_z=0.0,
               seed=0, band=0.09):
    """A thatched hip roof over an sx x sy rectangle (eaves at loc.z), its
    ridge along local X `ridge_frac` of the length; layers step as in
    thatch_gable. ridge_frac 0 makes a pyramid."""
    e = empty("roof", loc, rot_z, parent)
    X, Y = sx / 2 + over, sy / 2 + over
    rx = (sx / 2) * ridge_frac
    zr = h
    rnd = random.Random(seed)
    for k in range(layers):
        t = k / layers
        dz = -over * h / (sy / 2) * (1 - t) + h * t + k * 0.02
        x0, y0 = X * (1 - t) + rx * t + 0.012 * k, Y * (1 - t)
        f = 1.0 - 0.06 * k + rnd.uniform(-0.02, 0.02)
        m = thatch(tint(c, f))
        top = [(-rx, 0, zr + 0.02), (rx, 0, zr + 0.02)]
        corners = [(-x0, -y0, dz), (x0, -y0, dz), (x0, y0, dz), (-x0, y0, dz)]
        bottom = [(x, y, z - th) for x, y, z in corners]
        if rx < 1e-3:
            top = [(0, 0, zr + 0.02)]
        # the eave band: each corner a little way toward its ridge point
        tops = [top[0], top[-1], top[-1], top[0]]
        bf = min(0.4, band / max(y0, 1e-3))
        inner = [tuple(Vector(cv) + (Vector(tv) - Vector(cv)) * bf) for cv, tv in zip(corners, tops)]
        vs = corners + inner + top + bottom
        T = 8                        # first top vertex
        B = T + len(top)             # first bottom vertex
        fs = [(0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7),
              (B, B + 1, 1, 0), (B + 1, B + 2, 2, 1), (B + 2, B + 3, 3, 2), (B + 3, B, 0, 3),
              (B + 3, B + 2, B + 1, B)]
        if len(top) == 2:
            fs += [(4, 5, T + 1, T), (6, 7, T, T + 1), (5, 6, T + 1), (7, 4, T)]
        else:
            fs += [(4, 5, T), (5, 6, T), (6, 7, T), (7, 4, T)]
        ob = mesh(vs, fs, m, parent=e, name="roof")
        _eave_shade(ob, (0, 1, 2, 3, B, B + 1, B + 2, B + 3))
    if rx > 1e-3:
        cyl(0.06, 2 * rx, (0, 0, zr + 0.04), thatch(tint(c, 0.72), "x"), rot=(0, pi / 2, 0), parent=e,
            segs=10, name="roof")
    else:
        sphere(0.07, (0, 0, zr + 0.03), thatch(tint(c, 0.7)), parent=e, segs=10, scale=(1, 1, 0.8), name="roof")
    return e


def _cone_course(x, y, z0, rr, hh, segs, m, parent, band=0.09):
    """One course of a conical thatch: a solid cone of radius rr and height
    hh standing at z0, its eave band shaded dark (thatch_dk)."""
    f = min(0.4, band / max(hypot(rr, hh), 1e-3))
    vs = []
    for ring_f in (0.0, f):
        for i in range(segs):
            a = 2 * pi * i / segs
            vs.append((x + rr * (1 - ring_f) * cos(a), y + rr * (1 - ring_f) * sin(a), z0 + hh * ring_f))
    vs.append((x, y, z0 + hh))
    n, apex = segs, 2 * segs
    fs = [tuple(range(n - 1, -1, -1))]
    fs += [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
    fs += [(n + i, n + (i + 1) % n, apex) for i in range(n)]
    ob = mesh(vs, fs, m, parent=parent, name="roof")
    _eave_shade(ob, range(n))
    return ob


def thatch_cone(r, h, loc, parent, c=THATCH, layers=3, over=0.0, knot=True, segs=20, seed=0, band=0.09):
    """A conical thatched roof of radius r (with its overhang) and height h,
    its eave at loc.z: stepped courses and a bound top-knot."""
    x, y, z = loc
    rnd = random.Random(seed)
    for k in range(layers):
        t = k / layers
        rr = r * (1 - t)
        z0 = z + h * t - 0.06 + k * 0.012
        hh = h * (1 - t) + 0.06
        _cone_course(x, y, z0, rr, hh, segs, thatch(tint(c, 1 - 0.05 * k + rnd.uniform(-0.02, 0.02))), parent,
                     band)
    if knot:
        cyl(0.05, 0.12, (x, y, z + h + 0.02), thatch(tint(c, 0.7)), parent=parent, r_top=0.02, segs=8, name="roof")
        cyl(0.055, 0.025, (x, y, z + h - 0.03), THATCH_DK, parent=parent, segs=8)


def shed_thatch(sx, sy, h, loc, parent, rot_z=0.0, over=0.1, th=0.08, c=THATCH, layers=2):
    """A thatched lean-to: low eave at local -Y (z = loc.z), high edge at +Y."""
    e = empty("roof", loc, rot_z, parent)
    X, Y = sx / 2 + over, sy / 2
    a = h / sy
    for k in range(layers):
        t = k / layers
        y0 = -Y - over + (sy + over) * t
        z0 = -over * a + (h + over * a) * t + k * 0.02
        Xk = X + 0.014 * k
        _slab(e, (-Xk, y0, z0), (Xk, y0, z0), (-Xk, Y + 0.04, h + 0.02), (Xk, Y + 0.04, h + 0.02), th,
              thatch(tint(c, 1 - 0.05 * k)))
    return e


# --- walls and fences ---------------------------------------------------------


def hut_walls(parent, x0, x1, y0, y1, h, z=0.0, wall=None, footing=0.18, foot_m=None, t=0.06):
    """A daubed wall block on a fieldstone footing: the footing a little
    proud, uneven stones along its top."""
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    sx, sy = x1 - x0, y1 - y0
    box((sx, sy, h), (cx, cy, z + h / 2), wall or daub(), parent=parent, bevel=0.025, name="wall")
    if footing:
        box((sx + t, sy + t, footing), (cx, cy, z + footing / 2), foot_m or fieldstone(), parent=parent,
            bevel=0.02, name="wall")


def round_walls(parent, cx, cy, r, h, z=0.0, wall=None, footing=0.12, foot_m=None, segs=20):
    """A round daubed wall on a fieldstone footing."""
    cyl(r, h, (cx, cy, z + h / 2), wall or daub(), parent=parent, segs=segs, name="wall")
    if footing:
        cyl(r + 0.03, footing, (cx, cy, z + footing / 2), foot_m or fieldstone(), parent=parent, segs=segs,
            name="wall")


def wattle(points, parent, h=0.42, post=LOG_DK, weave=WATTLE, t=0.035, step=0.28, seed=0, gap=None):
    """A woven wattle fence along a polyline of (x, y): stakes and a panel
    of woven withies (horizontal bands). `gap` (i, t0, t1) leaves an opening
    in segment i between fractions t0 and t1."""
    rnd = random.Random(seed)
    import egyptian as eg
    wm = eg.stripemat((weave, tint(weave, 0.72), tint(weave, 1.12), tint(weave, 0.86)), 0.035, "z", rough=0.95)
    for j, ((x0, y0), (x1, y1)) in enumerate(zip(points, points[1:])):
        L = hypot(x1 - x0, y1 - y0)
        spans = [(0.0, 1.0)]
        if gap and gap[0] == j:
            spans = [(0.0, gap[1]), (gap[2], 1.0)]
        ang = atan2(y1 - y0, x1 - x0)
        for (t0, t1) in spans:
            if t1 - t0 < 1e-3:
                continue
            ax, ay = x0 + (x1 - x0) * t0, y0 + (y1 - y0) * t0
            bx, by = x0 + (x1 - x0) * t1, y0 + (y1 - y0) * t1
            seg = L * (t1 - t0)
            box((seg, t, h * 0.82), ((ax + bx) / 2, (ay + by) / 2, h * 0.47), wm, rot=(0, 0, ang),
                parent=parent, name="wattle")
            n = max(1, round(seg / step))
            for i in range(n + 1):
                f = i / n
                px, py = ax + (bx - ax) * f, ay + (by - ay) * f
                hh = h + rnd.uniform(0.0, 0.08)
                cyl(0.025, hh, (px, py, hh / 2), post, parent=parent, segs=6, name="stake")


def stakes(points, parent, h=0.7, r=0.045, m=None, step=0.1, seed=0, sharp=True, gap=None):
    """A palisade of pointed stakes along a polyline, a binding rail."""
    rnd = random.Random(seed)
    m = m or logwood()
    for j, ((x0, y0), (x1, y1)) in enumerate(zip(points, points[1:])):
        L = hypot(x1 - x0, y1 - y0)
        n = max(1, round(L / step))
        for i in range(0 if j == 0 else 1, n + 1):
            t = i / n
            if gap and gap[0] == j and gap[1] < t < gap[2]:
                continue
            px, py = x0 + (x1 - x0) * t, y0 + (y1 - y0) * t
            hh = h * rnd.uniform(0.9, 1.06)
            cyl(r, hh, (px, py, hh / 2), m, parent=parent, segs=7, name="stake")
            if sharp:
                cyl(r, 0.1, (px, py, hh + 0.05), tint(LOG, 1.15), parent=parent, r_top=0.004, segs=7,
                    name="stake")
        if gap and gap[0] == j:
            for (t0, t1) in ((0.0, gap[1]), (gap[2], 1.0)):
                rod((x0 + (x1 - x0) * t0, y0 + (y1 - y0) * t0, h * 0.62),
                    (x0 + (x1 - x0) * t1, y0 + (y1 - y0) * t1, h * 0.62), 0.018, LOG_DK, parent)
        else:
            rod((x0, y0, h * 0.62), (x1, y1, h * 0.62), 0.018, LOG_DK, parent)


# --- timber ----------------------------------------------------------------


def post(parent, x, y, h, r=0.045, z=0.0, m=None, fork=False):
    """A rough round post; `fork` a forked top (a crotch for a beam)."""
    cyl(r, h, (x, y, z + h / 2), m or logwood(), parent=parent, segs=8, r_top=r * 0.88, name="post")
    if fork:
        for s in (-1, 1):
            rod((x, y, z + h - 0.02), (x + s * 0.05, y, z + h + 0.09), r * 0.55, LOG, parent)


def log_beam(parent, p0, p1, r=0.04, m=None):
    a, b = Vector(p0), Vector(p1)
    d = b - a
    return cyl(r, d.length, (a + b) / 2, m or logwood(), rot=d.to_track_quat("Z", "Y").to_euler(),
               parent=parent, segs=8, name="beam")


def lashing(parent, at, r=0.05):
    """A twist of cord binding a joint."""
    cyl(r, 0.03, at, THATCH_DK, parent=parent, segs=8)


def ladder(parent, p0, p1, w=0.16, rungs=6, m=LOG):
    p0, p1 = Vector(p0), Vector(p1)
    d = p1 - p0
    side = Vector((-d.y, d.x, 0))
    if side.length < 1e-4:
        side = Vector((1, 0, 0))
    side.normalize()
    for s in (-1, 1):
        rod(p0 + side * s * w / 2, p1 + side * s * w / 2, 0.014, m, parent, 6)
    for i in range(rungs):
        t = (i + 0.7) / (rungs + 0.4)
        q = p0 + d * t
        rod(q - side * w / 2, q + side * w / 2, 0.011, m, parent, 6)


def firewood(parent, x, y, z=0.0, n=(4, 3, 2), L=0.5, r=0.035, rz=0.0):
    """A small stack of split firewood."""
    e = empty("firewood", (x, y, z), rz, parent)
    for row, k in enumerate(n):
        for i in range(k):
            xx = (i - (k - 1) / 2) * r * 2.1
            zz = r + row * r * 1.7
            cyl(r, L, (xx, 0, zz), logwood(), rot=(pi / 2, 0, 0), parent=e, segs=6)
            cyl(r * 0.85, 0.006, (xx, -L / 2 - 0.002, zz), (0.84, 0.66, 0.42), rot=(pi / 2, 0, 0), parent=e,
                segs=6)
    return e


# --- player colour -------------------------------------------------------------


def hide(parent, loc, w, h, player, rz=0.0, frame=True, wave=0.012, seed=0):
    """A dyed hide or blanket stretched on a frame of two posts and a bar,
    in the player's colour: its local -Y faces out."""
    e = empty("hide", loc, rz, parent)
    if frame:
        for s in (-1, 1):
            cyl(0.02, h + 0.2, (s * (w / 2 + 0.04), 0, (h + 0.2) / 2), LOG_DK, parent=e, segs=6)
        rod((-w / 2 - 0.08, 0, h + 0.14), (w / 2 + 0.08, 0, h + 0.14), 0.016, LOG_DK, e)
        greek.cloth(w, h, mat(player, rough=0.8), (0, -0.01, h + 0.13), 0, e, hang=True, wave=wave, nx=5,
                    seed=seed)
    else:
        greek.cloth(w, h, mat(player, rough=0.8), (0, -0.01, 0), 0, e, hang=True, wave=wave, nx=5, seed=seed)
    return e


def hide_shield(parent, loc, rz, player, r=0.14, tilt=0.15):
    """An oval hide shield in the player's colour with a pale rim and boss,
    its face toward local -Y."""
    e = empty("shield", loc, rz, parent)
    e.rotation_euler = (tilt, 0, rz)
    ob = cyl(r, 0.03, (0, 0, 0), mat(player, rough=0.75), rot=(pi / 2, 0, 0), parent=e, segs=14)
    ob.scale = (0.78, 1.0, 1.0)
    ob = cyl(r * 1.06, 0.022, (0, 0.006, 0), HIDE, rot=(pi / 2, 0, 0), parent=e, segs=14)
    ob.scale = (0.78, 1.0, 1.0)
    sphere(r * 0.22, (0, -0.02, 0), LOG_DK, parent=e, segs=8, scale=(1, 0.6, 1))
    return e


def club(parent, p0, p1, r=0.02):
    """A knobbed wooden club."""
    rod(p0, p1, r, LOG, parent, 6, r_top=r * 1.8)
    sphere(r * 2.1, p1, LOG_DK, parent=parent, segs=8)


def stone_spear(parent, p0, p1):
    """A spear with a knapped stone head."""
    a, b = Vector(p0), Vector(p1)
    d = (b - a).normalized()
    rod(a, b - d * 0.08, 0.011, LOG, parent, 5)
    cyl(0.025, 0.11, tuple(b - d * 0.04), FIELDSTONE, rot=d.to_track_quat("Z", "Y").to_euler(), parent=parent,
        r_top=0.002, segs=6)


# --- the yard kinds of the Tool Age: range, stable, market ---------------------


def target(parent, loc, rz, player, r=0.22, arrows=3, seed=0, frame_m=None, stand=0.3):
    """A target of bound straw on a tripod of rough poles, its face toward
    local -Y: painted rings of ochre and the owner's colour round a charcoal
    eye, a few arrows in it. `loc` is the ground under it; its rim `stand`
    above the ground (low, so the earth bank behind it shows)."""
    e = empty("target", loc, rz, parent)
    zc = r + stand
    rot = (pi / 2 - 0.14, 0, 0)
    cyl(r, 0.1, (0, 0.02, zc), "straw", rot=rot, parent=e, segs=16)
    for k in range(3):                 # the bindings round its rim
        cyl(r + 0.006, 0.014, (0, 0.02 - 0.03 + k * 0.03, zc + (k - 1) * 0.004), THATCH_DK, rot=rot, parent=e,
            segs=16)
    for k, (c_, rr) in enumerate((((0.86, 0.56, 0.26), 0.8), (player, 0.6), ((0.86, 0.56, 0.26), 0.36),
                                  ((0.12, 0.09, 0.07), 0.16))):
        cyl(r * rr, 0.01, (0, -0.034 - k * 0.003, zc + 0.006), mat(c_, rough=0.85), rot=rot, parent=e, segs=14)
    rnd = random.Random(seed)
    for i in range(arrows):
        x, z = rnd.uniform(-0.55, 0.55) * r, zc + rnd.uniform(-0.55, 0.55) * r
        rod((x, -0.03, z), (x + rnd.uniform(-0.03, 0.03), -0.24, z + 0.03), 0.005, LOG, e, 4)
        box((0.006, 0.04, 0.03), (x, -0.22, z + 0.03), "white", parent=e)
    fm = frame_m or LOG_DK
    for sx in (-1, 1):
        rod((sx * r * 0.75, 0.0, 0.0), (sx * r * 0.3, 0.05, zc + r * 0.5), 0.016, fm, e, 5)
    rod((0, 0.3, 0.0), (0, 0.06, zc + r * 0.3), 0.016, fm, e, 5)
    return e


def bow_rack(parent, loc, rz=0.0, L=0.7, n=4, pole_m=None):
    """An A-frame of rough poles along local Y hung with bows, side-on to
    local -X; quivers are the caller's."""
    e = empty("bowrack", loc, rz, parent)
    pm = pole_m or LOG_DK
    for y in (-L / 2, L / 2):
        for sx in (-1, 1):
            rod((sx * 0.11, y, 0.0), (0, y, 0.66), 0.015, pm, e, 5)
    rod((0, -L / 2 - 0.04, 0.64), (0, L / 2 + 0.04, 0.64), 0.016, LOG, e, 5)
    for i in range(n):
        greek.bow((-0.03, -L / 2 + 0.1 + i * (L - 0.2) / max(1, n - 1), 0.4), pi / 2, e, 0.46,
                  (LOG_DK, "leather")[i % 2])
    return e


def quiver(parent, loc, player, tilt=0.15, rz=0.0):
    """A quiver of hide full of arrows, banded in the owner's colour."""
    e = empty("quiver", loc, rz, parent)
    e.rotation_euler = (tilt, 0, rz)
    cyl(0.045, 0.3, (0, 0, 0.15), HIDE, parent=e, segs=8, r_top=0.05)
    cyl(0.052, 0.06, (0, 0, 0.22), mat(player, rough=0.75), parent=e, segs=8)
    for k in range(5):
        a = k * 1.3
        p = (0.022 * cos(a), 0.022 * sin(a), 0.3)
        rod(p, (p[0], p[1], 0.4), 0.005, LOG, e, 4)
        box((0.006, 0.03, 0.05), (p[0], p[1], 0.38), ("white", THATCH_DK)[k % 2], parent=e)
    return e


def rag(parent, loc, h, player, seed=0, pole_m=None):
    """A stick with a strip of the owner's cloth flying from it: a lane
    marker, a stall's sign."""
    x, y, z = loc
    rod((x, y, z), (x, y, z + h), 0.012, pole_m or LOG_DK, parent, 5)
    greek.cloth(0.22, 0.1, mat(player, rough=0.8), (x, y, z + h - 0.01), pi / 4, parent, taper=0.7, seed=seed,
                wave=0.03, nx=5)


def log_trough(parent, loc, rz=0.0, L=0.6, m=None):
    """A water trough hollowed out of a log, along local X."""
    e = empty("trough", loc, rz, parent)
    ob = cyl(0.11, L, (0, 0, 0.07), m or logwood(), rot=(0, pi / 2, 0), parent=e, segs=10)
    ob.scale = (1.0, 1.0, 1.0)
    for sx in (-1, 1):
        cyl(0.1, 0.006, (sx * L / 2, 0, 0.07), (0.80, 0.64, 0.42), rot=(0, pi / 2, 0), parent=e, segs=10)
    box((L - 0.08, 0.15, 0.012), (0, 0, 0.15), mat("water", rough=0.15), parent=e)
    box((L - 0.04, 0.17, 0.03), (0, 0, 0.135), mat((0.18, 0.13, 0.09)), parent=e)
    for sx in (-1, 1):
        blob(0.05, (sx * (L / 2 - 0.08), 0.1, 0.02), "rock", (1, 1, 0.6), e, 3 + sx, 0.3, 1)
    return e


def horse_door(parent, x, y, z, coat, mane, blaze=False, w=0.28, h=0.66, half=None, frame_m=None):
    """A stall's doorway in a wall whose face is at y (local -Y outward): a
    dark opening, a half-door (wattle by default), a horse looking out."""
    box((w, 0.03, h), (x, y - 0.004, z + h / 2), mat((0.10, 0.07, 0.05)), parent=parent)
    fm = frame_m or LOG_DK
    for s in (-1, 1):
        box((0.045, 0.05, h + 0.02), (x + s * (w / 2 + 0.02), y - 0.018, z + (h + 0.02) / 2), fm, parent=parent)
    log_beam(parent, (x - w / 2 - 0.07, y - 0.025, z + h + 0.03), (x + w / 2 + 0.07, y - 0.025, z + h + 0.03),
             0.026)
    import egyptian as eg
    hm = half or eg.stripemat((WATTLE, tint(WATTLE, 0.72), tint(WATTLE, 1.12)), 0.035, "h", rough=0.95)
    box((w, 0.035, 0.38), (x, y - 0.03, z + 0.2), hm, parent=parent)
    box((w + 0.02, 0.045, 0.03), (x, y - 0.034, z + 0.4), fm, parent=parent)
    greek.horse_head((x, y - 0.06, z + 0.41), 0, parent, coat, mane, blaze)


HORSE_COATS = [((0.52, 0.34, 0.2), "hair_black", True), ((0.86, 0.80, 0.70), (0.6, 0.55, 0.5), False),
               ((0.24, 0.17, 0.13), "hair_black", False), ((0.70, 0.48, 0.26), (0.36, 0.22, 0.13), True)]


def hay_heap(parent, x, y, z=0.0, s=1.0, seed=0):
    """A loose heap of hay with a few stalks fallen round it."""
    blob(0.24 * s, (x, y, z + 0.06 * s), thatch((0.84, 0.72, 0.40)), (1.25, 1.0, 0.62), parent, seed, 0.12, 2)
    for i in range(6):
        a = i * 1.1 + seed
        rod((x + 0.22 * s * cos(a), y + 0.18 * s * sin(a), z + 0.02),
            (x + 0.32 * s * cos(a + 0.2), y + 0.26 * s * sin(a + 0.2), z + 0.01), 0.006, "straw", parent, 4)


def _cover(parent, w, d, zb, zf, m, sag=0.03, n=5):
    """A sagging cover over a w x d stall, high edge zb at local +Y, low
    edge zf at -Y."""
    vs, fs = [], []
    for i in range(n + 1):
        u = i / n
        for j in range(n + 1):
            v = j / n
            zz = zf + (zb - zf) * v - sag * 4 * u * (1 - u) * (0.4 + 4 * v * (1 - v))
            vs.append(((u - 0.5) * (w + 0.12), (v - 0.5) * (d + 0.14), zz))
    for i in range(n):
        for j in range(n):
            k = i * (n + 1) + j
            fs.append((k, k + n + 1, k + n + 2, k + 1))
    return mesh(vs, fs, m, parent=parent, smooth=True, name="awning")


def stall(parent, loc, rz, player, w=0.66, d=0.46, goods=0, seed=0, cover="cloth", cover_c=None, post_m=None,
          thatch_c=THATCH):
    """A market stall of the first towns: four rough posts, a counter of a
    split log on two stones, a cover sloping to the front (local -Y): a dyed
    cloth in the owner's colour with an undyed hem (`cover` "cloth"), a hide
    ("hide", `cover_c` its colour), a little thatch ("thatch") or nothing;
    goods 0 baskets of fruit and grain, 1 pots, 2 fleeces and hides, 3 fish."""
    e = empty("stall", loc, rz, parent)
    zb, zf = 0.92, 0.76
    pm = post_m or logwood()
    for x in (-w / 2, w / 2):
        post(e, x, d / 2, zb, 0.022, m=pm)
        post(e, x, -d / 2, zf, 0.022, m=pm)
    for y, zz in ((d / 2, zb), (-d / 2, zf)):
        log_beam(e, (-w / 2 - 0.04, y, zz), (w / 2 + 0.04, y, zz), 0.018, pm)
    if cover == "cloth":
        _cover(e, w, d, zb + 0.02, zf + 0.02, mat(player, rough=0.8))
        greek.cloth(w + 0.12, 0.09, mat(cover_c or HIDE, rough=0.85), (0, -d / 2 - 0.07, zf + 0.02), 0, e,
                    hang=True, wave=0.008, nx=5, seed=seed)
    elif cover == "hide":
        _cover(e, w, d, zb + 0.02, zf + 0.02, mat(cover_c or HIDE, rough=0.85))
        greek.cloth(w + 0.12, 0.1, mat(player, rough=0.8), (0, -d / 2 - 0.07, zf + 0.02), 0, e, hang=True,
                    wave=0.008, nx=5, seed=seed)
    elif cover == "thatch":
        shed_thatch(w, d, zb - zf, (0, 0, zf + 0.02), e, over=0.08, th=0.05, c=thatch_c)
        greek.cloth(w + 0.1, 0.09, mat(player, rough=0.8), (0, -d / 2 - 0.1, zf + 0.0), 0, e, hang=True,
                    wave=0.008, nx=5, seed=seed)
    # the counter: a split log on two stones
    for x in (-w / 2 + 0.1, w / 2 - 0.1):
        blob(0.07, (x, -d * 0.12, 0.17), "rock", (0.9, 1.1, 1.6), e, seed + int(x * 10), 0.18, 1)
    box((w - 0.04, d * 0.55, 0.045), (0, -d * 0.12, 0.31), logwood((0.58, 0.42, 0.26)), parent=e, bevel=0.012)
    box((w - 0.02, 0.025, 0.13), (0, -d * 0.4, 0.24), mat(player, rough=0.8), parent=e)
    rnd = random.Random(seed)
    zt = 0.335
    if goods == 0:
        for i in range(3):
            greek.basket(((i - 1) * w * 0.3, -d * 0.12, zt), e, 0.085, rnd.randrange(6), seed + i)
    elif goods == 1:
        for i in range(4):
            greek.lathe([(0.03, 0), (0.06, 0.05), (0.055, 0.1), (0.03, 0.13), (0.035, 0.15), (0.025, 0.15)],
                        mat([(0.66, 0.36, 0.2), (0.30, 0.22, 0.17), (0.80, 0.58, 0.36), (0.56, 0.30, 0.18)][i],
                            rough=0.75), ((i - 1.5) * w * 0.22, -d * 0.12, zt), parent=e, segs=8)
    elif goods == 2:
        for i, c_ in enumerate(((0.92, 0.88, 0.78), HIDE, (0.40, 0.30, 0.22))):
            box((w * 0.26, d * 0.42, 0.05 + 0.02 * (i % 2)), ((i - 1) * w * 0.3, -d * 0.12, zt + 0.03),
                mat(c_, rough=0.95), parent=e, bevel=0.02, rot=(0, 0, rnd.uniform(-0.2, 0.2)))
    else:
        for i in range(5):
            sphere(0.03, ((i - 2) * w * 0.17, -d * 0.12, zt + 0.02), mat((0.62, 0.66, 0.70), rough=0.35),
                   scale=(2.4, 0.8, 0.6), rot=(0, 0, rnd.uniform(-0.4, 0.4)), parent=e, segs=6)
    return e


def goods_mat(parent, loc, rz, sx, sy, seed=0, c=(0.72, 0.60, 0.36)):
    """A woven mat on the ground with goods heaped on it: baskets, a pot,
    a fleece."""
    e = empty("goodsmat", loc, rz, parent)
    import egyptian as eg
    box((sx, sy, 0.012), (0, 0, 0.006), eg.stripemat((c, tint(c, 0.82), tint(c, 1.1)), 0.035, "x"), parent=e)
    rnd = random.Random(seed)
    greek.basket((-sx * 0.25, -sy * 0.15, 0.012), e, 0.09, rnd.randrange(6), seed)
    greek.basket((sx * 0.22, sy * 0.18, 0.012), e, 0.08, rnd.randrange(6), seed + 1)
    greek.lathe([(0.04, 0), (0.08, 0.06), (0.07, 0.13), (0.04, 0.17), (0.045, 0.19), (0.03, 0.19)],
                mat((0.66, 0.36, 0.2), rough=0.75), (sx * 0.25, -sy * 0.2, 0.012), parent=e, segs=8)
    box((sx * 0.3, sy * 0.3, 0.04), (-sx * 0.18, sy * 0.2, 0.03), mat((0.92, 0.88, 0.78), rough=0.95), parent=e,
        bevel=0.02, rot=(0, 0, 0.3))
    return e
