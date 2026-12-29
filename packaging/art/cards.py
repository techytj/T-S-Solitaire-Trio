"""Models and renders the playing cards: gold-rimmed enamel suits and numbers on ivory
stock, court cards with sculpted gold emblems in lacquer, and the five backs.

    blender -b --factory-startup -P packaging/art/cards.py -- [samples] [width] [out dir] [names]

names: classic-7H, small-KS, easy-10D, back-midnight ..., joined with commas (default: all).
Sizes below are the game's own card units (250 x 350, y down).
"""
import math
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
sys.dont_write_bytecode = True
import bpy
from mathutils import Matrix

ARGS, sys.argv = sys.argv[sys.argv.index("--") + 1:], sys.argv[:sys.argv.index("--")]
import home_cards as hc
from cards_shapes import club
from home_cards import circle, dome, flatten, foil, material, placed, puffed, slab, srgb, wire

SAMPLES = int(ARGS[0]) if ARGS else 64
WIDTH = int(ARGS[1]) if len(ARGS) > 1 else 500
OUT = Path(ARGS[2]) if len(ARGS) > 2 else hc.ROOT / "target/cards"
RANKS = ["A", *map(str, range(2, 11)), "J", "Q", "K"]
BACKS = {"midnight": ("#2f55b0", "#14254f", "#070d24"), "crimson": ("#d8283f", "#8a1226", "#40050f"),
         "emerald": ("#1fa06c", "#0c5a3b", "#032618"), "trio": ("#7a4fe0", "#33308c", "#0b4a63"),
         "ember": ("#e87a2c", "#a04312", "#4a1506")}
ALL = [f"{f}-{r}{s}" for f in ("classic", "small", "easy") for s in "SHDC" for r in RANKS] + [f"back-{b}" for b in BACKS]
WANT = ARGS[3].split(",") if len(ARGS) > 3 else ALL
SUIT = {s: flatten(re.search(rf"'{s}' => \"(M[^\"]+)\"", hc.ART).group(1)) for s in "SHD"}
SUIT["C"] = club()
T = 25                       # card units to sheet units: both are centred on the picture
box = lambda x, y, w, h, r, n=14: hc.rounded(x + T, y + T, w, h, r, n)
ring = lambda x, y, r, n=96: circle(x + T, y + T, r, n)


def turned(make):
    """Builds something, and the same thing again turned half round."""
    make()
    old = set(bpy.data.objects)
    make()
    for ob in set(bpy.data.objects) - old:
        ob.matrix_world = Matrix.Rotation(math.pi, 4, "Z") @ ob.matrix_basis


class Kit:
    """The materials of one card."""
    def __init__(self, red):
        self.ivory = material("ivory", srgb("#fffcf5"), 0.0, 0.6, 0.05)
        self.edge = material("edge", srgb("#e9dfc8"), 0.0, 0.5)
        self.gold = material("gold", srgb("#f0b95a"), 1.0, 0.20)
        self.bright = foil("bright", 0.17)
        ink = "#c20a24" if red else "#0b0e18"
        self.ink = material("ink", srgb(ink), 0.0, 0.22, 0.55)
        self.gem = material("gem", srgb("#1f55e0" if red else "#e0152f"), 0.0, 0.15, 0.8)


def suit(kit, s, x, y, size, rim=True, mat=None, turn=False):
    """A cushion of enamel in a fine gold setting, centred on (x, y)."""
    k = size / 100
    def make():
        polys = placed(SUIT[s], x + T - size / 2, y + T - size / 2, k)
        if turn:
            polys = [[(2 * (x + T) - a, 2 * (y + T) - b) for a, b in p] for p in polys]
        if rim:
            slab(polys, -0.5, 1.4, kit.gold, 0.9, 3, True)
        puffed(polys, 1.0 if rim else 0, max(3.2, size * 0.13), mat or kit.ink)
    make()


def text(label, x, y, size, mat, depth=1.8, space=1.0, bold=False):
    """A number, its middle at x and its baseline at y."""
    cu = bpy.data.curves.new("text", "FONT")
    cu.body, cu.size, cu.align_x, cu.space_character = label, size / 100 * 1.36, "CENTER", space
    cu.font = bpy.data.fonts.load(str(hc.ROOT / "assets/fonts/ReadexPro-SemiBold.ttf"), check_existing=True)
    cu.extrude, cu.bevel_depth, cu.bevel_resolution = depth / 200, 0.9 / 100, 3
    cu.offset = 0.004 if bold else 0.0
    ob = hc.add(cu, mat, 1.2)
    ob.location.x, ob.location.y = hc.P(x + T, y + T)[:2]
    return ob


def stock(kit):
    slab([box(2.2, 2.2, 245.6, 345.6, 15.8)], -5, 0, kit.ivory, 0.6, 3)
    # gilded edges: they also part the cards of an overlapping column
    slab([box(0.6, 0.6, 248.8, 348.8, 17.4), box(3, 3, 244, 344, 15)], -5, 0.7, kit.gold, 0.7, 4)


