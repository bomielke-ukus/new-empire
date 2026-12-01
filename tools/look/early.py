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


def thatch(c=THATCH, axis="z", amt=0.24, scale=16.0):
    """Thatch: straw streaked along `axis` (down the slope)."""
    return _streak(c, axis, amt, scale, "thatch")


def daub(c=DAUB, amt=0.12, scale=4.0):
    """Clay daub or mud plaster, blotchy."""
    return noisy(c, amt, scale, 0.95)


def fieldstone(c=FIELDSTONE, scale=12.0):
    """Rough coursed fieldstone: irregular light and dark stones, dark joints."""
    return greek.courses(c, scale, 0.55, 0.28)


def logwood(c=LOG):
    return _streak(c, "z", 0.18, 5.0, "log")


# --- roofs ------------------------------------------------------------------


def _slab(parent, a0, a1, b0, b1, th, m, name="roof"):
    """A thick quad: the top face a0 a1 b1 b0 (eave a, ridge b), pushed down
    along its normal by `th`."""
    p = [Vector(v) for v in (a0, a1, b1, b0)]
    nrm = (p[1] - p[0]).cross(p[3] - p[0]).normalized()
    if nrm.z < 0:
        nrm = -nrm
    q = [v - nrm * th for v in p]
    vs = [tuple(v) for v in p + q]
    fs = [(0, 1, 2, 3), (7, 6, 5, 4), (0, 4, 5, 1), (1, 5, 6, 2), (2, 6, 7, 3), (3, 7, 4, 0)]
    return mesh(vs, fs, m, parent=parent, name=name)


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
               seed=0):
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
        vs = corners + top + bottom
        fs = [(0, 1, 5, 4), (2, 3, 4, 5), (1, 2, 5), (3, 0, 4),
              (6, 7, 1, 0), (7, 8, 2, 1), (8, 9, 3, 2), (9, 6, 0, 3), (9, 8, 7, 6)]
        if rx < 1e-3:
            vs = corners + [(0, 0, zr + 0.02)] + bottom
            fs = [(0, 1, 4), (1, 2, 4), (2, 3, 4), (3, 0, 4),
                  (5, 6, 1, 0), (6, 7, 2, 1), (7, 8, 3, 2), (8, 5, 0, 3), (8, 7, 6, 5)]
        mesh(vs, fs, m, parent=e, name="roof")
    if rx > 1e-3:
        cyl(0.06, 2 * rx, (0, 0, zr + 0.04), thatch(tint(c, 0.72), "x"), rot=(0, pi / 2, 0), parent=e,
            segs=10, name="roof")
    else:
        sphere(0.07, (0, 0, zr + 0.03), thatch(tint(c, 0.7)), parent=e, segs=10, scale=(1, 1, 0.8), name="roof")
    return e


def thatch_cone(r, h, loc, parent, c=THATCH, layers=3, over=0.0, knot=True, segs=20, seed=0):
    """A conical thatched roof of radius r (with its overhang) and height h,
    its eave at loc.z: stepped courses and a bound top-knot."""
    x, y, z = loc
    rnd = random.Random(seed)
    for k in range(layers):
        t = k / layers
        rr = r * (1 - t)
        z0 = z + h * t - 0.06 + k * 0.012
        hh = h * (1 - t) + 0.06
        cyl(rr, hh, (x, y, z0 + hh / 2), thatch(tint(c, 1 - 0.05 * k + rnd.uniform(-0.02, 0.02))), parent=parent,
            r_top=0.0, segs=segs, name="roof")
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
