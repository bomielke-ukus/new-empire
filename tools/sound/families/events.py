"""The news: a building done, a unit trained, a technology learnt, an age
reached, the alarm, a loss, an idle unit, a priest's chant and a convert.
Tuned to the score's mode (D dorian), so a fanfare over the title theme is
in its key; the band of each age's fanfare grows as the score's does
(docs/05 §5.3): a bone flute and a drum in the Stone Age, the lyre in the
Tool Age, the reed pipes in the Bronze Age, the horn and the full band in
the Iron Age."""
from common import kit, np, entry, norm, outdoor, hall

D = 62  # D4, the home note


DORIAN = [0, 2, 3, 5, 7, 9, 10]


def dia(m, steps):
    """The note `steps` degrees of D dorian from m (m in the mode)."""
    octave, pc = divmod(m - D, 12)
    i = DORIAN.index(pc) + steps
    o, i = divmod(i, 7)
    return D + 12 * (octave + o) + DORIAN[i]


def lyre(m, dur, r, gain=1.0, bright=0.65, t60=1.4):
    return norm(kit.karplus(float(kit.midi_hz(m)), max(dur, t60), r, brightness=bright,
                            t60=t60)) * gain


def strum(notes, at, out, r, gap=0.028, gain=0.6, dur=1.4):
    for k, m in enumerate(notes):
        out = kit.place(out, lyre(m, dur, r, gain * (1 - 0.08 * k)), at + k * gap)
    return out


def completed(v, r):
    """A building done: two mallet taps, then the lyre's bright strum up
    the chord: there, finished."""
    out = np.zeros(1)
    for k, at in enumerate([0.0, 0.16]):
        tap = kit.struck("wood", 330 + 25 * k, 0.2, r, tau=0.05, brightness=0.6)
        out = kit.place(out, norm(tap), at, 0.55)
    out = strum([D, D + 7, D + 12, D + 16 - 1], 0.34, out, r, gain=0.55)  # D A D F: dorian's third
    return kit.fade(outdoor(out, 0.15, 0.5), 0.001, 0.15)


def trained(v, r):
    """A unit ready: a frame-drum tap and two lyre notes, a fifth apart."""
    out = kit.place(np.zeros(1), norm(kit.frame_drum(150, 0.4, r, "rim")), 0.0, 0.4)
    out = kit.place(out, lyre(D + 7, 1.0, r, 0.6), 0.05)
    out = kit.place(out, lyre(D + 14, 1.0, r, 0.5), 0.17)
    return kit.fade(outdoor(out, 0.12, 0.5), 0.001, 0.12)


def research(v, r):
    """Something learnt: the lyre climbs four notes of the mode and a finger
    cymbal answers."""
    out = np.zeros(1)
    for k, m in enumerate([D, D + 3, D + 7, D + 10]):
        out = kit.place(out, lyre(m, 1.2, r, 0.55 + 0.05 * k), k * 0.11)
    out = kit.place(out, norm(kit.finger_cymbal(2350, 1.4, r, 0.8)), 0.44, 0.18)
    return kit.fade(hall(out, 0.15, 1.2), 0.001, 0.2)


def tune(instrument, notes, r, start=0.0, beat=0.2, gain=0.7, legato=0.95):
    """Lays (midi, beats) notes end to end with an instrument."""
    out = np.zeros(1)
    at = start
    for m, beats in notes:
        dur = beats * beat
        if m is not None:
            x = instrument(float(kit.midi_hz(m)), dur * legato + 0.05, r)
            out = kit.place(out, norm(x), at, gain)
        at += dur
    return out


