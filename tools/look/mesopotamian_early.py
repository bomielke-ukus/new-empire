"""Mesopotamian buildings before the Bronze Age (docs/look/buildings.md,
"Which look"): a village of the marsh and the river plain. Arched reed
halls (mudhif) of bound bundles, plain mudbrick under mud plaster with
rounded tops, reed fences, palms and bread ovens; no glazed brick, no
merlons, no buttress ribs. Same kinds, footprints, props and attachment
points as mesopotamian.py.

    town_center()  3 x 3    house()       2 x 2
    barracks()     2 x 2    storehouse()  2 x 2
    watch_tower()  1 x 1    dock()        3 x 3 (over water)

(The Mesopotamian farm is a canal plot with a reed hut in every age: no
early set.)
"""
import random
from math import cos, pi, sin

import bpy  # noqa: F401  (before bmesh)
import bmesh  # noqa: F401

import lib
from lib import BLUE, blob, box, cyl, empty, mat, sphere
import greek
import mesopotamian as me
import early
from greek import basket, cloth, flag, noisy, rod, sack_pile, tint
from mesopotamian import (MUD, MUD_DK, MUD_LT, PALMWOOD, PALMWOOD_DK, REED, REED_DK, brick, jar, mudhif, palm,
                          plaster, quffa, reed_boat, tannur)
from early import LOG_DK, hide, log_beam

REED_FENCE = (0.74, 0.62, 0.36)


def jar(parent, x, y, z=0.0, s=0.4):
    """A plain storage jar: no glazed band yet."""
    me.jar(parent, x, y, z, s, band=None)


def mud_walls(r, x0, x1, y0, y1, h, z=0.0, c=MUD_LT):
    """A plain mud-plastered block, its top rounded off, a flat roof of reed
    mat on palm logs whose ends show: no ribs, no glaze, no merlons."""
    cx, cy, sx, sy = (x0 + x1) / 2, (y0 + y1) / 2, x1 - x0, y1 - y0
    box((sx, sy, h), (cx, cy, z + h / 2), plaster(c), parent=r, bevel=0.035, name="wall")
    box((sx + 0.03, sy + 0.03, 0.08), (cx, cy, z + 0.04), plaster(MUD_DK), parent=r, bevel=0.02, name="wall")
    box((sx - 0.12, sy - 0.12, 0.03), (cx, cy, z + h + 0.005), noisy(REED, 0.14, 12.0, 0.95), parent=r,
        name="roof")
    n = max(2, int(sx / 0.2))
    for i in range(n):
        x = x0 + 0.1 + (sx - 0.2) * i / (n - 1)
        cyl(0.028, 0.07, (x, y0 - 0.01, z + h - 0.08), PALMWOOD_DK, rot=(pi / 2, 0, 0), parent=r, segs=7)
    n = max(2, int(sy / 0.2))
    for i in range(n):
        y = y0 + 0.1 + (sy - 0.2) * i / (n - 1)
        cyl(0.028, 0.07, (x1 + 0.01, y, z + h - 0.08), PALMWOOD_DK, rot=(0, pi / 2, 0), parent=r, segs=7)
    return z + h


def dark_door(r, side, p, z, w=0.28, h=0.58, player=None):
    if side == "y":
        box((w, 0.03, h), (p[0], p[1] - 0.004, z + h / 2), mat((0.12, 0.08, 0.06)), parent=r)
        if player is not None:
            cloth(w * 0.6, h * 0.8, mat(player, rough=0.8), (p[0] - w * 0.18, p[1] - 0.03, z + h), 0, r, hang=True,
                  wave=0.01, nx=4)
    else:
        box((0.03, w, h), (p[0] + 0.004, p[1], z + h / 2), mat((0.12, 0.08, 0.06)), parent=r)
        if player is not None:
            cloth(w * 0.6, h * 0.8, mat(player, rough=0.8), (p[0] + 0.03, p[1] - w * 0.18, z + h), pi / 2, r,
                  hang=True, wave=0.01, nx=4)


