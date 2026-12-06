"""Spectrogram sheets of the rendered sounds, one PNG per family, to look
at in place of listening (docs/sound/recordings.md, "Checks").

    /usr/bin/python3.13 tools/sound/spectrograms.py [OUT_DIR]
"""
import glob
import importlib
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "families"))

import measure  # noqa: E402
from render_all import FAMILIES  # noqa: E402


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "target", "sound", "spectrograms")
    os.makedirs(out, exist_ok=True)
    sounds = os.path.join(ROOT, "assets", "sounds")
    extras = os.path.join(ROOT, "target", "sound", "extras")
    for fam in FAMILIES:
        try:
            m = importlib.import_module(fam)
        except ModuleNotFoundError:
            continue
        paths = []
        for base, table in ((sounds, m.SOUNDS), (extras, getattr(m, "EXTRAS", {}))):
            for name in table:
                paths += sorted(glob.glob(os.path.join(base, name, "*.ogg")))
        if not paths:
            continue
        # One variation of each sound on a sheet is plenty to read shapes; a
        # second sheet has them all.
        firsts = [p for p in paths if p.endswith("_0.ogg")]
        measure.spectrogram(firsts, os.path.join(out, f"{fam}.png"), fam)
        print(os.path.join(out, f"{fam}.png"))


if __name__ == "__main__":
    main()
