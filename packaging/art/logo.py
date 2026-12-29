"""Renders the logo pictures from the same 3D models as the home cards: the three emblem
cards of the loading screen, the T&S lettering, the header logo and the app icon.

    blender -b --factory-startup -P packaging/art/logo.py -- [samples] [scale] [out dir] [names]

names: any of klondike pyramid tripeaks mark lockup icon icon-small, joined with commas.
Then `python3 packaging/art/pack_logo.py <out dir>`. Units as in home_cards.py.
"""
import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
sys.dont_write_bytecode = True
import bpy
from mathutils import Matrix

ARGS, sys.argv = sys.argv[sys.argv.index("--") + 1:], sys.argv[:sys.argv.index("--")]
import home_cards as hc
from home_cards import (BOTTOM, SPADE, circle, dome, flatten, foil, lacquer, material, merged, octagon, placed, puffed,
                        rounded, slab, softened, srgb, wire)

SAMPLES = int(ARGS[0]) if ARGS else 160
SCALE = float(ARGS[1]) if len(ARGS) > 1 else 1.0
OUT = Path(ARGS[2]) if len(ARGS) > 2 else hc.ROOT / "target/logo"
WANT = ARGS[3].split(",") if len(ARGS) > 3 else [*hc.NAMES, "mark", "lockup", "icon", "icon-small"]
TS = hc.NAME_PATHS[3][0]      # 214 wide, capitals 72 high
FLOOR = -22


def emblem(k):
    """A home card with only its emblem, drawn large enough to read on an icon."""
    glow = [140, 110, 150][k]
    gold = material("gold", srgb("#f0b95a"), 1.0, 0.20, grain=0.06)
    old = material("old", srgb("#c08a3a"), 1.0, 0.34)
    bright, satin = foil("bright", 0.17), foil("satin", 0.28)
    face, deep = lacquer(k, "face", glow), lacquer(k, "deep", glow)
    dark = material("dark", srgb(["#0a1a4a", "#3d0a14", "#0a4636"][k]), 0.0, 0.5, 0.22)
    slab([rounded(1, 7, 298, 392, 20), rounded(12, 14, 276, 370, 12)], -46, -8, old, 3.0, 5)
    slab([rounded(4, 4, 292, BOTTOM - 8, 17), octagon(23, 34, BOTTOM)], FLOOR - 4, 0, face, 0.8)
    slab([rounded(1, 1, 298, BOTTOM - 1, 20), rounded(13, 13, 274, BOTTOM - 25, 10)], -14, 6, gold, 4.0, 6)
    slab([octagon(20, 35, BOTTOM), octagon(28, 32.5, BOTTOM)], FLOOR, 3.4, gold, 2.2, 5)
    slab([octagon(21, 34, BOTTOM)], FLOOR - 6, FLOOR, deep, 0.2, 1)

    def card(x, y, w, h, z, solid):
        slab([rounded(x, y, w, h, 5, 8)], z, z + 4, bright if solid else gold, 1.2, 4)
        if not solid:
            slab([rounded(x + 3.4, y + 3.4, w - 6.8, h - 6.8, 2.6, 6)], z + 3, z + 4.6, dark, 0.2, 1)

    if k == 0:
        puffed(placed(flatten(SPADE), 150 - 78, 52, 1.56), FLOOR, 26, bright)
        for c in range(4):
            for r in range(c + 1):
                card(55 + c * 49, 232 + r * 21, 43, 60, FLOOR + 1 + r * 4, r == c)
    elif k == 1:
        dome(circle(150, 84, 35), FLOOR, 22, satin)
        for r in range(4):
            for c in range(r + 1):
                card(150 - (r + 1) * 26 + c * 52 + 2, 132 + r * 53, 48, 63, FLOOR + 1 + r * 5, r == 3)
    else:
        moon = [((x - 202) * 1.35 + 212, (y - 94) * 1.35 + 94) for x, y in hc.MOON()]
        puffed(softened([moon], 1.5), FLOOR, 11, satin)
        X = Y = lambda v: v
        for x, top, half, z, h in ((88, 196, 56, 0, 14), (212, 196, 56, 0, 14), (150, 122, 84, 8, 22)):
            hc.peak(X, Y, x, top, half, 288, FLOOR + z, h, dark, gold, bright)
            wire([(x - half, 288, FLOOR + z + 2), (x, top, FLOOR + z + 2 + h * 0.35), (x + half, 288, FLOOR + z + 2)], 2.6, gold)
        for c in range(5):
            card(48 + c * 41.5, 296, 37, 52, FLOOR + 16, True)