def reed_fence(r, pts, h=0.42, gap=None, seed=0):
    """A fence of reed bundles lashed upright between palm posts."""
    early.wattle(pts, r, h, post=PALMWOOD_DK, weave=REED_FENCE, step=0.36, gap=gap, seed=seed)


def small_mudhif(r, x0, x1, y0, y1, H, player=None):
    """A reed hut: a small mudhif, its door to -Y."""
    mudhif(r, x0, x1, y0, y1, 0.03, H, player, na=4)


def _yard(r, side=2.0):
    box((side - 0.08, side - 0.08, 0.03), (0, 0, 0.015), noisy("sand", 0.1, 3.0, 1.0), parent=r, bevel=0.01)


def water_buffalo(r, loc, rz=0.0):
    """A dark water buffalo, lying."""
    e = empty("buffalo", loc, rz, r)
    m = mat((0.18, 0.16, 0.15), rough=0.8)
    box((0.42, 0.2, 0.18), (0, 0, 0.11), m, parent=e, bevel=0.06)
    box((0.13, 0.12, 0.12), (0.26, 0, 0.18), m, parent=e, bevel=0.03)
    for s in (-1, 1):
        rod((0.26, s * 0.05, 0.24), (0.22, s * 0.16, 0.27), 0.014, (0.6, 0.56, 0.5), e, 5, r_top=0.004)
    return e


# ------------------------------------------------------------------ house


def house(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None, variant=0):
    """2 x 2. A reed hut (a little mudhif) beside a mud-plastered storeroom,
    a reed fence round the yard, the bread oven (its smoke), jars, a palm."""
    r = empty("me_early_house", loc, rot_z, parent)
    _yard(r)
    small_mudhif(r, -0.88, 0.08, -0.1, 0.9, 0.95, player)
    zt = mud_walls(r, 0.22, 0.9, 0.32, 0.9, 0.6, 0.03)
    dark_door(r, "x", (0.9, 0.6), 0.03, 0.24, 0.48, None)
    jar(r, 0.5, 0.6, zt + 0.02, 0.32)
    reed_fence(r, [(-0.92, -0.92), (0.92, -0.92), (0.92, 0.25)], 0.4, gap=(0, 0.3, 0.48), seed=1)
    tannur(r, 0.55, -0.35, 0.03)
    lib.attach("smoke", (0.55, -0.35, 0.38), r)
    for i, (x, y) in enumerate(((0.62, 0.05), (0.42, 0.12))):
        jar(r, x, y, 0.03, 0.4 - 0.04 * i)
    palm(r, -0.62, -0.58, 0.03, 1.45, seed=3)
    basket((0.1, -0.5, 0.03), r, 0.11, 4, 2)
    greek.chicken((0.2, -0.25, 0.03), 0.6, r)
    return r


# ------------------------------------------------------------ town centre


def town_center(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None, flags=True):
    """3 x 3. The great guest house of the village: a big mudhif, its arched
    front hung with the owner's cloth, beside a mud-plastered house of the
    headman; a reed-fenced court with the oven, a shade, jars and grain, the
    village standard and its tall pole."""
    r = empty("me_early_tc", loc, rot_z, parent)
    _yard(r, 3.0)
    mudhif(r, -1.35, -0.05, -0.75, 1.38, 0.03, 1.55, player, na=7)
    zt = mud_walls(r, 0.15, 1.38, 0.55, 1.38, 0.95, 0.03)
    dark_door(r, "y", (0.55, 0.55), 0.03, 0.3, 0.62, player)
    dark_door(r, "x", (1.38, 0.95), 0.03, 0.26, 0.56, None)
    # an upper reed shelter on the roof
    me.reed_roof(r, 0.3, 1.0, 0.75, 1.3, zt + 0.55, posts=True, z_post=zt, valance=player)
    box((0.14, 0.14, 0.1), (1.2, 1.2, zt + 0.05), plaster(MUD_DK), parent=r)
    lib.attach("smoke", (1.2, 1.2, zt + 0.12), r)
    reed_fence(r, [(-1.42, -1.42), (1.42, -1.42), (1.42, 0.45)], 0.44, gap=(0, 0.6, 0.78), seed=2)
    # the court
    me.canopy(r, 0.25, 1.15, -1.0, -0.3, 0.72, player, fringe=False)
    sack_pile((0.7, -0.62, 0.03), r, seed=4, n=(3, 2), s=0.11, colours=("linen", "wool"))
    tannur(r, 0.15, 0.05, 0.03)
    for i, (x, y) in enumerate(((1.15, 0.05), (1.0, 0.2), (1.2, 0.3))):
        jar(r, x, y, 0.03, 0.42 - 0.04 * i)
    basket((-0.05, -1.1, 0.03), r, 0.12, 0, 1)
    palm(r, 1.12, -1.15, 0.03, 1.6, seed=5)
    palm(r, -1.2, -1.2, 0.03, 1.3, seed=6)
    water_buffalo(r, (-0.25, -0.95, 0.03), 0.4)
    me.standard((0.0, -0.55, 0.03), 1.2, player, r, 0.26, 0.4, seed=1)
    flag((0.2, -0.2, 0.03), 2.25, player, r, w=1.0, fh=0.62, pole_r=0.035, seed=2, flags=flags)
    return r


