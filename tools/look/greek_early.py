"""Greek buildings before the Bronze Age (docs/look/buildings.md, "Which
look"): a village of the first farmers of the Aegean. Fieldstone footings,
daub walls lime-washed pale, steep thatch, wattle fences, timber porches
where the late town has columns; the megaron hall that the later portico
grew from. Same kinds, footprints, props and attachment points as greek.py.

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
from lib import BLUE, blob, box, cyl, empty, mat, mesh, sphere
import greek
import early
import stages_fix
from greek import (amphora, basket, chicken, clumps, cloth, crate, flag, noisy, olive_tree, pithos, pot, rod,
                   sack, sack_pile, stone_pile, tint, timber_stack, hay_bale)
from early import (THATCH, DAUB_LT, LOG, LOG_DK, daub, fieldstone, firewood, hide, hide_shield, hut_walls,
                   post, log_beam, stakes, thatch_gable, thatch_hip, shed_thatch, wattle)

# The Greek village's walls: daub washed with lime, so even the first town
# is pale against the green, as the marble one will be.
WALL = (0.90, 0.84, 0.70)
WALL_DK = (0.80, 0.70, 0.54)


def wall_m():
    return daub(WALL, 0.10, 3.5)


def stage_colours(r):
    """The stages' blocks and rubble in the lime-washed daub and the thatch,
    not in the shaded wall the idle picture shows most of (stages_fix.hint)."""
    return stages_fix.hint(r, WALL, THATCH)


def _yard(r, side=2.0, m="sand"):
    box((side - 0.08, side - 0.08, 0.035), (0, 0, 0.012), noisy(m, 0.12, 3.0, 1.0), parent=r, bevel=0.012)


def door_hole(parent, loc, rz, w=0.3, h=0.6, player=None):
    """A low doorway: a dark opening framed by two rough jambs and a lintel
    log, a curtain of the player's colour half drawn."""
    e = greek.face(loc, rz, parent)
    box((w, 0.03, h), (0, -0.004, h / 2), mat((0.12, 0.08, 0.06)), parent=e)
    for s in (-1, 1):
        box((0.05, 0.05, h + 0.02), (s * (w / 2 + 0.02), -0.012, (h + 0.02) / 2), LOG_DK, parent=e)
    log_beam(e, (-w / 2 - 0.08, -0.02, h + 0.035), (w / 2 + 0.08, -0.02, h + 0.035), 0.03)
    if player is not None:
        cloth(w * 0.55, h * 0.8, mat(player, rough=0.8), (-w * 0.2, -0.035, h), 0, e, hang=True, wave=0.01, nx=4)
    box((w + 0.1, 0.14, 0.04), (0, -0.07, 0.02), fieldstone(), parent=e)
    return e


def smoke_hole(parent, x, y, z):
    """A clay-lined smoke hole on a ridge: where the hearth's smoke leaves."""
    cyl(0.07, 0.1, (x, y, z), daub(WALL_DK, 0.1, 6.0), parent=parent, segs=10, r_top=0.055)
    cyl(0.045, 0.012, (x, y, z + 0.05), mat((0.10, 0.07, 0.05)), parent=parent, segs=10)
    lib.attach("smoke", (x, y, z + 0.06), parent)


def hearth(parent, x, y, z=0.0, s=1.0, lit=True):
    """A ring of stones round a fire pit."""
    for i in range(8):
        a = i * pi / 4
        blob(0.045 * s, (x + 0.13 * s * cos(a), y + 0.13 * s * sin(a), z + 0.02), "rock", (1, 1, 0.7), parent,
             i, 0.3, 1)
    box((0.2 * s, 0.2 * s, 0.02), (x, y, z + 0.01), mat((0.18, 0.14, 0.12)), parent=parent)
    if lit:
        greek.fire((x, y, z + 0.02), parent, 0.55 * s)


def goat(parent, loc, rz=0.0, coat=(0.92, 0.88, 0.80)):
    """A small goat."""
    e = empty("goat", loc, rz, parent)
    m = mat(coat, rough=0.9)
    box((0.26, 0.1, 0.11), (0, 0, 0.2), m, parent=e, bevel=0.03)
    for sx in (-1, 1):
        for sy in (-1, 1):
            cyl(0.014, 0.15, (sx * 0.09, sy * 0.035, 0.075), m, parent=e, segs=5)
    box((0.08, 0.06, 0.08), (0.16, 0, 0.3), m, parent=e, bevel=0.02, rot=(0, 0.4, 0))
    for sy in (-1, 1):
        rod((0.15, sy * 0.02, 0.34), (0.11, sy * 0.03, 0.41), 0.008, LOG_DK, e, 4)
    return e


def drying_rack(parent, x, y, z, w, player, rz=0.0, seed=0):
    """Two forked posts and a pole hung with a dyed hide and fleeces."""
    e = empty("rack", (x, y, z), rz, parent)
    for s in (-1, 1):
        post(e, s * w / 2, 0, 0.62, 0.025, fork=True)
    log_beam(e, (-w / 2 - 0.05, 0, 0.64), (w / 2 + 0.05, 0, 0.64), 0.018)
    cloth(w * 0.45, 0.34, mat(player, rough=0.8), (-w * 0.2, -0.01, 0.63), 0, e, hang=True, wave=0.012, nx=4,
          seed=seed)
    cloth(w * 0.3, 0.26, mat((0.92, 0.88, 0.78), rough=0.95), (w * 0.24, -0.01, 0.63), 0, e, hang=True,
          wave=0.012, nx=4, seed=seed + 1)
    return e


# ------------------------------------------------------------------ house


