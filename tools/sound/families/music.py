"""The title theme, composed in code (docs/sound/recordings.md, "Music").

The score is data: a tempo, a bar count, and per part a list of notes
(bar, beat, midi note, length in beats, velocity). It is humanised (each
note a few ms early or late, its velocity a little up or down, from the
seeded generator) and rendered with the kit's instruments: the lyre
(Karplus-Strong), the bone flute, the aulos (a reed pipe), the frame drum
(a maqsum rhythm, dum and tek), finger cymbals and a soft drone. Each part
is rendered as its own stem and brought to its level in the mix by
loudness; the sum goes through a stone hall's reverb.

The piece is a loop: every note is laid onto a buffer exactly the score's
length, wrapping, so a tail ringing past the last bar sounds over the
first; the drone is tuned to whole cycles of the length; the reverb is
circular. It ends as it began, the lyre alone on its figure over the
drone, so the seam is a bar line and nothing more.

Form, 36 bars of 4/4 at 84 beats a minute (102.9 s), D dorian:
  1-4    intro: the drone, the lyre's figure
  5-12   A: the flute states the motif (a, a', b, a''), the drum enters
  13-20  A': the aulos takes the tune, the flute a counter-line above;
         full drum, finger cymbals
  21-28  B: D phrygian (E flat, B flat): the flute and the aulos call
         and answer; the drum lighter, a shaker
  29-34  A'': the motif in octaves, flute and aulos, everything in
  35-36  the lyre alone, back to the top
"""
from common import kit, np, entry, norm

TEMPO = 84
BEAT = 60.0 / TEMPO
BAR = 4 * BEAT
BARS = 36
LENGTH = BARS * BAR

# The motif and its phrases, (midi, beats); None is a rest.
A = [(69, 1), (74, .5), (72, .5), (71, 1), (69, 1), (67, .5), (69, .5), (65, 1), (64, 1), (62, 1)]
A2 = [(69, 1), (74, .5), (76, .5), (77, 1), (76, .5), (74, .5), (72, 1), (71, .5), (72, .5),
      (69, 2)]
B = [(77, 1), (76, .5), (74, .5), (72, 1), (71, 1), (69, .5), (71, .5), (72, .5), (71, .5),
     (69, 2)]
A3 = [(69, 1), (74, .5), (72, .5), (71, 1), (69, 1), (67, .5), (65, .5), (64, 1), (62, 2)]
# The B section's phrygian call and answer.
P1 = [(74, 1.5), (75, .5), (74, 1), (72, 1), (70, 1), (72, .5), (70, .5), (69, 2)]
P2 = [(67, 1.5), (69, .5), (70, 1), (69, 1), (67, .5), (65, .5), (63, 1), (62, 2)]
P3 = [(69, 1), (70, 1), (72, 1), (74, 1), (75, 1), (74, .5), (72, .5), (74, 2)]
P4 = [(72, 1), (71, 1), (69, 1), (67, 1), (69, 2), (None, 2)]
# The flute's counter-line over the aulos in A': long notes, a third or so up.
COUNTER = [(77, 4), (74, 4), (76, 4), (72, 2), (74, 2), (77, 4), (79, 4), (76, 3), (74, 1),
           (74, 4)]

# The harmony, one chord a bar: the lyre arpeggiates it. Roots and
# qualities in midi (root, third, fifth).
DM, G, C, AM, F, EB, GM, BB, A_ = ((50, 53, 57), (43, 47, 50), (48, 52, 55), (45, 48, 52),
                                    (41, 45, 48), (51, 55, 58), (43, 46, 50), (46, 50, 53),
                                    (45, 49, 52))
CHORDS = ([DM, DM, C, DM] +                     # intro
          [G, DM, C, AM, F, C, G, DM] +          # A
          [G, DM, C, AM, F, C, G, DM] +          # A'
          [DM, EB, GM, DM, BB, C, G, A_] +       # B
          [G, DM, C, AM, G, DM] +                # A''
          [DM, DM])                              # back to the top