def fanfare(age, r):
    out = np.zeros(1)
    if age == "stone":
        # A bone flute's call, a drum under it: sparse, old, open.
        for at, g in [(0.0, 0.9), (0.45, 0.5), (1.2, 0.9)]:
            out = kit.place(out, norm(kit.frame_drum(95, 0.8, r, "centre", 0.3)), at, g)
        fl = tune(lambda f, d, rr: kit.flute(f, d, rr, breath=0.16), [(D + 12, 1), (D + 19, 2),
                                                                      (D + 17, 1), (D + 19, 4)],
                  r, 0.15, 0.24, 0.75)
        out = kit.place(out, fl, 0.0)
    elif age == "tool":
        for at, g in [(0.0, 0.9), (0.3, 0.45), (0.6, 0.7), (1.2, 0.9)]:
            out = kit.place(out, norm(kit.frame_drum(105, 0.7, r, "centre", 0.25)), at, g)
        out = strum([D, D + 7, D + 12], 0.0, out, r, gain=0.45)
        fl = tune(lambda f, d, rr: kit.flute(f, d, rr, breath=0.12),
                  [(D + 12, 1), (D + 14, 1), (D + 15, 1), (D + 19, 2), (D + 17, 1), (D + 19, 4)],
                  r, 0.0, 0.2, 0.7)
        out = kit.place(out, fl, 0.0)
        out = strum([D + 7, D + 12, D + 19], 1.2, out, r, gain=0.45)
    elif age == "bronze":
        # The aulos: two pipes, the tune in thirds; drums, lyre, cymbal.
        for k in range(6):
            out = kit.place(out, norm(kit.frame_drum(100, 0.6, r, "centre" if k % 2 == 0 else
                                                     "rim", 0.25)), k * 0.24, 0.8 if k % 2 == 0
                            else 0.4)
        top = [(D + 12, 1), (D + 15, 1), (D + 17, 1), (D + 19, 2), (D + 17, 1), (D + 22, 1),
               (D + 19, 4)]
        low = [(dia(m, -2), b) for m, b in top]
        aul = lambda f, d, rr: kit.reed(f, d, rr, nasal=1300)  # noqa: E731
        out = kit.place(out, tune(aul, top, r, 0.0, 0.18, 0.55), 0.0)
        out = kit.place(out, tune(aul, low, r, 0.0, 0.18, 0.35), 0.0)
        out = strum([D, D + 7, D + 12, D + 15], 1.26, out, r, gain=0.5)
        out = kit.place(out, norm(kit.finger_cymbal(2600, 1.5, r)), 1.26, 0.2)
    elif age == "iron":
        # The horn's call over a drum roll, the band answering.
        for k in range(10):
            g = 0.3 + 0.5 * k / 9
            out = kit.place(out, norm(kit.frame_drum(92, 0.5, r, "rim" if k % 2 else "centre",
                                                     0.2)), k * 0.07, g)
        for at in (0.75, 1.5, 1.95):
            out = kit.place(out, norm(kit.frame_drum(88, 1.0, r, "centre", 0.3)), at, 0.6)
        hn = lambda f, d, rr: kit.horn(f, d, rr)  # noqa: E731
        call = [(D, 1), (D + 7, 1), (D + 12, 2), (None, 0.5), (D + 7, 0.5), (D + 12, 1),
                (D + 14, 1), (D + 12, 4)]
        out = kit.place(out, tune(hn, call, r, 0.7, 0.2, 0.7), 0.0)
        out = kit.place(out, tune(hn, [(m - 12 if m else None, b) for m, b in call], r, 0.7, 0.2,
                                  0.3), 0.0)
        aul = lambda f, d, rr: kit.reed(f, d, rr, nasal=1300)  # noqa: E731
        out = kit.place(out, tune(aul, [(D + 19, 2), (D + 17, 1), (D + 19, 3)], r, 1.9, 0.2, 0.3),
                        0.0)
        out = strum([D - 5, D, D + 7, D + 12], 1.9, out, r, gain=0.5, dur=1.8)
        out = kit.place(out, norm(kit.finger_cymbal(2500, 1.6, r)), 1.9, 0.22)
        out = kit.hp(out, 70, 2)
    return kit.fade(hall(out, 0.22, 1.4), 0.001, 0.3)


def make_fanfare(age):
    def fn(v, r):
        return fanfare(age, r)
    fn.__name__ = f"fanfare_{age}"
    return fn


def alarm(v, r):
    """Under attack: a bronze bell, struck three times quickly, then once
    more. Urgent by its rhythm, not by its brightness: the upper partials
    are tamed."""
    out = np.zeros(1)
    for k, at in enumerate([0.0, 0.26, 0.52, 1.0]):
        b = kit.bell(523, 1.6, r, tau=0.55, strike=0.3)
        b = kit.lp(b, 4200, 2)
        out = kit.place(out, norm(b), at, [1.0, 0.85, 0.9, 0.95][k])
    out = kit.place(out, norm(kit.frame_drum(85, 0.6, r, "centre", 0.3)), 0.0, 0.35)
    return kit.fade(outdoor(out, 0.2, 0.9), 0.001, 0.4)


