"""The villagers at work: a swing each, played every few seconds per
villager and a dozen at a time, so short, rounded, and different enough
between variations that a woodline is a texture (UX-AUDIO-02)."""
from common import kit, np, entry, norm, outdoor


def chop(v, r):
    """An axe into a trunk: the bit's bite (a bright crack, a few ms), the
    trunk answering (low wooden modes, a log's), a dull thunk under it, and
    a chip or two flying."""
    f0 = [410, 455, 385, 435][v]
    bite = kit.bp(kit.white(kit.n_of(0.03), r), 1800, 6500, 2) * kit.ar(kit.n_of(0.03), 0.0003, 0.004)
    trunk = kit.struck("wood", f0, 0.22, r, tau=0.032, brightness=0.8, noise_level=0.0)
    thunk = kit.thump(170, 110, 0.1, r, tau=0.022, noise=0.5, noise_cut=700)
    chips = kit.grains(kit.n_of(0.12), r, 120, 0.003, (2500, 6000)) * kit.ar(kit.n_of(0.12), 0.01, 0.04)
    out = np.zeros(1)
    out = kit.place(out, norm(bite), 0.0, 0.8)
    out = kit.place(out, norm(trunk), 0.001, 0.9)
    out = kit.place(out, norm(thunk), 0.0, 0.35)
    out = kit.place(out, norm(chips), 0.015, 0.15)
    out = kit.lp(out, 9000, 2)
    return kit.fade(outdoor(out, 0.1), 0.0005, 0.04)


def mine(v, r, metal="stone"):
    """A bronze pick on rock: the tip's short ring (inharmonic, quickly
    damped, a different ring for gold ore), the rock's crunch of grit, and
    a few pebbles skittering after."""
    f0 = [1650, 1820, 1540, 1730][v]
    if metal == "gold":
        tip = kit.struck("gold", f0 * 1.15, 0.35, r, tau=0.09, brightness=0.6, noise_level=0.1)
    else:
        tip = kit.struck("bronze", f0, 0.2, r, tau=0.028, brightness=0.45, noise_level=0.2)
    tip = kit.lp(tip, 5500, 2)
    n = kit.n_of(0.16)
    crunch = kit.lp(kit.grains(n, r, 1800, 0.002, (500, 4000)), 3500, 2) * kit.ar(n, 0.001, 0.035)
    knock = kit.struck("stone", [380, 420, 350, 400][v], 0.1, r, tau=0.02, brightness=0.6)
    pebbles = np.zeros(1)
    for k in range(r.integers(2, 4)):
        p = kit.lp(kit.struck("stone", r.uniform(1500, 2200), 0.03, r, tau=0.006, brightness=0.5,
                              noise_level=0.4), 3500, 2)
        pebbles = kit.place(pebbles, p, 0.06 + k * r.uniform(0.03, 0.06), r.uniform(0.2, 0.4))
    out = np.zeros(1)
    out = kit.place(out, norm(tip), 0.0, 0.55 if metal == "stone" else 0.6)
    out = kit.place(out, norm(knock), 0.0, 0.6)
    out = kit.place(out, norm(crunch), 0.002, 0.45)
    out = kit.place(out, norm(pebbles), 0.0, 0.3)
    out = kit.lp(out, 8000, 2)
    return kit.fade(outdoor(out, 0.1), 0.0005, 0.04)


def mine_gold(v, r):
    return mine(v, r, "gold")


def build(v, r):
    """A wooden mallet on a beam: a rounder, lower knock than the axe, the
    beam ringing a moment; now and then a peg's tick."""
    f0 = [300, 330, 285, 315][v]
    beam = kit.struck("wood", f0, 0.3, r, tau=0.048, brightness=0.6, noise_level=0.35)
    mallet = kit.thump(240, 140, 0.08, r, tau=0.018, noise=0.4, noise_cut=1200)
    out = kit.place(np.zeros(1), norm(beam), 0.0, 0.9)
    out = kit.place(out, norm(mallet), 0.0, 0.35)
    if v in (1, 3):
        peg = kit.struck("hollow", 950, 0.06, r, tau=0.012, brightness=0.6)
        out = kit.place(out, norm(peg), 0.003, 0.25)
    out = kit.lp(out, 7000, 2)
    return kit.fade(outdoor(out, 0.12), 0.0005, 0.04)


