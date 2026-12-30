"""Packs the rendered prizes into assets/grand: a JPEG each, with its see-through mask apart.

    python3 packaging/art/pack_grand.py <folder with the rendered PNGs>
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

src, out = Path(sys.argv[1]), Path(__file__).resolve().parents[2] / "assets/grand"
out.mkdir(exist_ok=True)
for name in ("day", "event"):
    im = Image.open(src / f"{name}.png").convert("RGBA").resize((512, 512), Image.LANCZOS)
    # its own colours spread outwards under the edge, so no dark line shows round it
    px = np.asarray(im, dtype=np.float32) / 255
    rgb, a = px[..., :3] * px[..., 3:], px[..., 3]
    flat = np.full(rgb.shape, (0.77, 0.57, 0.24), dtype=np.float32)
    blur = lambda v, r: np.asarray(Image.fromarray((v * 255).round().astype(np.uint8)).filter(ImageFilter.GaussianBlur(r)), dtype=np.float32) / 255
    for r in (16, 8, 4, 2):
        w = blur(a, r)
        soft = np.stack([blur(rgb[..., c], r) for c in range(3)], -1) / np.maximum(w, 1e-4)[..., None]
        flat = np.where((w > 0.02)[..., None], soft, flat)
    flat = np.where((a > 0.02)[..., None], px[..., :3], flat)
    flat = Image.fromarray((flat.clip(0, 1) * 255).round().astype(np.uint8))
    flat.save(out / f"{name}.jpg", quality=92, subsampling=0, optimize=True)
    im.getchannel("A").save(out / f"{name}-mask.png", optimize=True)
for p in sorted(out.iterdir()):
    print(p.name, p.stat().st_size)