def window(kit, red, x, y, w, h, r=10):
    """A sunken lacquer panel in a gold frame."""
    lo, mid, hi = ("#2c040b", "#720f20", "#b42338") if red else ("#050a20", "#11245f", "#2b51b4")
    hc.LACQUER[0] = (hi, mid, lo)
    slab([box(x, y, w, h, r)], -1, 0.6, hc.lacquer(0, "panel", 200), 0.2, 1)
    slab([box(x - 3, y - 3, w + 6, h + 6, r + 3), box(x + 1.5, y + 1.5, w - 3, h - 3, r - 1.5)], -0.5, 4.2, kit.gold, 1.7, 5)
    slab([box(x + 7, y + 7, w - 14, h - 14, r - 4), box(x + 8.4, y + 8.4, w - 16.8, h - 16.8, r - 5)], 0, 1.8, kit.gold, 0.5, 2)


def crest(kit, r, x, y, k):
    """Crown, tiara or feathered cap in cast gold; drawn round (125, 75)."""
    at = lambda polys: [[((a - 125) * k + x + T, (b - 75) * k + y + T) for a, b in p] for p in polys]
    if r == "J":
        y, k = y + 3 * k, k * 0.8          # the fleur-de-lis is the tallest of the three
    P2 = lambda a, b, rad: ring((a - 125) * k + x, (b - 75) * k + y, rad * k, 40)
    cast = lambda d, h=9: puffed(at(flatten(d)), 0.5, h * k, kit.bright)
    if r == "K":
        cast("M84 90l8-36 19 22 14-32 14 32 19-22 8 36z", 10)
        slab(at([hc.rounded(84, 89, 82, 12, 4)]), 0.5, 7 * k, kit.gold, 2 * k, 4)
        for a, b, q in ((92, 51, 5), (125, 40, 6.5), (158, 51, 5)):
            dome(P2(a, b, q), 1, q * 1.1 * k, kit.bright, 12)
        for a, q in ((100, 3.4), (125, 4.6), (150, 3.4)):
            dome(P2(a, 95, q), 6 * k, 3.4 * k, kit.gem, 10)
    elif r == "Q":
        cast("M84 98q2-28 12-44 4 14 13 18 6-18 16-30 10 12 16 30 9-4 13-18 10 16 12 44-41-12-82 0z", 10)
        for a, b, q in ((96, 50, 4), (125, 36, 5.5), (154, 50, 4)):
            dome(P2(a, b, q), 1, q * 1.1 * k, material("pearl", srgb("#fff6e6"), 0.0, 0.2, 0.6), 12)
        dome(P2(125, 73, 7), 6 * k, 7 * k, kit.gem, 14)
        for a, b in ((103, 82), (147, 82)):
            dome(P2(a, b, 3.6), 5 * k, 4 * k, kit.gem, 10)
    else:
        # a fleur-de-lis
        cast("M125 28c13 15 19 25 19 36 0 10-5 18-9 28h-20c-4-10-9-18-9-28 0-11 6-21 19-36z", 10)
        side = flatten("M112 92c-2-14-7-27-18-31-8-3-15 2-14 10 1 5 6 7 10 4 1 6-3 11-10 11-10 0-16-9-14-19 2-13 14-20 27-16 14 4 22 20 23 41z")
        for polys in (side, [[(250 - a, b) for a, b in reversed(p)] for p in side]):
            puffed(at(polys), 0.5, 8 * k, kit.bright)
        cast("M114 101h22c0 8-4 14-11 21-7-7-11-13-11-21z", 6)
        slab(at([hc.rounded(97, 90, 56, 11, 4)]), 0.5, 8 * k, kit.gold, 2 * k, 4)
        for a, q in ((108, 2.6), (125, 3.8), (142, 2.6)):
            dome(P2(a, 95.5, q), 7 * k, 3.2 * k, kit.gem, 10)


COLS, Y0, Y1 = (78, 125, 172), 66, 284
L, C, R = 0, 1, 2
PIPS = {2: [(C, 0), (C, 1)], 3: [(C, 0), (C, .5), (C, 1)], 4: [(L, 0), (R, 0), (L, 1), (R, 1)]}
PIPS[5] = PIPS[4] + [(C, .5)]
PIPS[6] = PIPS[4] + [(L, .5), (R, .5)]
PIPS[7] = PIPS[6] + [(C, .25)]
PIPS[8] = PIPS[7] + [(C, .75)]
NINE = PIPS[4] + [(c, t) for c in (L, R) for t in (1 / 3, 2 / 3)]
PIPS[9], PIPS[10] = NINE + [(C, .5)], NINE + [(C, 1 / 6), (C, 5 / 6)]


