"""The sampler for the owner: every proof sound once or twice in a
sensible order, then a "village at work" minute's third and a battle's,
mixed as the game would mix them (bus levels, the beds at BED_GAIN, the
music bus at 70%, positional gain and pan, ±5% pitch), then the title
theme alone. And the theme on its own file.

    /usr/bin/python3.13 tools/sound/sampler.py OUT_DIR

Writes OUT_DIR/sampler.mp3 and OUT_DIR/title-theme.mp3 (and .ogg twins),
from the rendered files in assets/sounds and target/sound/extras.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)

import numpy as np  # noqa: E402
import kit  # noqa: E402

SOUNDS = os.path.join(ROOT, "assets", "sounds")
EXTRAS = os.path.join(ROOT, "target", "sound", "extras")
BED_GAIN = 0.35     # crates/audio/src/score.rs
MUSIC_BUS = 0.70    # crates/view/src/settings.rs DEFAULT_VOLUMES
PITCH = 0.05        # crates/audio PITCH_VARIATION
R = kit.rng(4242)


def load(name, v=0):
    for base in (SOUNDS, EXTRAS):
        p = os.path.join(base, name, f"{name}_{v}.ogg")
        if os.path.exists(p):
            return kit.read(p)
    raise FileNotFoundError(name)


def variants(name):
    for base in (SOUNDS, EXTRAS):
        d = os.path.join(base, name)
        if os.path.isdir(d):
            return len([f for f in os.listdir(d) if f.endswith(".ogg")])
    return 0


def stereo(x):
    return x if x.ndim == 2 else np.stack([x, x], axis=1)


def kira_pan(x, p):
    """kira's panning law: unity in the centre, a side up to +3 dB."""
    x = stereo(x)
    if p == 0:
        return x
    m = (p + 1) / 2
    return np.stack([x[:, 0] * np.sqrt(1 - m), x[:, 1] * np.sqrt(m)], axis=1) * np.sqrt(2)


def rate(x, r):
    """Plays a clip at a rate (pitch and speed together, as the device does)."""
    n = len(x)
    idx = np.arange(0, n - 1, r)
    i = idx.astype(int)
    f = idx - i
    if x.ndim == 1:
        return x[i] * (1 - f) + x[i + 1] * f
    return x[i] * (1 - f)[:, None] + x[i + 1] * f[:, None]


class Mix:
    def __init__(self):
        self.out = np.zeros((1, 2))
        self.last = {}

    def cue(self, name, at, gain=1.0, pan=0.0, vary=True, v=None):
        n = variants(name)
        if v is None:
            choices = [k for k in range(n) if k != self.last.get(name)] or [0]
            v = choices[R.integers(0, len(choices))]
        self.last[name] = v
        x = load(name, v)
        if vary and not name.startswith("fanfare"):
            x = rate(x, 1 + R.uniform(-PITCH, PITCH))
            gain *= 1 - 0.03 * R.uniform()
        self.out = kit.place(self.out, kira_pan(x, pan) * gain, at)

    def bed(self, x, at, dur, gain, fade=1.0):
        n = kit.n_of(dur)
        x = stereo(x)
        reps = int(np.ceil(n / len(x)))
        y = np.tile(x, (reps, 1))[:n]
        y = kit.fade(y, fade, fade)
        self.out = kit.place(self.out, y * gain, at)


