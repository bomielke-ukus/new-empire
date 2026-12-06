"""The ambient beds (docs/05 §5.1): one per kind of ground, low, looping,
stereo, under everything. Each is rendered a little longer than its loop
and its tail cross-faded into its head (equal power, two seconds: the
noises are uncorrelated there, so the level holds through the seam), so it
loops without a seam to hear. In the game a bed plays at BED_GAIN (0.35)
of its level on the world bus, toward the side of the view its ground is
on."""
from common import kit, np, entry, norm

LOOP = 24.0     # seconds
XFADE = 2.0     # the seam's cross-fade


def seamless(x):
    """A loop from a render LOOP + XFADE long."""
    n, k = kit.n_of(LOOP), kit.n_of(XFADE)
    x = x[: n + k].copy()
    w = np.linspace(0, np.pi / 2, k)
    head, tail = x[:k], x[n:n + k]
    x[:k] = head * np.sin(w)[:, None] + tail * np.cos(w)[:, None]
    return x[:n]


def smooth_random(n, r, rate_hz, lo=0.0, hi=1.0):
    """A slowly wandering value in lo..hi (for gusts, swells)."""
    v = kit.zlp(r.normal(size=n), rate_hz, 2)
    v = (v - v.min()) / (v.max() - v.min() + 1e-12)
    return lo + (hi - lo) * v


def wind_layer(n, r, base=450, spread=300, level=1.0, gust_rate=0.15):
    out = np.zeros((n, 2))
    gust = smooth_random(n, r, gust_rate, 0.25, 1.0)
    for c in range(2):
        src = kit.pink(n, r)
        centre = base + spread * smooth_random(n, r, 0.2) * gust
        x = kit.sweep_bp(src, centre, q=1.4, block=512)
        x += 0.5 * kit.lp(kit.brown(n, r), 250, 2)
        out[:, c] = x * gust
    return norm(out) * level


def bird_call(r, kind):
    """A small songbird: chirps made of fast pitch sweeps, a warble, or a
    trill; or the wood-pigeon's soft coo."""
    out = np.zeros(1)
    if kind == "coo":
        for k, (at, dur) in enumerate([(0, 0.35), (0.45, 0.25), (0.75, 0.5)]):
            n = kit.n_of(dur)
            t = kit.time(n)
            f = 480 * (1 + 0.06 * np.sin(np.pi * t / dur))
            x = np.sin(2 * np.pi * np.cumsum(f) / kit.SR) * np.sin(np.pi * t / dur) ** 2
            x += 0.15 * np.sin(2 * 2 * np.pi * np.cumsum(f) / kit.SR) * np.sin(np.pi * t / dur) ** 2
            out = kit.place(out, x, at, 0.8)
        return out
    if kind == "trill":
        count, gap, f0, sweep = r.integers(6, 11), 0.045, r.uniform(3800, 4600), -0.25
    elif kind == "teeoo":
        count, gap, f0, sweep = 2, 0.16, r.uniform(3000, 3600), -0.35
    else:  # warble
        count, gap, f0, sweep = r.integers(3, 6), 0.09, r.uniform(2400, 3200), 0.3
    for k in range(count):
        dur = gap * 0.8
        n = kit.n_of(dur)
        t = kit.time(n)
        fk = f0 * (1 + (r.uniform(-0.12, 0.12) if kind == "warble" else 0))
        f = fk * (1 + sweep * t / dur + 0.05 * np.sin(2 * np.pi * 40 * t))
        x = np.sin(2 * np.pi * np.cumsum(f) / kit.SR) * np.sin(np.pi * t / dur) ** 2
        out = kit.place(out, x, k * gap, 1.0 - 0.3 * (k / max(count, 1)))
    return out


def scatter(out, r, calls, every, kinds, level, pan_spread=0.8):
    """Lays calls along the loop, about one per `every` seconds, wrapping."""
    at = r.uniform(0, every)
    while at < LOOP + XFADE:
        kind = kinds[r.integers(0, len(kinds))]
        c = calls(r, kind)
        c = kit.lp(c, 7000, 2)
        p = r.uniform(-pan_spread, pan_spread)
        out = kit.place(out, kit.pan(c * level * r.uniform(0.5, 1.0), p), at)
        at += every * r.uniform(0.5, 1.5)
    return out


def forest(v, r):
    """Under the canopy: leaves stirring in a light wind, songbirds near and
    far, a wood-pigeon now and then."""
    n = kit.n_of(LOOP + XFADE)
    out = wind_layer(n, r, 350, 200, 0.35)
    gust = smooth_random(n, r, 0.2, 0.2, 1.0)
    for c in range(2):
        leaves = kit.grains(n, r, 1400 * gust, 0.004, (1500, 5000))
        out[:, c] += norm(kit.lp(leaves, 5000, 2)) * 0.18
    out = scatter(out, r, bird_call, 2.2, ["trill", "teeoo", "warble", "warble"], 0.16)
    out = scatter(out, r, bird_call, 9.0, ["coo"], 0.1, 0.5)
    return finish(out, -25.0)


