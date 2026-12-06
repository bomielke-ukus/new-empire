"""The units answering (docs/03 §6.1): the single most important sound in
the game. Abstract voices, not words: a "hm?" when picked, a "ha!", a
"hup!", an "mm-hm!" when told, each class its own throat and pitch, and the
mounted and the ships with a sound of their own (hooves, a bell). Short:
they are heard hundreds of times a match."""
from common import kit, np, entry, norm, outdoor

# f0 (Hz) and the formant scale (a smaller throat is a higher one) per class.
THROATS = {
    "villager": (200, 1.1),
    "infantry": (122, 0.94),
    "ranged": (158, 1.02),
    "cavalry": (138, 0.97),
    "siege": (104, 0.92),
    "ship": (128, 0.96),
}


def syllable(kind, f0, scale, r):
    """One abstract utterance."""
    if kind == "hm?":  # picked: a questioning hum, rising
        x = kit.voice([(0, f0 * 0.95), (0.6, f0), (1, f0 * 1.22)], [(0, "m"), (1, "m")], 0.2, r,
                      breath=0.05, scale=scale)
        env = kit.adsr(len(x), 0.02, 0.04, 0.9, 0.06)
    elif kind == "ha!":
        x = kit.voice([(0, f0 * 1.12), (0.3, f0 * 1.18), (1, f0 * 0.92)], [(0, "a"), (1, "a")],
                      0.19, r, breath=0.08, aspirate=0.9, scale=scale)
        env = kit.adsr(len(x), 0.012, 0.05, 0.8, 0.07)
    elif kind == "hup!":
        x = kit.voice([(0, f0 * 1.0), (1, f0 * 1.25)], [(0, "uh"), (0.7, "uh"), (1, "u")], 0.15, r,
                      breath=0.08, aspirate=0.9, scale=scale)
        env = kit.adsr(len(x), 0.01, 0.03, 0.9, 0.025)  # the lips close on it
    elif kind == "mm-hm!":
        x = kit.voice([(0, f0 * 0.95), (0.4, f0 * 0.92), (0.55, f0 * 1.05), (1, f0 * 1.2)],
                      [(0, "m"), (0.5, "m"), (0.6, "uh"), (1, "m")], 0.32, r, breath=0.06,
                      aspirate=0.0, scale=scale)
        t = np.linspace(0, 1, len(x))
        env = kit.adsr(len(x), 0.02, 0.04, 0.9, 0.06) * (1 - 0.8 * np.exp(-((t - 0.46) / 0.05) ** 2))
    elif kind == "yah!":
        x = kit.voice([(0, f0 * 1.2), (0.35, f0 * 1.25), (1, f0 * 0.95)], [(0, "i"), (0.4, "a"),
                                                                           (1, "a")], 0.22, r,
                      breath=0.06, scale=scale)
        env = kit.adsr(len(x), 0.015, 0.05, 0.85, 0.08)
    elif kind == "hoy!":
        x = kit.voice([(0, f0 * 1.1), (0.5, f0 * 1.2), (1, f0 * 1.05)], [(0, "o"), (0.6, "o"),
                                                                          (1, "i")], 0.3, r,
                      breath=0.06, aspirate=0.7, scale=scale)
        env = kit.adsr(len(x), 0.015, 0.05, 0.85, 0.1)
    else:
        raise ValueError(kind)
    return norm(x * env)


def hoof(r, at, out, gain=1.0):
    """A hoof on packed earth: a dull double knock."""
    for k, dt in enumerate([0.0, 0.055]):
        h = kit.thump(r.uniform(170, 210), 90, 0.08, r, tau=0.015, noise=1.2, noise_cut=1400)
        out = kit.place(out, norm(h), at + dt, gain * (1.0 - 0.35 * k))
    return out


def whinny(r, dur=0.35):
    """The hint of a whinny: a nasal, quavering call sliding down, quiet."""
    n = kit.n_of(dur)
    t = kit.time(n)
    f = 620 * (1 - 0.35 * t / dur) * (1 + 0.04 * np.sin(2 * np.pi * 14 * t))
    ph = 2 * np.pi * np.cumsum(f) / kit.SR
    x = sum(np.sin(k * ph) / k ** 1.2 for k in range(1, 8))
    x = kit.peak_eq(kit.peak_eq(x, 1400, 6, 3), 2600, 4, 3)
    return norm(x) * kit.adsr(n, 0.05, 0.05, 0.7, 0.15)


def small_bell(r, f0=1180):
    return norm(kit.lp(kit.bell(f0, 0.7, r, tau=0.22, strike=0.15), 6000, 2))


def bark(cls, kind, v, r):
    f0, scale = THROATS[cls]
    f0 *= [1.0, 1.04, 0.97, 1.02][v % 4]
    out = np.zeros(1)
    if cls == "cavalry":
        out = hoof(r, 0.0, out, 0.55)
        out = kit.place(out, syllable(kind, f0, scale, r), 0.09, 0.9)
        if kind != "hm?" or v == 1:
            out = kit.place(out, whinny(r), 0.16, 0.12)
    elif cls == "ship":
        out = kit.place(out, small_bell(r, [1180, 1250, 1120, 1320][v % 4]), 0.0, 0.4)
        from combat import creak_sound
        out = kit.place(out, norm(creak_sound(0.3, r, 55)), 0.0, 0.2)
        if kind != "hm?":
            out = kit.place(out, syllable(kind, f0, scale, r), 0.1, 0.9)
    elif cls == "siege":
        from combat import creak_sound
        out = kit.place(out, norm(creak_sound(0.25, r, 110)), 0.0, 0.3)
        out = kit.place(out, syllable(kind, f0, scale, r), 0.05, 0.9)
    elif cls == "infantry":
        out = kit.place(out, syllable(kind, f0, scale, r), 0.0, 1.0)
        # Bronze gear shifting: a small clink with the word.
        c = kit.struck("plate", r.uniform(1300, 1600), 0.2, r, tau=0.04, brightness=0.4)
        out = kit.place(out, norm(kit.lp(c, 4500, 2)), 0.01, 0.12)
    else:
        out = kit.place(out, syllable(kind, f0, scale, r), 0.0, 1.0)
    out = kit.hp(out, 90, 2)
    return kit.fade(outdoor(out, 0.08), 0.001, 0.04)


ACKS = {
    "villager": ["mm-hm!", "ha!", "yah!", "hup!"],
    "infantry": ["ha!", "hup!", "hoy!", "yah!"],
    "ranged": ["hup!", "ha!", "mm-hm!", "yah!"],
    "cavalry": ["yah!", "ha!", "hup!", "hoy!"],
    "siege": ["hoy!", "ha!", "hup!", "mm-hm!"],
    "ship": ["hoy!", "ha!", "yah!", "hoy!"],
}


def make(cls, kind_list):
    def fn(v, r):
        return bark(cls, kind_list[v], v, r)
    fn.__name__ = f"bark_{cls}"
    return fn


SOUNDS = {}
for _cls in THROATS:
    SOUNDS[f"ack-{_cls}"] = entry(make(_cls, ACKS[_cls]), 4, "Voice", -19.0)
    SOUNDS[f"select-{_cls}"] = entry(make(_cls, ["hm?", "hm?"]), 2, "Voice", -20.0)
