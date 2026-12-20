"""The interface: a click, the refusal, and "cannot afford". Small, dry,
wooden and soft: they play constantly, so nothing bright or long."""
from common import kit, np, entry, norm


def click(v, r):
    """A small boxwood tap: one short knock, a hair of tick on top."""
    f0 = [1450, 1520, 1390, 1580][v]
    x = kit.struck("wood", f0, 0.06, r, tau=0.012, brightness=0.8, noise_level=0.25)
    x = kit.lp(x, 6500, 2)
    x = kit.hp(x, 300, 2)
    return kit.fade(x, 0.0005, 0.01)


def invalid(v, r):
    """No: two soft knocks on a hollow gourd, the second lower. Dull, not
    a buzzer; a shake of the head."""
    out = np.zeros(1)
    f = [310, 295, 325][v]
    for i, (k, at) in enumerate([(1.0, 0.0), (0.82, 0.11)]):
        x = kit.struck("hollow", f * k, 0.16, r, tau=0.045, brightness=0.55, noise_level=0.15)
        x = kit.lp(x, 2200, 2)
        out = kit.place(out, x, at, 1.0 if i == 0 else 0.85)
    return kit.fade(out, 0.0005, 0.03)


def poor(v, r):
    """Cannot afford: an empty purse. A couple of coins clink alone in a
    leather pouch, then a low voice goes "mm-mm", falling: not this."""
    out = np.zeros(1)
    for i in range(2):
        c = kit.struck("gold", [2650, 2900][i] * (1 + 0.02 * v), 0.12, r, tau=0.04,
                       brightness=0.7, noise_level=0.2)
        out = kit.place(out, kit.lp(c, 7000, 2), 0.0 + i * 0.07, 0.35)
    f = [150, 140, 160][v]
    hm = kit.voice([(0, f * 1.12), (0.4, f), (0.5, f * 0.95), (1, f * 0.84)],
                   [(0, "m"), (1, "m")], 0.42, r, breath=0.05)
    gate = np.ones(len(hm))
    n = len(hm)
    # Two hums, not one: a short dip in the middle.
    t = np.linspace(0, 1, n)
    gate *= 1 - 0.85 * np.exp(-((t - 0.42) / 0.06) ** 2)
    hm = hm * gate * kit.adsr(n, 0.02, 0.05, 0.9, 0.08)
    out = kit.place(out, norm(hm) * 0.9, 0.12)
    return kit.fade(out, 0.0005, 0.03)


SOUNDS = {
    "click": entry(click, 4, "Ui", -27.0),
    "invalid": entry(invalid, 3, "Ui", -22.0),
    "poor": entry(poor, 3, "Ui", -21.0),
}
