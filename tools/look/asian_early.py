"""Asian buildings before the Bronze Age (docs/look/buildings.md, "Which
look"): a village of the Yellow River's first farmers. Round houses of
wattle and daub sunk under deep conical thatch, halls of timber posts on
rammed-earth platforms under steep plain thatched hips, bamboo and wattle
fences, millet fields; no tiled sweeping roofs, no lacquer, no painted
beams. Same kinds, footprints, props and attachment points as asian.py.

    town_center()  3 x 3    house()       2 x 2
    barracks()     2 x 2    storehouse()  2 x 2
    watch_tower()  1 x 1    dock()        3 x 3 (over water)
    farm()         2 x 2 (flat)  archery_range() 2 x 2
    stable()       2 x 2         market()        2 x 2
"""
import random
from math import cos, pi, sin

import bpy  # noqa: F401  (before bmesh)
import bmesh  # noqa: F401

import lib
from lib import BLUE, blob, box, cyl, empty, mat, sphere
import greek as g
import stages_fix
import asian as a
import early
from greek import basket, cloth, clumps, noisy, rod, sack_pile, tint
from asian import RAMMED, bamboo, layered, pad
from early import LOG, LOG_DK, daub, hide, log_beam, post, round_walls, thatch_cone, thatch_hip

DAUB_A = (0.80, 0.66, 0.48)       # loess daub, yellow-brown
THATCH_A = (0.72, 0.58, 0.34)     # millet-straw thatch, a little greyer


def earth():
    return layered(RAMMED, 9.0, 0.12)


def jar(loc, parent, s=1.0, painted=True):
    """A painted pot of red clay (Yangshao): black spirals at the shoulder."""
    x, y, z = loc
    g.lathe([(0.07, 0), (0.15, 0.08), (0.18, 0.2), (0.15, 0.3), (0.08, 0.36), (0.08, 0.38)],
            mat((0.72, 0.36, 0.2), rough=0.6), loc, parent=parent, s=s, segs=12)
    if painted:
        g.lathe([(0.178, 0.2), (0.172, 0.25), (0.155, 0.29)], mat((0.12, 0.08, 0.06), rough=0.6), loc,
                parent=parent, s=s, segs=12)


def round_house(r, cx, cy, rad, h, roof_h, player=None, door_rz=0.0, seed=0, z=0.0):
    """A round house: a low daubed wall on a fieldstone footing, a deep
    conical thatch reaching almost to the ground, a door with a little
    gabled porch toward local -Y of `door_rz`, the owner's cloth at it."""
    round_walls(r, cx, cy, rad, h, z, daub(DAUB_A, 0.12, 4.0), 0.08, early.fieldstone())
    thatch_cone(rad + 0.2, roof_h, (cx, cy, z + h), r, c=THATCH_A, layers=3, seed=seed)
    e = empty("porch", (cx, cy, z), door_rz, r)
    box((0.26, 0.05, 0.46), (0, -rad - 0.005, 0.23), mat((0.12, 0.08, 0.06)), parent=e)
    for s in (-1, 1):
        post(e, s * 0.17, -rad - 0.2, h + 0.08, 0.025)
    early.thatch_gable(0.36, 0.42, 0.2, (0, -rad - 0.12, h + 0.08), e, axis="y", over=0.06, th=0.05, layers=2,
                       ridge=False, c=THATCH_A, seed=seed + 1)
    if player is not None:
        cloth(0.16, 0.36, mat(player, rough=0.8), (-0.05, -rad - 0.035, 0.44), 0, e, hang=True, wave=0.008, nx=3)
    return e


def hall(r, x0, x1, y0, y1, z, h, roof_h, player=None, ridge_frac=0.45, seed=0, posts_n=None):
    """A hall of timber posts with daub walls between them, under a steep
    plain thatched hip: the Erlitou hall, before tiles."""
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    box((x1 - x0, y1 - y0, h), (cx, cy, z + h / 2), daub(DAUB_A, 0.1, 4.0), parent=r, bevel=0.02, name="wall")
    n = posts_n or max(2, round((x1 - x0) / 0.38))
    for i in range(n + 1):
        x = x0 + (x1 - x0) * i / n
        cyl(0.035, h, (x, y0 - 0.01, z + h / 2), early.logwood(), parent=r, segs=8)
    m = max(2, round((y1 - y0) / 0.38))
    for i in range(1, m + 1):
        y = y0 + (y1 - y0) * i / m
        cyl(0.035, h, (x1 + 0.01, y, z + h / 2), early.logwood(), parent=r, segs=8)
    log_beam(r, (x0 - 0.05, y0 - 0.02, z + h - 0.03), (x1 + 0.05, y0 - 0.02, z + h - 0.03), 0.03)
    log_beam(r, (x1 + 0.02, y0 - 0.05, z + h - 0.03), (x1 + 0.02, y1 + 0.05, z + h - 0.03), 0.03)
    thatch_hip(x1 - x0, y1 - y0, roof_h, (cx, cy, z + h), r, over=0.2, ridge_frac=ridge_frac, th=0.1, c=THATCH_A,
               layers=3, seed=seed)


