"""Packs the rendered cards into assets/cards.pack: for each picture its name length (u8),
name, JPEG length (u32, little-endian) and JPEG.

    python3 packaging/art/pack_cards.py <folder with the rendered PNGs>
"""
import io
import sys
from pathlib import Path

from PIL import Image

src, out = Path(sys.argv[1]), Path(__file__).resolve().parents[2] / "assets/cards.pack"
RANKS = ["A", *map(str, range(2, 11)), "J", "Q", "K"]
# rank first, then suit: the game's own card numbers run S, H, D, C
names = [f"{f}-{r}{s}" for f in ("classic", "small", "easy") for s in "SHDC" for r in RANKS]
names += [f"back-{b}" for b in ("midnight", "crimson", "emerald", "trio", "ember")]
pack = bytearray()
for name in names:
    card = Image.open(src / f"{name}.png").convert("RGBA")
    # laid on gold, so the edges stay gold (the game rounds the corners)
    flat = Image.alpha_composite(Image.new("RGBA", card.size, (196, 146, 60, 255)), card).convert("RGB")
    buf = io.BytesIO()
    flat.save(buf, "JPEG", quality=88, subsampling=0, optimize=True)
    pack += bytes([len(name)]) + name.encode() + len(buf.getvalue()).to_bytes(4, "little") + buf.getvalue()
out.write_bytes(pack)
print(len(names), "cards", len(pack), "bytes")
