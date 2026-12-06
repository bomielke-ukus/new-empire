"""What the family scripts share: the import of the kit, the small
outdoor space every world sound sits in, and the entry shape."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

import numpy as np  # noqa: E402,F401
import kit  # noqa: E402,F401
from kit import SR  # noqa: E402,F401

_IRS = {}


def outdoor(x, wet=0.12, rt60=0.35):
    """A village square in the open: a short, bright space, mono."""
    key = ("out", rt60)
    if key not in _IRS:
        _IRS[key] = kit.impulse(rt60, kit.rng(7001), pre=0.012, early=6, damp=7000,
                                stereo=False, er_gain=0.6)
    return kit.reverb(x, _IRS[key], wet)


def hall(x, wet=0.25, rt60=1.6):
    """A temple's stone hall, mono: for the chant and the fanfares' tails."""
    key = ("hall", rt60)
    if key not in _IRS:
        _IRS[key] = kit.impulse(rt60, kit.rng(7002), pre=0.02, early=10, damp=5000,
                                stereo=False)
    return kit.reverb(x, _IRS[key], wet)


def entry(fn, variants, bus, target, kind="oneshot", ceiling=-1.0, note=""):
    """A sound the family renders: `fn(variant, rng)` makes one variation;
    `target` is its loudness in LUFS (active loudness for a one-shot,
    integrated for a loop)."""
    return dict(fn=fn, variants=variants, bus=bus, target=target, kind=kind,
                ceiling=ceiling, note=note)


def norm(x):
    return x / (np.max(np.abs(x)) + 1e-12)