def dark_door(r, x, y, z, w=0.3, h=0.6, player=None):
    box((w, 0.03, h), (x, y - 0.005, z + h / 2), mat((0.12, 0.08, 0.06)), parent=r)
    if player is not None:
        cloth(w * 0.6, h * 0.8, mat(player, rough=0.8), (x - w * 0.18, y - 0.03, z + h), 0, r, hang=True, wave=0.01,
              nx=4)


def ram_wall(r, p0, p1, h=0.4, t=0.12):
    """A low rammed-earth wall between two points (axis-aligned), its top
    rounded and capped with a little thatch."""
    (x0, y0), (x1, y1) = p0, p1
    sx, sy = abs(x1 - x0) + t, abs(y1 - y0) + t
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    if sy > sx:      # a wall along y stops at the x walls' faces: no coplanar ends
        sy -= 2 * t + 0.004
        box((sx, sy, h), (cx, cy, h / 2), earth(), parent=r, bevel=0.02, name="wall")
        box((sx + 0.05, sy - 0.02, 0.05), (cx, cy, h + 0.02), early.thatch(THATCH_A), parent=r, bevel=0.02)
        return
    box((sx, sy, h), (cx, cy, h / 2), earth(), parent=r, bevel=0.02, name="wall")
    box((sx + 0.05, sy + 0.05, 0.05), (cx, cy, h + 0.02), early.thatch(THATCH_A), parent=r, bevel=0.02)


def millet_rack(r, x, y, z, w, rz=0.0):
    """A rack of drying millet heads on forked posts."""
    e = empty("millet", (x, y, z), rz, r)
    for s in (-1, 1):
        post(e, s * w / 2, 0, 0.6, 0.022, fork=True)
    log_beam(e, (-w / 2 - 0.04, 0, 0.6), (w / 2 + 0.04, 0, 0.6), 0.015)
    for k in range(int(w / 0.07)):
        xx = -w / 2 + 0.05 + k * 0.07
        cyl(0.025, 0.22, (xx, 0, 0.47), mat((0.86, 0.66, 0.28), rough=0.9), parent=e, segs=6, r_top=0.012)
    return e


def pig(r, loc, rz=0.0):
    e = empty("pig", loc, rz, r)
    m = mat((0.24, 0.18, 0.16), rough=0.85)
    sphere(0.13, (0, 0, 0.13), m, parent=e, segs=10, scale=(1.5, 0.9, 0.85))
    cyl(0.05, 0.06, (0.2, 0, 0.13), m, rot=(0, pi / 2, 0), parent=e, segs=8)
    for sx in (-1, 1):
        for sy in (-1, 1):
            cyl(0.02, 0.08, (sx * 0.1, sy * 0.06, 0.04), m, parent=e, segs=5)
    return e


# ------------------------------------------------------------------ house


def house(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None, variant=0):
    """2 x 2. A round house of wattle and daub under a deep cone of thatch,
    its hearth's smoke from the top; a bamboo fence round the yard, a rack
    of millet drying, a painted pot, a pig and a clump of bamboo."""
    r = empty("as_early_house", loc, rot_z, parent)
    pad(r, 2)
    round_house(r, -0.28, 0.3, 0.58, 0.42, 1.05, player, 0.0, seed=1, z=0.03)
    lib.attach("smoke", (-0.28, 0.3, 0.03 + 0.42 + 1.12), r)
    a.fence([(-0.93, -0.93), (0.93, -0.93), (0.93, 0.6)], r, 0.36)
    millet_rack(r, 0.55, -0.45, 0.03, 0.5, 0.0)
    jar((0.6, 0.3, 0.03), r, 0.9)
    jar((0.42, 0.42, 0.03), r, 0.75)
    early.firewood(r, 0.62, 0.72, 0.03, (3, 2), 0.4, 0.03)
    pig(r, (0.0, -0.45, 0.03), 0.4)
    bamboo((-0.75, -0.7, 0.03), r, n=6, h=1.3, seed=2)
    basket((-0.25, -0.6, 0.03), r, 0.1, 4, 1)
    return r


# ------------------------------------------------------------ town centre


