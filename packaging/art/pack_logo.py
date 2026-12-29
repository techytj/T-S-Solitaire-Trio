"""Packs the rendered logo pictures: assets/logo for the game, assets/icons for the systems.

    python3 packaging/art/pack_logo.py <folder with the rendered PNGs>
"""
import base64
import io
import sys
from pathlib import Path

from PIL import Image

src, assets = Path(sys.argv[1]), Path(__file__).resolve().parents[2] / "assets"
logo, icons = assets / "logo", assets / "icons"
logo.mkdir(exist_ok=True)
pic = lambda name: Image.open(src / f"{name}.png").convert("RGBA")

# loading-screen cards: laid on gold, so their edges stay gold (the game cuts the corners
# with the home cards' edge mask)
for name in ("klondike", "pyramid", "tripeaks"):
    card = pic(name)
    under = Image.new("RGBA", card.size, (196, 146, 60, 255))
    Image.alpha_composite(under, card).convert("RGB").save(logo / f"{name}.jpg", quality=92, subsampling=0, optimize=True)
for name in ("mark", "lockup"):
    pic(name).save(logo / f"{name}.png", optimize=True)

big, small = pic("icon"), pic("icon-small")
size = {n: (small if n <= 48 else big).resize((n, n), Image.LANCZOS) for n in (16, 24, 32, 48, 64, 128, 256, 512)}
for n, im in size.items():
    if n != 24:
        im.save(icons / f"{n}x{n}.png", optimize=True)
size[256].save(icons / "icon.ico", sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)], append_images=[size[n] for n in (16, 24, 32, 48, 64, 128)])
# places that want an SVG (Linux menus, the browser tab) get the same picture in one
buf = io.BytesIO()
size[256].save(buf, "PNG", optimize=True)
data = base64.b64encode(buf.getvalue()).decode()
(icons / "tstrio.svg").write_text(f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 256 256" width="256" height="256"><image width="256" height="256" xlink:href="data:image/png;base64,{data}"/></svg>\n')
for p in sorted([*logo.iterdir(), *icons.iterdir()]):
    print(p.relative_to(assets), p.stat().st_size)
