"""Fighting: blows on shields and on walls, stones from the engines, the
fallen, and buildings coming down. Wood and bronze and stone, never gore:
a clack is a hit, a grunt and a thump is a fall."""
from common import kit, np, entry, norm, outdoor


def hit_unit(v, r):
    """A spear-shaft or a blade on a hide-and-bronze shield: the wood's
    clack, the bronze rim's short ring under it, and a leather thud."""
    f_wood = [620, 680, 580, 650][v]
    f_rim = [930, 1010, 880, 970][v]
    clack = kit.struck("wood", f_wood, 0.15, r, tau=0.03, brightness=0.8, noise_level=0.6)
    rim = kit.struck("plate", f_rim, 0.3, r, tau=0.07, brightness=0.6, noise_level=0.05)
    thud = kit.thump(180, 110, 0.12, r, tau=0.03, noise=0.8, noise_cut=600)
    out = kit.place(np.zeros(1), norm(clack), 0.0, 0.85)
    out = kit.place(out, norm(kit.lp(rim, 4500, 2)), 0.002, [0.32, 0.22, 0.38, 0.27][v])
    out = kit.place(out, norm(thud), 0.0, 0.45)
    out = kit.lp(out, 8000, 2)
    return kit.fade(outdoor(out, 0.1), 0.0005, 0.04)


def hit_building(v, r):
    """A blow on a wall: a stone's dull thud, a crumble of grit and the
    odd chip falling away."""
    thud = kit.thump([120, 135, 110][v], [70, 78, 65][v], 0.25, r, tau=0.05, noise=0.7,
                     noise_cut=450)
    knock = kit.struck("stone", [260, 300, 240][v], 0.15, r, tau=0.03, brightness=0.5)
    n = kit.n_of(0.35)
    grit = kit.lp(kit.grains(n, r, 900 * np.exp(-kit.time(n) / 0.1) + 5, 0.003, (400, 3000)),
                  3000, 2)
    out = kit.place(np.zeros(1), norm(thud), 0.0, 0.9)
    out = kit.place(out, norm(knock), 0.0, 0.5)
    out = kit.place(out, norm(grit), 0.01, 0.3)
    for k in range(2):
        chip = kit.lp(kit.struck("stone", r.uniform(900, 1500), 0.05, r, tau=0.01, brightness=0.5,
                                 noise_level=0.5), 3500, 2)
        out = kit.place(out, norm(chip), r.uniform(0.12, 0.3), 0.18)
    return kit.fade(outdoor(out, 0.12), 0.0005, 0.05)


def impact(v, r):
    """A siege stone landing: a crack, the ground's boom dropping in
    pitch, and a spray of earth and stones settling."""
    boom = kit.thump([75, 68, 82][v], [38, 34, 42][v], 0.8, r, tau=0.16, noise=0.6, noise_cut=250)
    crack = kit.struck("stone", [520, 470, 560][v], 0.2, r, tau=0.03, brightness=0.8,
                       noise_level=1.0)
    n = kit.n_of(0.9)
    debris_density = 1500 * np.exp(-kit.time(n) / 0.18) + 10
    debris = kit.lp(kit.grains(n, r, debris_density, 0.004, (300, 3500)), 3500, 2)
    out = kit.place(np.zeros(1), norm(boom), 0.0, 1.0)
    out = kit.place(out, norm(crack), 0.0, 0.55)
    out = kit.place(out, norm(debris), 0.02, 0.35)
    for k in range(4):
        s = kit.lp(kit.struck("stone", r.uniform(500, 1200), 0.08, r, tau=0.015, brightness=0.5,
                              noise_level=0.5), 3000, 2)
        out = kit.place(out, norm(s), r.uniform(0.15, 0.6), r.uniform(0.1, 0.22))
    return kit.fade(outdoor(out, 0.18, 0.6), 0.0005, 0.1)


def fall(v, r, f0, scale, weight=1.0, gear=True):
    """A fall: a short grunt falling away, then the body meeting the
    ground, and for a soldier his gear clattering."""
    contour = [(0, f0 * 1.15), (0.25, f0), (1, f0 * 0.62)]
    vowel = [["uh", "o"], ["a", "uh"], ["o", "u"]][v % 3]
    g = kit.voice(contour, [(0, vowel[0]), (1, vowel[1])], 0.26, r, breath=0.15,
                  aspirate=0.6, tilt=1.4, scale=scale, creak=0.3)
    g = norm(g) * kit.adsr(len(g), 0.015, 0.05, 0.85, 0.09)
    body = kit.hp(kit.thump(120 * weight, 70, 0.22, r, tau=0.04, noise=1.2, noise_cut=700), 80, 2)
    out = kit.place(np.zeros(1), g, 0.0, 1.0)
    out = kit.place(out, norm(body), 0.24, 0.5)
    if gear:
        c = kit.struck("plate", r.uniform(800, 1000), 0.25, r, tau=0.05, brightness=0.5)
        out = kit.place(out, norm(kit.lp(c, 4000, 2)), 0.27, 0.18)
    return kit.fade(outdoor(out, 0.1), 0.002, 0.05)


