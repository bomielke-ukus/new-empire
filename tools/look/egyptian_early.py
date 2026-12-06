"""Egyptian buildings before the Bronze Age (docs/look/buildings.md, "Which
look"): a village on the Nile before the pharaohs. Plain mudbrick and
reed, roofs of palm logs under reed mats, here and there a coat of
whitewash, beehive granaries, palms; no pylons, no painted cornices, no
columns. Same kinds, footprints, props and attachment points as
egyptian.py.

    town_center()  3 x 3    house()       2 x 2
    barracks()     2 x 2    storehouse()  2 x 2
    watch_tower()  1 x 1    dock()        3 x 3 (over water)
    archery_range() 2 x 2   stable()      2 x 2    market()  2 x 2

(The Egyptian farm is a reed-shaded plot in every age: no early set.)
"""
import math
import random
from math import cos, pi, sin

import bpy  # noqa: F401  (before bmesh)
import bmesh  # noqa: F401

import lib
from lib import RED, blob, box, cyl, empty, mat, mesh, sphere
import greek as _greek
import stages_fix
import egyptian as eg
import early
from egyptian import (M, basket, brickmat, flagpole, hay, jar, lathe, logs, mat_reed, mottle, oven, pad, palm,
                      rod, sack, stripemat)
from early import LOG_DK, hide, log_beam, stakes

MUD = (0.74, 0.55, 0.38)
MUD_DK = (0.58, 0.41, 0.27)
WASH = (0.95, 0.92, 0.84)          # a plain coat of whitewash
REED = (0.82, 0.70, 0.42)
PALM_LOG = (0.52, 0.38, 0.24)


def mud():
    return brickmat(MUD, 0.2, 0.07, 0.07, 0.82, blotch=0.12)


def washed():
    return brickmat(WASH, 0.24, 0.085, 0.025, 0.92, blotch=0.07)


def block(r, x0, x1, y0, y1, h, z=0.0, m=None, logs_=True, roof=True, lip=0.05):
    """A plain mudbrick block with a slight batter, a roof of palm logs (their
    ends showing below the top on the two seen faces) and a reed mat; the
    top edge rounded off with mud, no cornice."""
    sx, sy = x1 - x0, y1 - y0
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    eg.loft([(sx, sy, 0), (sx - 0.05, sy - 0.05, h)], m or mud(), (cx, cy, z), r)
    box((sx - 0.02, sy - 0.02, 0.06), (cx, cy, z + 0.03), M(MUD_DK), parent=r)
    zt = z + h
    if roof:
        box((sx - 0.03, sy - 0.03, 0.05), (cx, cy, zt + 0.02), mottle(tint(MUD, 1.08), 0.1, 3.0), parent=r,
            bevel=0.02)
        mat_reed(r, cx, cy, zt + 0.045, sx - 0.16, sy - 0.16, (REED, tint(REED, 0.86)))
    if logs_:
        n = max(2, int(sx / 0.17))
        for i in range(n):
            x = x0 + 0.08 + (sx - 0.16) * i / (n - 1)
            cyl(0.03, 0.08, (x, y0 - 0.0, zt - 0.06), PALM_LOG, rot=(pi / 2, 0, 0), parent=r, segs=7)
        n = max(2, int(sy / 0.17))
        for i in range(n):
            y = y0 + 0.08 + (sy - 0.16) * i / (n - 1)
            cyl(0.03, 0.08, (x1 - 0.0, y, zt - 0.06), PALM_LOG, rot=(0, pi / 2, 0), parent=r, segs=7)
    return zt + 0.05


def tint(c, f):
    return tuple(max(0.0, min(1.0, v * f)) for v in c)


def doorway(r, side, p, z, w=0.28, h=0.6, player=None):
    """A plain doorway, a palm-log lintel, a reed curtain or a player cloth."""
    if side == "y":
        box((w, 0.03, h), (p[0], p[1] - 0.005, z + h / 2), M((0.12, 0.08, 0.06)), parent=r)
        cyl(0.03, w + 0.14, (p[0], p[1] - 0.025, z + h + 0.03), PALM_LOG, rot=(0, pi / 2, 0), parent=r, segs=7)
        if player is not None:
            box((w * 0.55, 0.012, h * 0.75), (p[0] - w * 0.2, p[1] - 0.03, z + h * 0.62), M(player), parent=r)
    else:
        box((0.03, w, h), (p[0] + 0.005, p[1], z + h / 2), M((0.12, 0.08, 0.06)), parent=r)
        cyl(0.03, w + 0.14, (p[0] + 0.025, p[1], z + h + 0.03), PALM_LOG, rot=(pi / 2, 0, 0), parent=r, segs=7)
        if player is not None:
            box((0.012, w * 0.55, h * 0.75), (p[0] + 0.03, p[1] - w * 0.2, z + h * 0.62), M(player), parent=r)