def house(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None, variant=0):
    """2 x 2. A one-room hut: daub on a fieldstone footing under a steep
    thatch, a smoke hole on the ridge, a wattle yard with a pithos, firewood,
    a goat and the household's dyed blanket drying on the fence."""
    r = empty("gr_early_house", loc, rot_z, parent)
    stage_colours(r)
    _yard(r)
    z = 0.03
    x0, x1, y0, y1, h = -0.9, 0.3, 0.02, 0.9, 0.66
    c = ((x0 + x1) / 2, (y0 + y1) / 2)
    hut_walls(r, x0, x1, y0, y1, h, z, wall_m(), 0.2)
    thatch_gable(x1 - x0, y1 - y0, 0.7, (c[0], c[1], z + h), r, over=0.18, th=0.1, gable=daub(WALL_DK), seed=1)
    door_hole(r, (-0.18, y0, z), 0, 0.3, 0.56, player)
    box((0.14, 0.03, 0.12), (-0.62, y0 - 0.004, z + 0.44), mat((0.12, 0.08, 0.06)), parent=r)
    box((0.03, 0.14, 0.12), (x1 + 0.004, c[1] + 0.05, z + 0.44), mat((0.12, 0.08, 0.06)), parent=r)
    smoke_hole(r, -0.45, c[1], z + h + 0.72)
    # a lean-to of firewood against the +X wall
    firewood(r, x1 + 0.16, 0.62, z, (4, 3, 2), 0.42, 0.032)
    # the yard: wattle along the front, a gap for the path
    wattle([(-0.92, -0.92), (0.92, -0.92), (0.92, 0.3)], r, 0.36, gap=(0, 0.42, 0.62), seed=2)
    drying_rack(r, 0.55, -0.55, z, 0.5, player, 0.0, seed=3)
    pithos((0.62, 0.08, z), r, 0.44)
    amphora((0.42, 0.1, z), 0.4, parent=r, s=0.36, colour=(0.70, 0.42, 0.26), band=None)
    basket((-0.66, -0.3, z), r, 0.1, 4, 3)
    hearth(r, -0.2, -0.46, z, 0.8, lit=False)
    olive_tree((-0.7, -0.66, z), r, 0.7, seed=4)
    goat(r, (0.1, -0.3, z), 0.6)
    chicken((0.3, -0.62, z), 2.0, r, (0.72, 0.42, 0.2))
    return r


# ------------------------------------------------------------ town centre


def town_center(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None, flags=True):
    """3 x 3. The chief's megaron: a long hall on a fieldstone footing, its
    porch on two timber posts toward -Y, a great thatch; a second hut, a
    wattle-fenced court with the common hearth, hides drying in the owner's
    colour, store jars, and the tall pole the village gathers under."""
    r = empty("gr_early_tc", loc, rot_z, parent)
    stage_colours(r)
    _yard(r, 3.0)
    z = 0.03
    # the megaron, long axis along Y, porch at -Y
    mx0, mx1, my0, my1, h = -1.35, -0.05, -0.55, 1.4, 1.05
    mc = ((mx0 + mx1) / 2, (my0 + my1) / 2)
    hut_walls(r, mx0, mx1, my0 + 0.42, my1, h, z, wall_m(), 0.26)
    # the porch: the side walls run on as antae, two posts between them
    for x in (mx0 + 0.06, mx1 - 0.06):
        box((0.12, 0.42, h), (x, my0 + 0.21, z + h / 2), wall_m(), parent=r, bevel=0.02)
        box((0.16, 0.46, 0.26), (x, my0 + 0.21, z + 0.13), fieldstone(), parent=r, bevel=0.02)
        box((0.16, 0.06, h + 0.04), (x, my0 + 0.01, z + (h + 0.04) / 2), LOG, parent=r)
    for x in (mc[0] - 0.24, mc[0] + 0.24):
        post(r, x, my0 + 0.06, h, 0.06, z)
        box((0.16, 0.16, 0.06), (x, my0 + 0.06, z + 0.03), fieldstone(), parent=r)
    log_beam(r, (mx0, my0 + 0.06, z + h + 0.02), (mx1, my0 + 0.06, z + h + 0.02), 0.05)
    box((mx1 - mx0 - 0.2, 0.42, 0.04), (mc[0], my0 + 0.24, z + 0.02), fieldstone(), parent=r)
    door_hole(r, (mc[0], my0 + 0.42, z), 0, 0.42, 0.78, player)
    thatch_gable(my1 - my0, mx1 - mx0, 1.0, (mc[0], mc[1], z + h), r, axis="y", over=0.2, th=0.12,
                 gable=daub(WALL_DK), seed=11)
    smoke_hole(r, mc[0], mc[1] + 0.35, z + h + 1.0)
    for y in (0.3, 0.9):
        box((0.03, 0.16, 0.14), (mx1 + 0.004, y, z + 0.66), mat((0.12, 0.08, 0.06)), parent=r)
    # hides hung on the hall's long side
    for i, y in enumerate((0.1, 0.62, 1.12)):
        cloth(0.3, 0.42, mat(player, rough=0.8), (mx1 + 0.03, y, z + h - 0.08), pi / 2, r, hang=True, wave=0.01,
              nx=4, seed=i)
    # a second hut at the back right
    hx0, hx1, hy0, hy1, hh = 0.35, 1.35, 0.6, 1.38, 0.62
    hut_walls(r, hx0, hx1, hy0, hy1, hh, z, wall_m(), 0.18)
    thatch_gable(hx1 - hx0, hy1 - hy0, 0.62, ((hx0 + hx1) / 2, (hy0 + hy1) / 2, z + hh), r, over=0.15,
                 gable=daub(WALL_DK), seed=13)
    door_hole(r, (0.85, hy0, z), 0, 0.28, 0.52, player)
    # the court: wattle round it, the hearth, store jars, a drying rack
    wattle([(-1.42, -1.42), (1.42, -1.42), (1.42, 0.55)], r, 0.4, gap=(0, 0.52, 0.66), seed=5)
    hearth(r, 0.45, -0.35, z, 1.2)
    for i, (x, y) in enumerate(((0.0, 0.1), (0.2, 0.0), (-0.02, -0.12))):
        pithos((x, y, z), r, 0.5 - 0.05 * i)
    drying_rack(r, 0.95, -0.85, z, 0.7, player, 0.2, seed=6)
    drying_rack(r, 1.08, 0.05, z, 0.6, player, pi / 2 + 0.1, seed=7)
    firewood(r, -0.75, -1.0, z, (5, 4, 3), 0.55, 0.035, 0.3)
    sack_pile((0.1, -1.05, z), r, seed=8, n=(3, 2, 1), s=0.11, colours=("wool", "linen"))
    basket((-0.2, -0.75, z), r, 0.11, 0, 1)
    goat(r, (-0.35, -0.3, z), 2.4)
    goat(r, (0.95, -0.4, z), 0.3, (0.55, 0.42, 0.30))
    olive_tree((-1.15, -1.1, z), r, 0.85, seed=9)
    # the village's pole: the main flag
    flag((0.15, 0.3, z), 2.4, player, r, w=1.0, fh=0.62, pole_r=0.035, seed=2, flags=flags)
    return r