def town_center(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None, flags=True):
    """3 x 3. The clan's hall: a long hall of timber posts and daub on a
    rammed-earth platform with a step up, a steep thatched hip over it; a
    round house beside it, a court in a low rammed-earth wall with the drum
    on its frame, the owner's streamers, millet drying, and the tall pole."""
    r = empty("as_early_tc", loc, rot_z, parent)
    pad(r, 3)
    ph = 0.22
    a.platform(2.0, 1.25, ph, (-0.35, 0.72, 0.0), r, m=earth(), edge=tint(RAMMED, 0.92), steps="y", step_w=0.5)
    hall(r, -1.2, 0.5, 0.3, 1.18, ph, 0.88, 0.95, player, 0.42, seed=3)
    dark_door(r, -0.35, 0.3, ph, 0.36, 0.66, player)
    for x in (-0.95, 0.25):
        box((0.16, 0.03, 0.14), (x, 0.295, ph + 0.5), mat((0.12, 0.08, 0.06)), parent=r)
    lib.attach("smoke", (-0.6, 0.74, ph + 0.88 + 0.98), r)
    # a round house on the right
    round_house(r, 1.0, 0.95, 0.38, 0.36, 0.78, player, 0.0, seed=5)   # its porch to the court
    # the court wall
    ram_wall(r, (-1.4, -1.4), (-0.25, -1.4))
    ram_wall(r, (0.35, -1.4), (1.4, -1.4))
    ram_wall(r, (1.4, -1.4), (1.4, 0.4))
    # the court
    a.drum((0.65, -0.6, 0.0), r, 0.8, 0.0, player)
    for (x, y, s) in ((-0.25, -1.3, 0), (0.35, -1.3, 1)):
        a.streamer((x, y, 0.0), 1.5, player, r, 0.22, 0.6, seed=s)
    millet_rack(r, -0.8, -0.55, 0.0, 0.6, 0.0)
    for i, (x, y) in enumerate(((1.1, -0.1), (1.0, 0.08), (1.18, 0.12))):
        jar((x, y, 0.0), r, 1.0 - 0.1 * i)
    sack_pile((-0.95, -1.05, 0.0), r, seed=2, n=(3, 2), s=0.11, colours=("linen", "wool"))
    pig(r, (0.1, -0.95, 0.0), 2.6)
    bamboo((-1.2, -0.15, 0.0), r, n=6, h=1.4, seed=7)
    a.flag((0.15, -0.3, 0.0), 2.3, player, r, w=1.0, fh=0.62, seed=2, flags=flags)
    return r


# ---------------------------------------------------------------- barracks


def barracks(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None, flags=True):
    """2 x 2. A yard in a rammed-earth wall, an open shed of thatch on posts
    at the back with racks of stone-bladed dagger-axes and spears, tall hide
    shields in the owner's colour, the training dummy and a straw target."""
    r = empty("as_early_barracks", loc, rot_z, parent)
    pad(r, 2)
    for x in (-0.85, -0.3, 0.3, 0.85):
        post(r, x, 0.42, 0.85, 0.04, 0.03)
        post(r, x, 0.88, 1.05, 0.04, 0.03)
    box((1.85, 0.1, 0.55), (0, 0.88, 0.3), earth(), parent=r, bevel=0.02)
    thatch_hip(1.85, 0.56, 0.42, (0, 0.65, 0.95), r, over=0.16, ridge_frac=0.7, th=0.09, c=THATCH_A, layers=2,
               seed=4)
    log_beam(r, (-0.85, 0.75, 0.55), (0.85, 0.75, 0.55), 0.016)
    for i in range(7):
        x = -0.78 + i * 0.25
        early.stone_spear(r, (x, 0.7, 0.03), (x + 0.03, 0.78, 0.98))
    for i in range(3):
        a.shield((-0.5 + i * 0.5, 0.6, 0.27), 0.0, r, player, 1.1)
    # the yard wall
    ram_wall(r, (-0.92, 0.3), (-0.92, -0.92))
    ram_wall(r, (-0.92, -0.92), (-0.3, -0.92))
    ram_wall(r, (0.3, -0.92), (0.92, -0.92))
    ram_wall(r, (0.92, -0.92), (0.92, 0.3))
    for s in (-1, 1):
        post(r, s * 0.3, -0.92, 1.0, 0.055, 0.0)
    log_beam(r, (-0.42, -0.92, 0.95), (0.42, -0.92, 0.95), 0.04)
    cloth(0.42, 0.26, mat(player, rough=0.8), (0, -0.96, 0.92), 0, r, hang=True, wave=0.01)
    a.shield((-0.62, -0.985, 0.25), 0.0, r, player, 0.8)
    a.shield((0.985, -0.45, 0.25), pi / 2, r, player, 0.8)
    # dummy and target
    dx, dy = 0.42, -0.3
    cyl(0.03, 0.9, (dx, dy, 0.45), LOG_DK, parent=r, segs=6)
    cyl(0.1, 0.34, (dx, dy, 0.62), "straw", parent=r, segs=8, r_top=0.085)
    for zz in (0.52, 0.7):
        cyl(0.104, 0.025, (dx, dy, zz), "leather", parent=r, segs=8)
    rod((dx - 0.26, dy - 0.02, 0.72), (dx + 0.26, dy + 0.02, 0.72), 0.022, LOG, r)
    sphere(0.085, (dx, dy, 0.9), "straw", parent=r, segs=8)
    g.target((-0.5, -0.3, 0.03), 0.3, r)
    for i in range(3):
        early.club(r, (-0.75 + i * 0.14, -0.7, 0.03), (-0.72 + i * 0.14, -0.8, 0.45))
    a.flag((0.75, 0.88, 1.3), 0.8, player, r, w=0.5, fh=0.3, seed=4, flags=flags)
    return r