def farm(v, r):
    """A hoe into soft earth: a dull thud, the soil's grainy scrape as the
    blade drags, a knock up the handle."""
    n = kit.n_of(0.3)
    thud = kit.lp(kit.white(n, r), 500, 2) * kit.ar(n, 0.002, 0.035)
    drag = kit.white(n, r)
    drag = kit.bp(drag, 700, 2600, 2) * (0.5 + 0.5 * kit.lp(r.uniform(0, 1, n), 60, 1) * 3)
    env = kit.adsr(n, 0.04, 0.05, 0.8, 0.12) * (kit.time(n) < 0.26)
    soil = kit.grains(n, r, 500, 0.003, (800, 3200))
    handle = kit.struck("wood", [340, 360, 320, 350][v], 0.1, r, tau=0.025, brightness=0.5)
    out = np.zeros(n)
    out += 0.9 * norm(thud)
    out = kit.place(out, norm(drag * env) * 0.32, 0.03)
    out = kit.place(out, norm(soil * env) * 0.18, 0.03)
    out = kit.place(out, norm(handle) * 0.3, 0.0)
    out = kit.lp(out, 6000, 2)
    return kit.fade(outdoor(out, 0.08), 0.001, 0.05)


def forage(v, r):
    """A hand among berry leaves: a brief rustle of many small leaf-grains,
    rising and falling, and a twig's snap in some."""
    dur = [0.32, 0.28, 0.36, 0.3][v]
    n = kit.n_of(dur)
    t = kit.time(n) / dur
    density = 2500 * np.sin(np.pi * np.clip(t, 0, 1)) ** 1.5 + 50
    leaves = kit.grains(n, r, density, 0.005, (900, 4200))
    body = kit.bp(kit.white(n, r), 350, 1400, 1) * np.sin(np.pi * t) ** 2 * 0.15
    out = norm(leaves) * 0.8 + norm(body) * 0.35
    if v in (0, 2):
        snap = kit.struck("wood", 1300, 0.05, r, tau=0.006, brightness=0.9, noise_level=0.6)
        out = kit.place(out, norm(snap) * 0.4, dur * 0.45)
    out = kit.lp(out, 4500, 2)
    return kit.fade(outdoor(out, 0.06), 0.004, 0.05)


def deposited(v, r):
    """A load set down at the stockpile: a soft sack-thud, then a small
    reward, two quick bright ticks (a coin on a coin, grain on a jar)."""
    thud = kit.thump(130, 80, 0.16, r, tau=0.04, noise=0.6, noise_cut=700)
    out = kit.place(np.zeros(1), norm(thud), 0.0, 0.85)
    base = [1480, 1570, 1400][v]
    for i, k in enumerate([1.0, 1.335]):
        tick = kit.struck("gold", base * k, 0.3, r, tau=0.06, brightness=0.35, noise_level=0.05)
        out = kit.place(out, norm(kit.lp(tick, 4500, 2)), 0.07 + i * 0.075, 0.28 - i * 0.05)
    return kit.fade(outdoor(out, 0.1), 0.0005, 0.06)


SOUNDS = {
    "work-chop": entry(chop, 4, "World", -21.0),
    "work-mine": entry(mine, 4, "World", -22.0),
    "work-build": entry(build, 4, "World", -21.0),
    "work-farm": entry(farm, 4, "World", -23.0),
    "work-forage": entry(forage, 4, "World", -24.0),
    "deposited": entry(deposited, 3, "World", -21.0),
}

# Made and measured, heard in the sampler, but with no cue to play them
# yet: the simulation's Work event does not say which ore is mined.
EXTRAS = {
    "extra-mine-gold": entry(mine_gold, 3, "World", -22.0,
                             note="gold ore: no cue tells gold from stone yet"),
}
