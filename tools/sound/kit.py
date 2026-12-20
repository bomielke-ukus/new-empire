"""The sound-making kit (docs/sound/recordings.md): building blocks every
family script draws its sounds from. Pure synthesis, numpy and scipy only,
every random number from a seeded generator so a render is the same on
every machine.

Signals are float64 numpy arrays at SR, mono (n,) or stereo (n, 2), in -1..1.
"""
import numpy as np
from scipy import signal

SR = 44100


# ----- time and randomness ---------------------------------------------------

def rng(seed):
    """A generator of its own for one sound: the same seed, the same sound."""
    return np.random.Generator(np.random.PCG64(seed))


def n_of(seconds):
    return max(1, int(round(seconds * SR)))


def silence(seconds):
    return np.zeros(n_of(seconds))


def time(n):
    return np.arange(n) / SR


def place(dst, src, at, gain=1.0):
    """Adds src into dst from `at` seconds, growing dst if need be."""
    i = int(round(at * SR))
    end = i + len(src)
    if end > len(dst):
        pad = np.zeros((end - len(dst),) + dst.shape[1:])
        dst = np.concatenate([dst, pad])
    if src.ndim == 1 and dst.ndim == 2:
        src = np.stack([src, src], axis=1)
    dst[i:end] += src * gain
    return dst


def place_wrapped(dst, src, at, gain=1.0):
    """Adds src into a loop from `at` seconds, wrapping past the end."""
    n = len(dst)
    i = int(round(at * SR)) % n
    idx = (i + np.arange(len(src))) % n
    if src.ndim == 1 and dst.ndim == 2:
        src = np.stack([src, src], axis=1)
    np.add.at(dst, idx, src * gain)
    return dst


def db(x):
    return 10 ** (x / 20.0)


def midi_hz(m):
    return 440.0 * 2 ** ((np.asarray(m, dtype=float) - 69) / 12.0)


# ----- noise -------------------------------------------------------------------

def white(n, r):
    return r.uniform(-1, 1, n)