def death_villager(v, r):
    return fall(v, r, [205, 190, 220][v], 1.08, gear=False)


def death_infantry(v, r):
    return fall(v, r, [135, 125, 145][v], 0.95)


def death_ranged(v, r):
    return fall(v, r, [165, 155, 175][v], 1.0, gear=False)


def death_cavalry(v, r):
    """A rider down: his grunt, the horse's snort and the heavier fall."""
    out = fall(v, r, [140, 130, 150][v], 0.95, weight=0.8)
    n = kit.n_of(0.3)
    snort = kit.bp(kit.white(n, r), 300, 1500, 2) * kit.ar(n, 0.02, 0.07)
    snort = kit.peak_eq(snort, 700, 8, 3)
    out = kit.place(out, norm(snort), 0.05, 0.35)
    body = kit.hp(kit.thump(95, 55, 0.4, r, tau=0.07, noise=1.2, noise_cut=500), 70, 2)
    out = kit.place(out, norm(body), 0.34, 0.5)
    return kit.fade(out, 0.002, 0.08)


def death_siege(v, r):
    """An engine breaking: timber splitting, a crack, the frame thudding
    down."""
    n = kit.n_of(0.4)
    creak = creak_sound(0.4, r, [140, 120][v])
    splinter = kit.lp(kit.grains(n, r, 2500 * np.exp(-kit.time(n) / 0.12), 0.003, (900, 5000)),
                      5000, 2)
    out = kit.place(np.zeros(1), norm(creak), 0.0, 0.4)
    out = kit.place(out, norm(splinter), 0.12, 0.45)
    crack = kit.struck("wood", 420, 0.2, r, tau=0.03, brightness=0.9, noise_level=1.0)
    out = kit.place(out, norm(crack), 0.12, 0.7)
    for k, at in enumerate([0.32, 0.45]):
        th = kit.hp(kit.thump(110, 60, 0.3, r, tau=0.05, noise=0.8, noise_cut=600), 70, 2)
        out = kit.place(out, norm(th), at, 0.55 - 0.2 * k)
    return kit.fade(outdoor(out, 0.12), 0.002, 0.08)


def creak_sound(dur, r, f):
    """Wood straining: stick-slip friction, a pulse train wandering in
    rate, rung through the timber's resonances."""
    n = kit.n_of(dur)
    t = kit.time(n)
    rate = f * (1 + 0.25 * np.sin(2 * np.pi * 2.3 * t + r.uniform(0, 6)) +
                0.15 * kit.zlp(r.normal(size=n), 8, 1) / 0.1)
    ph = np.cumsum(rate) / kit.SR
    pulses = (np.diff(np.floor(ph), prepend=0) > 0).astype(float)
    pulses *= r.uniform(0.5, 1.0, n)
    x = sum(kit.resonator(pulses, fr, 12) * a for fr, a in [(420, 1.0), (760, 0.7), (1350, 0.5),
                                                            (2100, 0.25)])
    return kit.lp(x, 2500, 2) * kit.adsr(n, 0.05, 0.1, 0.8, 0.1)


def death_ship(v, r):
    """A ship going down: the hull's long creak, a timber's crack, the
    splash and the water closing over with bubbles."""
    out = kit.place(np.zeros(1), norm(creak_sound(0.9, r, [70, 60][v])), 0.0, 0.5)
    crack = kit.struck("wood", 260, 0.3, r, tau=0.05, brightness=0.8, noise_level=0.9)
    out = kit.place(out, norm(crack), 0.5, 0.55)
    n = kit.n_of(1.2)
    t = kit.time(n)
    splash = kit.white(n, r) * kit.ar(n, 0.01, 0.25)
    splash = kit.sweep_lp(splash, 2600, 400, 0.5)
    out = kit.place(out, norm(splash), 0.62, 0.8)
    bubbles = np.zeros(n)
    for k in range(14):
        f = r.uniform(350, 900)
        bl = kit.n_of(0.05)
        bt = kit.time(bl)
        b = np.sin(2 * np.pi * np.cumsum(f * (1 + 2.5 * bt / 0.05)) / kit.SR) * np.exp(-bt / 0.015)
        bubbles = kit.place(bubbles, b, r.uniform(0.15, 1.0), r.uniform(0.15, 0.4))
    out = kit.place(out, norm(bubbles), 0.65, 0.3)
    low = kit.lp(kit.brown(n, r), 300, 2) * kit.ar(n, 0.05, 0.35)
    out = kit.place(out, norm(low), 0.62, 0.5)
    del t
    return kit.fade(outdoor(out, 0.14), 0.005, 0.15)