# -------------------------------------------------------------- storehouse


def storehouse(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None):
    """2 x 2. A granary raised on posts under a steep thatch at the back, an
    open thatched shed over the timber, the yard's sacks, pots, a heap of
    field stone and gold in a basket, the owner's cloth over the logs."""
    r = empty("as_early_storehouse", loc, rot_z, parent)
    pad(r, 2)
    # the raised granary
    gx0, gx1, gy0, gy1 = -0.92, 0.1, 0.3, 0.92
    for x in (gx0 + 0.06, (gx0 + gx1) / 2, gx1 - 0.06):
        for y in (gy0 + 0.06, gy1 - 0.06):
            post(r, x, y, 0.36, 0.04, 0.03)
    box((gx1 - gx0, gy1 - gy0, 0.05), ((gx0 + gx1) / 2, (gy0 + gy1) / 2, 0.41), early.logwood(), parent=r)
    box((gx1 - gx0 - 0.08, gy1 - gy0 - 0.08, 0.42), ((gx0 + gx1) / 2, (gy0 + gy1) / 2, 0.64),
        daub(DAUB_A, 0.1, 4.0), parent=r, bevel=0.02)
    dark_door(r, -0.4, gy0 + 0.04, 0.45, 0.24, 0.34, None)
    early.ladder(r, (-0.4, gy0 - 0.35, 0.03), (-0.4, gy0 + 0.0, 0.44), 0.16, 4)
    early.thatch_gable(gx1 - gx0, gy1 - gy0, 0.55, ((gx0 + gx1) / 2, (gy0 + gy1) / 2, 0.85), r, over=0.16,
                       c=THATCH_A, gable=daub(DAUB_A), seed=5)
    # the shed
    lx0, lx1, ly0, ly1 = 0.3, 0.94, -0.12, 0.92
    for y in (ly0 + 0.04, (ly0 + ly1) / 2, ly1 - 0.04):
        for x in (lx0 + 0.04, lx1 - 0.04):
            post(r, x, y, 0.74 + (0.2 if x < 0.6 else 0.0), 0.035, 0.03)
    early.shed_thatch(ly1 - ly0, lx1 - lx0, 0.24, ((lx0 + lx1) / 2, (ly0 + ly1) / 2, 0.77), r, rot_z=pi / 2,
                      over=0.08, th=0.08, c=THATCH_A)
    g.timber_stack((0.62, 0.45, 0.03), 0, r, (4, 3, 2), 0.8, 0.055, tarp=player)
    for i in range(6):
        aa = i * 1.1
        blob(0.08, (0.6 + 0.14 * cos(aa), -0.45 + 0.12 * sin(aa), 0.07), "rock", (1, 1, 0.7), r, i, 0.3, 1)
    blob(0.1, (0.6, -0.45, 0.16), "rock", (1, 1, 0.7), r, 9, 0.3, 1)
    sack_pile((-0.56, -0.1, 0.03), r, seed=2, colours=("linen", "wool"))
    for i, (x, y) in enumerate(((-0.1, -0.05), (0.05, -0.18))):
        jar((x, y, 0.03), r, 1.0 - 0.1 * i)
    g.gold_pile((0.05, -0.62, 0.03), r, seed=4, chest=False)
    basket((-0.6, -0.65, 0.03), r, 0.12, 1, 2)
    millet_rack(r, -0.45, -0.88, 0.03, 0.5, 0.0)
    return r


# ------------------------------------------------------------- watch tower