def catalogue(m, t):
    """Each proof sound once or twice, a beat apart, family by family."""
    def run(names, gap, reps=1, pause=0.8):
        nonlocal t
        for name in names:
            for k in range(reps):
                m.cue(name, t, vary=False, v=k % max(variants(name), 1))
                t += max(gap, len(load(name, k % max(variants(name), 1))) / kit.SR + 0.25)
        t += pause
    run(["click"], 0.35, 3)
    run(["invalid", "poor"], 0.6, 2, 1.2)
    for cls in ["villager", "infantry", "ranged", "cavalry", "siege", "ship"]:
        m.cue(f"select-{cls}", t, vary=False)
        t += 0.75
        for k in range(3):
            m.cue(f"ack-{cls}", t, vary=False, v=k)
            t += 0.75
        t += 0.5
    t += 0.6
    run(["work-chop", "work-mine", "extra-mine-gold", "work-build", "work-farm", "work-forage",
         "deposited"], 0.55, 3, 0.4)
    run(["hit-unit"], 0.5, 3, 0.3)
    run(["hit-building"], 0.6, 2, 0.4)
    for k in range(2):
        m.cue("extra-loose", t, vary=False, v=k)
        m.cue("extra-arrow-hit", t + 0.45, vary=False, v=k)
        t += 1.2
    run(["impact"], 1.0, 2, 0.4)
    run(["death-villager", "death-infantry", "death-ranged", "death-cavalry", "death-siege",
         "death-ship", "death-building"], 0.8, 1, 0.8)
    run(["completed", "trained", "research"], 1.0, 1, 0.6)
    run(["fanfare-stone", "fanfare-tool", "fanfare-bronze", "fanfare-iron"], 3.5, 1, 0.6)
    run(["alarm", "loss", "idle", "chant", "converted"], 1.2, 1, 1.0)
    for bed in ["bed-field", "bed-forest", "bed-surf", "bed-wind"]:
        # Heard at the file's own level here, so it can be judged; in the
        # game it is a third of this under everything else.
        m.bed(load(bed), t, 6.0, 1.0, 0.8)
        t += 6.5
    return t + 1.0


def village(m, t, dur=20.0):
    """Three choppers, two miners, a builder, two farmers, the loads coming
    in, a building finished, a villager trained, an order or two: the beds
    and the theme under it at their game levels."""
    m.bed(load("bed-field"), t, dur, BED_GAIN * 0.6, 1.5)
    m.bed(load("bed-forest"), t, dur, BED_GAIN, 1.5)
    title = load("stem-title")
    start = kit.n_of(16 * 4 * 60 / 84)  # from the A' section
    m.bed(title[start:start + kit.n_of(dur + 1)], t, dur, MUSIC_BUS, 2.0)
    workers = ([("work-chop", -0.5, 1.0)] * 3 + [("work-mine", 0.4, 0.8)] * 2 +
               [("work-build", 0.0, 1.0), ("work-farm", -0.2, 0.7), ("work-farm", 0.6, 0.6)])
    period = 16 / 20  # WORK_PERIOD ticks at 20 a second
    for k, (name, pan, g) in enumerate(workers):
        at = t + 0.5 + R.uniform(0, period)
        while at < t + dur - 0.5:
            m.cue(name, at, g * R.uniform(0.75, 1.0), pan + R.uniform(-0.15, 0.15))
            at += period * (name == "work-farm" and 1.6 or 1.0) + R.uniform(-0.03, 0.03)
    for at in np.arange(t + 2.0, t + dur - 1, 3.1):
        m.cue("deposited", at + R.uniform(0, 0.5), 0.9, R.uniform(-0.3, 0.3))
    m.cue("ack-villager", t + 1.0)
    m.cue("work-forage", t + 4.0, 0.8, 0.5)
    m.cue("completed", t + 9.0, 1.0, 0.2)
    m.cue("select-villager", t + 12.0)
    m.cue("ack-villager", t + 12.6)
    m.cue("trained", t + 15.0, 1.0, -0.3)
    m.cue("idle", t + 15.6)
    return t + dur + 0.5