# ---------------------------------------------------------------- barracks


def barracks(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None, flags=True):
    """2 x 2. A drill yard in a stake palisade, a long open shed of thatch
    on posts at the back with racks of spears and clubs and hide shields in
    the owner's colour; the training dummy and a straw target in the yard."""
    r = empty("gr_early_barracks", loc, rot_z, parent)
    stage_colours(r)
    _yard(r)
    z = 0.03
    # the shed: a back wall of daub, posts in front, a thatch lean-to
    bx0, bx1, by0, by1, bh = -0.95, 0.95, 0.5, 0.92, 0.82
    hut_walls(r, bx0, bx1, by1 - 0.14, by1, bh + 0.3, z, wall_m(), 0.2)
    for x in (bx0, bx1):
        box((0.12, by1 - by0, bh), (x + 0.06 * (1 if x < 0 else -1), (by0 + by1) / 2, z + bh / 2), wall_m(),
            parent=r, bevel=0.02)
    for x in (-0.7, -0.1, 0.5):
        post(r, x, by0 - 0.06, bh, 0.045, z)
    log_beam(r, (bx0, by0 - 0.06, z + bh), (bx1, by0 - 0.06, z + bh), 0.04)
    shed_thatch(bx1 - bx0, by1 - by0 + 0.14, 0.42, (0, (by0 + by1) / 2 - 0.05, z + bh), r, over=0.14, th=0.1)
    # racks under the shed
    log_beam(r, (-0.85, by1 - 0.2, z + 0.56), (0.85, by1 - 0.2, z + 0.56), 0.016)
    for i in range(7):
        x = -0.8 + i * 0.24
        early.stone_spear(r, (x, by1 - 0.26, z + 0.02), (x + 0.03, by1 - 0.18, z + 0.98))
    for i in range(3):
        hide_shield(r, (-0.55 + i * 0.5, by1 - 0.3, z + 0.36), 0, player, 0.15)
    # the palisade: stakes round the yard, a gate of two big posts
    stakes([(-0.93, by0 - 0.1), (-0.93, -0.93), (0.93, -0.93), (0.93, by0 - 0.1)], r, 0.62, 0.04, step=0.095,
           seed=3, gap=(1, 0.36, 0.64))
    for s in (-1, 1):
        post(r, s * 0.27, -0.93, 1.0, 0.06, z)
        cyl(0.065, 0.06, (s * 0.27, -0.93, z + 1.0), early.THATCH_DK, parent=r, segs=8)
    log_beam(r, (-0.38, -0.93, z + 0.9), (0.38, -0.93, z + 0.9), 0.04)
    cloth(0.4, 0.26, mat(player, rough=0.8), (0, -0.97, z + 0.88), 0, r, hang=True, wave=0.01)
    hide_shield(r, (-0.6, -0.99, z + 0.34), 0, player, 0.13)
    hide_shield(r, (0.6, -0.99, z + 0.34), 0, player, 0.13)
    hide_shield(r, (0.99, -0.45, z + 0.34), pi / 2, player, 0.13)
    # the training dummy: a straw man on a post with a crossbar
    dx, dy = 0.45, -0.32
    cyl(0.03, 0.9, (dx, dy, z + 0.45), LOG_DK, parent=r, segs=6)
    cyl(0.1, 0.34, (dx, dy, z + 0.62), "straw", parent=r, segs=8, r_top=0.085)
    for zz in (0.52, 0.7):
        cyl(0.104, 0.025, (dx, dy, z + zz), "leather", parent=r, segs=8)
    rod((dx - 0.26, dy - 0.02, z + 0.72), (dx + 0.26, dy + 0.02, z + 0.72), 0.022, LOG, r)
    sphere(0.085, (dx, dy, z + 0.9), "straw", parent=r, segs=8)
    hide_shield(r, (dx - 0.2, dy - 0.07, z + 0.62), 0.3, player, 0.12)
    # a straw target on a tripod, clubs leaning on a log
    tx, ty = -0.5, -0.3
    for k, (c_, rr) in enumerate((("straw", 0.2), ("flower_red", 0.13), ("straw", 0.07))):
        cyl(rr, 0.06 + k * 0.012, (tx, ty, z + 0.42), c_, rot=(pi / 2 - 0.25, 0, -0.5), parent=r, segs=12)
    for sx in (-1, 1):
        rod((tx + sx * 0.13, ty + sx * 0.08 - 0.02, z), (tx, ty + 0.03, z + 0.56), 0.016, LOG_DK, r)
    rod((tx - 0.1, ty + 0.2, z), (tx, ty + 0.03, z + 0.56), 0.016, LOG_DK, r)
    log_beam(r, (-0.75, -0.72, z + 0.06), (-0.2, -0.72, z + 0.06), 0.05)
    for i in range(3):
        early.club(r, (-0.65 + i * 0.16, -0.66, z), (-0.62 + i * 0.16, -0.78, z + 0.42))
    hay_bale((0.05, 0.1, z), 0.2, r)
    # the war band's flag on the shed
    flag((-0.7, 0.78, z + bh + 0.34), 0.85, player, r, w=0.5, fh=0.3, seed=4, flags=flags)
    return r