def watch_tower(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None, flags=True):
    """1 x 1. A lookout on four timber legs over a rammed-earth footing, a
    platform with a wattle breastwork hung with the owner's cloth, a steep
    thatched pyramid on it, a ladder."""
    r = empty("as_early_tower", loc, rot_z, parent)
    box((0.92, 0.92, 0.14), (0, 0, 0.07), earth(), parent=r, bevel=0.02)
    zp = 1.4
    for sx in (-1, 1):
        for sy in (-1, 1):
            log_beam(r, (sx * 0.37, sy * 0.37, 0.12), (sx * 0.32, sy * 0.32, zp + 0.8), 0.045)
    for k in (0.4, 0.8):
        for s in (-1, 1):
            log_beam(r, (-0.37, s * 0.36, zp * k), (0.37, s * 0.36, zp * k), 0.02)
            log_beam(r, (s * 0.36, -0.37, zp * k), (s * 0.36, 0.37, zp * k), 0.02)
    box((0.86, 0.86, 0.06), (0, 0, zp), early.logwood(), parent=r)
    E = 0.42
    early.wattle([(-E, -E), (E, -E), (E, E), (-E, E), (-E, -E)], empty("bw", (0, 0, zp + 0.03), 0, r), 0.32,
                 seed=2)
    cloth(0.44, 0.3, mat(player, rough=0.8), (0, -E - 0.03, zp + 0.36), 0, r, hang=True, wave=0.008, nx=4)
    cloth(0.44, 0.3, mat(player, rough=0.8), (E + 0.03, 0, zp + 0.36), pi / 2, r, hang=True, wave=0.008, nx=4,
          seed=1)
    zc = zp + 0.8
    thatch_hip(0.7, 0.7, 0.55, (0, 0, zc), r, over=0.14, ridge_frac=0.0, th=0.08, c=THATCH_A, layers=2, seed=3)
    a.flag((0, 0, zc + 0.55), 0.6, player, r, w=0.5, fh=0.24, pennant=True, flags=flags)
    g.brazier((0.14, 0.16, zp + 0.03), r, 0.9)
    early.ladder(r, (0.47, -0.05, 0.14), (0.4, -0.05, zp + 0.05), 0.18, 9)
    jar((-0.28, -0.42, 0.14), r, 0.7)
    return r


# ----------------------------------------------------------------- dock


def raft(r, loc, rz=0.0, L=1.25, player=BLUE):
    """A bamboo raft along local X, the waterline at loc.z: bound canes, a
    little thatched shelter with the owner's cloth, a pole."""
    e = empty("raft", loc, rz, r)
    for i in range(7):
        y = -0.21 + i * 0.07
        cyl(0.035, L, (0, y, 0.03), mat(tint((0.80, 0.70, 0.40), 0.9 + 0.03 * (i % 3)), rough=0.6),
            rot=(0, pi / 2, 0), parent=e, segs=8)
    for x in (-L * 0.38, 0.0, L * 0.38):
        cyl(0.03, 0.5, (x, 0, 0.07), LOG_DK, rot=(pi / 2, 0, 0), parent=e, segs=6)
    early.thatch_gable(0.42, 0.36, 0.22, (-0.15, 0, 0.36), e, over=0.06, th=0.05, layers=2, c=THATCH_A, ridge=False)
    for x in (-0.33, 0.03):
        for y in (-0.15, 0.15):
            rod((x, y, 0.06), (x, y, 0.37), 0.012, LOG, e, 5)
    cloth(0.34, 0.2, mat(player, rough=0.8), (-0.15, -0.19, 0.34), 0, e, hang=True, wave=0.006, nx=4)
    rod((0.4, 0.15, 0.05), (0.2, 0.3, 0.9), 0.012, LOG, e, 5)
    return e


def dock(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None, flags=True):
    """3 x 3 over water: a landing of laid logs on rough piles, two log
    jetties round a slip under a thatched shelter with a bamboo raft in it,
    nets, fish drying, pots and baskets, the owner's pole and streamer."""
    r = empty("as_early_dock", loc, rot_z, parent)
    zd = 0.24
    E = 1.4

    def deck(x0, x1, y0, y1, along, seed):
        rnd = random.Random(seed)
        if along == "x":
            n = max(1, round((y1 - y0) / 0.1))
            for i in range(n):
                yy = y0 + (i + 0.5) * (y1 - y0) / n
                cyl(0.05, x1 - x0 + rnd.uniform(-0.04, 0.06), ((x0 + x1) / 2, yy, zd - 0.05),
                    early.logwood(tint(LOG, rnd.uniform(0.88, 1.1))), rot=(0, pi / 2, 0), parent=r, segs=7)
        else:
            n = max(1, round((x1 - x0) / 0.1))
            for i in range(n):
                xx = x0 + (i + 0.5) * (x1 - x0) / n
                cyl(0.05, y1 - y0 + rnd.uniform(-0.04, 0.06), (xx, (y0 + y1) / 2, zd - 0.05),
                    early.logwood(tint(LOG, rnd.uniform(0.88, 1.1))), rot=(pi / 2, 0, 0), parent=r, segs=7)
        nxp = max(1, round((x1 - x0) / 0.55))
        nyp = max(1, round((y1 - y0) / 0.55))
        for i in range(nxp + 1):
            for k in range(nyp + 1):
                px, py = x0 + (x1 - x0) * i / nxp, y0 + (y1 - y0) * k / nyp
                cyl(0.055, zd + 0.06, (px, py, (zd + 0.06) / 2 - 0.02), LOG_DK, parent=r, segs=8)

    deck(-E, E, 0.5, E, "x", 1)
    deck(-E, -0.62, -E, 0.5, "y", 2)
    deck(0.58, E, -E, 0.5, "y", 3)
    sx0, sx1, sy0, sy1 = -0.68, 0.64, -0.5, 1.05
    for y in (sy0, (sy0 + sy1) / 2, sy1):
        for x in (sx0, sx1):
            post(r, x, y, 1.1, 0.05, zd - 0.02)
    thatch_hip(sy1 - sy0, sx1 - sx0, 0.6, ((sx0 + sx1) / 2, (sy0 + sy1) / 2, zd + 1.08), r, over=0.16,
               ridge_frac=0.5, th=0.09, c=THATCH_A, layers=2, rot_z=pi / 2, seed=6)
    raft(r, (-0.02, -0.25, 0.0), pi / 2 + 0.04, 1.2, player)
    for i in range(3):
        jar((-1.15 + i * 0.22, 1.1, zd), r, 0.9)
    sack_pile((1.0, 1.1, zd), r, seed=3, n=(3, 2), s=0.1, colours=("linen", "wool"))
    g.net_rack((-1.03, -0.45, zd), pi / 2, r, 0.75, 0.8)
    for i, (x, y) in enumerate(((1.15, 0.2), (0.85, 0.25), (-1.2, 0.2))):
        basket((x, y, zd), r, 0.1, 0, i)
    millet_rack(r, 1.05, -0.75, zd, 0.55, pi / 2)
    a.streamer((-0.68, -1.36, zd), 1.4, player, r, 0.22, 0.55, seed=3)
    a.flag((0.64, -1.36, zd), 1.75, player, r, w=0.6, fh=0.36, seed=5, flags=flags)
    return r