def coloured(n, r, slope_db_per_oct, circular=False):
    """Noise with a spectral slope: 0 white, -3 pink, -6 brown. Made in the
    frequency domain, so it is periodic over its length: `circular` noise
    loops without a seam."""
    m = n if circular else int(2 ** np.ceil(np.log2(n + 1)))
    spec = r.normal(size=m // 2 + 1) + 1j * r.normal(size=m // 2 + 1)
    f = np.fft.rfftfreq(m, 1 / SR)
    f[0] = f[1]
    spec *= (f / 1000.0) ** (slope_db_per_oct / 6.0206)
    spec[0] = 0
    out = np.fft.irfft(spec, m)[:n]
    return out / (np.max(np.abs(out)) + 1e-12)


def pink(n, r, circular=False):
    return coloured(n, r, -3.0, circular)


def brown(n, r, circular=False):
    return coloured(n, r, -6.0, circular)


def grains(n, r, density, length=0.004, bright=(2000, 7000)):
    """Sparse random clicks of filtered noise: grit, pebbles, leaves.
    `density` is grains per second, a scalar or an array over time."""
    out = np.zeros(n)
    dens = np.broadcast_to(np.asarray(density, dtype=float), (n,))
    p = dens / SR
    hits = np.nonzero(r.uniform(size=n) < p)[0]
    gl = n_of(length)
    for h in hits:
        g = white(gl, r) * np.exp(-np.linspace(0, 6, gl)) * r.uniform(0.3, 1.0)
        end = min(n, h + gl)
        out[h:end] += g[: end - h]
    lo, hi = bright
    return bp(out, lo, hi, 2)


# ----- filters -----------------------------------------------------------------

def _sos(kind, f, order=2):
    nyq = SR / 2
    f = np.clip(np.asarray(f, dtype=float), 10, nyq * 0.95)
    return signal.butter(order, f / nyq, btype=kind, output="sos")


def lp(x, f, order=2):
    return signal.sosfilt(_sos("lowpass", f, order), x, axis=0)


def hp(x, f, order=2):
    return signal.sosfilt(_sos("highpass", f, order), x, axis=0)


def bp(x, lo, hi, order=2):
    return signal.sosfilt(_sos("bandpass", [lo, hi], order), x, axis=0)


def zlp(x, f, order=2):
    """Zero-phase low-pass (for loops and envelopes)."""
    return signal.sosfiltfilt(_sos("lowpass", f, order), x, axis=0)


def peak_eq(x, f, gain_db, q=1.0):
    """An RBJ peaking filter."""
    a = 10 ** (gain_db / 40)
    w = 2 * np.pi * f / SR
    alpha = np.sin(w) / (2 * q)
    b = [1 + alpha * a, -2 * np.cos(w), 1 - alpha * a]
    den = [1 + alpha / a, -2 * np.cos(w), 1 - alpha / a]
    return signal.lfilter(np.array(b) / den[0], np.array(den) / den[0], x, axis=0)


def shelf(x, f, gain_db, high=True):
    """An RBJ shelf, high or low, slope 1."""
    a = 10 ** (gain_db / 40)
    w = 2 * np.pi * f / SR
    cs, sn = np.cos(w), np.sin(w)
    alpha = sn / 2 * np.sqrt(2)
    sq = 2 * np.sqrt(a) * alpha
    if high:
        b = [a * ((a + 1) + (a - 1) * cs + sq), -2 * a * ((a - 1) + (a + 1) * cs),
             a * ((a + 1) + (a - 1) * cs - sq)]
        den = [(a + 1) - (a - 1) * cs + sq, 2 * ((a - 1) - (a + 1) * cs),
               (a + 1) - (a - 1) * cs - sq]
    else:
        b = [a * ((a + 1) - (a - 1) * cs + sq), 2 * a * ((a - 1) - (a + 1) * cs),
             a * ((a + 1) - (a - 1) * cs - sq)]
        den = [(a + 1) + (a - 1) * cs + sq, -2 * ((a - 1) + (a + 1) * cs),
               (a + 1) + (a - 1) * cs - sq]
    return signal.lfilter(np.array(b) / den[0], np.array(den) / den[0], x, axis=0)


def resonator(x, f, q):
    """A two-pole band-pass ringing at f: excite it with a click to get a mode."""
    w = 2 * np.pi * f / SR
    alpha = np.sin(w) / (2 * q)
    b = [alpha, 0, -alpha]
    den = [1 + alpha, -2 * np.cos(w), 1 - alpha]
    return signal.lfilter(np.array(b) / den[0], np.array(den) / den[0], x)


def sweep_lp(x, f_start, f_end, curve=1.0):
    """A one-pole low-pass whose cutoff moves from f_start to f_end over x."""
    n = len(x)
    f = f_start + (f_end - f_start) * np.linspace(0, 1, n) ** curve
    a = 1 - np.exp(-2 * np.pi * f / SR)
    y = np.empty(n)
    acc = 0.0
    for i in range(n):
        acc += a[i] * (x[i] - acc)
        y[i] = acc
    return y


def sweep_bp(x, centre, q=4.0, block=256):
    """A band-pass whose centre follows an array over x (block-wise)."""
    n = len(x)
    centre = np.broadcast_to(np.asarray(centre, dtype=float), (n,))
    y = np.zeros(n)
    zi = np.zeros(2)
    for s in range(0, n, block):
        e = min(n, s + block)
        f = float(np.clip(centre[s], 30, SR * 0.45))
        w = 2 * np.pi * f / SR
        alpha = np.sin(w) / (2 * q)
        b = np.array([alpha, 0, -alpha]) / (1 + alpha)
        a = np.array([1 + alpha, -2 * np.cos(w), 1 - alpha]) / (1 + alpha)
        y[s:e], zi = signal.lfilter(b, a, x[s:e], zi=zi)
    return y


# ----- envelopes ---------------------------------------------------------------

def ar(n, attack, decay_tau, curve="exp"):
    """Attack in seconds, then an exponential decay with time constant tau."""
    t = time(n)
    a = np.clip(t / max(attack, 1e-5), 0, 1)
    a = np.sin(a * np.pi / 2) ** 2
    return a * np.exp(-np.maximum(t - attack, 0) / decay_tau)


def adsr(n, a, d, s, r):
    t = time(n)
    dur = n / SR
    env = np.where(t < a, t / max(a, 1e-5),
                   np.where(t < a + d, 1 - (1 - s) * (t - a) / max(d, 1e-5), s))
    rel_start = max(dur - r, 0)
    env = env * np.clip((dur - t) / max(r, 1e-5), 0, 1) ** 1.5 if r > 0 else env
    del rel_start
    return env


def fade(x, fin=0.002, fout=0.01):
    """Short raised-cosine fades so a clip starts and ends on silence."""
    x = x.copy()
    n = len(x)
    i, o = min(n, n_of(fin)), min(n, n_of(fout))
    if i > 1:
        w = np.sin(np.linspace(0, np.pi / 2, i)) ** 2
        x[:i] *= w if x.ndim == 1 else w[:, None]
    if o > 1:
        w = np.cos(np.linspace(0, np.pi / 2, o)) ** 2
        x[-o:] *= w if x.ndim == 1 else w[:, None]
    return x


def trim_tail(x, floor_db=-70.0, keep=0.02):
    """Cuts the silent end: past the last sample above floor (plus keep)."""
    mono = np.abs(x if x.ndim == 1 else x.max(axis=1))
    above = np.nonzero(mono > db(floor_db) * max(mono.max(), 1e-9))[0]
    if len(above) == 0:
        return x
    end = min(len(x), above[-1] + n_of(keep))
    return x[:end]


# ----- struck things: modal synthesis -------------------------------------------

MATERIALS = {
    # ratios of the partials to the fundamental, their decay times relative
    # to the fundamental's, their levels, and how much noise the strike has.
    "wood": dict(ratios=[1.0, 2.32, 4.25, 6.63, 9.38], decay=[1.0, 0.6, 0.38, 0.25, 0.15],
                 amps=[1.0, 0.55, 0.32, 0.18, 0.1], noise=0.5, noise_band=(1200, 6000)),
    "hollow": dict(ratios=[1.0, 2.71, 5.15, 8.2], decay=[1.0, 0.45, 0.3, 0.2],
                   amps=[1.0, 0.35, 0.15, 0.08], noise=0.25, noise_band=(800, 4000)),
    "stone": dict(ratios=[1.0, 1.47, 2.09, 2.56, 3.39, 4.17, 5.33], decay=[1, .8, .6, .5, .4, .3, .25],
                  amps=[1, .8, .7, .6, .5, .4, .3], noise=1.2, noise_band=(600, 5000)),
    "bronze": dict(ratios=[1.0, 2.76, 5.40, 8.93, 13.34], decay=[1.0, 0.75, 0.5, 0.35, 0.22],
                   amps=[1.0, 0.6, 0.35, 0.2, 0.1], noise=0.15, noise_band=(2000, 8000)),
    "plate": dict(ratios=[1.0, 1.59, 2.14, 2.30, 2.65, 2.92, 3.16, 3.50],
                  decay=[1, .8, .7, .7, .6, .55, .5, .45], amps=[1, .7, .6, .5, .45, .4, .3, .25],
                  noise=0.3, noise_band=(1500, 7000)),
    "gold": dict(ratios=[1.0, 2.0, 2.98, 4.1, 5.2], decay=[1.0, 0.7, 0.5, 0.35, 0.25],
                 amps=[1.0, 0.45, 0.3, 0.15, 0.08], noise=0.1, noise_band=(3000, 9000)),
}


def modal(freqs, taus, amps, dur, r, detune=0.0, attack=0.0008):
    """Exponentially decaying sines: a struck object's modes."""
    n = n_of(dur)
    t = time(n)
    out = np.zeros(n)
    for f, tau, a in zip(freqs, taus, amps):
        f = f * (1 + r.uniform(-detune, detune))
        if f >= SR * 0.45:
            continue
        ph = r.uniform(0, 0.25) * 2 * np.pi
        out += a * np.sin(2 * np.pi * f * t + ph) * np.exp(-t / tau)
    env = np.clip(t / attack, 0, 1)
    # Whatever still rings at the end is let go, not cut.
    return fade(out * env, 0, min(0.05, dur * 0.2))


def struck(material, f0, dur, r, tau=0.08, brightness=1.0, noise_level=None, detune=0.02):
    """A struck object of a material: its modes plus the strike's noise."""
    m = MATERIALS[material]
    freqs = [f0 * k for k in m["ratios"]]
    taus = [tau * d for d in m["decay"]]
    amps = [a * (brightness ** i) for i, a in enumerate(m["amps"])]
    body = modal(freqs, taus, amps, dur, r, detune)
    n = len(body)
    nl = m["noise"] if noise_level is None else noise_level
    lo, hi = m["noise_band"]
    click = bp(white(n, r), lo, min(hi * brightness, SR * 0.45), 2) * ar(n, 0.0003, 0.006)
    out = body / (np.max(np.abs(body)) + 1e-9) + nl * click / (np.max(np.abs(click)) + 1e-9)
    return out


def thump(f_start, f_end, dur, r, tau=0.05, noise=0.3, noise_cut=300):
    """A low body blow: a sine dropping in pitch with a puff of low noise."""
    n = n_of(dur)
    t = time(n)
    f = f_end + (f_start - f_end) * np.exp(-t / (tau * 0.6))
    ph = 2 * np.pi * np.cumsum(f) / SR
    body = np.sin(ph) * ar(n, 0.001, tau)
    puff = lp(white(n, r), noise_cut, 2) * ar(n, 0.0005, tau * 0.5)
    puff /= np.max(np.abs(puff)) + 1e-9
    return fade(body + noise * puff, 0, min(0.02, dur * 0.2))


# ----- strings: Karplus-Strong ---------------------------------------------------

def karplus(f, dur, r, brightness=0.5, t60=1.2, pluck_pos=0.2, body=True):
    """A plucked string: a burst of noise round a tuned delay line whose
    loop averages two samples (the string's losses) with a linear
    fractional delay for tuning, so the note rings with `t60` seconds of
    decay at any pitch; plucked at a point along it (a comb on the burst),
    and sounded through a small wooden body. Vectorised a period at a time:
    every sample depends only on samples a period or more before it."""
    n = n_of(dur)
    period = SR / f
    d = period - 0.5
    di = int(np.floor(d))
    frac = d - di
    g = 10 ** (-3 / (f * t60))
    # The string's shape when let go: a triangle peaking where it was
    # plucked (a strong fundamental, the harmonics falling away), with a
    # little noise for the finger's grain, softened by `brightness`.
    p = max(1, int(pluck_pos * di))
    shape = np.concatenate([np.linspace(0, 1, p, endpoint=False), np.linspace(1, 0, di - p)])
    grain = lp(r.uniform(-1, 1, di), 600 + 9000 * brightness, 1)
    exc = shape + 0.35 * brightness * grain / (np.max(np.abs(grain)) + 1e-9)
    exc = lp(np.tile(exc, 3), 900 + 9000 * brightness, 1)[2 * di:]
    exc -= exc.mean()
    out = np.zeros(n + 2)
    out[2:di + 2] = exc
    for s in range(di + 2, n + 2, di):
        e = min(n + 2, s + di)
        i = np.arange(s, e)
        out[s:e] = g * 0.5 * ((1 - frac) * out[i - di] + out[i - di - 1] + frac * out[i - di - 2])
    out = out[2:]
    if body:
        out = out + 0.35 * resonator(out, 280, 3) + 0.25 * resonator(out, 520, 4) \
            + 0.12 * resonator(out, 1100, 5)
    out = hp(out, 60, 2)
    out *= np.clip(time(n) / 0.0015, 0, 1)
    out = fade(out, 0, min(0.04, dur * 0.2))
    return out / (np.max(np.abs(out)) + 1e-9)


# ----- wind instruments -----------------------------------------------------------

def _vibrato(n, rate, depth, delay, r):
    t = time(n)
    ramp = np.clip((t - delay) / 0.25, 0, 1)
    wobble = 1 + depth * ramp * np.sin(2 * np.pi * rate * t + r.uniform(0, 6.28))
    drift = 1 + 0.002 * zlp(r.normal(size=n), 3, 1) / 0.05
    return wobble * np.clip(drift, 0.99, 1.01)


def additive(f, n, amps, r, vib=None, phase_jitter=True):
    """Harmonics k*f with the given levels, following a pitch curve."""
    fcurve = f * (vib if vib is not None else np.ones(n))
    ph = 2 * np.pi * np.cumsum(fcurve) / SR
    out = np.zeros(n)
    for k, a in enumerate(amps, start=1):
        if a == 0 or k * f > SR * 0.45:
            continue
        p0 = r.uniform(0, 2 * np.pi) if phase_jitter else 0
        out += a * np.sin(k * ph + p0)
    return out


def flute(f, dur, r, breath=0.12, vibrato=0.006, attack=0.06, release=0.08, chiff=0.35):
    """A bone or reed flute: a near-sine with a weak second and third
    harmonic, breath noise round the pitch and above it, a chiff at the
    start and vibrato coming in late."""
    n = n_of(dur)
    vib = _vibrato(n, 5.2, vibrato, 0.18, r)
    tone = additive(f, n, [1.0, 0.22, 0.09, 0.03, 0.015], r, vib)
    env = adsr(n, attack, 0.08, 0.85, release)
    air = white(n, r)
    breath_sig = 0.6 * bp(air, f * 0.8, f * 1.3, 2) / 0.05 * 0.02 + 0.4 * bp(air, 2000, 7000, 1) * 0.6
    breath_sig = breath_sig / (np.max(np.abs(breath_sig)) + 1e-9)
    ch = bp(air, f * 2, min(f * 6, 15000), 2) * ar(n, 0.003, 0.03)
    ch /= np.max(np.abs(ch)) + 1e-9
    out = tone * env + breath * breath_sig * env + chiff * 0.25 * ch
    return out


def reed(f, dur, r, attack=0.04, release=0.07, vibrato=0.004, bright=1.0, nasal=1200):
    """A reed pipe (the aulos): odd harmonics strong, a buzzy upper series,
    a nasal formant; a little breath."""
    n = n_of(dur)
    vib = _vibrato(n, 5.6, vibrato, 0.15, r)
    amps = []
    for k in range(1, 30):
        a = (1.0 / k ** 1.05) * (1.0 if k % 2 else 0.45)
        amps.append(a)
    tone = additive(f, n, amps, r, vib)
    tone = peak_eq(tone, nasal, 7, 1.6)
    tone = peak_eq(tone, nasal * 2.3, 3, 2.0)
    tone = lp(tone, 3500 * bright, 2)
    env = adsr(n, attack, 0.05, 0.9, release)
    air = bp(white(n, r), 1500, 6000, 1)
    out = tone / (np.max(np.abs(tone)) + 1e-9) * env + 0.03 * air * env
    return out


def horn(f, dur, r, attack=0.07, release=0.1, vibrato=0.003):
    """A lip-reed horn (salpinx, shofar-like): a full harmonic series whose
    upper harmonics bloom as the note swells, dark at the start."""
    n = n_of(dur)
    vib = _vibrato(n, 5.0, vibrato, 0.2, r)
    env = adsr(n, attack, 0.1, 0.85, release)
    dark = additive(f, n, [1 / k ** 1.8 for k in range(1, 20)], r, vib)
    brightv = additive(f, n, [1 / k ** 0.9 for k in range(1, 20)], r, vib)
    mix = np.clip(env, 0, 1) ** 2
    tone = dark * (1 - mix) + brightv * mix * 0.6
    tone = lp(tone, 4000, 2)
    tone = peak_eq(tone, 1100, 4, 1.2)
    return tone / (np.max(np.abs(tone)) + 1e-9) * env


def drone(f, dur, r, voices=3, spread=0.004, cutoff=900, circular=False):
    """A soft sustained tone: several sawtooth-ish voices a hair apart,
    dark, breathing slowly. With `circular`, every frequency is rounded to
    whole cycles of the length so the drone loops."""
    n = n_of(dur)
    t = time(n)
    out = np.zeros(n)
    for v in range(voices):
        fv = f * (1 + spread * (v - (voices - 1) / 2))
        if circular:
            fv = round(fv * dur) / dur
        for k in range(1, 16):
            if k * fv > SR * 0.45:
                break
            fk = k * fv
            out += (1 / k ** 1.4) * np.sin(2 * np.pi * fk * t + r.uniform(0, 6.28))
    out = lp(out, cutoff, 2) if not circular else zlp(out, cutoff, 1)
    return out / (np.max(np.abs(out)) + 1e-9)


# ----- drums ----------------------------------------------------------------------

MEMBRANE = [1.0, 1.594, 2.136, 2.296, 2.653, 2.918, 3.156, 3.501]


def frame_drum(f0, dur, r, hit="centre", tau=0.18, slap=0.35):
    """A frame drum (tof, tympanon): the membrane's modes, the low one
    dropping a little in pitch, a skin slap; struck at the centre it booms,
    at the rim it rings and taps."""
    n = n_of(dur)
    t = time(n)
    out = np.zeros(n)
    if hit == "centre":
        amps = [1.0, 0.35, 0.2, 0.1, 0.08, 0.05, 0.03, 0.02]
    else:
        amps = [0.25, 0.7, 0.6, 0.5, 0.45, 0.35, 0.3, 0.2]
        tau *= 0.55
    for k, (ratio, a) in enumerate(zip(MEMBRANE, amps)):
        f = f0 * ratio * (1 + r.uniform(-0.01, 0.01))
        drop = 1 + (0.12 if k == 0 else 0.04) * np.exp(-t / 0.03)
        ph = 2 * np.pi * np.cumsum(f * drop) / SR
        out += a * np.sin(ph) * np.exp(-t / (tau / (1 + 0.6 * k)))
    out /= np.max(np.abs(out)) + 1e-9
    s = bp(white(n, r), 700, 5000 if hit == "centre" else 8000, 2) * ar(n, 0.0004, 0.012)
    s /= np.max(np.abs(s)) + 1e-9
    out = out + slap * s
    return fade(out * np.clip(t / 0.0008, 0, 1), 0, min(0.03, dur * 0.2))


def shaker(dur, r, density=900, bright=(3000, 9000)):
    n = n_of(dur)
    env = ar(n, dur * 0.3, dur * 0.25)
    g = grains(n, r, density * env + 1, 0.002, bright)
    return g / (np.max(np.abs(g)) + 1e-9)


def finger_cymbal(f0, dur, r, tau=0.9):
    """Crotales, struck together: a bright bronze ting, long and pure."""
    dur = max(dur, tau * 3.5)  # rung out, not cut
    freqs = [f0, f0 * 2.04, f0 * 3.47, f0 * 5.11]
    taus = [tau, tau * 0.6, tau * 0.35, tau * 0.2]
    out = modal(freqs, taus, [1.0, 0.4, 0.25, 0.12], dur, r, 0.003)
    # Two discs a hair apart: a slow beating.
    out += 0.6 * modal([f0 * 1.006, f0 * 2.05], [tau, tau * 0.6], [1.0, 0.3], dur, r, 0.0)
    click = hp(white(len(out), r), 5000, 2) * ar(len(out), 0.0002, 0.003)
    out = out / (np.max(np.abs(out)) + 1e-9) + 0.15 * click
    return out


def bell(f0, dur, r, tau=1.4, strike=0.25):
    """A small bronze bell: the hum, prime, minor third, fifth, nominal and
    upper partials of a church bell's spectrum, gentler, the strike a
    soft clank."""
    dur = max(dur, tau * 1.6 * 3.0)  # rung out, not cut
    ratios = [0.5, 1.0, 1.183, 1.506, 2.0, 2.514, 2.662, 3.011, 4.166]
    amps = [0.5, 0.8, 0.6, 0.35, 1.0, 0.3, 0.25, 0.2, 0.08]
    taus = [tau * 1.6, tau * 1.1, tau * 0.9, tau * 0.6, tau * 0.7, tau * 0.35, tau * 0.3,
            tau * 0.25, tau * 0.12]
    out = modal([f0 * k for k in ratios], taus, amps, dur, r, 0.002)
    n = len(out)
    clank = bp(white(n, r), 1500, 6000, 2) * ar(n, 0.0003, 0.008)
    out = out / (np.max(np.abs(out)) + 1e-9) + strike * clank / (np.max(np.abs(clank)) + 1e-9)
    return out


# ----- voices ---------------------------------------------------------------------

VOWELS = {
    # formants (Hz) and bandwidths: an abstract voice, not words.
    "a": [(730, 90), (1090, 110), (2440, 160), (3400, 250)],
    "o": [(570, 80), (840, 100), (2410, 160), (3300, 250)],
    "u": [(320, 70), (870, 100), (2240, 160), (3300, 250)],
    "e": [(530, 80), (1840, 120), (2480, 160), (3500, 250)],
    "i": [(300, 70), (2200, 130), (2950, 170), (3700, 250)],
    "uh": [(640, 90), (1190, 110), (2390, 160), (3400, 250)],
    "m": [(260, 60), (1000, 300), (2300, 400), (3300, 500)],
}


def _formant_gain(freqs, formants):
    g = np.zeros_like(freqs)
    for fc, bw in formants:
        g += 1.0 / np.sqrt(1 + ((freqs - fc) / (bw / 2)) ** 2) ** 2
    return g


def voice(contour, vowels, dur, r, breath=0.08, aspirate=0.0, tilt=1.3, jitter=0.006,
          scale=1.0, creak=0.0):
    """An abstract voice: a glottal source made of harmonics with a spectral
    tilt, shaped by the formants of a vowel path. `contour` is a list of
    (time fraction, f0 Hz) points; `vowels` of (time fraction, vowel) points,
    the formants gliding between them. `scale` shifts every formant (a
    smaller throat higher). `aspirate` is an "h" at the start; `creak` a
    little vocal fry at the end."""
    n = n_of(dur)
    tf = np.linspace(0, 1, n)
    cx, cy = zip(*contour)
    f0 = np.interp(tf, cx, cy)
    f0 = f0 * (1 + jitter * zlp(r.normal(size=n), 30, 1) / 0.15)
    if creak > 0:
        fry = (tf > 1 - creak) * (1 + 0.25 * np.sign(np.sin(2 * np.pi * 37 * time(n))))
        f0 = f0 * np.where(fry > 0, 0.85, 1.0)
    ph = 2 * np.pi * np.cumsum(f0) / SR
    vx = [p for p, _ in vowels]
    forms = np.array([[fc * scale for fc, _ in VOWELS[v]] for _, v in vowels])
    bws = np.array([[bw for _, bw in VOWELS[v]] for _, v in vowels])
    fcs = np.stack([np.interp(tf, vx, forms[:, i]) for i in range(4)], axis=1)
    bwc = np.stack([np.interp(tf, vx, bws[:, i]) for i in range(4)], axis=1)
    out = np.zeros(n)
    kmax = int(5000 / max(np.min(f0), 50))
    shimmer = 1 + 0.05 * zlp(r.normal(size=n), 20, 1) / 0.15
    for k in range(1, kmax + 1):
        fk = k * f0
        g = np.zeros(n)
        for i in range(4):
            g += (1.0 / (1 + ((fk - fcs[:, i]) / (bwc[:, i] / 2)) ** 2)) * (1.0 if i < 2 else 0.6)
        g *= (1.0 / k ** tilt) * (fk < SR * 0.45)
        out += g * np.sin(k * ph)
    out *= shimmer
    out /= np.max(np.abs(out)) + 1e-9
    # Breath and the "h": noise through the same vocal tract, frame-wise.
    noise = white(n, r)
    hop = 512
    shaped = np.zeros(n + 1024)
    win = np.hanning(1024)
    for s in range(0, n, hop):
        seg = np.zeros(1024)
        e = min(n, s + 1024)
        seg[: e - s] = noise[s:e]
        spec = np.fft.rfft(seg * win)
        fr = np.fft.rfftfreq(1024, 1 / SR)
        i = min(s + 512, n - 1)
        g = _formant_gain(fr, list(zip(fcs[i], bwc[i] * 2.5)))
        shaped[s:s + 1024] += np.fft.irfft(spec * g, 1024) * win
    shaped = shaped[:n]
    shaped /= np.max(np.abs(shaped)) + 1e-9
    env_h = np.exp(-time(n) / 0.05) if aspirate > 0 else np.zeros(n)
    out = out + breath * shaped + aspirate * shaped * env_h
    return out


# ----- space ------------------------------------------------------------------------

def impulse(rt60, r, pre=0.008, early=8, damp=6000, length=None, stereo=True, er_gain=0.5):
    """A synthesised room or open-air impulse: early reflections, then
    noise decaying at rt60, the highs dying faster."""
    length = length or rt60 * 1.3
    n = n_of(length)
    t = time(n)
    chans = []
    for c in range(2 if stereo else 1):
        tail = white(n, r) * 10 ** (-3 * t / rt60)
        hi = hp(tail, 3000, 1) * 10 ** (-3 * t / (rt60 * 0.45))
        lo = lp(tail, damp, 1)
        tail = lo * 0.8 + hi * 0.2
        tail *= np.clip((t - pre) / 0.02, 0, 1)
        for _ in range(early):
            at = r.uniform(pre, pre + 0.06)
            i = n_of(at)
            if i < n:
                tail[i] += er_gain * r.uniform(-1, 1)
        chans.append(tail / (np.sqrt(np.sum(tail ** 2)) + 1e-9))
    return np.stack(chans, axis=1) if stereo else chans[0]


def reverb(x, ir, wet=0.2, circular=False):
    """Convolution with an impulse, mixed in under the dry sound. Mono in,
    stereo out when the impulse is stereo. `circular` wraps the tail round
    to the start, for loops."""
    if x.ndim == 2:
        x = x.mean(axis=1) if ir.ndim == 1 else x
    if circular:
        n = len(x)
        m = n
        def conv(a, h):
            H = np.fft.rfft(np.concatenate([h, np.zeros(max(0, m - len(h)))])[:m] if len(h) <= m
                            else _fold(h, m))
            return np.fft.irfft(np.fft.rfft(a, m) * H, m)
    else:
        def conv(a, h):
            return signal.fftconvolve(a, h)
    if ir.ndim == 2:
        if x.ndim == 1:
            wetsig = np.stack([conv(x, ir[:, 0]), conv(x, ir[:, 1])], axis=1)
            dry = np.stack([x, x], axis=1)
        else:
            wetsig = np.stack([conv(x[:, 0], ir[:, 0]), conv(x[:, 1], ir[:, 1])], axis=1)
            dry = x
    else:
        wetsig = conv(x, ir)
        dry = x
    out = np.zeros((max(len(dry), len(wetsig)),) + dry.shape[1:])
    out[: len(dry)] += dry * (1 - wet * 0.5)
    out[: len(wetsig)] += wetsig * wet
    return out


def _fold(h, m):
    out = np.zeros(m)
    for s in range(0, len(h), m):
        seg = h[s:s + m]
        out[: len(seg)] += seg
    return np.fft.rfft(out)


def circular(fn, x):
    """Runs a filter over a loop as a loop: over three copies end to end,
    keeping the middle one, so its state at the start is what the end
    left it."""
    n = len(x)
    y = fn(np.concatenate([x, x, x]))
    return y[n:2 * n]


def pan(x, p):
    """Constant-power placement of a mono sound, -1 left to 1 right."""
    a = (p + 1) * np.pi / 4
    return np.stack([x * np.cos(a), x * np.sin(a)], axis=1)


def to_mono(x):
    return x if x.ndim == 1 else x.mean(axis=1)


# ----- level ---------------------------------------------------------------------------

def peak(x):
    return float(np.max(np.abs(x))) if len(x) else 0.0


def true_peak(x):
    """Peak of the signal 4x oversampled: the inter-sample peaks a DAC makes."""
    up = signal.resample_poly(x, 4, 1, axis=0)
    return float(np.max(np.abs(up)))


def k_weight(x):
    """The BS.1770 K-weighting: a high shelf and a high-pass, at SR."""
    # Coefficients from the standard's analogue prototypes, bilinear at SR.
    f0, g, q = 1681.974450955533, 3.999843853973347, 0.7071752369554196
    k = np.tan(np.pi * f0 / SR)
    vh, vb = 10 ** (g / 20), 10 ** (g / 20) ** 0.4996667741545416
    a0 = 1 + k / q + k * k
    b = [(vh + vb * k / q + k * k) / a0, 2 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0]
    a = [1, 2 * (k * k - 1) / a0, (1 - k / q + k * k) / a0]
    y = signal.lfilter(b, a, x, axis=0)
    f0, q = 38.13547087602444, 0.5003270373238773
    k = np.tan(np.pi * f0 / SR)
    a0 = 1 + k / q + k * k
    b = [1, -2, 1]
    a = [1, 2 * (k * k - 1) / a0, (1 - k / q + k * k) / a0]
    return signal.lfilter(b, a, y, axis=0)


def loudness(x, block=0.4, overlap=0.75):
    """Gated loudness, LUFS, per BS.1770: K-weighted mean square in blocks,
    the absolute gate at -70 and the relative gate 10 below. With
    block=0.4 it is the integrated loudness; short sounds use block=0.1
    (the 'active loudness' docs/sound/recordings.md speaks of)."""
    y = k_weight(x)
    if y.ndim == 1:
        y = y[:, None]
    bl = n_of(block)
    step = max(1, int(bl * (1 - overlap)))
    if len(y) < bl:
        y = np.concatenate([y, np.zeros((bl - len(y), y.shape[1]))])
    zs = []
    for s in range(0, len(y) - bl + 1, step):
        zs.append(np.sum(np.mean(y[s:s + bl] ** 2, axis=0)))
    zs = np.array(zs)
    lk = -0.691 + 10 * np.log10(zs + 1e-20)
    zs = zs[lk > -70]
    if len(zs) == 0:
        return -120.0
    rel = -0.691 + 10 * np.log10(np.mean(zs)) - 10
    lk = -0.691 + 10 * np.log10(zs + 1e-20)
    zs = zs[lk > rel]
    return float(-0.691 + 10 * np.log10(np.mean(zs)))


def limit(x, ceiling_db=-1.0, release=0.05, lookahead=0.003):
    """A look-ahead peak limiter: the gain falls ahead of any peak above
    the ceiling and recovers slowly. Gentle: for the odd overshoot after
    normalising, not a loudness weapon."""
    ceiling = db(ceiling_db)
    mono = np.abs(x) if x.ndim == 1 else np.max(np.abs(x), axis=1)
    la = n_of(lookahead)
    need = np.minimum(1.0, ceiling / np.maximum(mono, 1e-9))
    held = _running_min(need, la)
    g = np.empty_like(held)
    rel = np.exp(-1 / (release * SR))
    acc = 1.0
    for i in range(len(held)):
        acc = held[i] if held[i] < acc else held[i] + (acc - held[i]) * rel
        g[i] = acc
    g = zlp(g, 200, 1) if len(g) > 30 else g
    g = np.minimum(g, held)
    return x * (g if x.ndim == 1 else g[:, None])


def _running_min(v, w):
    """min over v[i .. i+w]: the look-ahead."""
    from scipy.ndimage import minimum_filter1d
    return minimum_filter1d(v, size=2 * w + 1, origin=0, mode="nearest")


def normalise(x, target_lufs, block=0.1, ceiling_db=-1.0, passes=4, release=0.015):
    """Brings a sound to a loudness with its true peak under a ceiling:
    gain to the target, a fast look-ahead limit on the peaks over the
    ceiling, and again, a few passes (the limiting costs a little
    loudness each time). A very peaky sound comes out a little short of
    its target rather than squashed flat: the check allows 1.5 LU."""
    y = x
    for _ in range(passes):
        y = y * db(target_lufs - loudness(y, block))
        if true_peak(y) <= db(ceiling_db):
            break
        y = limit(y, ceiling_db - 0.3, release=release)
    if true_peak(y) > db(ceiling_db):
        y = y * db(ceiling_db - 0.3) / true_peak(y)
    return y


# ----- export --------------------------------------------------------------------------

def dither16(x, r):
    """TPDF dither to 16 bits: the quantisation noise made a gentle hiss
    instead of distortion on quiet tails."""
    lsb = 1 / 32768
    d = (r.uniform(-0.5, 0.5, x.shape) + r.uniform(-0.5, 0.5, x.shape)) * lsb
    y = np.clip(x + d, -1, 1 - lsb)
    return np.round(y * 32767) / 32767


def write(path, x, r, quality=0.6):
    """Writes a sound: OGG Vorbis (`quality` 0-1, libsndfile's scale) or
    16-bit WAV/FLAC by the extension, dithered."""
    import soundfile as sf
    y = dither16(x, r)
    ext = path.rsplit(".", 1)[-1].lower()
    if ext == "ogg":
        # In blocks: libsndfile's Vorbis encoder crashes on a long write in
        # one call.
        ch = 1 if y.ndim == 1 else y.shape[1]
        with sf.SoundFile(path, "w", SR, ch, format="OGG", subtype="VORBIS",
                          compression_level=1 - quality) as f:
            for s in range(0, len(y), 8192):
                f.write(y[s:s + 8192].astype(np.float32))
    elif ext == "flac":
        sf.write(path, y, SR, format="FLAC", subtype="PCM_16")
    else:
        sf.write(path, y, SR, format="WAV", subtype="PCM_16")


def read(path):
    import soundfile as sf
    x, rate = sf.read(path, always_2d=False)
    assert rate == SR, (path, rate)
    return x
