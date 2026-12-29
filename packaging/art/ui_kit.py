"""Models and renders the buttons, panels, grooves and card slots.

    blender -b --factory-startup -P packaging/art/ui_kit.py -- [samples] [scale] [out dir] [names]

Then `python3 packaging/art/pack_ui.py <out dir>`. The game stretches each piece through
its middle only, so the ends and corners keep their shape (Ui::piece).
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
sys.dont_write_bytecode = True
import bpy

ARGS, sys.argv = sys.argv[sys.argv.index("--") + 1:], sys.argv[:sys.argv.index("--")]
import home_cards as hc
from cards_shapes import club
from home_cards import circle, dome, flatten, material, placed, puffed, rounded, slab, srgb

SAMPLES = int(ARGS[0]) if ARGS else 128
SCALE = float(ARGS[1]) if len(ARGS) > 1 else 1.0
OUT = Path(ARGS[2]) if len(ARGS) > 2 else hc.ROOT / "target/ui"
# name: picture size in pixels and how many sheet units wide it is
SIZES = {"gold": (256, 128, 256), "dark": (256, 128, 256), "panel": (256, 256, 256), "groove": (256, 128, 256),
         "knob": (128, 128, 128), **{f"slot-{k}": (250, 350, 250) for k in ("S", "H", "D", "C", "blank")}}
WANT = ARGS[3].split(",") if len(ARGS) > 3 else list(SIZES)


def box(w, h, inset, r):
    return rounded(150 - w / 2 + inset, 200 - h / 2 + inset, w - 2 * inset, h - 2 * inset, max(r - inset, 1), 24)


def frame(w, h, r, a, b, z0, z1, mat, bevel):
    slab([box(w, h, a, r), box(w, h, b, r)], z0, z1, mat, bevel, 5)


def build(name):
    gold = material("gold", srgb("#f0b95a"), 1.0, 0.20)
    if name == "gold":
        # a cast bar: a raised rim round a softly brushed, slightly domed face
        slab([box(248, 120, 0, 60)], -6, 4, material("rim", srgb("#eeb450"), 1.0, 0.22), 4.5, 8)
        slab([box(248, 120, 9, 60)], 0, 6, material("face", srgb("#f6c768"), 1.0, 0.36, grain=0.05), 5, 8)
    elif name in ("dark", "panel"):
        w, h, r = (248, 120, 60) if name == "dark" else (248, 248, 52)
        hc.LACQUER[0] = ("#22335f", "#131f44", "#0a1230")
        slab([box(w, h, 2, r)], -6, 0, hc.lacquer(0, "face", 170), 0.5, 2)
        frame(w, h, r, 0, 4.4, -6, 3.4, gold, 1.8)
        frame(w, h, r, 8.6, 9.6, -1, 0.9, gold, 0.4)
    elif name == "groove":
        slab([box(248, 120, 2, 60)], -14, -12, material("deep", srgb("#060b1c"), 0.0, 0.5), 0.2, 1)
        frame(248, 120, 60, 0, 6, -14, 2.4, gold, 2.2)
    elif name == "knob":
        dome(circle(150, 200, 54), 0, 20, material("pearl", srgb("#fff8ea"), 0.0, 0.25, 0.5))
        slab([circle(150, 200, 60), circle(150, 200, 53)[::-1]], -2, 7, gold, 3, 6)
    else:
        # a tray sunk into the cloth, its suit inlaid in the floor
        what = name[-1]
        slab([rounded(26, 26, 248, 348, 17), rounded(30, 30, 240, 340, 14)], -8, 2.6, gold, 1.3, 5)
        slab([rounded(34, 34, 232, 332, 11), rounded(35.2, 35.2, 229.6, 329.6, 10)], -8, -5, gold, 0.4, 2)
        if name != "slot-blank":
            polys = club() if what == "C" else flatten(re.search(rf"'{what}' => \"(M[^\"]+)\"", hc.ART).group(1))
            polys = placed(polys, 150 - 50, 200 - 50, 1.0)
            puffed(polys, -7, 8, material("inlay", srgb("#d9a441"), 1.0, 0.34))


if __name__ == "__main__":
    for name in WANT:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        build(name)
        hc.studio()
        w, h, units = SIZES[name]
        hc.shoot(OUT / f"{name}.png", round(w * SCALE), round(h * SCALE), units, SAMPLES)
