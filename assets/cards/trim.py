#!/usr/bin/env python3
"""Cuts the card recordings to size: `trim.py <folder of 44.1 kHz stereo WAVs>`.
Source: "Casino Audio" by Kenney (kenney.nl), CC0. Writes raw 16-bit stereo .pcm
files next to this script. Each starts right at the sound, so nothing lags."""
import array, os, sys, wave
SRC, OUT, R = sys.argv[1], os.path.dirname(os.path.abspath(__file__)), 44100
LEAD = {"place": 0.022, "slide": 0.012}   # how much is kept before the loudest moment
for f in sorted(os.listdir(SRC)):
    n = f[:-4]
    if n.startswith("cards-pack-open") or n in ("card-shuffle", "card-fan-2"):
        continue
    w = wave.open(f"{SRC}/{f}")
    a = array.array("h", w.readframes(w.getnframes()))
    # a gentle low cut takes the microphone rumble out
    ch = []
    for c in (0, 1):
        x1 = y1 = 0.0
        o = []
        for v in a[c::2]:
            y1 = 0.990 * (y1 + v - x1); x1 = v; o.append(y1)
        ch.append(o)
    m = [max(abs(l), abs(r)) for l, r in zip(*ch)]
    pk = max(m); at = m.index(pk)
    on = next(i for i, v in enumerate(m) if v > pk * 0.05)
    lead = next((s for k, s in LEAD.items() if k in n), None)
    start = max(0, on - 130 if lead is None else max(on - 130, at - int(lead * R)))
    end = min(len(m), max(i for i, v in enumerate(m) if v > pk * 0.03) + int(0.05 * R))
    if lead is not None:
        end = min(end, at + int(0.17 * R))
    k, N, fi, fo = 29000 / pk, end - start, int(0.003 * R), int(0.045 * R)
    out = array.array("h")
    for i in range(N):
        g = k * min(1, i / fi) * min(1, (N - 1 - i) / fo)
        out.extend((int(ch[0][start + i] * g), int(ch[1][start + i] * g)))
    open(f"{OUT}/{n}.pcm", "wb").write(out.tobytes())
    print(f"{n:24} {N / R * 1000:4.0f} ms, loudest at {(at - start) / R * 1000:3.0f} ms")