def put(make, x, y, z, turn, size):
    """Builds something round the sheet's middle, then moves, turns and scales it."""
    old = set(bpy.data.objects)
    make()
    m = Matrix.Translation(hc.P(x, y, z)) @ Matrix.Rotation(math.radians(turn), 4, "Z") @ Matrix.Scale(size, 4)
    for ob in set(bpy.data.objects) - old:
        ob.matrix_world = m @ ob.matrix_basis


def fan(x, y, size, spread, z=0):
    """Klondike left, TriPeaks right, Pyramid in front."""
    lift = 46 * size
    put(lambda: emblem(0), x - spread, y + 14 * size, z + lift, 15, size)
    put(lambda: emblem(2), x + spread, y + 14 * size, z + lift + 8 * size, -15, size)
    put(lambda: emblem(1), x, y - 8 * size, z + lift + 62 * size, 0, size)


def letters(x, y, size, z, depth):
    """T&S, its left edge at x and its baseline at y: a solid base with a rounded top."""
    puffed(softened(merged(placed(flatten(TS), x, y, size)), 0.5 * size), z + depth - 0.6, 6.5 * size, foil("rounded", 0.2))
    slab(softened(merged(placed(flatten(TS), x, y, size)), 0.12 * size), z, z + depth, foil("letters", 0.18), 0.9 * size, 5, True)


def plinth():
    """The icon's square: green lacquer in a gold rim (sheet x 0-300, y 50-350)."""
    gold = material("rim", srgb("#f0b95a"), 1.0, 0.20, grain=0.06)
    slab([rounded(3, 53, 294, 294, 64, 24), rounded(11, 61, 278, 278, 56, 24)], -12, 5, gold, 3.4, 6)
    slab([rounded(5, 55, 290, 290, 62, 24)], -14, -4, lacquer(2, "field", 150), 0.4, 2)


def words(text, x, y, size, spacing):
    """A line in the game's own font, pearl white."""
    cu = bpy.data.curves.new("words", "FONT")
    cu.body, cu.size, cu.space_character = text, size / 100, spacing
    cu.font = bpy.data.fonts.load(str(hc.ROOT / "assets/fonts/ReadexPro-SemiBold.ttf"))
    cu.extrude, cu.bevel_depth = 0.02, 0.003
    ob = hc.add(cu, material("pearl", srgb("#f6f1e4"), 0.0, 0.35, 0.3), 4)
    ob.location.x, ob.location.y = hc.P(x, y)[:2]
    bpy.context.view_layer.update()
    return ob.dimensions.x * 100


for name in WANT:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    if name in hc.NAMES:
        emblem(hc.NAMES.index(name))
        size, units = (300, 400), 300
    elif name == "mark":
        letters(150 - 107, 236, 1.0, 0, 9)
        size, units = (856, 320), 214 * 1.06
    elif name == "lockup":
        fan(-22, 201, 0.37, 45)
        letters(106, 212, 1.2, 0, 10)
        words("SOLITAIRE TRIO", 108, 262, 38, 1.16)
        size, units = (870, 278), 580
    elif name == "icon":
        plinth()
        fan(150, 153, 0.36, 56)
        letters(150 - 107 * 0.64, 311, 0.64, -2, 10)
        size, units = (1024, 1024), 300
    else:
        plinth()
        fan(150, 199, 0.425, 48)
        size, units = (512, 512), 300
    hc.studio()
    hc.shoot(OUT / f"{name}.png", round(size[0] * SCALE), round(size[1] * SCALE), units, SAMPLES)
