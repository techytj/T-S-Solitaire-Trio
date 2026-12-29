"""Packs the rendered home cards for the game: one JPEG each, sharing one edge mask.

    python3 packaging/art/pack_home_cards.py <folder with the rendered PNGs>
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image

src, out = Path(sys.argv[1]), Path(__file__).resolve().parents[2] / "assets/home"
out.mkdir(parents=True, exist_ok=True)
for i, name in enumerate(("klondike", "pyramid", "tripeaks")):
    px = np.asarray(Image.open(src / f"{name}.png").convert("RGBA")).astype(np.float32)
    rgb, a = px[..., :3].copy(), px[..., 3]
    if i == 0:
        Image.fromarray(a.astype(np.uint8)).save(out / "edge.png", optimize=True)
    # carry the edge colours outwards, so the corners don't pick up black
    known = a > 200
    for _ in range(40):
        total, n = np.zeros_like(rgb), np.zeros(a.shape, np.float32)
        for axis, step in ((0, 1), (0, -1), (1, 1), (1, -1)):
            k = np.roll(known, step, axis)
            total += np.roll(rgb, step, axis) * k[..., None]
            n += k
        new = ~known & (n > 0)
        rgb[new] = total[new] / n[new][:, None]
        known |= new
    rgb[~known] = rgb[known].mean(0)
    Image.fromarray(rgb.clip(0, 255).astype(np.uint8)).save(out / f"{name}.jpg", quality=90, subsampling=0, optimize=True)
    print(name, (out / f"{name}.jpg").stat().st_size)
print("edge", (out / "edge.png").stat().st_size)