# -------------------------------------------------------------- storehouse


def storehouse(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None):
    """2 x 2. A thatched store hut at the back, an open shed on posts over
    the timber and the stone, baskets and sacks of grain and pithoi in the
    yard, the owner's colour on the hide over the logs."""
    r = empty("gr_early_storehouse", loc, rot_z, parent)
    stage_colours(r)
    _yard(r)
    z = 0.03
    x0, x1, y0, y1, h = -0.95, 0.15, 0.25, 0.95, 0.72
    c = ((x0 + x1) / 2, (y0 + y1) / 2)
    hut_walls(r, x0, x1, y0, y1, h, z, wall_m(), 0.2)
    thatch_gable(x1 - x0, y1 - y0, 0.6, (c[0], c[1], z + h), r, over=0.17, gable=daub(WALL_DK), seed=51)
    door_hole(r, (-0.4, y0, z), 0, 0.38, 0.6, None)
    # an open shed on six posts down the +X side
    lx0, lx1, ly0, ly1 = 0.3, 0.94, -0.12, 0.92
    zl = 0.74
    for y in (ly0 + 0.04, (ly0 + ly1) / 2, ly1 - 0.04):
        for x in (lx0 + 0.04, lx1 - 0.04):
            post(r, x, y, zl + (0.2 if x < 0.6 else 0.0), 0.035, z)
    shed_thatch(ly1 - ly0, lx1 - lx0, 0.24, ((lx0 + lx1) / 2, (ly0 + ly1) / 2, z + zl), r, rot_z=pi / 2,
                over=0.08, th=0.08)
    timber_stack((0.62, 0.45, z), 0, r, (4, 3, 2), 0.8, 0.055, tarp=player)
    stone_pile((0.6, -0.5, z), r, seed=3)
    # the yard: grain and jars
    sack_pile((-0.58, -0.1, z), r, seed=2, colours=("wool", "linen"))
    for i, (x, y) in enumerate(((-0.12, -0.08), (0.05, -0.2), (-0.05, 0.08))):
        pithos((x, y, z), r, 0.46 - 0.04 * i)
    for i, (x, y) in enumerate(((-0.72, -0.55), (-0.5, -0.7), (-0.25, -0.58))):
        basket((x, y, z), r, 0.12, i, i + 2)
    greek.gold_pile((0.05, -0.65, z), r, seed=4, chest=False)
    wattle([(-0.95, -0.95), (0.95, -0.95)], r, 0.3, gap=(0, 0.35, 0.6), seed=6)
    hide(r, (-0.74, -0.84, z), 0.3, 0.38, player, 0.0, seed=1)
    return r


# ------------------------------------------------------------- watch tower


def watch_tower(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None, flags=True):
    """1 x 1. A lookout of four raking log legs, cross-braced, a platform
    with a wattle breastwork hung with hides, a little thatch cap and a
    ladder: the stone tower's wooden forebear."""
    r = empty("gr_early_tower", loc, rot_z, parent)
    box((0.9, 0.9, 0.05), (0, 0, 0.025), fieldstone(), parent=r, bevel=0.012)
    zp = 1.35
    lo, hi = 0.4, 0.3
    for sx in (-1, 1):
        for sy in (-1, 1):
            log_beam(r, (sx * lo, sy * lo, 0.0), (sx * hi, sy * hi, zp + 0.75), 0.045)
            box((0.14, 0.14, 0.1), (sx * lo, sy * lo, 0.07), fieldstone(), parent=r)
    for sy in (-1, 1):       # braces on the two faces the camera sees and their backs
        f = lambda t: lo + (hi - lo) * t  # noqa: E731
        log_beam(r, (-f(0.05), sy * f(0.05), 0.08), (f(0.55), sy * f(0.55), zp * 0.55), 0.022)
        log_beam(r, (f(0.05), sy * f(0.05), 0.08), (-f(0.55), sy * f(0.55), zp * 0.55), 0.022)
    for sx in (-1, 1):
        f = lambda t: lo + (hi - lo) * t  # noqa: E731
        log_beam(r, (sx * f(0.05), -f(0.05), 0.08), (sx * f(0.55), f(0.55), zp * 0.55), 0.022)
        log_beam(r, (sx * f(0.05), f(0.05), 0.08), (sx * f(0.55), -f(0.55), zp * 0.55), 0.022)
    # the platform
    box((0.86, 0.86, 0.06), (0, 0, zp), early.logwood(), parent=r)
    for i in range(6):
        cyl(0.03, 0.88, (-0.37 + i * 0.148, 0, zp + 0.035), LOG, rot=(pi / 2, 0, 0), parent=r, segs=6)
    # a wattle breastwork round it, hides on the two seen sides
    E = 0.42
    zb = zp + 0.04
    wattle([(-E, -E), (E, -E), (E, E), (-E, E), (-E, -E)], empty("bw", (0, 0, zb), 0, r), 0.32, seed=2)
    cloth(0.44, 0.3, mat(player, rough=0.8), (0, -E - 0.03, zb + 0.32), 0, r, hang=True, wave=0.008, nx=4)
    cloth(0.44, 0.3, mat(player, rough=0.8), (E + 0.03, 0, zb + 0.32), pi / 2, r, hang=True, wave=0.008, nx=4,
          seed=1)
    # posts and a thatch cap
    zc = zp + 0.78
    thatch_hip(0.72, 0.72, 0.42, (0, 0, zc), r, over=0.12, ridge_frac=0.0, th=0.07, layers=2, seed=3)
    flag((0, 0, zc + 0.42), 0.6, player, r, w=0.5, fh=0.24, pennant=True, flags=flags)
    greek.brazier((0.14, 0.16, zb), r, 0.9)
    early.ladder(r, (0.47, -0.05, 0.05), (0.38, -0.05, zp + 0.05), 0.18, 9)
    pithos((-0.25, -0.42, 0.05), r, 0.32)
    return r