# ---------------------------------------------------------------- barracks


def barracks(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None, flags=True):
    """2 x 2. A long reed hall at the back with racks of spears and clubs
    before it, hide shields in the owner's colour; a yard in a low plain mud
    wall with a gate of two posts, the training dummy and a straw target."""
    r = empty("me_early_barracks", loc, rot_z, parent)
    _yard(r)
    # the hall: a mudhif along X
    e = empty("hall", (0, 0.66, 0), pi / 2, r)
    mudhif(e, -0.3, 0.3, -0.92, 0.92, 0.03, 0.85, None, na=5)
    log_beam(r, (-0.85, 0.3, 0.5), (0.85, 0.3, 0.5), 0.016)
    for i in range(7):
        x = -0.8 + i * 0.24
        early.stone_spear(r, (x, 0.26, 0.03), (x + 0.03, 0.33, 0.98))
    for i in range(3):
        early.hide_shield(r, (-0.55 + i * 0.5, 0.22, 0.38), 0, player, 0.15)
    # the yard wall
    wm = plaster(MUD_LT)
    me.yard_wall(r, [(-0.92, 0.2), (-0.92, -0.92), (-0.3, -0.92)], 0.42, m=wm)
    me.yard_wall(r, [(0.3, -0.92), (0.92, -0.92), (0.92, 0.2)], 0.42, m=wm)
    for s in (-1, 1):
        early.post(r, s * 0.3, -0.92, 0.95, 0.055, 0.0, mat(PALMWOOD))
    log_beam(r, (-0.4, -0.92, 0.9), (0.4, -0.92, 0.9), 0.04, mat(PALMWOOD))
    cloth(0.42, 0.26, mat(player, rough=0.8), (0, -0.96, 0.88), 0, r, hang=True, wave=0.01)
    early.hide_shield(r, (-0.62, -0.99, 0.3), 0, player, 0.13)
    early.hide_shield(r, (0.99, -0.45, 0.3), pi / 2, player, 0.13)
    # the dummy and target
    dx, dy = 0.45, -0.35
    cyl(0.03, 0.9, (dx, dy, 0.45), LOG_DK, parent=r, segs=6)
    cyl(0.1, 0.34, (dx, dy, 0.62), "straw", parent=r, segs=8, r_top=0.085)
    for zz in (0.52, 0.7):
        cyl(0.104, 0.025, (dx, dy, zz), "leather", parent=r, segs=8)
    rod((dx - 0.26, dy - 0.02, 0.72), (dx + 0.26, dy + 0.02, 0.72), 0.022, PALMWOOD, r)
    sphere(0.085, (dx, dy, 0.9), "straw", parent=r, segs=8)
    greek.target((-0.5, -0.3, 0.03), 0.3, r)
    for i in range(3):
        early.club(r, (-0.75 + i * 0.14, -0.7, 0.03), (-0.72 + i * 0.14, -0.8, 0.45))
    flag((0.75, 0.62, 1.0), 0.85, player, r, w=0.5, fh=0.3, seed=4, flags=flags)
    return r


