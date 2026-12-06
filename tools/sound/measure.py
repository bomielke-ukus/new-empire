"""Objective measures of a sound, in place of ears (docs/sound/recordings.md,
"Checks"): level, loudness, length, where its energy sits, whether it
starts and ends on silence, and for a loop whether the seam is heard.

    /usr/bin/python3.13 tools/sound/measure.py FILE ...   # a table
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import numpy as np  # noqa: E402
import kit  # noqa: E402


def bands(x):
    """Fractions of the energy below 200 Hz, 200 Hz-3 kHz and above 3 kHz,
    and the spectral centroid (energy-weighted mean frequency)."""
    m = kit.to_mono(x)
    spec = np.abs(np.fft.rfft(m * np.hanning(len(m)))) ** 2
    f = np.fft.rfftfreq(len(m), 1 / kit.SR)
    tot = spec.sum() + 1e-20
    low = spec[f < 200].sum() / tot
    high = spec[f > 3000].sum() / tot
    return low, 1 - low - high, high, float((spec * f).sum() / tot)


def edges(x):
    """The first sample, and the largest in the last millisecond: a clip
    that starts or ends mid-wave clicks. (A strike may reach full level
    within a millisecond: that is its attack, not a click.)"""
    m = np.abs(kit.to_mono(x))
    k = max(1, kit.n_of(0.001))
    return float(m[0]), float(m[-k:].max())


def seam(x):
    """How audible a loop's seam is: the jump from the last sample to the
    first, against the signal's typical sample-to-sample step (1 is an
    ordinary step; a click is tens); and how alike the spectra of the
    50 ms either side of the seam are, against the same measure taken
    across twenty points inside the loop (1: the seam is like any other
    moment; well under 1: something changes there)."""
    m = kit.to_mono(x)
    step = np.sqrt(np.mean(np.diff(m) ** 2)) + 1e-12
    jump = abs(m[0] - m[-1]) / step
    w = kit.n_of(0.05)

    def likeness(a, b):
        a = np.abs(np.fft.rfft(a * np.hanning(w)))
        b = np.abs(np.fft.rfft(b * np.hanning(w)))
        return float(np.dot(a, b) / (np.linalg.norm(a) * np.linalg.norm(b) + 1e-12))
    at_seam = likeness(m[-w:], m[:w])
    inside = [likeness(m[i - w:i], m[i:i + w])
              for i in np.linspace(w, len(m) - w, 22).astype(int)[1:-1]]
    return float(jump), at_seam / (np.median(inside) + 1e-12)


def measure(x, looped=False):
    low, mid, high, centroid = bands(x)
    start, end = edges(x)
    out = dict(
        dur=len(x) / kit.SR,
        peak_db=20 * np.log10(kit.peak(x) + 1e-12),
        tp_db=20 * np.log10(kit.true_peak(x) + 1e-12),
        lufs=kit.loudness(x, 0.4 if looped else 0.1),
        dc=float(np.abs(np.mean(x))),
        centroid=centroid,
        low=low, mid=mid, high=high,
        start=start, end=end,
        clipped=int(np.sum(np.abs(x) >= 0.9999)),
        channels=1 if x.ndim == 1 else x.shape[1],
    )
    if looped:
        out["seam_jump"], out["seam_corr"] = seam(x)
    return out


HEADER = (f"{'file':40} {'ch':>2} {'dur s':>6} {'peak':>6} {'TP':>6} {'LUFS':>6} {'cent Hz':>7} "
          f"{'<200':>5} {'mid':>5} {'>3k':>5} {'edge':>7} {'seam':>9}")


def row(name, m):
    seamtxt = (f"{m['seam_jump']:.1f}/{m['seam_corr']:.2f}" if "seam_jump" in m else "")
    return (f"{name:40} {m['channels']:>2} {m['dur']:6.2f} {m['peak_db']:6.1f} {m['tp_db']:6.1f} "
            f"{m['lufs']:6.1f} {m['centroid']:7.0f} {m['low']:5.2f} {m['mid']:5.2f} {m['high']:5.2f} "
            f"{max(m['start'], m['end']):7.4f} {seamtxt:>9}")


def spectrogram(paths, out_png, title=None):
    """One panel per file, log-frequency spectrogram, stacked: to look at."""
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    n = len(paths)
    cols = 4 if n > 4 else n
    rows = (n + cols - 1) // cols
    fig, axes = plt.subplots(rows, cols, figsize=(4 * cols, 2.6 * rows), squeeze=False)
    for ax in axes.flat:
        ax.axis("off")
    for ax, p in zip(axes.flat, paths):
        ax.axis("on")
        x = kit.to_mono(kit.read(p))
        nfft = 1024 if len(x) > 4096 else 256
        f, t, s = __import__("scipy").signal.spectrogram(x, kit.SR, nperseg=nfft,
                                                          noverlap=nfft * 3 // 4)
        s = 10 * np.log10(s + 1e-14)
        ax.pcolormesh(t, f[1:], s[1:], shading="auto", cmap="magma",
                      vmin=s.max() - 80, vmax=s.max())
        ax.set_yscale("log")
        ax.set_ylim(40, 16000)
        ax.set_title(os.path.basename(p), fontsize=8)
        ax.tick_params(labelsize=6)
    if title:
        fig.suptitle(title)
    fig.tight_layout()
    fig.savefig(out_png, dpi=80)
    plt.close(fig)


if __name__ == "__main__":
    print(HEADER)
    for p in sys.argv[1:]:
        x = kit.read(p)
        print(row(os.path.relpath(p), measure(x, looped=x.ndim == 2)))