assert len(CHORDS) == BARS


def seq(part, bar, notes, vel=0.8, transpose=0):
    """Lays (midi, beats) end to end from the start of a bar."""
    beat = 0.0
    for m, beats in notes:
        if m is not None:
            part.append((bar, beat, m + transpose, beats, vel))
        beat += beats


def score():
    """The parts: {name: [(bar, beat, midi, beats, velocity)]} (bars from 0)."""
    p = {k: [] for k in ("lyre", "flute", "aulos", "aulos2", "drum", "cymbal", "shaker")}
    # The lyre's figure: root, fifth, octave, fifth, tenth, fifth, octave,
    # fifth, in eighths; softer in the intro and the coda, and with a little
    # lilt (the off-beats lighter).
    for bar, (r, t, f) in enumerate(CHORDS):
        figure = [r, f, r + 12, f, t + 12, f, r + 12, f]
        quiet = bar < 4 or bar >= 34
        for k, m in enumerate(figure):
            v = (0.55 if quiet else 0.62) * (1.0 if k % 2 == 0 else 0.72)
            if bar >= 20 and bar < 28 and k % 4 == 3:
                continue  # B breathes
            p["lyre"].append((bar, k * 0.5, m + 12, 1.6, v))
    # A: the flute.
    for bar, phrase in ((4, A), (6, A2), (8, B), (10, A3)):
        seq(p["flute"], bar, phrase, 0.75)
    # A': the aulos with the tune, the flute's counter-line.
    for bar, phrase in ((12, A), (14, A2), (16, B), (18, A3)):
        seq(p["aulos"], bar, phrase, 0.8)
    seq(p["flute"], 12, COUNTER, 0.5)
    # B: call and answer.
    seq(p["flute"], 20, P1, 0.75)
    seq(p["aulos"], 22, P2, 0.8)
    seq(p["flute"], 24, P3, 0.75)
    seq(p["aulos"], 26, P4, 0.8)
    seq(p["flute"], 26, P4, 0.45, 12)
    # A'': both, an octave apart, the last phrase home.
    for bar, phrase in ((28, A), (30, A2), (32, A3)):
        seq(p["flute"], bar, phrase, 0.75, 12 if bar > 28 else 0)
        seq(p["aulos"], bar, phrase, 0.75, 0 if bar > 28 else -12)
    # The second pipe of the aulos: its drone on D, under the tune.
    for start, end in ((12, 20), (28, 34)):
        for bar in range(start, end, 2):
            p["aulos2"].append((bar, 0, 62, 8, 0.35))
    # The drum: maqsum (dum, tek, -, tek, dum, -, tek, -), ghost notes in
    # the full sections. Midi 0 is a dum, 1 a tek, 2 a ghost.
    for bar in range(4, 34):
        full = 12 <= bar < 20 or bar >= 28
        light = 20 <= bar < 28
        base = 0.55 if bar < 12 else (0.5 if light else 0.75)
        for beat, kind in ((0, 0), (0.5, 1), (1.5, 1), (2, 0), (3, 1)):
            if light and kind == 1 and beat == 0.5:
                continue
            p["drum"].append((bar, beat, kind, 0.5, base * (1.0 if kind == 0 else 0.7)))
        if full:
            for beat in (1.0, 2.5, 3.5):
                p["drum"].append((bar, beat, 2, 0.5, base * 0.3))
        if bar == 33 or bar == 19:  # a fill into the next section
            for k in range(4):
                p["drum"].append((bar, 3 + k * 0.25, 1, 0.25, base * (0.4 + 0.15 * k)))
    # One soft dum on the first beat of the coda, then the lyre alone.
    p["drum"].append((34, 0, 0, 1, 0.4))
    for bar in list(range(12, 20, 2)) + list(range(28, 34, 2)):
        p["cymbal"].append((bar, 0, 0, 2, 0.6))
    for bar in range(20, 28):
        for k in range(4):
            p["shaker"].append((bar, k + 0.5, 0, 0.5, 0.5))
    return p