# -------------------------------------------------------------- storehouse


def storehouse(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None):
    """2 x 2. A reed store hall at the back, a shade on palm poles over the
    sacks, logs of palm, a heap of field stone, a basket of gold, jars."""
    r = empty("me_early_storehouse", loc, rot_z, parent)
    _yard(r)
    small_mudhif(r, -0.92, 0.12, 0.05, 0.92, 0.9, None)
    me.reed_roof(r, 0.3, 0.92, 0.0, 0.9, 0.82, posts=True, valance=player)
    sack_pile((0.6, 0.55, 0.03), r, seed=2, colours=("linen", "wool"))
    sack_pile((0.6, 0.15, 0.03), r, seed=5, n=(3, 2), s=0.11, colours=("wool", "linen"))
    greek.timber_stack((-0.45, -0.55, 0.03), pi / 2, r, (4, 3, 2), 0.8, 0.055, tarp=None)
    for i in range(6):
        a = i * 1.1
        blob(0.08, (0.2 + 0.14 * cos(a), -0.45 + 0.12 * sin(a), 0.07), "rock", (1, 1, 0.7), r, i, 0.3, 1)
    blob(0.1, (0.2, -0.45, 0.16), "rock", (1, 1, 0.7), r, 9, 0.3, 1)
    greek.gold_pile((0.62, -0.42, 0.03), r, seed=4, chest=False)
    for i, (x, y) in enumerate(((-0.85, -0.1), (-0.7, -0.05), (-0.25, -0.1))):
        jar(r, x, y, 0.03, 0.42 - 0.03 * i)
    quffa((0.7, -0.82, 0.03), r, 0.7)
    hide(r, (-0.1, -0.85, 0.03), 0.3, 0.36, player, 0.0, seed=1)
    return r


# ------------------------------------------------------------- watch tower


def watch_tower(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None, flags=True):
    """1 x 1. A tapering tower of plain mud, its top rounded off, a reed
    shelter on palm poles over the lookout, the owner's cloth hung on it,
    a ladder up the side."""
    r = empty("me_early_tower", loc, rot_z, parent)
    box((0.94, 0.94, 0.05), (0, 0, 0.025), plaster(MUD_DK), parent=r, bevel=0.012)
    h = 1.45
    import egyptian as eg
    eg.loft([(0.82, 0.82, 0), (0.66, 0.66, h)], plaster(MUD_LT), (0, 0, 0.04), r)
    box((0.7, 0.7, 0.06), (0, 0, 0.04 + h), plaster(tint(MUD_LT, 0.95)), parent=r, bevel=0.03)
    for zz in (0.95,):
        box((0.06, 0.03, 0.2), (0, -0.37, zz), mat((0.12, 0.08, 0.06)), parent=r)
        box((0.03, 0.06, 0.2), (0.37, 0, zz), mat((0.12, 0.08, 0.06)), parent=r)
    dark_door(r, "y", (0, -0.405), 0.05, 0.24, 0.5, player)
    zt = 0.04 + h + 0.03
    me.reed_roof(r, -0.36, 0.36, -0.36, 0.36, zt + 0.62, posts=True, z_post=zt, valance=player)
    cloth(0.5, 0.24, mat(player, rough=0.8), (0.37, 0, zt + 0.45), pi / 2, r, hang=True, wave=0.008, nx=4)
    greek.brazier((0.1, 0.12, zt), r, 0.8)
    flag((0, 0, zt + 0.66), 0.6, player, r, w=0.5, fh=0.24, pennant=True, flags=flags)
    early.ladder(r, (0.55, 0.1, 0.03), (0.36, 0.1, zt), 0.16, 9, PALMWOOD)
    jar(r, -0.3, -0.48, 0.03, 0.32)
    return r


# ----------------------------------------------------------------- dock