# ----------------------------------------------------------------- dock


def dugout(parent, loc, rz, L=1.2, player=BLUE):
    """A dugout canoe along local X, its waterline at loc.z, a paddle and a
    dyed hide over the thwart."""
    e = empty("dugout", loc, rz, parent)
    hull = early.logwood(tint(LOG, 0.9))
    cyl(0.14, L, (0, 0, 0.06), hull, rot=(0, pi / 2, 0), parent=e, segs=12, r_top=0.12)
    for s in (-1, 1):
        sphere(0.13, (s * L / 2, 0, 0.07), hull, parent=e, segs=10, scale=(1.3, 1, 0.8))
    box((L * 0.86, 0.17, 0.03), (0, 0, 0.19), mat((0.18, 0.12, 0.08)), parent=e)
    rod((-0.3, -0.25, 0.2), (0.25, 0.1, 0.24), 0.012, LOG, e, 5)
    box((0.1, 0.05, 0.02), (0.28, 0.12, 0.24), LOG, parent=e)
    cloth(0.3, 0.16, mat(player, rough=0.8), (0.1, 0.0, 0.26), pi / 2, e, hang=True, wave=0.006, nx=4)
    return e


def dock(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None, flags=True):
    """3 x 3 over water (none modelled, as greek.dock): a landing of laid
    logs on rough piles at the back, two log jetties forward round a slip,
    a thatched boat shelter over a dugout, fish drying on racks, nets,
    baskets and jars, the village pole at the jetty's head."""
    r = empty("gr_early_dock", loc, rot_z, parent)
    zd = 0.24
    E = 1.4

    def deck(x0, x1, y0, y1, along="x", seed=0):
        rnd = random.Random(seed)
        if along == "x":
            n = max(1, round((y1 - y0) / 0.1))
            for i in range(n):
                yy = y0 + (i + 0.5) * (y1 - y0) / n
                cyl(0.05, x1 - x0 + rnd.uniform(-0.05, 0.08), ((x0 + x1) / 2 + rnd.uniform(-0.03, 0.03), yy, zd - 0.05),
                    early.logwood(tint(LOG, rnd.uniform(0.88, 1.1))), rot=(0, pi / 2, 0), parent=r, segs=7)
        else:
            n = max(1, round((x1 - x0) / 0.1))
            for i in range(n):
                xx = x0 + (i + 0.5) * (x1 - x0) / n
                cyl(0.05, y1 - y0 + rnd.uniform(-0.05, 0.08), (xx, (y0 + y1) / 2 + rnd.uniform(-0.03, 0.03), zd - 0.05),
                    early.logwood(tint(LOG, rnd.uniform(0.88, 1.1))), rot=(pi / 2, 0, 0), parent=r, segs=7)
        nxp = max(1, round((x1 - x0) / 0.55))
        nyp = max(1, round((y1 - y0) / 0.55))
        for i in range(nxp + 1):
            for k in range(nyp + 1):
                px, py = x0 + (x1 - x0) * i / nxp, y0 + (y1 - y0) * k / nyp
                cyl(0.055, zd + 0.06, (px, py, (zd + 0.06) / 2 - 0.02), LOG_DK, parent=r, segs=8)
        for (a, b) in (((x0, y0), (x1, y0)), ((x0, y1), (x1, y1))) if along == "y" else \
                (((x0, y0), (x0, y1)), ((x1, y0), (x1, y1))):
            log_beam(r, (a[0], a[1], zd - 0.12), (b[0], b[1], zd - 0.12), 0.04)

    deck(-E, E, 0.5, E, "x", 1)
    deck(-E, -0.62, -E, 0.5, "y", 2)
    deck(0.58, E, -E, 0.5, "y", 3)
    # the boat shelter: forked posts on the jetties, a thatch over the slip
    sx0, sx1, sy0, sy1 = -0.68, 0.64, -0.5, 1.05
    for y in (sy0, (sy0 + sy1) / 2, sy1):
        for x in (sx0, sx1):
            post(r, x, y, 1.1, 0.05, zd - 0.02, fork=True)
    for x in (sx0, sx1):
        log_beam(r, (x, sy0 - 0.06, zd + 1.1), (x, sy1 + 0.06, zd + 1.1), 0.045)
    thatch_gable(sy1 - sy0, sx1 - sx0, 0.62, ((sx0 + sx1) / 2, (sy0 + sy1) / 2, zd + 1.12), r, axis="y",
                 over=0.16, th=0.1, seed=131)
    dugout(r, (-0.02, -0.2, 0.0), pi / 2 + 0.05, 1.25, player)
    # the landing: jars, baskets of fish, sacks, a stack of logs
    z = zd
    for i in range(3):
        pithos((-1.2 + i * 0.2, 0.75 + (i % 2) * 0.08, z), r, 0.4)
    sack_pile((1.0, 1.1, z), r, seed=3, n=(3, 2), s=0.1, colours=("wool", "linen"))
    firewood(r, -0.95, 1.15, z, (4, 3), 0.5, 0.035, pi / 2)
    for i, (x, y) in enumerate(((-1.2, 0.2), (-0.85, 0.25), (1.1, -0.2))):
        basket((x, y, z), r, 0.1, 0, i)
        for k in range(3):
            sphere(0.03, (x + 0.03 * cos(k * 2), y + 0.03 * sin(k * 2), z + 0.11), mat((0.6, 0.68, 0.74), rough=0.3),
                   scale=(2.2, 0.8, 0.6), parent=r, segs=6)
    # fish drying on a rack, nets on the left jetty
    fr = empty("fishrack", (1.05, -0.75, z), pi / 2, r)
    for s in (-1, 1):
        post(fr, s * 0.3, 0, 0.62, 0.025, fork=True)
    log_beam(fr, (-0.36, 0, 0.62), (0.36, 0, 0.62), 0.016)
    for k in range(5):
        rod((-0.24 + k * 0.12, 0, 0.6), (-0.24 + k * 0.12, 0, 0.5), 0.004, "wool", fr, 3)
        sphere(0.03, (-0.24 + k * 0.12, 0, 0.44), mat((0.62, 0.66, 0.70), rough=0.35), scale=(0.7, 0.5, 2.4),
               parent=fr, segs=6)
    greek.net_rack((-1.03, -0.45, z), pi / 2, r, 0.75, 0.8)
    hide(r, (-1.0, -1.1, z), 0.34, 0.4, player, pi / 2, seed=2)
    for (x, y) in ((-0.68, -1.36), (0.64, -1.36)):
        post(r, x, y, 0.22, 0.05, z - 0.02)
    flag((0.64, -1.36, z), 1.75, player, r, w=0.6, fh=0.36, seed=5, flags=flags)
    return r


