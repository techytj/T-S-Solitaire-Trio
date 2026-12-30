"""The two prizes on the celebration screen: a crowned medal for all three daily
challenges, and a trophy for a finished event. Same gold and lights as the home cards.

    blender -b --factory-startup -P packaging/art/grand.py -- [samples] [size] [out dir] [names]
    python3 packaging/art/pack_grand.py <out dir>
"""
import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
sys.dont_write_bytecode = True
args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
sys.argv = sys.argv[:1]
import bpy  # noqa: E402
import home_cards as hc  # noqa: E402
from home_cards import circle, dome, foil, lacquer, material, mesh, slab, srgb, wire  # noqa: E402

SAMPLES = int(args[0]) if args else 160
SIZE = int(args[1]) if len(args) > 1 else 640
OUT = Path(args[2]).resolve() if len(args) > 2 else hc.ROOT / "target/grand"
WANT = args[3].split(",") if len(args) > 3 else ["day", "event"]
CX, CY = 150, 200


def burst(n, outer, inner, cx=CX, cy=CY, turn=-90):
    return [(cx + r * math.cos(a), cy + r * math.sin(a)) for k in range(n * 2)
            for r, a in [(inner if k % 2 else outer, math.radians(turn + k * 180 / n))]]


def lathe(profile, mat, n=128):
    """A turned solid: (radius, y) pairs spun round the upright axis."""
    v = [(CX + r * math.cos(k * math.tau / n), y, r * math.sin(k * math.tau / n)) for r, y in profile for k in range(n)]
    f = [(i * n + k, i * n + (k + 1) % n, (i + 1) * n + (k + 1) % n, (i + 1) * n + k) for i in range(len(profile) - 1) for k in range(n)]
    ob = mesh(v, f, mat, True)
    bpy.context.view_layer.objects.active = ob
    ob.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.normals_make_consistent(inside=False)
    bpy.ops.object.mode_set(mode="OBJECT")
    ob.select_set(False)
    return ob


def day():
    gold = material("gold", srgb("#f0b95a"), 1.0, 0.20, grain=0.06)
    bright, satin = foil("bright", 0.17), foil("satin", 0.28)
    red = material("ruby", srgb("#b3122c"), 0.0, 0.12, 0.8)
    slab([burst(24, 140, 118)], -30, -14, satin, 3, 4)
    slab([burst(24, 124, 110)], -20, -15.5, bright, 2.5, 4)
    slab([circle(CX, CY, 108), circle(CX, CY, 90)], -10, 8, gold, 5, 6)
    slab([circle(CX, CY, 92)], -14, -5, lacquer(0, "face", 190), 0.3, 1)
    for k in range(48):
        a = k * math.tau / 48
        dome(circle(CX + 84 * math.cos(a), CY + 84 * math.sin(a), 2.0, 16), -5, 2.2, bright, 6)
    # the crown: a band and five points, each with a pearl
    band = 232
    pts = [(98, 176), (120, 206), (130, 160), (143, 200), (150, 146), (157, 200), (170, 160), (180, 206), (202, 176), (193, band), (107, band)]
    slab([pts], -4, 14, bright, 3.2, 6)
    slab([hc.rounded(103, band - 3, 94, 17, 5)], -4, 19, gold, 3.4, 6)
    for x, y, r in ((98, 172, 6.5), (130, 155, 6), (150, 140, 7.5), (170, 155, 6), (202, 172, 6.5)):
        dome(circle(x, y, r, 40), 3, r * 1.1, satin, 14)
    for x, r in ((122, 4), (150, 5.6), (178, 4)):
        dome(circle(x, band + 5.5, r, 32), 18, r * 0.9, red, 12)


def event():
    gold = material("gold", srgb("#f3bd60"), 1.0, 0.16)
    bright = foil("bright", 0.17)
    navy = material("navy", srgb("#14307c"), 0.0, 0.3, 0.6)
    cup = []
    for k in range(41):
        t = k / 40  # the bowl, from its rim down to the stem
        cup.append((62 * (1 - t ** 3.2) ** 0.62 + 7, 92 + 104 * t))
    lathe([(60, 96), (64, 90), (70, 87), (73, 90), (72, 95)] + cup[2:], gold)
    lathe([(7, 192), (13, 199), (15, 204), (13, 209), (8, 214), (7, 228), (10, 240), (20, 250), (34, 256), (37, 260), (36, 264), (0, 264)], gold)
    lathe([(0, 263), (46, 263), (49, 266), (49, 294), (46, 297), (0, 297)], navy)
    lathe([(0, 296), (56, 296), (60, 299), (60, 307), (57, 310), (0, 310)], gold)
    lathe([(49.5, 266), (51, 268), (49.5, 270)], gold)
    for s in (-1, 1):
        pts = []
        for k in range(49):
            a = math.radians(-100 + 235 * k / 48)
            r = 34 * (1 - 0.18 * k / 48)
            pts.append((CX + s * (72 + r * math.cos(a) * 1.05), 132 + r * math.sin(a) * 1.12, 0))
        wire(pts, 5.2, gold)
    slab([burst(5, 31, 13.5, CX, 134)], 66, 76, bright, 3.0, 5)
    slab([hc.rounded(122, 272, 56, 17, 3)], 46, 52, bright, 1.4, 4)


for name in WANT:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    {"day": day, "event": event}[name]()
    hc.studio()
    hc.shoot(OUT / f"{name}.png", SIZE, SIZE, 300, SAMPLES)