def classic(kit, r, s, red):
    ten = r == "10"
    def corner():
        text(r, 26, 58, 38 if ten else 46, kit.ink, space=0.86 if ten else 1)
        suit(kit, s, 25, 82, 27, False)
    turned(corner)
    if r == "A":
        for q, z, w in ((82, 3.4, 3.4), (74, 1.8, 1.2)):
            slab([ring(125, 175, q), ring(125, 175, q - w)[::-1]], -0.5, z, kit.gold, w * 0.4, 4)
        for i in range(48):
            a = i * math.tau / 48
            dome(ring(125 + 68 * math.cos(a), 175 + 68 * math.sin(a), 1.5, 12), 0, 1.6, kit.bright, 5)
        for i in range(4):
            a = i * math.tau / 4
            dome(ring(125 + 80.4 * math.cos(a), 175 + 80.4 * math.sin(a), 5, 32), 1, 5, kit.gem, 10)
        suit(kit, s, 125, 175, 108 if s == "S" else 96)
    elif r in "JQK":
        window(kit, red, 47, 36, 156, 278)
        def half():
            crest(kit, r, 125, 88, 1.12)
            suit(kit, s, 125, 144, 38, mat=kit.bright)
        turned(half)
        slab([box(62, 173.8, 126, 2.4, 1.2)], 0.4, 2.6, kit.gold, 0.8, 3)
        dome(ring(125, 175, 6, 40), 1, 6, kit.gem, 12)
    else:
        n = int(r)
        for c, t in PIPS[n]:
            suit(kit, s, COLS[c], Y0 + (Y1 - Y0) * t, 46 if n >= 9 else 52, turn=t > 0.5)


def small(kit, r, s, red):
    """Phones: one big number, and one big suit or emblem below."""
    ten = r == "10"
    text(r, 78 if ten else 62, 104, 112 if ten else 122, kit.ink, 3, 0.86 if ten else 1, True)
    suit(kit, s, 197, 66, 68, False)
    if r in "JQK":
        window(kit, red, 40, 134, 170, 184, 12)
        crest(kit, r, 125, 194, 1.45)
        suit(kit, s, 125, 270, 62, mat=kit.bright)
    else:
        suit(kit, s, 125, 230, 152)


def easy(kit, r, s, red):
    """Large, easy-read cards: strong plain shapes first, polish second."""
    ten = r == "10"
    text(r, 78 if ten else 62, 106, 120 if ten else 130, kit.ink, 3, 0.86 if ten else 1, True)
    suit(kit, s, 197, 62, 88, False)
    if r in "JQK":
        window(kit, red, 40, 138, 170, 182, 12)
        suit(kit, s, 125, 229, 126, mat=kit.bright)
    else:
        suit(kit, s, 125, 230, 172, False)


def back(kit, key):
    stock(kit)
    hc.LACQUER[0] = BACKS[key]
    slab([box(13, 13, 224, 324, 10)], -1, 0.6, hc.lacquer(0, "panel", 200), 0.2, 1)
    slab([box(10, 10, 230, 330, 13), box(14.5, 14.5, 221, 321, 8.5)], -0.5, 4.2, kit.gold, 1.7, 5)
    slab([box(21, 21, 208, 308, 5), box(22.6, 22.6, 204.8, 304.8, 4)], 0, 2, kit.gold, 0.6, 2)
    # a trellis of fine wire, stopping at the inner frame and round the medallion
    x0, x1, y0, y1, step = 24, 226, 24, 326, 25.25
    for sgn in (1, -1):
        for i in range(-14, 22):
            c = i * step
            pts = []
            for j in range(0, 809):
                x = x0 + j * 0.25
                y = (y0 + c + (x - x0)) if sgn > 0 else (y1 - c - (x - x0))
                if y0 <= y <= y1 and math.hypot(x - 125, y - 175) > 60:
                    if pts and x - pts[-1][0] > 1:
                        if len(pts) > 4:
                            wire([(pts[0][0] + T, pts[0][1] + T, 0.8), (pts[-1][0] + T, pts[-1][1] + T, 0.8)], 0.42, kit.gold)
                        pts = []
                    pts.append((x, y))
            if len(pts) > 4:
                wire([(pts[0][0] + T, pts[0][1] + T, 0.8), (pts[-1][0] + T, pts[-1][1] + T, 0.8)], 0.42, kit.gold)
    for q, z, w in ((58, 5, 4.5), (48, 2.4, 1.4)):
        slab([ring(125, 175, q), ring(125, 175, q - w)[::-1]], -0.5, z, kit.gold, w * 0.4, 4)
    star = [(125 + T + q * math.sin(a), 175 + T - q * math.cos(a)) for i in range(16)
            for a, q in [(i * math.tau / 16, 12 if i % 2 else (42 if i % 4 == 0 else 25))]]
    puffed([star], 0.5, 9, kit.bright)
    for x, y in ((34, 34), (216, 34), (34, 316), (216, 316)):
        dome(ring(x, y, 5, 32), 0.5, 5, kit.bright, 10)


if __name__ == "__main__":
    for name in WANT:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        style, what = name.split("-")
        kit = Kit(what[-1] in "HD")
        if style == "back":
            back(kit, what)
        else:
            stock(kit)
            {"classic": classic, "small": small, "easy": easy}[style](kit, what[:-1], what[-1], what[-1] in "HD")
        hc.studio()
        hc.shoot(OUT / f"{name}.png", WIDTH, WIDTH * 7 // 5, 250, SAMPLES)