def battle(m, t, dur=20.0):
    """A fight in view: the alarm, orders, blows and arrows thick, the
    engines' stones, the fallen, a building coming down; the theme under it
    (the combat stem is still the placeholder)."""
    title = load("stem-title")
    start = kit.n_of(28 * 4 * 60 / 84)  # the A'' section, the fullest
    m.bed(title[start:start + kit.n_of(dur + 1)], t, dur, MUSIC_BUS, 2.0)
    m.bed(load("bed-field"), t, dur, BED_GAIN * 0.5, 1.5)
    m.cue("alarm", t + 0.2)
    m.cue("select-infantry", t + 1.8)
    m.cue("ack-infantry", t + 2.4)
    m.cue("select-cavalry", t + 3.4)
    m.cue("ack-cavalry", t + 4.0)
    m.cue("ack-ranged", t + 5.0)
    for at in np.sort(R.uniform(t + 3.0, t + dur - 1.0, 70)):
        m.cue("hit-unit", at, R.uniform(0.5, 1.0), R.uniform(-0.6, 0.6))
    for at in np.sort(R.uniform(t + 4.0, t + dur - 2.0, 24)):
        p = R.uniform(-0.7, 0.7)
        m.cue("extra-loose", at, R.uniform(0.4, 0.7), -p * 0.5)
        m.cue("extra-arrow-hit", at + R.uniform(0.4, 0.7), R.uniform(0.5, 0.9), p)
    for at in [6.0, 9.5, 13.0, 16.5]:
        m.cue("impact", t + at, R.uniform(0.7, 1.0), R.uniform(-0.5, 0.5))
        m.cue("hit-building", t + at + 2.0, 0.9, R.uniform(-0.5, 0.5))
    for k, name in enumerate(["death-infantry", "death-villager", "death-cavalry",
                              "death-infantry", "death-ranged", "death-infantry", "death-siege"]):
        m.cue(name, t + 5.5 + k * 1.9 + R.uniform(0, 0.6), R.uniform(0.7, 1.0), R.uniform(-0.5, 0.5))
    m.cue("loss", t + 8.3)
    m.cue("death-building", t + 14.5, 1.0, 0.3)
    m.cue("chant", t + 11.0, 0.8, -0.4)
    m.cue("converted", t + 13.0, 0.8, -0.4)
    return t + dur + 0.5


def main():
    out_dir = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "target", "sound")
    os.makedirs(out_dir, exist_ok=True)
    m = Mix()
    t = catalogue(m, 0.5)
    print(f"catalogue: {t:.0f} s")
    t = village(m, t)
    t = battle(m, t)
    title = load("stem-title")
    m.bed(title, t + 1.0, len(title) / kit.SR, 1.0, 0.002)
    t += 1.0 + len(title) / kit.SR
    mix = m.out[: kit.n_of(t + 0.5)]
    peak = kit.peak(mix)
    print(f"sampler: {len(mix) / kit.SR:.0f} s, peak {20 * np.log10(peak):.1f} dBFS")
    if peak > kit.db(-1.0):
        print("  (a pile-up over -1 dBFS: limited, as the game's safety compressor would)")
        mix = kit.limit(mix, -1.0)
    for ext in ("mp3", "ogg"):
        write(os.path.join(out_dir, f"sampler.{ext}"), mix)
        write(os.path.join(out_dir, f"title-theme.{ext}"), title)
    for f in sorted(os.listdir(out_dir)):
        if f.startswith(("sampler.", "title-theme.")):
            p = os.path.join(out_dir, f)
            print(f"{p}: {os.path.getsize(p) / 1e6:.1f} MB")


def write(path, x):
    import soundfile as sf
    y = kit.dither16(np.clip(x, -1, 1), kit.rng(1))
    if path.endswith(".mp3"):
        fmt, sub, kw = "MP3", "MPEG_LAYER_III", dict(compression_level=0.25)
    else:
        fmt, sub, kw = "OGG", "VORBIS", dict(compression_level=0.45)
    with sf.SoundFile(path, "w", kit.SR, 2, format=fmt, subtype=sub, **kw) as f:
        for s in range(0, len(y), 8192):
            f.write(y[s:s + 8192].astype(np.float32))


if __name__ == "__main__":
    main()