# ------------------------------------------------------------------- farm


def farm(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None, ripe=True):
    """2 x 2. A hoed plot of wheat in a wattle fence, a little thatched
    shelter at the far corner over the seed jars, the scarecrow in the
    owner's colours, sheaves on the stubble at the front."""
    r = empty("gr_early_farm", loc, rot_z, parent)
    box((1.94, 1.94, 0.04), (0, 0, 0.01), noisy("earth", 0.16, 4.0, 1.0), parent=r, bevel=0.015)
    rnd = random.Random(7)
    dk = mat(tint("earth", 0.75))
    wheat = [mat(tint("wheat", f), rough=0.9) for f in (0.88, 0.96, 1.03)]
    pts = [[], [], []]
    rows = [-0.78 + i * 0.145 + rnd.uniform(-0.02, 0.02) for i in range(12)]
    for j, y in enumerate(rows):
        box((1.7, 0.06, 0.03), (0.0, y, 0.035), dk if j % 2 else mat(tint("earth", 0.86)), parent=r,
            rot=(0, 0, rnd.uniform(-0.02, 0.02)))
        if y < -0.45:
            for i in range(12):
                cyl(0.012, 0.06, (-0.78 + i * 0.14 + rnd.uniform(-0.03, 0.03), y, 0.08), "straw", parent=r, segs=4)
            continue
        for i in range(18):
            x = -0.84 + i * 0.098 + rnd.uniform(-0.03, 0.03)
            if x < -0.32 and y > 0.3:
                continue
            hh = rnd.uniform(0.17, 0.26) if ripe else rnd.uniform(0.07, 0.12)
            pts[rnd.randrange(3)].append(((x, y + rnd.uniform(-0.02, 0.02), 0.05 + hh * 0.6), (0.8, 0.75, hh / 0.09)))
    for k in range(3):
        clumps(pts[k], 0.045, wheat[k] if ripe else mat(("leaf", "grass", "leaf_olive")[k]), r, seed=k)
    wattle([(-0.95, -0.95), (0.95, -0.95), (0.95, 0.95), (-0.95, 0.95), (-0.95, -0.95)], r, 0.17, step=0.32,
           gap=(0, 0.6, 0.75), seed=4)
    # the shelter: four forked posts, a little thatch
    sx, sy = -0.64, 0.64
    for dx in (-0.22, 0.22):
        for dy in (-0.2, 0.2):
            post(r, sx + dx, sy + dy, 0.56 if dy < 0 else 0.66, 0.03, 0.03)
    thatch_hip(0.5, 0.46, 0.3, (sx, sy, 0.62), r, over=0.1, ridge_frac=0.3, th=0.06, layers=2, seed=12)
    for i, (x, y) in enumerate(((sx - 0.1, sy + 0.05), (sx + 0.1, sy - 0.05))):
        pithos((x, y, 0.03), r, 0.34)
    # scarecrow in the owner's colours
    qx, qy = 0.2, 0.18
    rod((qx, qy, 0.0), (qx, qy, 0.86), 0.018, LOG_DK, r)
    rod((qx - 0.24, qy, 0.64), (qx + 0.24, qy, 0.64), 0.016, LOG_DK, r)
    cloth(0.32, 0.36, mat(player, rough=0.75), (qx, qy - 0.02, 0.68), 0, r, hang=True, wave=0.03, nx=5)
    cloth(0.32, 0.36, mat(player, rough=0.75), (qx, qy + 0.02, 0.68), pi, r, hang=True, wave=0.03, nx=5)
    sphere(0.075, (qx, qy, 0.8), "straw", parent=r, segs=8)
    cyl(0.12, 0.05, (qx, qy, 0.86), "straw", parent=r, segs=10, r_top=0.02)
    stalk = mat(tint("grass_dry", 0.9))
    for i, (x, y) in enumerate(((-0.5, -0.66), (-0.15, -0.7), (0.25, -0.64))):
        e = empty("sheaf", (x, y, 0.04), i * 0.7, r)
        cyl(0.07, 0.26, (0, 0, 0.13), stalk, parent=e, segs=8, r_top=0.05)
        blob(0.08, (0, 0, 0.3), wheat[i % 3], (1, 1, 1.3), e, i, 0.3, 1)
        cyl(0.062, 0.03, (0, 0, 0.16), "thatch", parent=e, segs=8)
    basket((0.62, -0.72, 0.04), r, 0.11, 1, 3)
    return r


# ------------------------------------------------------------ archery range


