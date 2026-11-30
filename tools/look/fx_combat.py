"""Combat feedback and small life in the new look (docs/look/atmosphere.md,
"Combat feedback" and "Life"): small colour sets, exported by
export_all.py like the other effects (fx.py), each an `idle` whose frames
the game picks as it needs.

    fx_arrow    an arrow in flight: frame k flies toward the game's facing
                k (0 = +x, 1 = +x+y, ... 7 = +x-y), its fletching in the
                owner's colour
    fx_stone    a siege engine's stone in flight, tumbling over 4 frames
    fx_spark    where a blow lands: a bright burst, 4 frames, gone by the
                last
    fx_dust     a puff of dust thrown up: a kill, a hammer, hooves; 6
                frames swelling and thinning to nothing
    fx_splash   a stone or a hull into water: a white-blue column of spray and
                droplets rising and falling over an expanding foam ring; 6
                frames like fx_dust, which it replaces over water
    fx_birds    a few birds far above, wings beating, a 6-frame loop; the
                game flies them across the map (no shadow: they are high)

A module of its own rather than more of fx.py, so the sets fx.py already
exported keep their hashes. The game's (gx, gy) is Blender's (gx, -gy)
(export.py's RIGHT and UP). Nothing stands on the ground (`no_ground`).
"""
import math
import random

import bpy  # noqa: F401  (before bmesh)
from mathutils import Matrix, Vector

import lib
from lib import BLUE, mat
from fx import RIGHT, UP, TOWARD, _disc_material, _no_ground, disc

ARROW_FRAMES = 8
STONE_FRAMES, STONE_MS = 4, 90
SPARK_FRAMES, SPARK_MS = 4, 50
DUST_FRAMES, DUST_MS = 6, 70
BIRD_FRAMES, BIRD_MS = 6, 90


def _facing(k):
    """The game's facing k as a unit direction in Blender's ground plane."""
    a = math.radians(45 * k)
    return Vector((math.cos(a), -math.sin(a), 0.0))


def _along(ob, d, up=0.0):
    """Turn `ob`, built along local +Z, to point along `d` tilted `up`."""
    v = (d + Vector((0, 0, up))).normalized()
    ob.rotation_euler = v.to_track_quat("Z", "Y").to_euler()


def _streak(parent, head, tail, width, colour, opacity, key):
    """A soft streak facing the camera from `tail` to `head` (world points),
    `width` across: a long disc, brightest at its middle."""
    m = _disc_material(key, colour, colour, opacity, False, 0.0, 5, soft=0.9)
    a = Vector(head) - Vector(tail)
    a = a - TOWARD * a.dot(TOWARD)            # in the camera's plane
    if a.length < 1e-4:
        return None
    half = a.length / 2
    a.normalize()
    p = TOWARD.cross(a).normalized()
    n = 16
    vs = [(0.0, 0.0, 0.0)] + [(math.cos(2 * math.pi * i / n), math.sin(2 * math.pi * i / n), 0.0)
                              for i in range(n)]
    fs = [(0, 1 + i, 1 + (i + 1) % n) for i in range(n)]
    ob = lib.mesh(vs, fs, m, parent=parent, name="fx_streak")
    c = (Vector(head) + Vector(tail)) / 2
    ob.matrix_world = Matrix(((a.x * half, p.x * width, TOWARD.x, c.x),
                              (a.y * half, p.y * width, TOWARD.y, c.y),
                              (a.z * half, p.z * width, TOWARD.z, c.z), (0, 0, 0, 1)))
    ob.visible_shadow = False
    return ob


