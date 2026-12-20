"""The sound gate (docs/sound/recordings.md, "Checks"), as scripts/check-art.sh
is the art's: every recording the manifest names is measured, and the
build fails on a violation.

    /usr/bin/python3.13 tools/sound/check.py [--sounds assets/sounds] [--table FILE]

Fails on: a missing file; a rate other than the manifest's; a one-shot not
mono or a loop not stereo; clipping (a sample at full scale); a DC offset;
silence; a length out of bounds; a one-shot that starts or ends off zero (a
click); a true peak over its bus's ceiling; a loudness more than 1.5 LU off
its target, or a target outside its bus's window; a loop whose seam jumps
or changes character. Warns (does not fail) on a sound whose energy is
mostly above 3 kHz (harsh, when it repeats) or below 200 Hz (muddy), and
on a sound whose render is stale against its family script.
"""
import argparse
import importlib
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "families"))

import kit  # noqa: E402
import measure  # noqa: E402

# The windows the Rust side holds the declared targets to
# (audio::recordings::loudness_window); the measured loudness must be
# within 1.5 LU of the declared target.
WINDOWS = {"Ui": (-30, -14), "Voice": (-23, -16), "World": (-30, -14), "Music": (-24, -17)}
# True-peak ceilings, dBTP: a one-shot by its bus (with half a dB for the
# codec), a loop under -1.
CEILING = {"Ui": -3.5, "Voice": -5.5, "World": -7.5, "Music": -1.0}
LOOP_CEILING = -1.0
# Sounds that are meant to be mostly low: a stone landing, a building down,
# the drum-led loss, a fall's thump.
LOW_OK = {"impact", "death-building", "loss", "death-siege", "death-cavalry"}

LINE = re.compile(r'^\s*"([^"]+)": \(bus: (\w+), gain_db: ([-\d.]+), target: ([-\d.]+), '
                  r'looped: (\w+), files: \[([^\]]*)\], hash: "([0-9a-f]*)"\),\s*$')


def read_manifest(path):
    out = {}
    rate = None
    for line in open(path):
        m = re.match(r"\s*rate: (\d+),", line)
        if m:
            rate = int(m.group(1))
        m = LINE.match(line)
        if m:
            files = [f.strip().strip('"') for f in m.group(6).split(",") if f.strip()]
            out[m.group(1)] = dict(bus=m.group(2), gain_db=float(m.group(3)),
                                   target=float(m.group(4)), looped=m.group(5) == "true",
                                   files=files, hash=m.group(7))
    return rate, out


def stale(entries):
    """Names whose render no longer matches its family script."""
    from render_all import FAMILIES, entry_hash
    out = []
    for fam in FAMILIES:
        try:
            module = importlib.import_module(fam)
        except ModuleNotFoundError:
            continue
        for name, e in module.SOUNDS.items():
            if name in entries and entries[name]["hash"] != entry_hash(name, e, module):
                out.append(name)
            elif name not in entries:
                out.append(name + " (not rendered)")
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--sounds", default=os.path.join(ROOT, "assets", "sounds"))
    ap.add_argument("--table", default=os.path.join(ROOT, "target", "sound", "measure.txt"))
    a = ap.parse_args()
    path = os.path.join(a.sounds, "sounds.ron")
    if not os.path.exists(path):
        print("no recordings: every cue plays its placeholder")
        return 0
    rate, entries = read_manifest(path)
    errors, warnings, rows = [], [], [measure.HEADER]
    total = 0
    for name, e in sorted(entries.items()):
        lo, hi = WINDOWS[e["bus"]]
        if not lo <= e["target"] <= hi:
            errors.append(f"{name}: target {e['target']} outside the {e['bus']} window {lo}..{hi}")
        for f in e["files"]:
            p = os.path.join(a.sounds, f)
            if not os.path.isfile(p):
                errors.append(f"{name}: {f} missing")
                continue
            total += os.path.getsize(p)
            import soundfile as sf
            info = sf.info(p)
            if info.samplerate != rate:
                errors.append(f"{f}: {info.samplerate} Hz, not {rate}")
                continue
            x = kit.read(p)
            m = measure.measure(x, looped=e["looped"])
            rows.append(measure.row(f, m))
            want_ch = 2 if e["looped"] else 1
            if m["channels"] != want_ch:
                errors.append(f"{f}: {m['channels']} channels, a {'loop' if e['looped'] else 'one-shot'} has {want_ch}")
            if m["clipped"]:
                errors.append(f"{f}: {m['clipped']} samples at full scale")
            if m["dc"] > 0.002:
                errors.append(f"{f}: DC offset {m['dc']:.4f}")
            if m["peak_db"] < -40:
                errors.append(f"{f}: silent (peak {m['peak_db']:.1f} dBFS)")
            lo_s, hi_s = (8.0, 180.0) if e["looped"] else (0.02, 6.0)
            if not lo_s <= m["dur"] <= hi_s:
                errors.append(f"{f}: {m['dur']:.2f} s, outside {lo_s}..{hi_s}")
            ceiling = LOOP_CEILING if e["looped"] else CEILING[e["bus"]]
            if m["tp_db"] > ceiling:
                errors.append(f"{f}: true peak {m['tp_db']:.1f} dBTP over {ceiling}")
            if abs(m["lufs"] - e["target"]) > 1.5:
                errors.append(f"{f}: {m['lufs']:.1f} LUFS, made to {e['target']}")
            if e["looped"]:
                if m["seam_jump"] > 4 or m["seam_corr"] < 0.4:
                    errors.append(f"{f}: the seam shows (jump {m['seam_jump']:.1f}, "
                                  f"likeness {m['seam_corr']:.2f})")
            else:
                # (0.02: the codec rings a little before a sharp attack.)
                if m["start"] > 0.02 or m["end"] > 0.01:
                    errors.append(f"{f}: starts or ends off zero ({m['start']:.3f}, {m['end']:.3f})")
            if m["high"] > 0.45 and not e["looped"]:
                warnings.append(f"{f}: {m['high']:.0%} of its energy above 3 kHz: harsh?")
            if m["low"] > 0.6 and name not in LOW_OK:
                warnings.append(f"{f}: {m['low']:.0%} of its energy below 200 Hz: muddy?")
    try:
        for s in stale(entries):
            warnings.append(f"{s}: stale against its family script (re-run render_all.py)")
    except Exception as err:  # the families need numpy and scipy; the files do not
        warnings.append(f"could not check staleness: {err}")
    os.makedirs(os.path.dirname(a.table), exist_ok=True)
    with open(a.table, "w") as f:
        f.write("\n".join(rows) + "\n")
    print(f"{len(entries)} sounds, {sum(len(e['files']) for e in entries.values())} files, "
          f"{total / 1e6:.2f} MB; measurements in {os.path.relpath(a.table, ROOT)}")
    for w in warnings:
        print("warning:", w)
    for e in errors:
        print("FAIL:", e)
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
