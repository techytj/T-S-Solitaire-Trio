"""Lays the rendered buttons, panels and slots out on one sheet, assets/ui.png, adding
their soft shadows. The places are the ones in src/ui.rs (`Piece`).

    python3 packaging/art/pack_ui.py <folder with the rendered PNGs>
"""
import sys
from pathlib import Path

from PIL import Image, ImageEnhance, ImageFilter

src, out = Path(sys.argv[1]), Path(__file__).resolve().parents[2] / "assets/ui.png"
M = 24                                                   # room for the shadow
sheet = Image.new("RGBA", (1024, 948))
pic = lambda name: Image.open(src / f"{name}.png").convert("RGBA")


def lit(im, by):
    rgb = ImageEnhance.Brightness(im.convert("RGB")).enhance(by)
    rgb.putalpha(im.getchannel("A"))
    return rgb


def shaded(im):
    big = Image.new("RGBA", (im.width + 2 * M, im.height + 2 * M))
    shade = Image.new("L", big.size)
    shade.paste(im.getchannel("A").point(lambda a: a * 0.50), (M, M + 7))
    dark = Image.new("RGBA", big.size, (0, 0, 0, 255))
    dark.putalpha(shade.filter(ImageFilter.GaussianBlur(7)))
    big.paste(im, (M, M))
    return Image.alpha_composite(dark, big)


gold, dark = pic("gold"), pic("dark")
sheet.paste(shaded(gold), (0, 0))
sheet.paste(shaded(lit(gold, 1.10)), (306, 0))
sheet.paste(shaded(dark), (612, 0))
sheet.paste(shaded(lit(dark, 1.45)), (0, 178))
sheet.paste(pic("groove"), (306, 178))
sheet.paste(shaded(pic("knob").resize((96, 96), Image.LANCZOS)), (612, 178))
sheet.paste(shaded(pic("panel")), (0, 356))
for i, k in enumerate(("S", "H", "D", "C", "blank")):
    tray = pic(f"slot-{k}")
    # the sunken floor, darkest under the top edge; the gold is kept quiet so it stays table
    floor = Image.new("RGBA", tray.size)
    px = floor.load()
    for y in range(tray.height):
        for x in range(6, 244):
            if 6 <= y < 344:
                px[x, y] = (0, 0, 0, int(105 * (1 - y / 350) + 34))
    tray.putalpha(tray.getchannel("A").point(lambda a: int(a * 0.62)))
    tray = Image.alpha_composite(floor, tray).resize((200, 280), Image.LANCZOS)
    sheet.paste(tray, (i * 204, 664))
sheet.save(out, optimize=True)
print(out, sheet.size, out.stat().st_size)