@_no_ground
def arrow(frame=0, player=BLUE, length=0.62):
    """An arrow flying toward facing `frame`, nose a little down: a pale
    shaft thick enough to read at zoom 1, a dark iron head, broad fletching
    in the owner's colour, and a faint motion streak behind it."""
    r = lib.empty("fx_arrow")
    d = _facing(frame)
    pivot = lib.empty("arrow", (0, 0, 0.0), parent=r)
    lib.cyl(0.030, length, (0, 0, 0), mat((0.95, 0.86, 0.66), rough=0.6), parent=pivot,
            segs=8, name="shaft")
    lib.cyl(0.062, 0.15, (0, 0, length / 2 + 0.07), mat((0.20, 0.20, 0.22), metal=0.6,
            rough=0.4), parent=pivot, r_top=0.0, segs=8, name="head")
    for i in range(3):
        a = 2 * math.pi * i / 3
        vs = [(0, 0, -length / 2 + 0.0), (0, 0, -length / 2 + 0.22),
              (0.11, 0, -length / 2 - 0.03), (0.10, 0, -length / 2 + 0.06)]
        ob = lib.mesh(vs, [(0, 1, 3, 2)], mat(player, rough=0.6), parent=pivot, name="fletch")
        ob.rotation_euler = (0, 0, a)
    _along(pivot, d, up=-0.12)
    bpy.context.view_layer.update()
    v = (d + Vector((0, 0, -0.12))).normalized()
    tail = -v * (length / 2)
    _streak(r, tail + v * 0.05, tail - v * 0.42, 0.035, (1.0, 0.98, 0.92), 0.45, "arrow_streak")
    for ob in r.children_recursive:
        ob.visible_shadow = False
    return r


@_no_ground
def stone(frame=0):
    """A rough stone ball, a little over a tenth of a tile, tumbling."""
    r = lib.empty("fx_stone")
    ob = lib.blob(0.13, (0, 0, 0), mat((0.56, 0.53, 0.49), rough=0.9), parent=r, seed=7,
                  rough=0.22, subdiv=2, name="stone")
    ob.rotation_euler = (frame * math.pi / 2 / STONE_FRAMES * 2, 0.4, frame * 0.7)
    ob.visible_shadow = False
    return r


def _ring(frame_t, parent, n, r0, r1, colour, opacity, size, seed):
    """`n` soft discs thrown out from the origin, `frame_t` 0 to 1 of the way."""
    for k in range(n):
        rnd = random.Random(seed * 31 + k)
        a = 2 * math.pi * (k + rnd.uniform(-0.3, 0.3)) / n
        dist = r0 + (r1 - r0) * frame_t * rnd.uniform(0.7, 1.1)
        pos = RIGHT * math.cos(a) * dist + UP * math.sin(a) * dist * 0.8
        alpha = opacity * (1.0 - frame_t) ** 1.2
        if alpha < 0.02:
            continue
        m = _disc_material("spark%d" % k, colour, colour, alpha, False, 0.1, seed + k, soft=0.8)
        disc(pos, size * (1.0 - 0.5 * frame_t), m, parent, toward=0.1, name="fx_mote")


@_no_ground
def spark(frame=0):
    """Where a blow lands: a white-gold flash, and motes flying out of it,
    gone by the last frame."""
    r = lib.empty("fx_spark")
    t = frame / SPARK_FRAMES
    core = 1.0 * (1.0 - t) ** 1.3
    if core > 0.02:
        m = _disc_material("flash", (1.0, 1.0, 0.94), (1.0, 0.70, 0.20), core, False, 0.15, 3,
                           soft=0.8)
        disc((0, 0, 0), 0.16 + 0.10 * t, m, r, name="fx_flash")
    # a star of bright rays, shooting out and thinning (easy to spot in a
    # melee at zoom 1)
    if t < 0.75:
        for k in range(5):
            a = 2 * math.pi * (k + 0.2) / 5 + 0.3
            dirv = RIGHT * math.cos(a) + UP * math.sin(a) * 0.9
            r0, r1 = 0.03 + 0.14 * t, 0.20 + 0.20 * t
            _streak(r, dirv * r1, dirv * r0, 0.022 * (1 - t), (1.0, 0.95, 0.70),
                    0.95 * (1 - t), "spark_ray%d" % frame)
    _ring(t, r, 7, 0.05, 0.34, (1.0, 0.90, 0.50), 1.0, 0.05, 11)
    return r