def granary(r, x, y, rad=0.26, h=0.8, z=0.0, c=MUD, seed=0):
    """A beehive granary of mud, its hatch toward -Y: plain, no paint."""
    m = mottle(c, 0.08, 3.0 + seed)
    lathe([(rad * 1.04, 0), (rad, 0.1 * h), (rad * 0.98, 0.45 * h), (rad * 0.84, 0.7 * h), (rad * 0.56, 0.88 * h),
           (rad * 0.24, 0.97 * h), (0, 1.0 * h)], m, (x, y, z), r, segs=14)
    box((0.12, 0.04, 0.12), (x, y - rad * 0.82, z + 0.68 * h), M("wood_dark"), parent=r, rot=(-0.5, 0, 0))


def reed_shade(r, x0, x1, y0, y1, z, rise=0.08, player=None, front_only=False):
    """A flat shade of reed mat on four palm-log posts, sloping to the
    front; a player-coloured cloth along its front edge."""
    for x in (x0 + 0.04, x1 - 0.04):
        for y in (y0 + 0.04, y1 - 0.04):
            if front_only and y > y0 + 0.1:
                continue
            eg.post(r, x, y, z + (rise if y > (y0 + y1) / 2 else 0.0), 0.035)
    eg.reed_roof(r, x0 - 0.04, y0 - 0.05, x1 + 0.04, y1 + 0.03, z, z + rise, axis="y", edge=player)


def goat(r, loc, rz=0.0, coat=(0.30, 0.22, 0.16)):
    import greek_early
    return greek_early.goat(r, loc, rz, coat)


# ------------------------------------------------------------------ house


def house(loc=(0, 0, 0), rot_z=0.0, player=RED, parent=None, variant=0):
    """2 x 2. A one-room mudbrick house, roofed with palm logs and a reed
    mat, a reed shade over its door, a low mud yard wall with the bread oven
    (its smoke), water jars, a palm and a goat."""
    r = empty("eg_early_house", loc, rot_z, parent)
    pad(r, 2, 2)
    x0, x1, y0, y1, h = -0.9, 0.28, 0.02, 0.9, 0.78
    zt = block(r, x0, x1, y0, y1, h)
    doorway(r, "y", (-0.2, y0 + 0.025), 0.0, 0.28, 0.58, player)
    box((0.12, 0.03, 0.1), (-0.66, y0 + 0.02, 0.5), M((0.12, 0.08, 0.06)), parent=r)
    box((0.03, 0.12, 0.1), (x1 - 0.02, 0.5, 0.5), M((0.12, 0.08, 0.06)), parent=r)
    reed_shade(r, -0.6, 0.2, -0.42, y0 + 0.02, 0.62, 0.12, player, front_only=True)
    # roof clutter: a basket of dates, firewood
    basket(r, -0.5, 0.6, zt, 0.8, (0.6, 0.26, 0.1))
    early.firewood(r, 0.0, 0.62, zt, (3, 2), 0.36, 0.03)
    # the yard
    eg._yard_wall(r, -0.92, -0.92, 0.92, -0.92, 0.32, mottle(MUD, 0.1, 4.0))
    eg._yard_wall(r, 0.92, -0.92, 0.92, 0.5, 0.32, mottle(MUD, 0.1, 4.0))
    oven(r, 0.6, -0.3, 0.0)
    lib.attach("smoke", (0.6, -0.3, 0.3), r)
    for i, (x, y) in enumerate(((0.52, 0.12), (0.7, 0.2), (0.62, 0.36))):
        jar(r, x, y, 0.0, 0.85 - 0.08 * i, "terracotta")
    palm(r, -0.7, -0.6, 1.45, seed=2)
    goat(r, (0.1, -0.55, 0.0), 0.8)
    hay(r, 0.55, -0.7, 0.0, 0.5, 1)
    return r


# ------------------------------------------------------------ town centre