def loss(v, r):
    """Something lost: a soft, muted drum and the lyre's low note falling a
    step. Subtle: it can come often in a war."""
    out = kit.place(np.zeros(1), norm(kit.hp(kit.frame_drum(85, 0.6, r, "centre", 0.2), 60, 2)),
                    0.0, 0.5)
    out = kit.place(out, lyre(D - 5, 1.0, r, 0.45, bright=0.4, t60=0.8), 0.08)
    out = kit.place(out, lyre(D - 7, 1.0, r, 0.4, bright=0.35, t60=0.7), 0.3)
    return kit.fade(outdoor(out, 0.12, 0.5), 0.001, 0.15)


def idle(v, r):
    """A new unit idle: a soft chime, two crotale tings a fourth apart."""
    out = kit.place(np.zeros(1), norm(kit.finger_cymbal(1760, 1.0, r, 0.5)), 0.0, 0.7)
    out = kit.place(out, norm(kit.finger_cymbal(2349, 1.0, r, 0.45)), 0.14, 0.5)
    out = kit.lp(out, 7000, 2)
    return kit.fade(outdoor(out, 0.12, 0.6), 0.001, 0.2)


def chant(v, r):
    """A priest's chant: a low voice on "o", turning round a note of the
    mode and back, over his own hum. Long enough to turn round for."""
    f = float(kit.midi_hz(D - 12 + [0, 2][v]))
    steps = [0, 3, 5, 3, 0] if v == 0 else [0, -2, 0, 3, 0]
    pts = []
    for k, s in enumerate(steps):
        t = k / (len(steps) - 1)
        pts.append((t, f * 2 ** (s / 12)))
    vowels = [(0, "o"), (0.3, "a"), (0.6, "o"), (1, "u")]
    x = kit.voice(pts, vowels, 1.4, r, breath=0.06, tilt=1.5, scale=0.93, jitter=0.004)
    x = norm(x) * kit.adsr(len(x), 0.12, 0.2, 0.9, 0.35)
    hum = kit.voice([(0, f / 2 * 1.0), (1, f / 2)], [(0, "m"), (1, "m")], 1.4, r, breath=0.02)
    out = norm(x) * 0.85 + norm(hum) * kit.adsr(len(hum), 0.2, 0.2, 0.9, 0.3) * 0.25
    return kit.fade(hall(out, 0.28, 1.6), 0.002, 0.3)


def converted(v, r):
    """Gone over: a struck bowl ringing, and a second, higher, answering:
    something changed hands."""
    out = np.zeros(1)
    for k, (m, at) in enumerate([(D + 12, 0.0), (D + 19, 0.22)]):
        f = float(kit.midi_hz(m))
        bowl = kit.modal([f, f * 2.71, f * 5.12], [1.2, 0.6, 0.3], [1, 0.35, 0.12], 1.6, r, 0.002)
        bowl += 0.5 * kit.modal([f * 1.004], [1.2], [1], 1.6, r)
        out = kit.place(out, norm(bowl), at, 0.6 + 0.1 * k)
    return kit.fade(hall(out, 0.25, 1.4), 0.001, 0.3)


SOUNDS = {
    "completed": entry(completed, 2, "World", -20.5),
    "trained": entry(trained, 2, "World", -21.5),
    "research": entry(research, 1, "Ui", -19.0),
    "fanfare-stone": entry(make_fanfare("stone"), 1, "Ui", -18.0),
    "fanfare-tool": entry(make_fanfare("tool"), 1, "Ui", -18.0),
    "fanfare-bronze": entry(make_fanfare("bronze"), 1, "Ui", -17.5),
    "fanfare-iron": entry(make_fanfare("iron"), 1, "Ui", -17.0),
    "alarm": entry(alarm, 1, "Ui", -17.0),
    "loss": entry(loss, 2, "Ui", -22.0),
    "idle": entry(idle, 1, "Ui", -23.0),
    "chant": entry(chant, 2, "World", -21.5),
    "converted": entry(converted, 1, "World", -21.5),
}
