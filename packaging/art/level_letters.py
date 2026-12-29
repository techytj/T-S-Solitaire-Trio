"""Draws the letters of the level plates (assets/home/letters.png): "LEV0123456789" side by
side in the game's own font, as a mask. Prints their widths for LETTERS in src/art.rs.

    python3 packaging/art/level_letters.py
"""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[2]
SIZE, HEIGHT = 80, 64      # font size; the strip is a little taller than a capital (56)
font = ImageFont.truetype(str(next((ROOT / "assets/fonts").glob("*SemiBold*.ttf"))), SIZE)
cap = -font.getbbox("L", anchor="ls")[1]
widths = [round(font.getlength(c)) for c in "LEV0123456789"]
strip = Image.new("L", (sum(widths), HEIGHT))
x = 0
for c, w in zip("LEV0123456789", widths):
    cell = Image.new("L", (w, HEIGHT))
    ImageDraw.Draw(cell).text((0, (HEIGHT + cap) / 2), c, fill=255, font=font, anchor="ls")
    strip.paste(cell, (x, 0))
    x += w
strip.save(ROOT / "assets/home/letters.png", optimize=True)
print("cap height", cap, "widths", widths, "space", round(font.getlength(" ")), (ROOT / "assets/home/letters.png").stat().st_size, "bytes")