def archery_range(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None):
    """2 x 2. A shooting ground: three straw targets before a bank of earth
    and turf revetted with wattle at the back, lanes marked by sticks with
    rags of the owner's colour, a log for the shooting line with quivers
    and bows on it, and a thatched lean-to over a rack of bows."""
    r = empty("gr_early_range", loc, rot_z, parent)
    _yard(r)
    z = 0.03
    # the bank: earth heaped high behind a wattle revetment, the targets low
    # before it, so the butt shows over and between them
    bank = blob(1.0, (-0.27, 0.78, z), noisy((0.58, 0.44, 0.29), 0.14, 5.0, 1.0), (0.68, 0.19, 0.78), r, 5, 0.06,
                3)
    bank.rotation_euler = (0, 0, 0)     # along X (a blob is turned at random)
    stages_fix.clip_below_ground(bank)
    for i in range(5):      # turf on its top
        blob(0.13, (-0.8 + i * 0.27, 0.8, z + 0.66 - 0.4 * (abs(i - 2) / 2) ** 2), ("grass", "grass_dry")[i % 2],
             (1.4, 1.0, 0.45), r, 20 + i, 0.25, 1)
    wattle([(-0.92, 0.6), (0.38, 0.6)], r, 0.26, seed=3)
    for i in range(4):
        blob(0.13, (-0.8 + i * 0.36, 0.5, z + 0.03), ("grass", "grass_dry")[i % 2], (1.3, 0.9, 0.5), r, 10 + i,
             0.25, 1)
    for i, x in enumerate((-0.74, -0.3, 0.14)):
        early.target(r, (x, 0.36, z), 0.0, player, 0.17, 3, seed=i, stand=0.1)
    # lanes: sticks with rags; the shooting line a log on the ground
    for i, x in enumerate((-0.92, -0.51, -0.09, 0.32)):
        early.rag(r, (x, 0.3, z), 0.8 if i % 3 == 0 else 0.68, player, seed=i)
        cyl(0.012, 0.012, (x, -0.1, z), LOG_DK, parent=r, segs=5)
    log_beam(r, (-0.9, -0.62, z + 0.05), (0.35, -0.62, z + 0.05), 0.05)
    early.quiver(r, (-0.62, -0.72, z), player, 0.25)
    early.quiver(r, (-0.05, -0.72, z), player, -0.2)
    greek.bow((-0.38, -0.69, z + 0.28), 0.1, r, 0.42, LOG_DK)
    # the lean-to in the +X back corner, a bow rack under it
    sx0, sx1, sy0, sy1 = 0.56, 0.94, 0.0, 0.94
    for y in (sy0 + 0.05, (sy0 + sy1) / 2, sy1 - 0.05):
        post(r, sx1 - 0.04, y, 0.78, 0.035, z)
        post(r, sx0 + 0.04, y, 1.04, 0.035, z)
    log_beam(r, (sx1 - 0.04, sy0 - 0.05, z + 0.78), (sx1 - 0.04, sy1 + 0.05, z + 0.78), 0.03)
    shed_thatch(sy1 - sy0, sx1 - sx0, 0.28, ((sx0 + sx1) / 2, (sy0 + sy1) / 2, z + 0.78), r, rot_z=pi / 2,
                over=0.1, th=0.08, layers=2)
    cloth(0.62, 0.2, mat(player, rough=0.8), (sx1 + 0.04, (sy0 + sy1) / 2, z + 0.76), pi / 2, r, hang=True,
          wave=0.01, nx=5)
    early.bow_rack(r, ((sx0 + sx1) / 2, (sy0 + sy1) / 2 + 0.04, z), 0.0, 0.66, 4)
    early.quiver(r, (0.72, -0.25, z), player, -0.12, pi / 2)
    early.quiver(r, (0.84, -0.12, z), player, 0.15, pi / 2)
    # spare straw for the targets, a jar of water
    hay_bale((-0.55, -0.3, z), 0.3, r)
    early.hay_heap(r, 0.3, -0.35, z, 0.6, 2)
    pithos((0.72, -0.62, z), r, 0.36)
    hide(r, (-0.76, -0.86, z), 0.28, 0.34, player, 0.0, seed=4)
    return r


# ----------------------------------------------------------------- stable