@_no_ground
def dust(frame=0):
    """A puff of dust off the ground: a few soft tan balls swelling and
    rising a little, thinning to nothing by the last frame."""
    r = lib.empty("fx_dust")
    t = (frame + 0.5) / DUST_FRAMES
    for k in range(7):
        rnd = random.Random(70 + k)
        a = 2 * math.pi * (k + rnd.uniform(-0.3, 0.3)) / 7
        dist = 0.05 + 0.22 * t ** 0.7 * rnd.uniform(0.6, 1.0)
        pos = (RIGHT * math.cos(a) * dist + Vector((0, 0, 0.04 + 0.16 * t * rnd.uniform(0.5, 1.0)))
               + UP * math.sin(a) * dist * 0.35)
        alpha = 0.75 * min(1.0, t * 4.0) * (1.0 - t) ** 1.3
        if alpha < 0.02:
            continue
        m = _disc_material("dust", (0.86, 0.78, 0.62), (0.62, 0.54, 0.42), alpha, True, 0.35,
                           20 + k)
        disc(pos, 0.07 + 0.12 * t ** 0.8, m, r, rnd.uniform(0.8, 1.0), toward=-0.1 * k,
             name="fx_puff")
    return r


@_no_ground
def splash(frame=0):
    """A splash on the water: a column of white-blue spray that shoots up
    and sinks back, droplets thrown out on arcs (up, then falling), and a
    foam ring on the surface widening and thinning to nothing. Same frame
    count and timing as the dust it replaces over water."""
    r = lib.empty("fx_splash")
    t = (frame + 0.5) / DUST_FRAMES
    fade = min(1.0, t * 5.0) * (1.0 - t) ** 1.1
    # the column: balls stacked up the axis, the head rising fast and falling
    height = 0.50 * math.sin(math.pi * min(1.0, t * 1.15)) ** 0.8
    for k in range(6):
        rnd = random.Random(90 + k)
        f = k / 5.0
        z = 0.03 + height * f
        wob = rnd.uniform(-0.03, 0.03)
        alpha = 0.85 * fade * (1.0 - 0.35 * f)
        if alpha < 0.02:
            continue
        m = _disc_material("splash_col", (0.97, 0.99, 1.0), (0.62, 0.78, 0.92), alpha, True,
                           0.3, 40 + k)
        disc(RIGHT * wob + Vector((0, 0, z)), (0.11 - 0.05 * f) * (0.6 + 0.6 * t ** 0.5), m, r,
             rnd.uniform(0.9, 1.2), toward=0.02 * k, name="fx_spray")
    # droplets on arcs, each landing at its own time
    for k in range(9):
        rnd = random.Random(120 + k)
        a = 2 * math.pi * (k + rnd.uniform(-0.25, 0.25)) / 9
        v = rnd.uniform(0.8, 1.3)
        out = 0.06 + 0.20 * t * v
        z = max(0.0, 0.03 + 1.05 * v * t * (1.0 - 0.95 * t) * 0.9)
        pos = RIGHT * math.cos(a) * out + UP * math.sin(a) * out * 0.35 + Vector((0, 0, z))
        alpha = 0.95 * min(1.0, t * 6.0) * (1.0 - t ** 2.5)
        if alpha < 0.03:
            continue
        m = _disc_material("splash_drop", (1.0, 1.0, 1.0), (0.70, 0.84, 0.96), alpha, False,
                           0.1, 60 + k, soft=0.5)
        disc(pos, 0.032 + 0.015 * rnd.random(), m, r, toward=0.05, name="fx_drop")
    # the foam ring on the surface, flattened to the ground plane
    n = 12
    for k in range(n):
        rnd = random.Random(150 + k)
        a = 2 * math.pi * (k + rnd.uniform(-0.2, 0.2)) / n
        dist = 0.05 + 0.34 * t ** 0.6
        pos = (RIGHT * math.cos(a) * dist + UP * math.sin(a) * dist * 0.5
               + Vector((0, 0, 0.01)))
        alpha = 0.8 * min(1.0, t * 5.0) * (1.0 - t) ** 1.2
        if alpha < 0.02:
            continue
        m = _disc_material("splash_foam", (0.96, 0.99, 1.0), (0.72, 0.86, 0.95), alpha, False,
                           0.35, 80 + k, soft=0.8)
        disc(pos, 0.07 + 0.05 * t, m, r, 0.55, toward=-0.05, name="fx_foam")
    return r