# ------------------------------------------------------------------- farm


def farm(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None, ripe=True):
    """2 x 2. A dry field of foxtail millet in a low bamboo fence (the
    paddies come later), a little thatched shelter on the far corner over
    the seed pots, the scarecrow in the owner's colours, sheaves in front."""
    r = empty("as_early_farm", loc, rot_z, parent)
    box((1.94, 1.94, 0.04), (0, 0, 0.01), noisy((0.62, 0.48, 0.30), 0.16, 4.0, 1.0), parent=r, bevel=0.015)
    rnd = random.Random(9)
    dk = mat(tint((0.62, 0.48, 0.30), 0.78))
    heads = [mat(tint((0.86, 0.66, 0.28), f), rough=0.9) for f in (0.9, 1.0, 1.08)]
    pts = [[], [], []]
    for j in range(12):
        y = -0.78 + j * 0.145
        box((1.7, 0.07, 0.03), (0.0, y, 0.035), dk, parent=r)
        if y < -0.45:
            continue
        for i in range(16):
            x = -0.84 + i * 0.11 + rnd.uniform(-0.03, 0.03)
            if x < -0.32 and y > 0.3:
                continue
            hh = rnd.uniform(0.2, 0.3) if ripe else rnd.uniform(0.08, 0.13)
            pts[rnd.randrange(3)].append(((x, y, 0.05 + hh * 0.55), (0.7, 0.7, hh / 0.08)))
    for k in range(3):
        clumps(pts[k], 0.045, heads[k] if ripe else mat(("leaf", "grass", "leaf_olive")[k]), r, seed=k)
    a.fence([(-0.95, -0.86), (-0.95, -0.95), (0.95, -0.95), (0.95, 0.95), (-0.95, 0.95), (-0.95, -0.72)], r, 0.2)
    sx, sy = -0.64, 0.64
    for dx in (-0.22, 0.22):
        for dy in (-0.2, 0.2):
            post(r, sx + dx, sy + dy, 0.56 if dy < 0 else 0.66, 0.03, 0.03)
    thatch_hip(0.5, 0.46, 0.34, (sx, sy, 0.62), r, over=0.1, ridge_frac=0.3, th=0.06, c=THATCH_A, layers=2, seed=12)
    jar((sx - 0.1, sy + 0.05, 0.03), r, 0.8)
    jar((sx + 0.1, sy - 0.05, 0.03), r, 0.7)
    qx, qy = 0.2, 0.18
    rod((qx, qy, 0.0), (qx, qy, 0.86), 0.018, LOG_DK, r)
    rod((qx - 0.24, qy, 0.64), (qx + 0.24, qy, 0.64), 0.016, LOG_DK, r)
    cloth(0.32, 0.36, mat(player, rough=0.75), (qx, qy - 0.02, 0.68), 0, r, hang=True, wave=0.03, nx=5)
    cloth(0.32, 0.36, mat(player, rough=0.75), (qx, qy + 0.02, 0.68), pi, r, hang=True, wave=0.03, nx=5)
    sphere(0.075, (qx, qy, 0.8), "straw", parent=r, segs=8)
    a.straw_hat((qx, qy, 0.84), r, 1.0)
    for i, (x, y) in enumerate(((-0.5, -0.66), (-0.15, -0.7), (0.25, -0.64))):
        e = empty("sheaf", (x, y, 0.04), i * 0.7, r)
        cyl(0.07, 0.26, (0, 0, 0.13), mat(tint("grass_dry", 0.9)), parent=e, segs=8, r_top=0.05)
        blob(0.08, (0, 0, 0.3), heads[i % 3], (1, 1, 1.3), e, i, 0.3, 1)
    basket((0.62, -0.72, 0.04), r, 0.11, 1, 3)
    return r