def stable(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None):
    """2 x 2. A long thatched byre of daub on fieldstone at the back, horses
    looking out over wattle half-doors; a loft of hay under the thatch at
    its end, a paddock of rough rails with a horse in the owner's blanket,
    a trough hollowed from a log, hay."""
    r = empty("gr_early_stable", loc, rot_z, parent)
    stage_colours(r)
    _yard(r, m="earth")
    z = 0.03
    x0, x1, y0, y1, h = -0.95, 0.55, 0.36, 0.95, 0.78
    c = ((x0 + x1) / 2, (y0 + y1) / 2)
    hut_walls(r, x0, x1, y0, y1, h, z, wall_m(), 0.2)
    thatch_gable(x1 - x0, y1 - y0, 0.62, (c[0], c[1], z + h), r, over=0.18, th=0.1, gable=daub(WALL_DK), seed=71)
    for i, x in enumerate((-0.72, -0.36, 0.0, 0.34)):
        cm, mn, bl = early.HORSE_COATS[i]
        early.horse_door(r, x, y0, z, cm, mn, bl, 0.26, 0.6)
    # the hay loft in the gable end, hay spilling out
    box((0.03, 0.24, 0.2), (x1 + 0.004, c[1], z + h + 0.12), mat((0.10, 0.07, 0.05)), parent=r)
    blob(0.1, (x1 + 0.04, c[1], z + h + 0.06), "straw", (0.6, 1.4, 0.6), r, 3, 0.3, 1)
    # a hay shed against the +X end
    for y in (0.4, 0.92):
        post(r, 0.92, y, 0.66, 0.03, z)
    shed_thatch(0.62, 0.36, 0.16, (0.76, 0.66, z + 0.66), r, rot_z=pi / 2, over=0.06, th=0.06)
    for (x, y, zz) in ((0.76, 0.5, z), (0.76, 0.8, z), (0.76, 0.65, z + 0.16)):
        hay_bale((x, y, zz), pi / 2, r, (0.28, 0.2, 0.16))
    # the paddock: rough rails on forked stakes
    fm, pm = early.logwood(), early.logwood(LOG_DK)
    greek.fence([(-0.93, 0.25), (-0.93, -0.93), (-0.1, -0.93)], r, 0.44, fm, pm)
    greek.fence([(0.3, -0.93), (0.93, -0.93), (0.93, 0.25)], r, 0.44, fm, pm)
    for sx in (-0.1, 0.3):
        post(r, sx, -0.93, 0.62, 0.045, 0.0, fork=True)
    for (x, y, rz) in ((-0.93, -0.45, pi / 2), (0.6, -0.93, 0.0)):
        e = greek.face((x, y, 0.44), rz, r)
        cloth(0.3, 0.22, mat(player, rough=0.8), (0, -0.02, 0.0), 0, e, hang=True, wave=0.01, nx=4)
        cloth(0.3, 0.22, mat(player, rough=0.8), (0, 0.02, 0.0), pi, e, hang=True, wave=0.01, nx=4)
    # the horse at the paddock's left, side-on, where it hides no stall door
    greek._horse((-0.6, -0.44, z), -3 * pi / 4, r, coat=(0.62, 0.38, 0.2), cloth=[mat(player, rough=0.8)])
    early.log_trough(r, (0.48, -0.6, z), 0.0, 0.55)
    early.hay_heap(r, 0.5, -0.2, z, 0.7, 4)
    pithos((-0.78, 0.08, z), r, 0.34)
    rag_x, rag_y = -0.93, 0.3
    early.rag(r, (rag_x, rag_y, z), 1.25, player, seed=7)
    return r


# ----------------------------------------------------------------- market


def market(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None):
    """2 x 2. A trading ground: a thatched store hut at the back, stalls of
    rough posts under cloths of the owner's colour and a hide, baskets of
    fruit, pots and fleeces; goods on mats on the ground, pithoi and
    amphorae, a goat tethered to a post, a rag on a pole for a sign."""
    r = empty("gr_early_market", loc, rot_z, parent)
    stage_colours(r)
    _yard(r)
    z = 0.03
    x0, x1, y0, y1, h = -0.95, 0.05, 0.42, 0.95, 0.64
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    hut_walls(r, x0, x1, y0, y1, h, z, wall_m(), 0.18)
    thatch_gable(x1 - x0, y1 - y0, 0.52, (cx, cy, z + h), r, over=0.16, gable=daub(WALL_DK), seed=81)
    door_hole(r, (-0.45, y0, z), 0, 0.3, 0.52, player)
    for i in range(4):
        amphora((-0.82 + i * 0.12, y0 - 0.1 - (i % 2) * 0.05, z), i * 0.5, parent=r, s=0.34,
                colour=((0.80, 0.52, 0.30), (0.70, 0.42, 0.26))[i % 2], band=None)
    sack_pile((-0.12, y0 - 0.12, z), r, seed=3, n=(2, 1), s=0.1, colours=("wool", "linen"))
    # stalls
    early.stall(r, (0.52, 0.55, z), 0.0, player, 0.66, 0.44, goods=1, seed=1)
    early.stall(r, (-0.48, -0.12, z), 0.0, player, 0.7, 0.46, goods=0, seed=2)
    early.stall(r, (0.58, -0.32, z), pi / 2, player, 0.62, 0.44, goods=2, seed=3, cover="hide")
    early.goods_mat(r, (-0.45, -0.72, z), 0.1, 0.56, 0.36, seed=4)
    early.goods_mat(r, (0.12, 0.05, z), -0.2, 0.42, 0.32, seed=5, c=(0.66, 0.54, 0.34))
    pithos((0.08, -0.62, z), r, 0.42)
    basket((0.22, -0.84, z), r, 0.1, 0, 3)
    post(r, -0.88, 0.2, 0.42, 0.03, z)
    goat(r, (-0.72, 0.18, z), 0.4)
    early.rag(r, (0.92, 0.92, z), 1.3, player, seed=9)
    chicken((0.3, -0.6, z), 1.0, r, (0.72, 0.42, 0.2))
    return r


greek.with_fires(globals(), {"house": 3, "town_center": 4, "barracks": 3, "watch_tower": 2, "storehouse": 3,
                             "dock": 3, "archery_range": 3, "stable": 3, "market": 3})

SETS = {
    "house_early": dict(func="greek_early.house", cls="MediumBuilding", tiles=2, kwargs={}),
    "town_center_early": dict(func="greek_early.town_center", cls="LargeBuilding", tiles=3,
                              kwargs={"flags": False}),
    "barracks_early": dict(func="greek_early.barracks", cls="MediumBuilding", tiles=2, kwargs={"flags": False}),
    "storehouse_early": dict(func="greek_early.storehouse", cls="MediumBuilding", tiles=2, kwargs={}),
    "watch_tower_early": dict(func="greek_early.watch_tower", cls="SmallBuilding", tiles=1,
                              kwargs={"flags": False}),
    "dock_early": dict(func="greek_early.dock", cls="LargeBuilding", tiles=3, kwargs={"flags": False},
                       stages="flat", fires=3),
    "farm_early": dict(func="greek_early.farm", cls="MediumBuilding", tiles=2, kwargs={}, stages="flat"),
    "archery_range_early": dict(func="greek_early.archery_range", cls="MediumBuilding", tiles=2, kwargs={}),
    "stable_early": dict(func="greek_early.stable", cls="MediumBuilding", tiles=2, kwargs={}),
    "market_early": dict(func="greek_early.market", cls="MediumBuilding", tiles=2, kwargs={}),
}