@_no_ground
def birds(frame=0):
    """Five birds in a loose V, wings beating out of step a little, seen
    from below as they are high overhead: pale bellies and wing linings,
    dark heads, tails and wing tips, the wings swept and pointed; the
    stroke reads as the span shortening and lengthening (up, level, down).
    Turned to face the camera so the wings never foreshorten to a stroke
    (they are far, flat things up there)."""
    r = lib.empty("fx_birds")
    dark = mat((0.22, 0.20, 0.22), rough=0.9)
    pale = mat((0.86, 0.84, 0.78), rough=0.9)
    lining = mat((0.68, 0.66, 0.62), rough=0.9)
    spots = [(0.0, 0.0), (-0.24, 0.18), (-0.24, -0.18), (-0.48, 0.34), (-0.46, -0.37)]
    # a wing's outline in its own frame (x forward, y out along the span),
    # and its dark tip
    wing = [(0.04, 0.0), (0.035, 0.07), (-0.005, 0.16), (-0.05, 0.185), (-0.025, 0.08),
            (-0.035, 0.0)]
    tip = [(0.0, 0.135), (-0.005, 0.16), (-0.05, 0.185), (-0.035, 0.125)]
    for k, (x, y) in enumerate(spots):
        phase = 2 * math.pi * (frame / BIRD_FRAMES + k * 0.17)
        flap = 42 * math.sin(phase)            # degrees: up (+) to down (-)
        at = Vector((x, y, 0.0))
        # local -Z is toward the camera (seen from below)
        lib.sphere(0.034, at, pale, scale=(1.9, 0.85, 0.8), parent=r, segs=8, name="bird")
        lib.sphere(0.02, at + Vector((0.06, 0, 0.0)), dark, parent=r, segs=6, name="head")
        lib.mesh([(at.x - 0.05, at.y, -0.005), (at.x - 0.11, at.y + 0.03, -0.005),
                  (at.x - 0.11, at.y - 0.03, -0.005)], [(0, 1, 2)], dark, parent=r, name="tail")
        for side in (-1, 1):
            M = (Matrix.Translation(at) @ Matrix.Rotation(math.radians(-side * flap), 4, "X"))
            lo = [M @ Vector((wx, side * wy, -0.003)) for wx, wy in wing]
            hi = [M @ Vector((wx, side * wy, 0.003)) for wx, wy in wing]
            tp = [M @ Vector((wx, side * wy, -0.006)) for wx, wy in tip]
            lib.mesh([tuple(v) for v in lo], [tuple(range(len(wing)))], lining, parent=r,
                     name="lining")
            lib.mesh([tuple(v) for v in hi], [tuple(range(len(wing)))], dark, parent=r,
                     name="wing")
            lib.mesh([tuple(v) for v in tp], [tuple(range(len(tip)))], dark, parent=r,
                     name="wingtip")
    # Flying toward the game's facing 7 (+x-y): along the screen's right,
    # the belly to the camera.
    r.matrix_world = Matrix((RIGHT, -UP, -TOWARD)).transposed().to_4x4()
    for ob in r.children_recursive:
        ob.visible_shadow = False
    return r


def _frames(n):
    return {"idle": [{"frame": i} for i in range(n)]}


def _set(func, n, ms, loops, samples=64):
    return dict(func=func, cls="SmallBuilding", tiles=1, stages=False, anims=_frames(n),
                timing={"idle": [ms, loops]}, samples=samples)


SETS = {
    "fx_arrow": _set("fx_combat.arrow", ARROW_FRAMES, 100, True),
    "fx_stone": _set("fx_combat.stone", STONE_FRAMES, STONE_MS, True),
    "fx_spark": _set("fx_combat.spark", SPARK_FRAMES, SPARK_MS, False),
    "fx_dust": _set("fx_combat.dust", DUST_FRAMES, DUST_MS, False),
    "fx_splash": _set("fx_combat.splash", DUST_FRAMES, DUST_MS, False),
    "fx_birds": _set("fx_combat.birds", BIRD_FRAMES, BIRD_MS, True),
}