# ------------------------------------------------------------ archery range


def archery_range(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None):
    """2 x 2. A shooting ground: straw targets before a bank of rammed
    earth capped with thatch, lanes marked with rags on sticks, a thatched
    shed on posts over a rack of bows, a bamboo fence down the side,
    quivers and bows on the shooting line."""
    r = empty("as_early_range", loc, rot_z, parent)
    pad(r, 2)
    z = 0.03
    # the bank stands well over the targets, which stand low before it, so
    # the butt reads behind and between them
    ram_wall(r, (-0.88, 0.84), (0.36, 0.84), 0.82, 0.2)
    for i in range(5):
        blob(0.15, (-0.8 + i * 0.27, 0.64, z + 0.05), ("grass", "earth", "grass_dry")[i % 3], (1.2, 0.9, 0.7), r, i,
             0.25, 1)
    for i, x in enumerate((-0.74, -0.3, 0.14)):
        early.target(r, (x, 0.42, z), 0.0, player, 0.17, 3, seed=i, stand=0.1)
    for i, x in enumerate((-0.92, -0.51, -0.09, 0.32)):
        early.rag(r, (x, 0.32, z), 0.8 if i % 3 == 0 else 0.68, player, seed=i)
    log_beam(r, (-0.9, -0.62, z + 0.05), (0.35, -0.62, z + 0.05), 0.05)
    early.quiver(r, (-0.62, -0.72, z), player, 0.22)
    early.quiver(r, (-0.05, -0.72, z), player, -0.18)
    g.bow((-0.38, -0.69, z + 0.28), 0.1, r, 0.42, LOG_DK)
    # the shed in the +X back corner
    sx0, sx1, sy0, sy1 = 0.56, 0.94, 0.0, 0.94
    for y in (sy0 + 0.05, (sy0 + sy1) / 2, sy1 - 0.05):
        for x in (sx0 + 0.04, sx1 - 0.04):
            post(r, x, y, 0.82, 0.035, z)
    thatch_hip(sx1 - sx0, sy1 - sy0, 0.36, ((sx0 + sx1) / 2, (sy0 + sy1) / 2, z + 0.82), r, over=0.12,
               ridge_frac=0.5, th=0.07, c=THATCH_A, layers=2, rot_z=pi / 2, seed=21)
    cloth(0.7, 0.16, mat(player, rough=0.8), (sx1 + 0.1, (sy0 + sy1) / 2, z + 0.8), pi / 2, r, hang=True,
          wave=0.01, nx=6)
    early.bow_rack(r, ((sx0 + sx1) / 2, (sy0 + sy1) / 2, z), 0.0, 0.7, 4)
    a.fence([(-0.95, 0.62), (-0.95, -0.95)], r, 0.36)
    jar((0.72, -0.55, z), r, 0.7)
    early.hay_heap(r, -0.5, -0.3, z, 0.6, 3)
    return r


# ----------------------------------------------------------------- stable


def stable(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None):
    """2 x 2. A long hall of timber posts and daub under a steep thatched
    hip at the back, horses looking out over wattle half-doors between the
    posts; a hay shed, a bamboo-fenced paddock with a horse in the owner's
    blanket, a log trough, millet straw."""
    r = empty("as_early_stable", loc, rot_z, parent)
    # the stages' blocks and rubble in its daub, not the shade of its stalls (stages_fix.hint)
    stages_fix.hint(r, DAUB_A, THATCH_A)
    pad(r, 2, (0.6, 0.47, 0.32))
    z = 0.03
    x0, x1, y0, y1 = -0.95, 0.45, 0.42, 0.92
    hall(r, x0, x1, y0, y1, z, 0.8, 0.62, None, 0.6, seed=31, posts_n=4)
    for i, x in enumerate((-0.775, -0.425, -0.075, 0.275)):
        cm, mn, bl = early.HORSE_COATS[i]
        early.horse_door(r, x, y0, z, cm, mn, bl, 0.24, 0.6)
    # the hay shed on the +X end
    for (x, y) in ((0.62, 0.45), (0.62, 0.9), (0.92, 0.45), (0.92, 0.9)):
        post(r, x, y, 0.62, 0.03, z)
    thatch_hip(0.3, 0.45, 0.24, (0.77, 0.67, z + 0.62), r, over=0.08, ridge_frac=0.4, th=0.06, c=THATCH_A,
               layers=2, rot_z=pi / 2, seed=32)
    for (x, y, zz) in ((0.77, 0.55, z), (0.77, 0.8, z), (0.77, 0.67, z + 0.16)):
        g.hay_bale((x, y, zz), pi / 2, r, (0.24, 0.2, 0.16))
    # paddock
    a.fence([(-0.93, 0.25), (-0.93, -0.93), (-0.1, -0.93)], r, 0.42)
    a.fence([(0.3, -0.93), (0.93, -0.93), (0.93, 0.2)], r, 0.42)
    for sx in (-0.1, 0.3):
        post(r, sx, -0.93, 0.6, 0.04, 0.0)
    for (x, y, rz) in ((-0.93, -0.45, pi / 2), (0.6, -0.93, 0.0)):
        f = g.face((x, y, 0.42), rz, r)
        cloth(0.3, 0.22, mat(player, rough=0.8), (0, -0.02, 0.0), 0, f, hang=True, wave=0.01, nx=4)
        cloth(0.3, 0.22, mat(player, rough=0.8), (0, 0.02, 0.0), pi, f, hang=True, wave=0.01, nx=4)
    # the horse at the paddock's left, side-on, where it hides no stall door
    g._horse((-0.6, -0.44, z), -3 * pi / 4, r, coat=(0.62, 0.38, 0.2), cloth=[mat(player, rough=0.8)])
    early.log_trough(r, (0.5, -0.62, z), 0.0, 0.55)
    early.hay_heap(r, 0.18, -0.5, z, 0.6, 4)
    millet_rack(r, 0.7, 0.0, z, 0.45, pi / 2)
    early.rag(r, (-0.93, 0.3, z), 1.25, player, seed=7)
    return r