def dock(loc=(0, 0, 0), rot_z=0.0, player=BLUE, parent=None, flags=True):
    """3 x 3 over water: a landing of palm logs on piles, two log jetties
    round a slip roofed by a reed hall with a reed boat in it, a coracle,
    nets, fish, jars, the owner's standard at a jetty's head."""
    r = empty("me_early_dock", loc, rot_z, parent)
    zd = 0.24
    E = 1.4

    def deck(x0, x1, y0, y1, along, seed):
        rnd = random.Random(seed)
        if along == "x":
            n = max(1, round((y1 - y0) / 0.1))
            for i in range(n):
                yy = y0 + (i + 0.5) * (y1 - y0) / n
                cyl(0.05, x1 - x0 + rnd.uniform(-0.04, 0.06), ((x0 + x1) / 2, yy, zd - 0.05),
                    tint(PALMWOOD, rnd.uniform(0.9, 1.12)), rot=(0, pi / 2, 0), parent=r, segs=7)
        else:
            n = max(1, round((x1 - x0) / 0.1))
            for i in range(n):
                xx = x0 + (i + 0.5) * (x1 - x0) / n
                cyl(0.05, y1 - y0 + rnd.uniform(-0.04, 0.06), (xx, (y0 + y1) / 2, zd - 0.05),
                    tint(PALMWOOD, rnd.uniform(0.9, 1.12)), rot=(pi / 2, 0, 0), parent=r, segs=7)
        nxp = max(1, round((x1 - x0) / 0.55))
        nyp = max(1, round((y1 - y0) / 0.55))
        for i in range(nxp + 1):
            for k in range(nyp + 1):
                px, py = x0 + (x1 - x0) * i / nxp, y0 + (y1 - y0) * k / nyp
                cyl(0.055, zd + 0.06, (px, py, (zd + 0.06) / 2 - 0.02), PALMWOOD_DK, parent=r, segs=8)

    deck(-E, E, 0.5, E, "x", 1)
    deck(-E, -0.62, -E, 0.5, "y", 2)
    deck(0.58, E, -E, 0.5, "y", 3)
    mudhif(r, -0.62, 0.58, -0.55, 1.2, zd, 1.15, player, na=5)
    reed_boat((-0.02, -0.25, 0.0), pi / 2 + 0.04, r, 1.2, player)
    quffa((-1.0, 0.9, zd), r, 0.8)
    for i in range(3):
        jar(r, 0.85 + 0.18 * i, 1.1, zd, 0.4)
    sack_pile((1.0, 0.75, zd), r, seed=3, n=(3, 2), s=0.1, colours=("linen", "wool"))
    greek.net_rack((-1.03, -0.45, zd), pi / 2, r, 0.75, 0.8)
    for i, (x, y) in enumerate(((1.15, 0.2), (0.85, 0.25), (-1.2, 0.2))):
        basket((x, y, zd), r, 0.1, 0, i)
    hide(r, (1.05, -0.9, zd), 0.34, 0.4, player, pi / 2, seed=2)
    me.standard((-0.68, -1.36, zd), 1.3, player, r, 0.26, 0.4, seed=3)
    flag((0.64, -1.36, zd), 1.75, player, r, w=0.6, fh=0.36, seed=5, flags=flags)
    return r


greek.with_fires(globals(), {"house": 3, "town_center": 4, "barracks": 3, "watch_tower": 2, "storehouse": 3,
                             "dock": 3})

SETS = {
    "house_mesopotamian_early": dict(func="mesopotamian_early.house", cls="MediumBuilding", tiles=2, kwargs={}),
    "town_center_mesopotamian_early": dict(func="mesopotamian_early.town_center", cls="LargeBuilding", tiles=3,
                                           kwargs={"flags": False}),
    "barracks_mesopotamian_early": dict(func="mesopotamian_early.barracks", cls="MediumBuilding", tiles=2,
                                        kwargs={"flags": False}),
    "storehouse_mesopotamian_early": dict(func="mesopotamian_early.storehouse", cls="MediumBuilding", tiles=2,
                                          kwargs={}),
    "watch_tower_mesopotamian_early": dict(func="mesopotamian_early.watch_tower", cls="SmallBuilding", tiles=1,
                                           kwargs={"flags": False}),
    "dock_mesopotamian_early": dict(func="mesopotamian_early.dock", cls="LargeBuilding", tiles=3,
                                    kwargs={"flags": False}, stages="flat", fires=3),
}