def town_center(loc=(0, 0, 0), rot_z=0.0, player=RED, parent=None, flags=True):
    """3 x 3. The headman's compound: a whitewashed house of two storeys at
    the back (palm-log roof, an upper room under a reed shade), a lower
    mudbrick wing, a row of beehive granaries, a court in a mud wall with a
    reed shade, the common oven and the tall mast of the village."""
    r = empty("eg_early_tc", loc, rot_z, parent)
    pad(r, 3, 3)
    E = 1.42
    # the main house
    x0, x1, y0, y1 = -1.38, 0.5, 0.45, 1.38
    zt = block(r, x0, x1, y0, y1, 1.15, 0.0, washed())
    doorway(r, "y", (-0.3, y0 + 0.03), 0.0, 0.36, 0.74, player)
    for x in (-1.0, 0.25):
        box((0.12, 0.03, 0.12), (x, y0 + 0.02, 0.72), M((0.12, 0.08, 0.06)), parent=r)
    box((0.03, 0.13, 0.12), (x1 - 0.02, 0.9, 0.72), M((0.12, 0.08, 0.06)), parent=r)
    # the upper room and its shade
    ux0, ux1, uy0, uy1 = -1.32, -0.18, 0.62, 1.34
    zu = block(r, ux0, ux1, uy0, uy1, 0.72, zt, washed())
    doorway(r, "x", (ux1 - 0.02, 1.0), zt, 0.26, 0.5, None)
    doorway(r, "y", (-0.75, uy0 + 0.03), zt, 0.22, 0.44, player)
    box((0.12, 0.03, 0.1), (-1.1, uy0 + 0.02, zt + 0.44), M((0.12, 0.08, 0.06)), parent=r)
    reed_shade(r, -0.12, 0.46, 0.55, 1.3, zt + 0.66, 0.06, player)
    eg.hangings(r, -0.08, 0.42, 0.5, zt + 0.64, player, 3, 0.28)
    # a little roof room on the upper storey: the lookout the chief's house
    # has over the fields
    zr = block(r, -1.25, -0.85, 0.95, 1.3, 0.42, zu, washed())
    reed_shade(r, -0.8, -0.3, 0.75, 1.28, zu + 0.48, 0.05, player)
    lib.attach("smoke", (-0.6, 1.05, zu + 0.08), r)
    box((0.14, 0.14, 0.12), (-0.6, 1.05, zu + 0.02), mottle(MUD, 0.1, 5.0), parent=r)
    # the low wing on the -X side
    block(r, -1.38, -0.75, -0.85, 0.45, 0.72)
    doorway(r, "x", (-0.77, -0.2), 0.0, 0.26, 0.54, player)
    # granaries along the +X side
    for i, (x, y, s) in enumerate(((1.08, 1.05, 1.0), (1.12, 0.48, 0.88), (0.78, 1.12, 0.8))):
        granary(r, x, y, 0.27 * s, 0.95 * s, 0.0, MUD if i != 1 else WASH, i)
    eg.ladder(r, (0.8, 0.62, 0.0), (0.95, 0.85, 0.78), 0.14)
    # the court wall
    wm = mottle(MUD, 0.1, 4.0)
    eg._yard_wall(r, -0.7, -E, 0.05, -E, 0.58, wm)
    eg._yard_wall(r, 0.55, -E, E, -E, 0.58, wm)
    eg._yard_wall(r, E, -E, E, 0.15, 0.58, wm)
    # the gate: two plain mud piers, a palm-log lintel hung with the cloth
    gy = -E + 0.04      # the piers' faces inside the footprint
    for x in (0.05, 0.55):
        eg.loft([(0.22, 0.22, 0), (0.18, 0.18, 1.02)], mud(), (x, gy, 0.0), r)
        cyl(0.09, 0.05, (x, gy, 1.04), M(MUD_DK), parent=r, segs=8)
    cyl(0.04, 0.74, (0.3, gy, 0.96), PALM_LOG, rot=(0, pi / 2, 0), parent=r, segs=7)
    box((0.36, 0.012, 0.26), (0.3, gy - 0.045, 0.8), M(player), parent=r)
    # the court: a reed shade, the oven, jars, sacks, a palm
    reed_shade(r, 0.3, 1.2, -0.9, -0.15, 0.78, 0.08, player)
    mat_reed(r, 0.75, -0.52, 0.0, 0.8, 0.66, ("straw", "thatch"))
    for i in range(5):
        sack(r, 0.45 + 0.16 * (i % 3), -0.32 - 0.18 * (i // 3), 0.01, 0.9, ("linen", "wool")[i % 2])
    oven(r, -0.35, -0.55, 0.0)
    for i, (x, y) in enumerate(((-0.55, -0.2), (-0.38, -0.1), (-0.6, -0.02))):
        jar(r, x, y, 0.0, 1.0 - 0.1 * i, "terracotta")
    basket(r, 0.95, -1.15, 0.0, 0.9, "wheat")
    basket(r, 1.15, -1.0, 0.0, 0.8, (0.6, 0.26, 0.1))
    palm(r, -1.15, -1.15, 1.7, seed=4)
    palm(r, 1.2, -0.05, 1.5, seed=5, lean=(-0.05, 0.08))
    goat(r, (-0.05, -0.95, 0.0), 2.2)
    flagpole(r, -0.2, -0.62, 2.7, player, 0.0, 0.045, (0.7, 0.24), kind="banner", seed=2, c=PALM_LOG, flags=flags)
    return r


# ---------------------------------------------------------------- barracks


def barracks(loc=(0, 0, 0), rot_z=0.0, player=RED, parent=None, flags=True):
    """2 x 2. A yard in a mud wall, a long room at the back with a reed
    shade before it, racks of stone-tipped spears and clubs, cowhide shields
    banded in the owner's colour, the training dummy and a straw target."""
    r = empty("eg_early_barracks", loc, rot_z, parent)
    pad(r, 2, 2)
    E = 0.9
    zt = block(r, -0.92, 0.92, 0.5, 0.92, 0.9)
    doorway(r, "y", (-0.55, 0.53), 0.0, 0.28, 0.62, player)
    reed_shade(r, -0.2, 0.9, 0.08, 0.5, 0.78, 0.06, player, front_only=True)
    # racks under the shade
    log_beam(r, (-0.15, 0.44, 0.5), (0.85, 0.44, 0.5), 0.016)
    for i in range(6):
        x = -0.1 + i * 0.18
        early.stone_spear(r, (x, 0.4, 0.0), (x + 0.03, 0.46, 0.95))
    for i in range(3):
        eg.shield(r, -0.02 + i * 0.36, 0.36, 0.08, player, s=0.85, seed=i)
    # the yard wall and its gate
    wm = mottle(MUD, 0.1, 4.0)
    eg._yard_wall(r, -E, -E, -0.3, -E, 0.46, wm)
    eg._yard_wall(r, 0.3, -E, E, -E, 0.46, wm)
    eg._yard_wall(r, E, -E, E, 0.45, 0.46, wm)
    eg._yard_wall(r, -E, -E, -E, 0.45, 0.46, wm)
    for s in (-1, 1):
        box((0.16, 0.16, 0.8), (s * 0.3, -E, 0.4), mud(), parent=r)
    cyl(0.035, 0.76, (0, -E, 0.8), PALM_LOG, rot=(0, pi / 2, 0), parent=r, segs=7)
    box((0.36, 0.012, 0.24), (0, -E - 0.04, 0.66), M(player), parent=r)
    eg.shield(r, -0.62, -E - 0.06, 0.12, player, s=0.75, seed=3)
    eg.shield(r, E + 0.06, -0.4, 0.12, player, rot=(0, 0, pi / 2), s=0.75, seed=4)
    # the dummy and the target
    dx, dy = 0.42, -0.34
    cyl(0.03, 0.9, (dx, dy, 0.45), LOG_DK, parent=r, segs=6)
    cyl(0.1, 0.34, (dx, dy, 0.62), "straw", parent=r, segs=8, r_top=0.085)
    for zz in (0.52, 0.7):
        cyl(0.104, 0.025, (dx, dy, zz), "leather", parent=r, segs=8)
    rod((dx - 0.26, dy - 0.02, 0.72), (dx + 0.26, dy + 0.02, 0.72), 0.022, PALM_LOG, r)
    sphere(0.085, (dx, dy, 0.9), "straw", parent=r, segs=8)
    eg.target(r, -0.48, -0.32, 0.0, player, 0.4, 0.8, arrows=2)
    for i in range(3):
        early.club(r, (-0.75 + i * 0.14, -0.7, 0.0), (-0.72 + i * 0.14, -0.8, 0.42))
    hay(r, 0.1, 0.0, 0.0, 0.5, 2)
    flagpole(r, 0.72, 0.72, 1.25, player, zt, 0.03, (0.5, 0.18), seed=4, c=PALM_LOG, flags=flags)
    return r


# -------------------------------------------------------------- storehouse


def storehouse(loc=(0, 0, 0), rot_z=0.0, player=RED, parent=None):
    """2 x 2. Beehive granaries on a mud floor at the back, a reed shade
    over the sacks, the yard's logs, a heap of field stones and gold in a
    basket, jars of oil."""
    r = empty("eg_early_storehouse", loc, rot_z, parent)
    pad(r, 2, 2)
    box((1.0, 0.95, 0.14), (-0.45, 0.45, 0.07), mud(), parent=r)
    granary(r, -0.65, 0.66, 0.26, 0.9, 0.14, MUD, 0)
    granary(r, -0.2, 0.7, 0.22, 0.78, 0.14, WASH, 1)
    granary(r, -0.68, 0.2, 0.2, 0.72, 0.14, MUD, 2)
    eg.ladder(r, (-0.3, 0.2, 0.14), (-0.5, 0.45, 0.8), 0.13)
    # the shade
    x0, x1, y0, y1 = 0.18, 0.94, 0.12, 0.94
    reed_shade(r, x0, x1, y0, y1, 0.92, 0.1, player)
    for i in range(7):
        sack(r, x0 + 0.16 + 0.17 * (i % 4), y1 - 0.22 - 0.18 * (i // 4), 0.0, 1.0,
             ("linen", "wool", "linen", (0.86, 0.80, 0.62))[i % 4])
    # the yard
    logs(r, -0.4, -0.58, 0.0, (4, 3, 2), L=0.8, r=0.055, c=PALM_LOG)
    for i in range(6):
        a = i * 1.1
        blob(0.08, (0.2 + 0.14 * cos(a), -0.45 + 0.12 * sin(a), 0.05), "rock", (1, 1, 0.7), r, i, 0.3, 1)
    blob(0.1, (0.2, -0.45, 0.14), "rock", (1, 1, 0.7), r, 9, 0.3, 1)
    eg.gold_heap(r, 0.62, -0.42, 0.0, 0.9)
    basket(r, 0.25, -0.86, 0.0, 0.8, "wheat")
    for i, (x, y) in enumerate(((-0.88, -0.15), (-0.75, -0.05))):
        jar(r, x, y, 0.0, 0.85, "terracotta")
    hide(r, (0.75, -0.85, 0.0), 0.3, 0.36, player, 0.0, seed=2)
    return r


# ------------------------------------------------------------- watch tower


def watch_tower(loc=(0, 0, 0), rot_z=0.0, player=RED, parent=None, flags=True):
    """1 x 1. A lookout of four palm trunks on a mud footing, a platform of
    logs with a reed-mat breastwork hung with the owner's cloth, a reed
    shade on top and a ladder."""
    r = empty("eg_early_tower", loc, rot_z, parent)
    box((0.92, 0.92, 0.12), (0, 0, 0.06), mud(), parent=r, bevel=0.02)
    zp = 1.45
    for sx in (-1, 1):
        for sy in (-1, 1):
            rod((sx * 0.36, sy * 0.36, 0.1), (sx * 0.3, sy * 0.3, zp + 0.8), 0.045, PALM_LOG, r, r_top=0.038,
                segs=8)
    for k in (0.45, 0.9):
        for s in (-1, 1):
            log_beam(r, (-0.36, s * 0.35, zp * k), (0.36, s * 0.35, zp * k), 0.02)
            log_beam(r, (s * 0.35, -0.36, zp * k), (s * 0.35, 0.36, zp * k), 0.02)
    box((0.84, 0.84, 0.06), (0, 0, zp), M(PALM_LOG), parent=r)
    E = 0.41
    rm = stripemat((REED, tint(REED, 0.85)), 0.03, "h")
    for (cx, cy, sx, sy) in ((0, -E, 0.84, 0.03), (E, 0, 0.03, 0.84), (0, E, 0.84, 0.03), (-E, 0, 0.03, 0.84)):
        box((sx, sy, 0.34), (cx, cy, zp + 0.2), rm, parent=r)
    box((0.5, 0.012, 0.22), (0, -E - 0.025, zp + 0.24), M(player), parent=r)
    box((0.012, 0.5, 0.22), (E + 0.025, 0, zp + 0.24), M(player), parent=r)
    eg.reed_roof(r, -0.5, -0.5, 0.5, 0.5, zp + 0.8, zp + 0.88, axis="y", edge=player)
    flagpole(r, 0.0, 0.0, 0.7, player, zp + 0.88, 0.025, (0.4, 0.14), seed=3, c=PALM_LOG, flags=flags)
    eg.ladder(r, (0.465, -0.05, 0.12), (0.4, -0.05, zp + 0.05), 0.16, rungs=9)
    jar(r, -0.25, -0.42, 0.12, 0.7, "terracotta")
    return r


# ----------------------------------------------------------------- dock


def papyrus_boat(r, loc, rz=0.0, L=1.3, player=RED):
    """A boat of bound papyrus bundles, its ends curled up, a reed shelter
    with the owner's cloth on it; the waterline at loc.z."""
    e = eg._sub(r, loc, rz, 1.0, "papyrus")
    n = 12
    pts = []
    for i in range(n + 1):
        t = -1 + 2 * i / n
        pts.append((t * L / 2, 0, 0.07 + 0.22 * t ** 6))
    for k, dy in enumerate((-0.09, 0.0, 0.09)):
        for a, b in zip(pts, pts[1:]):
            rod((a[0], dy, a[2] + (0.02 if k == 1 else 0)), (b[0], dy, b[2] + (0.02 if k == 1 else 0)),
                0.075 if k == 1 else 0.065, REED, e, segs=8)
    for i in range(1, n, 2):
        x = pts[i][0]
        cyl(0.13, 0.025, (x, 0, pts[i][2] + 0.01), (0.5, 0.38, 0.2), rot=(0, pi / 2, 0), parent=e, segs=10)
    for x in (-0.2, 0.15):
        for s in (-1, 1):
            rod((x, s * 0.1, 0.12), (x, s * 0.1, 0.42), 0.012, PALM_LOG, e, segs=5)
    box((0.42, 0.26, 0.02), (-0.03, 0, 0.43), M(player), parent=e)
    rod((-L * 0.4, 0.1, 0.3), (-L * 0.56, 0.16, -0.02), 0.012, PALM_LOG, e, segs=5)
    return e


def dock(loc=(0, 0, 0), rot_z=0.0, player=RED, parent=None, flags=True):
    """3 x 3 over water: a landing of palm logs on rough piles, two log
    jetties round a berth with a papyrus boat in it, a reed shed on posts
    at the back, nets, fish on lines, jars and baskets, the village mast."""
    r = empty("eg_early_dock", loc, rot_z, parent)
    zd = 0.24
    E = 1.4

    def deck(x0, x1, y0, y1, along, seed):
        rnd = random.Random(seed)
        if along == "x":
            n = max(1, round((y1 - y0) / 0.1))
            for i in range(n):
                yy = y0 + (i + 0.5) * (y1 - y0) / n
                cyl(0.05, x1 - x0 + rnd.uniform(-0.04, 0.06), ((x0 + x1) / 2, yy, zd - 0.05),
                    tint(PALM_LOG, rnd.uniform(0.9, 1.12)), rot=(0, pi / 2, 0), parent=r, segs=7)
        else:
            n = max(1, round((x1 - x0) / 0.1))
            for i in range(n):
                xx = x0 + (i + 0.5) * (x1 - x0) / n
                cyl(0.05, y1 - y0 + rnd.uniform(-0.04, 0.06), (xx, (y0 + y1) / 2, zd - 0.05),
                    tint(PALM_LOG, rnd.uniform(0.9, 1.12)), rot=(pi / 2, 0, 0), parent=r, segs=7)
        nxp = max(1, round((x1 - x0) / 0.55))
        nyp = max(1, round((y1 - y0) / 0.55))
        for i in range(nxp + 1):
            for k in range(nyp + 1):
                px, py = x0 + (x1 - x0) * i / nxp, y0 + (y1 - y0) * k / nyp
                cyl(0.055, zd + 0.06, (px, py, (zd + 0.06) / 2 - 0.02), LOG_DK, parent=r, segs=8)

    deck(-E, E, 0.5, E, "x", 1)
    deck(-E, -0.62, -E, 0.5, "y", 2)
    deck(0.58, E, -E, 0.5, "y", 3)
    # the reed shed at the back
    reed_shade(r, -1.3, 0.2, 0.62, 1.34, zd + 0.95, 0.12, player)
    for i in range(4):
        jar(r, -1.15 + i * 0.22, 1.1, zd, 0.9, "terracotta")
    basket(r, -0.6, 0.85, zd, 0.9, "wheat")
    for i in range(3):
        sack(r, -0.2 + 0.17 * i, 1.12, zd, 0.9, ("linen", "wool")[i % 2])
    papyrus_boat(r, (-0.02, -0.25, 0.0), pi / 2 + 0.04, 1.35, player)
    # nets and fish on the jetties
    eg.net(r, (-1.2, -0.2), (-1.2, -0.9), zd, zd + 0.75)
    fr = eg._sub(r, (1.05, -0.65, zd), pi / 2, 1.0, "fishline")
    for s in (-1, 1):
        rod((s * 0.3, 0, 0), (s * 0.3, 0, 0.62), 0.02, PALM_LOG, fr, segs=6)
    rod((-0.34, 0, 0.6), (0.34, 0, 0.6), 0.012, PALM_LOG, fr, segs=5)
    for k in range(5):
        rod((-0.24 + k * 0.12, 0, 0.58), (-0.24 + k * 0.12, 0, 0.5), 0.004, "linen", fr, segs=3)
        sphere(0.03, (-0.24 + k * 0.12, 0, 0.44), mat((0.62, 0.66, 0.70), rough=0.35), scale=(0.7, 0.5, 2.4),
               parent=fr, segs=6)
    for i, (x, y) in enumerate(((1.15, 0.2), (0.85, 0.25))):
        basket(r, x, y, zd, 0.8, (0.62, 0.66, 0.70))
    flagpole(r, 0.66, -1.34, 1.85, player, zd, 0.035, (0.6, 0.2), seed=5, c=PALM_LOG, flags=flags)
    return r


# ------------------------------------------------------------ archery range


def archery_range(loc=(0, 0, 0), rot_z=0.0, player=RED, parent=None):
    """2 x 2. A shooting yard: straw targets before a bank of earth faced
    with plain mudbrick, a reed shade on palm posts against a mud wall over
    a rack of bows, lanes marked with rags on sticks, a reed mat at the
    shooting line with quivers and spent arrows."""
    r = empty("eg_early_range", loc, rot_z, parent)
    pad(r, 2, 2)
    # the butt: earth heaped behind a low plain mud wall
    # the bank stands well over the targets, which are small and low before
    # it, so the butt reads behind and between them
    eg.loft([(1.8, 0.36, 0, 0.08, 0.75), (1.7, 0.16, 0.78, 0.08, 0.81)], mottle("earth", 0.12, 4.0), (0, 0, 0.02),
            r)
    box((1.8, 0.1, 0.9), (0.08, 0.92, 0.45), mud(), parent=r)
    cyl(0.05, 1.8, (0.08, 0.92, 0.9), mottle(MUD, 0.1, 4.0), rot=(0, pi / 2, 0), parent=r, segs=8)
    for i, x in enumerate((-0.3, 0.22, 0.72)):
        eg.target(r, x, 0.4, 0.02, player, rz=0.0 if i != 2 else 0.2, s=0.7, arrows=2 + i, seed=i)
    # the shade on the left
    x0, x1, y0, y1 = -0.96, -0.5, -0.7, 0.42
    box((0.1, y1 - y0, 0.9), (x0 + 0.05, (y0 + y1) / 2, 0.45), mud(), parent=r)
    for y in (y0 + 0.05, y1 - 0.05):
        eg.post(r, x1, y, 0.9, 0.04, c=PALM_LOG)
    eg.reed_roof(r, x0 - 0.02, y0 - 0.04, x1 + 0.08, y1 + 0.04, 1.0, 0.9, axis="x", edge=player)
    early.bow_rack(r, (x0 + 0.24, (y0 + y1) / 2, 0.0), 0.0, 0.8, 5, PALM_LOG)
    for i, y in enumerate((-0.55, 0.25)):
        early.quiver(r, (x1 - 0.06, y, 0.0), player, 0.12, pi / 2)
    jar(r, x1 + 0.08, -0.15, 0.0, 0.8, "terracotta")
    # lanes and the shooting line
    for i, x in enumerate((-0.42, 0.0, 0.46, 0.94)):
        early.rag(r, (x, 0.25, 0.02), 0.72 if i % 3 else 0.86, player, seed=i, pole_m=PALM_LOG)
    mat_reed(r, 0.25, -0.7, 0.02, 1.2, 0.22, ("straw", "thatch"))
    early.quiver(r, (-0.25, -0.86, 0.0), player, 0.2)
    early.quiver(r, (0.7, -0.86, 0.0), player, -0.15)
    _greek.bow((0.2, -0.8, 0.3), 0.0, r, 0.42, PALM_LOG)
    for k in range(5):
        x, y = 0.0 + 0.2 * k, 0.05 + 0.04 * (k % 3)
        rod((x, y, 0.02), (x - 0.05, y - 0.22, 0.12), 0.005, "wood", r, segs=3)
    hay(r, -0.25, -0.3, 0.0, 0.45, 3)
    return r


# ----------------------------------------------------------------- stable


def stable(loc=(0, 0, 0), rot_z=0.0, player=RED, parent=None):
    """2 x 2. A row of mudbrick stalls under a palm-log roof at the back,
    horses looking out over reed half-doors beneath a reed shade; a paddock
    of palm rails with a horse in the owner's blanket, a mud trough, hay,
    a palm."""
    r = empty("eg_early_stable", loc, rot_z, parent)
    # the stages' blocks and rubble in its mud, not the shade of its stalls (stages_fix.hint)
    stages_fix.hint(r, MUD, REED)
    pad(r, 2, 2, "earth")
    x0, x1, y0, y1 = -0.95, 0.6, 0.4, 0.95
    zt = block(r, x0, x1, y0, y1, 0.9)
    reed = stripemat((REED, tint(REED, 0.8), tint(REED, 1.1)), 0.03, "h")
    for i, x in enumerate((-0.72, -0.34, 0.04, 0.4)):
        cm, mn, bl = early.HORSE_COATS[i]
        early.horse_door(r, x, y0 + 0.03, 0.0, cm, mn, bl, 0.26, 0.62, half=reed, frame_m=M(PALM_LOG))
    box((1.5, 0.012, 0.1), (-0.17, y0 - 0.008, 0.8), M(player), parent=r)
    hay(r, -0.5, 0.6, zt, 0.6, 1)
    # hay against the +X end
    hay(r, 0.76, 0.68, 0.0, 0.62, 2)
    hay(r, 0.76, 0.3, 0.0, 0.5, 5)
    # the paddock
    pm = M(PALM_LOG)
    for (xa, ya, xb, yb) in ((-0.92, -0.92, -0.1, -0.92), (0.3, -0.92, 0.92, -0.92), (0.92, -0.92, 0.92, 0.15),
                             (-0.92, -0.92, -0.92, 0.1)):
        n = max(2, int(round(math.hypot(xb - xa, yb - ya) / 0.38)) + 1)
        for i in range(n):
            t = i / (n - 1)
            rod((xa + (xb - xa) * t, ya + (yb - ya) * t, 0), (xa + (xb - xa) * t, ya + (yb - ya) * t, 0.6),
                0.026, LOG_DK, r, segs=6)
        for zz in (0.3, 0.55):
            rod((xa, ya, zz), (xb, yb, zz), 0.02, pm, r, segs=5)
    for (x, y, rz) in ((-0.92, -0.45, pi / 2), (0.6, -0.92, 0.0)):
        e = _greek.face((x, y, 0.55), rz, r)
        _greek.cloth(0.3, 0.22, M(player), (0, -0.025, 0.0), 0, e, hang=True, wave=0.01, nx=4)
        _greek.cloth(0.3, 0.22, M(player), (0, 0.025, 0.0), pi, e, hang=True, wave=0.01, nx=4)
    # the horse at the paddock's left, side-on, where it hides no stall door
    eg.horse(r, (-0.58, -0.44, 0), -3 * pi / 4, coat=(0.36, 0.22, 0.13), cloth=M(player))
    box((0.6, 0.22, 0.2), (0.45, -0.6, 0.1), mud(), parent=r)
    box((0.5, 0.13, 0.02), (0.45, -0.6, 0.19), mat(lib.PAL["water"], rough=0.12), parent=r)
    hay(r, 0.45, -0.18, 0.0, 0.5, 4)
    jar(r, 0.05, -0.75, 0.0, 0.8, "terracotta")
    early.rag(r, (-0.92, 0.25, 0.0), 1.2, player, seed=6, pole_m=PALM_LOG)
    return r


# ----------------------------------------------------------------- market


def market(loc=(0, 0, 0), rot_z=0.0, player=RED, parent=None):
    """2 x 2. A market by the river: a plain mudbrick store at the back
    with jars on its roof, stalls under cloths of the owner's colour and a
    reed shade, produce in baskets on reed mats, jars of oil and beer, a
    donkey with panniers, a palm."""
    r = empty("eg_early_market", loc, rot_z, parent)
    pad(r, 2, 2)
    x0, x1, y0, y1 = -0.95, -0.05, 0.4, 0.95
    zt = block(r, x0, x1, y0, y1, 0.82)
    doorway(r, "y", (-0.5, y0 + 0.025), 0.0, 0.28, 0.58, player)
    for i, (x, y) in enumerate(((-0.8, 0.7), (-0.6, 0.78), (-0.3, 0.65))):
        jar(r, x, y, zt, 0.7, "terracotta")
    basket(r, -0.2, 0.82, zt, 0.7, (0.6, 0.26, 0.1))
    # a reed shade at the back right over sacks of grain
    reed_shade(r, 0.15, 0.94, 0.4, 0.94, 0.9, 0.08, player)
    for i in range(5):
        sack(r, 0.3 + 0.16 * (i % 3), 0.62 + 0.16 * (i // 3), 0.0, 0.85, ("linen", "wool")[i % 2])
    # stalls
    early.stall(r, (-0.45, -0.05, 0.0), 0.0, player, 0.7, 0.46, goods=0, seed=2, post_m=M(PALM_LOG))
    early.stall(r, (0.6, -0.25, 0.0), pi / 2, player, 0.6, 0.42, goods=1, seed=3, post_m=M(PALM_LOG))
    early.stall(r, (0.2, 0.18, 0.0), 0.0, player, 0.5, 0.36, goods=3, seed=4, cover="hide", post_m=M(PALM_LOG))
    # produce on mats
    mat_reed(r, -0.5, -0.66, 0.0, 0.64, 0.4, ("straw", "thatch"))
    for i, (bx, by, fill) in enumerate(((-0.7, -0.6, "flower_red"), (-0.48, -0.72, (0.42, 0.20, 0.10)),
                                        (-0.28, -0.6, "wheat"))):
        basket(r, bx, by, 0.012, 0.8, fill)
    for i, (x, y) in enumerate(((0.05, -0.75), (0.18, -0.85))):
        jar(r, x, y, 0.0, 0.85, "terracotta")
    import figures as F
    F.donkey((0.25, -0.5, 0.0), math.pi * 0.95, player, parent=r, seed=1, load=True)
    palm(r, -0.88, -0.88, 1.3, seed=8)
    early.rag(r, (0.92, -0.92, 0.0), 1.2, player, seed=5, pole_m=PALM_LOG)
    return r


_greek.with_fires(globals(), {"house": 3, "town_center": 4, "barracks": 3, "watch_tower": 2, "storehouse": 3,
                              "dock": 3, "archery_range": 3, "stable": 3, "market": 3})

SETS = {
    "house_egyptian_early": dict(func="egyptian_early.house", cls="MediumBuilding", tiles=2, kwargs={}),
    "town_center_egyptian_early": dict(func="egyptian_early.town_center", cls="LargeBuilding", tiles=3,
                                       kwargs={"flags": False}),
    "barracks_egyptian_early": dict(func="egyptian_early.barracks", cls="MediumBuilding", tiles=2,
                                    kwargs={"flags": False}),
    "storehouse_egyptian_early": dict(func="egyptian_early.storehouse", cls="MediumBuilding", tiles=2, kwargs={}),
    "watch_tower_egyptian_early": dict(func="egyptian_early.watch_tower", cls="SmallBuilding", tiles=1,
                                       kwargs={"flags": False}),
    "dock_egyptian_early": dict(func="egyptian_early.dock", cls="LargeBuilding", tiles=3, kwargs={"flags": False},
                                stages="flat", fires=3),
    "archery_range_egyptian_early": dict(func="egyptian_early.archery_range", cls="MediumBuilding", tiles=2,
                                         kwargs={}),
    "stable_egyptian_early": dict(func="egyptian_early.stable", cls="MediumBuilding", tiles=2, kwargs={}),
    "market_egyptian_early": dict(func="egyptian_early.market", cls="MediumBuilding", tiles=2, kwargs={}),
}