# ----------------------------------------------------------------- market


def market(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None):
    """2 x 2. A village market: a round store house at the back, stalls of
    rough posts under thatch and cloths of the owner's colour, painted
    pots, baskets of millet and fruit, fleeces, goods on mats, a pig, a
    clump of bamboo."""
    r = empty("as_early_market", loc, rot_z, parent)
    pad(r, 2)
    z = 0.03
    round_house(r, -0.5, 0.48, 0.42, 0.38, 0.82, player, 0.0, seed=41, z=z)
    for i, (x, y) in enumerate(((0.12, 0.8), (0.28, 0.86), (0.2, 0.68))):
        jar((x, y, z), r, 0.85 - 0.08 * i)
    early.stall(r, (0.58, 0.45, z), 0.0, player, 0.62, 0.42, goods=0, seed=1, cover="thatch", thatch_c=THATCH_A)
    early.stall(r, (-0.42, -0.3, z), 0.0, player, 0.7, 0.46, goods=1, seed=2)
    early.stall(r, (0.6, -0.32, z), pi / 2, player, 0.6, 0.42, goods=2, seed=3)
    early.goods_mat(r, (-0.4, -0.82, z), 0.05, 0.56, 0.28, seed=4)
    sack_pile((0.1, -0.7, z), r, seed=5, n=(2, 1), s=0.1, colours=("linen", "wool"))
    millet_rack(r, 0.05, 0.1, z, 0.45, 0.0)
    pig(r, (0.15, -0.35, z), 2.4)
    bamboo((-0.8, -0.05, z), r, n=5, h=1.3, seed=8)
    early.rag(r, (0.92, -0.92, z), 1.2, player, seed=5)
    return r


g.with_fires(globals(), {"house": 3, "town_center": 4, "barracks": 3, "watch_tower": 2, "storehouse": 3,
                         "dock": 3, "archery_range": 3, "stable": 3, "market": 3})

SETS = {
    "house_asian_early": dict(func="asian_early.house", cls="MediumBuilding", tiles=2, kwargs={}),
    "town_center_asian_early": dict(func="asian_early.town_center", cls="LargeBuilding", tiles=3,
                                    kwargs={"flags": False}),
    "barracks_asian_early": dict(func="asian_early.barracks", cls="MediumBuilding", tiles=2,
                                 kwargs={"flags": False}),
    "storehouse_asian_early": dict(func="asian_early.storehouse", cls="MediumBuilding", tiles=2, kwargs={}),
    "watch_tower_asian_early": dict(func="asian_early.watch_tower", cls="SmallBuilding", tiles=1,
                                    kwargs={"flags": False}),
    "dock_asian_early": dict(func="asian_early.dock", cls="LargeBuilding", tiles=3, kwargs={"flags": False},
                             stages="flat", fires=3),
    "farm_asian_early": dict(func="asian_early.farm", cls="MediumBuilding", tiles=2, kwargs={}, stages="flat"),
    "archery_range_asian_early": dict(func="asian_early.archery_range", cls="MediumBuilding", tiles=2, kwargs={}),
    "stable_asian_early": dict(func="asian_early.stable", cls="MediumBuilding", tiles=2, kwargs={}),
    "market_asian_early": dict(func="asian_early.market", cls="MediumBuilding", tiles=2, kwargs={}),
}