def collapse(v, r):
    """A building coming down: a groan, a cascade of stones and beams
    thudding over a rumble, and dust settling."""
    dur = 1.9
    n = kit.n_of(dur)
    t = kit.time(n)
    rumble = kit.lp(kit.brown(n, r), 220, 2) * np.clip(t / 0.08, 0, 1) * np.exp(-t / 0.7)
    out = np.zeros(n)
    out += norm(rumble) * 0.8
    out = kit.place(out, norm(creak_sound(0.35, r, 90 + 15 * v)), 0.0, 0.3)
    for k in range(11):
        at = 0.12 + (k / 11) ** 1.4 * 1.1 + r.uniform(-0.03, 0.03)
        weight = 1 - k / 14
        th = kit.thump(r.uniform(85, 140), r.uniform(45, 70), 0.3, r, tau=0.05, noise=0.8)
        out = kit.place(out, norm(th), at, 0.55 * weight)
        if k % 2 == 0:
            st = kit.struck("stone", r.uniform(300, 700), 0.12, r, tau=0.02, brightness=0.5)
            out = kit.place(out, norm(st), at + 0.01, 0.25 * weight)
    debris = kit.lp(kit.grains(n, r, 1200 * np.exp(-((t - 0.6) / 0.5) ** 2) + 20, 0.004,
                               (400, 3500)), 3000, 2)
    out = kit.place(out, norm(debris), 0.0, 0.35)
    dust = kit.bp(kit.pink(n, r), 600, 3000, 1) * np.clip((t - 0.5) / 0.4, 0, 1) * np.exp(-t / 0.6)
    out = kit.place(out, norm(dust), 0.0, 0.12)
    out = kit.hp(out, 45, 2)
    return kit.fade(outdoor(out, 0.15, 0.7), 0.005, 0.3)


def loose(v, r):
    """A bow loosing: the string's short low twang and the arrow's whoosh."""
    f = [118, 128, 112][v]
    n = kit.n_of(0.35)
    t = kit.time(n)
    fcurve = f * (1 + 0.6 * np.exp(-t / 0.01))
    twang = np.sin(2 * np.pi * np.cumsum(fcurve) / kit.SR) * np.exp(-t / 0.06)
    twang += 0.4 * np.sin(2 * np.pi * np.cumsum(2.01 * fcurve) / kit.SR) * np.exp(-t / 0.03)
    snap = kit.struck("wood", 900, 0.05, r, tau=0.008, brightness=0.8)
    whoosh = kit.sweep_bp(kit.white(n, r), 2500 * np.exp(-t / 0.12) + 500, 2.5)
    whoosh *= np.sin(np.pi * np.clip(t / 0.25, 0, 1)) ** 2
    out = norm(twang) * 0.8
    out = kit.place(out, norm(snap), 0.0, 0.4)
    out = kit.place(out, norm(whoosh), 0.01, 0.35)
    return kit.fade(outdoor(out, 0.08), 0.0005, 0.04)


def arrow_hit(v, r):
    """An arrow striking home: a dry thock into hide or wood, the shaft
    quivering a moment."""
    n = kit.n_of(0.25)
    t = kit.time(n)
    thock = kit.struck("wood", [760, 820, 700][v], 0.1, r, tau=0.015, brightness=0.7,
                       noise_level=0.8)
    quiver = np.sin(2 * np.pi * 95 * t) * np.exp(-t / 0.06) * (1 + 0.5 * np.sin(2 * np.pi * 30 * t))
    out = kit.place(np.zeros(1), norm(thock), 0.0, 0.8)
    out = kit.place(out, norm(quiver), 0.003, 0.25)
    return kit.fade(outdoor(out, 0.08), 0.0005, 0.04)


SOUNDS = {
    "hit-unit": entry(hit_unit, 4, "World", -22.5),
    "hit-building": entry(hit_building, 3, "World", -21.5),
    "impact": entry(impact, 3, "World", -20.5),
    "death-villager": entry(death_villager, 3, "World", -21.5),
    "death-infantry": entry(death_infantry, 3, "World", -21.5),
    "death-ranged": entry(death_ranged, 3, "World", -21.5),
    "death-cavalry": entry(death_cavalry, 3, "World", -20.5),
    "death-siege": entry(death_siege, 2, "World", -20.5),
    "death-ship": entry(death_ship, 2, "World", -20.5),
    "death-building": entry(collapse, 2, "World", -19.5),
}

EXTRAS = {
    "extra-loose": entry(loose, 3, "World", -23.5, note="no cue: the sim has no loose event"),
    "extra-arrow-hit": entry(arrow_hit, 3, "World", -22.5,
                             note="no cue: a Hit does not say an arrow landed it"),
}
