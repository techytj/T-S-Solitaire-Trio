#!/usr/bin/env python3
"""Cuts and tunes the instrument recordings: `trim.py <folder>`, holding
harp-<note>.wav (KSHarp_<note>_mf1) and vibes-<note>.wav (Vibes_soft_<note>_v2_rr1_Main).
Source: Versilian Community Sample Library (github.com/sgossner/VCSL), CC0.
Writes mono 16-bit .pcm files named by MIDI note next to this script; each starts
right at the note and is retuned to A = 440 Hz."""
import array, math, os, sys, wave
SRC, OUT, R = sys.argv[1], os.path.dirname(os.path.abspath(__file__)), 44100
STEP = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}
LEN = {"harp": 1.5, "vibes": 1.7}

def pitch(x, want):
    """The real frequency near `want`: the strongest peak of a fine Fourier scan."""
    seg = x[int(0.08 * R):int(0.68 * R)]
    n = len(seg)
    seg = [v * (0.5 - 0.5 * math.cos(2 * math.pi * i / n)) for i, v in enumerate(seg)]
    def power(f):
        c = 2 * math.cos(2 * math.pi * f / R); a = b = 0.0
        for v in seg:
            a, b = v + c * a - b, a
        return a * a + b * b - c * a * b
    best = 0.0
    for span, steps in ((60, 24), (6, 12), (1, 10)):
        best = max((best + span * (k / steps * 2 - 1) for k in range(steps + 1)), key=lambda c: power(want * 2 ** (c / 1200)))
    return best

for f in sorted(os.listdir(SRC)):
    if not f.endswith(".wav"):
        continue
    kind, name = f[:-4].split("-")
    # (the vibraphone's files are named an octave below how they sound)
    midi = STEP[name[0]] + 12 * (int(name[1]) + (2 if kind == "vibes" else 1))
    w = wave.open(f"{SRC}/{f}")
    a = array.array("h", w.readframes(int(3 * R)))
    l, r = a[0::2], a[1::2]
    m = [(p + q) / 2 for p, q in zip(l, r)]
    pk = max(map(abs, m)); on = next(i for i, v in enumerate(m) if abs(v) > pk * 0.04)
    cents = pitch(m[on:], 440 * 2 ** ((midi - 69) / 12))
    k = 2 ** (-cents / 1200)
    start = max(0, on - 90); n = int(LEN[kind] * R)
    out = array.array("h")
    for i in range(n):
        p = start + i * k; j = int(p); t = p - j
        if j + 2 >= len(m):
            break
        y0, y1, y2, y3 = m[max(j - 1, 0)], m[j], m[j + 1], m[j + 2]
        v = y1 + 0.5 * t * (y2 - y0 + t * (2 * y0 - 5 * y1 + 4 * y2 - y3 + t * (3 * (y1 - y2) + y3 - y0)))
        fade = min(1.0, i / 90) * min(1.0, (n - 1 - i) / (0.7 * R)) ** 1.6
        out.append(int(max(-32767, min(32767, v * fade * 26000 / pk))))
    open(f"{OUT}/{kind}-{midi}.pcm", "wb").write(out.tobytes())
    side = max(abs(p - q) / 2 for p, q in zip(l, r))
    print(f"{f:15} midi {midi} off by {cents:+6.1f} cents, onset {on / R:.3f}s, peak {pk:6.0f}, side {side:6.0f}, {len(out) / R:.2f}s")