def surf(v, r):
    """The shore: a wave every eight seconds or so, swelling, breaking and
    drawing back fizzing over sand, over a low, constant wash."""
    n = kit.n_of(LOOP + XFADE)
    t = kit.time(n)
    out = np.zeros((n, 2))
    for c in range(2):
        out[:, c] = norm(kit.lp(kit.brown(n, r), 350, 2)) * 0.25
    at = 0.3
    while at < LOOP + XFADE:
        dur = r.uniform(6.5, 8.5)
        m = kit.n_of(dur)
        tt = kit.time(m) / dur
        swell = np.clip(tt / 0.35, 0, 1) ** 2 * np.exp(-np.clip(tt - 0.35, 0, None) / 0.12)
        wash = np.clip((tt - 0.3) / 0.08, 0, 1) * np.exp(-np.clip(tt - 0.38, 0, None) / 0.25)
        fizz = np.clip((tt - 0.4) / 0.1, 0, 1) * np.exp(-np.clip(tt - 0.5, 0, None) / 0.2)
        wave = np.zeros((m, 2))
        p = r.uniform(-0.4, 0.4)
        for c in range(2):
            lowpart = kit.sweep_lp(kit.white(m, r), 300, 1400, 1.0) * swell
            crash = kit.lp(kit.pink(m, r), 2500, 2) * wash
            foam = kit.lp(kit.grains(m, r, 3000 * fizz + 1, 0.002, (1500, 6000)), 5000, 2)
            x = norm(lowpart) * 0.6 + norm(crash) * 0.8 + norm(foam) * 0.18
            wave[:, c] = x * (1 + (p if c else -p) * 0.5)
        # Each wave swells in from nothing and its foam dies away, overlapping
        # the next: no wave starts or stops at an edge.
        out = kit.place(out, kit.fade(wave, 0.5, 2.5), at, 1.0)
        at += dur * r.uniform(0.7, 0.85)
    del t
    return finish(out, -24.0)


def wind(v, r):
    """Desert wind: a broad, restless hiss rising in gusts, a low moan in
    the strongest, sand ticking."""
    n = kit.n_of(LOOP + XFADE)
    out = wind_layer(n, r, 600, 700, 1.0, 0.12)
    gust = smooth_random(n, r, 0.1, 0.0, 1.0) ** 2
    moan = kit.sweep_bp(kit.pink(n, r), 300 + 150 * gust, q=8, block=512) * gust
    out += kit.pan(norm(moan) * 0.25, 0.2)
    for c in range(2):
        sand = kit.grains(n, r, 400 * gust + 5, 0.002, (2500, 6000))
        out[:, c] += norm(kit.lp(sand, 6000, 2)) * 0.05
    return finish(out, -25.0)


def cricket(r, kind):
    """A field cricket's chirp: three or four pulses of a 4.6 kHz tone."""
    out = np.zeros(1)
    f = r.uniform(4300, 4800)
    for k in range(r.integers(3, 5)):
        n = kit.n_of(0.018)
        t = kit.time(n)
        x = np.sin(2 * np.pi * f * t) * np.sin(np.pi * t / 0.018) ** 2
        out = kit.place(out, x, k * 0.032, 1.0)
    return out


def field(v, r):
    """The open field: quiet. A breath of wind, crickets far off, a bird
    once in a while."""
    n = kit.n_of(LOOP + XFADE)
    out = wind_layer(n, r, 380, 200, 0.5, 0.1)
    out = scatter(out, r, cricket, 0.7, ["c"], 0.05, 0.9)
    out = scatter(out, r, bird_call, 6.0, ["teeoo", "warble"], 0.08, 0.9)
    return finish(out, -27.0)


def finish(out, target):
    out = kit.hp(out, 40, 2)
    out = seamless(out)
    out = out * kit.db(target - kit.loudness(out, 0.4))
    if kit.true_peak(out) > kit.db(-3):
        out = kit.limit(out, -3.3)
    return out


SOUNDS = {
    "bed-forest": entry(forest, 1, "World", -25.0, kind="loop"),
    "bed-surf": entry(surf, 1, "World", -24.0, kind="loop"),
    "bed-wind": entry(wind, 1, "World", -25.0, kind="loop"),
    "bed-field": entry(field, 1, "World", -27.0, kind="loop"),
}