# Each stem's loudness (LUFS, integrated over the whole loop) in the mix,
# and its place in the stereo field: the lyre a little left, the flute a
# little right, the aulos right of centre, the drum in the middle.
MIX = {
    "lyre": (-26.0, -0.3),
    "flute": (-22.5, 0.3),
    "aulos": (-23.5, 0.12),
    "aulos2": (-34.0, 0.12),
    "drum": (-28.5, -0.05),
    "cymbal": (-36.0, 0.45),
    "shaker": (-38.0, -0.4),
    "drone": (-32.0, 0.0),
}


def render_note(part, m, dur, vel, r):
    if part == "lyre":
        return kit.karplus(float(kit.midi_hz(m)), max(dur, 1.2), r, brightness=0.55 + 0.25 * vel,
                           t60=1.6) * vel
    if part == "flute":
        return kit.flute(float(kit.midi_hz(m)), dur * 0.97, r, breath=0.1, chiff=0.25) * vel
    if part in ("aulos", "aulos2"):
        return kit.reed(float(kit.midi_hz(m)), dur * 0.97, r, bright=0.85, nasal=1250) * vel
    if part == "drum":
        if m == 0:
            return kit.frame_drum(88, 0.7, r, "centre", 0.22, slap=0.25) * vel
        return kit.frame_drum(140, 0.3, r, "rim", 0.12, slap=0.4) * vel
    if part == "cymbal":
        return kit.finger_cymbal(2480, 2.0, r, 0.9) * vel
    if part == "shaker":
        return kit.shaker(0.12, r, 700) * vel
    raise ValueError(part)


def stems(r):
    """Every part rendered on its own loop buffer, humanised."""
    n = kit.n_of(LENGTH)
    out = {}
    for part, notes in score().items():
        buf = np.zeros(n)
        for bar, beat, m, beats, vel in notes:
            at = bar * BAR + beat * BEAT + r.normal(0, 0.006 if part != "drum" else 0.004)
            v = vel * float(np.clip(r.normal(1.0, 0.07), 0.8, 1.2))
            x = render_note(part, m, beats * BEAT, v, r)
            buf = kit.place_wrapped(buf, x, at % LENGTH)
        out[part] = buf
    # The drone: D and A low, a breath of movement, whole cycles of the loop.
    d = kit.drone(float(kit.midi_hz(38)), LENGTH, r, voices=3, spread=0.003, cutoff=500,
                  circular=True)
    d += 0.6 * kit.drone(float(kit.midi_hz(45)), LENGTH, r, voices=2, spread=0.003, cutoff=500,
                         circular=True)
    t = kit.time(n)
    breathe = 0.8 + 0.2 * np.sin(2 * np.pi * t * (4 / LENGTH))  # four slow breaths a loop
    out["drone"] = d * breathe
    return out


_HALL = None


def title(v, r):
    global _HALL
    parts = stems(r)
    n = kit.n_of(LENGTH)
    mix = np.zeros((n, 2))
    for part, x in parts.items():
        level, p = MIX[part]
        x = kit.circular(lambda y: kit.hp(y, 50 if part != "drone" else 30, 2), x)
        x = x * kit.db(level - kit.loudness(x, 0.4))
        mix += kit.pan(x, p)
    if _HALL is None:
        _HALL = kit.impulse(2.0, kit.rng(9001), pre=0.02, early=10, damp=6000, stereo=True)
    wet = kit.reverb(mix, _HALL, 0.28, circular=True)
    # Mastering: a touch of air, a firmer low end, the loudness and a ceiling.
    wet = kit.circular(lambda y: kit.shelf(kit.shelf(y, 8000, 1.5, True), 120, -1.0, False), wet)
    wet = wet * kit.db(-20.0 - kit.loudness(wet, 0.4))
    if kit.true_peak(wet) > kit.db(-1.5):
        wet = kit.circular(lambda y: kit.limit(y, -1.8), wet)
    return wet


SOUNDS = {
    "stem-title": entry(title, 1, "Music", -20.0, kind="loop"),
}
