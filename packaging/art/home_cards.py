"""Renders the three home-screen cards (PNG, 900 x 1200).

The cards are modelled in 3D and path-traced once, here. The game only ever shows the
finished pictures, so all of their depth, metal and shadow costs nothing while playing.

    blender -b --factory-startup -P packaging/art/home_cards.py -- [samples] [width] [out dir] [cards]

Then `python3 packaging/art/pack_home_cards.py <out dir>` packs them into assets/home.

Units: a 300 x 400 sheet, y down; 100 units = 1 metre.
"""
import json
import math
import re
import sys
from pathlib import Path

import bpy
from mathutils import Vector
from mathutils.geometry import delaunay_2d_cdt

ROOT = Path(__file__).resolve().parents[2]
ARGS = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
SAMPLES = int(ARGS[0]) if ARGS else 96
WIDTH = int(ARGS[1]) if len(ARGS) > 1 else 900
OUT = Path(ARGS[2]) if len(ARGS) > 2 else ROOT / "target/home-cards"
ONLY = [int(c) for c in ARGS[3]] if len(ARGS) > 3 else [0, 1, 2]
NAMES = ["klondike", "pyramid", "tripeaks"]

ART = (ROOT / "src/art.rs").read_text()
# the names and "T&S" as outlines, baseline y = 0: Playfair Display Bold, and Noto Serif for
# the "&" (both SIL OFL 1.1)
NAME_PATHS = [(n["path"], n["middle"]) for n in json.loads((Path(__file__).parent / "names.json").read_text())]
SPADE = re.search(r"'S' => \"(M[^\"]+)\"", ART).group(1)

# lit, middle and shaded lacquer (sRGB)
LACQUER = [("#3a69d8", "#12307f", "#050d2c"), ("#cf4141", "#6d1323", "#22040b"), ("#27a07e", "#0b5040", "#02180f")]


def srgb(h):
    v = [int(h[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    return tuple(((c + 0.055) / 1.055) ** 2.4 if c > 0.04045 else c / 12.92 for c in v) + (1.0,)


def P(x, y, z=0.0):
    """Sheet units to metres, centred on the card."""
    return ((x - 150) / 100, (200 - y) / 100, z / 100)


# ---------- outlines ----------

def flatten(d, steps=10):
    """An SVG path as closed polygons of points."""
    tok = re.findall(r"[A-Za-z]|-?\d*\.?\d+(?:e-?\d+)?", d)
    i, cmd, last, x, y, sx, sy, lx, ly = 0, "", "", 0.0, 0.0, 0.0, 0.0, 0.0, 0.0
    polys, cur = [], []

    def n():
        nonlocal i
        i += 1
        return float(tok[i - 1])

    def curve(pts):
        k = len(pts) - 1
        for s in range(1, steps + 1):
            t = s / steps
            cur.append(tuple(sum(math.comb(k, j) * (1 - t) ** (k - j) * t ** j * pts[j][a] for j in range(k + 1)) for a in (0, 1)))

    while i < len(tok):
        if tok[i].isalpha():
            cmd = tok[i]
            i += 1
        rel, c = cmd.islower(), cmd.upper()
        ox, oy = (x, y) if rel else (0.0, 0.0)
        if c == "Z":
            if cur:
                polys.append(cur)
            cur, x, y = [], sx, sy
            continue
        if c == "M":
            if cur:
                polys.append(cur)
            x, y = ox + n(), oy + n()
            sx, sy, cur = x, y, [(x, y)]
            cmd = "l" if rel else "L"
        elif c in "LHV":
            if c != "V":
                x = ox + n()
            if c != "H":
                y = oy + n()
            cur.append((x, y))
        elif c in "CSQT":
            smooth = (2 * x - lx, 2 * y - ly)
            pts = [(x, y)]
            if c == "S":
                pts.append(smooth if last in "CS" else (x, y))
            if c == "T":
                pts.append(smooth if last in "QT" else (x, y))
            for _ in range({"C": 3, "S": 2, "Q": 2, "T": 1}[c]):
                pts.append((ox + n(), oy + n()))
            curve(pts)
            (lx, ly), (x, y) = pts[-2], pts[-1]
        else:
            raise ValueError(f"path command {cmd}")
        last = c
    if cur:
        polys.append(cur)
    clean = []
    for p in polys:
        q = [a for k, a in enumerate(p) if k == 0 or math.dist(a, p[k - 1]) > 1e-4]
        if len(q) > 1 and math.dist(q[0], q[-1]) < 1e-4:
            q.pop()
        if len(q) > 2:
            clean.append(q)
    return clean


def placed(polys, dx, dy, s):
    return [[(dx + x * s, dy + y * s) for x, y in p] for p in polys]


def softened(polys, r, n=5):
    """Outlines with every sharp corner rounded off by about `r`, and no crowded points:
    sharp corners and tiny steps would grow spikes when the edges are bevelled."""
    out = []
    for p in polys:
        q = []
        for a in p:
            if not q or math.dist(a, q[-1]) > r * 0.35:
                q.append(a)
        while len(q) > 3 and math.dist(q[0], q[-1]) <= r * 0.35:
            q.pop()
        o = []
        for i, b in enumerate(q):
            a, c = q[i - 1], q[(i + 1) % len(q)]
            u, v = (b[0] - a[0], b[1] - a[1]), (c[0] - b[0], c[1] - b[1])
            lu, lv = math.hypot(*u), math.hypot(*v)
            turn = abs(math.atan2(u[0] * v[1] - u[1] * v[0], u[0] * v[0] + u[1] * v[1]))
            if turn < 0.45:
                o.append(b)
                continue
            d = min(r, lu * 0.45, lv * 0.45)
            s, e = (b[0] - u[0] / lu * d, b[1] - u[1] / lu * d), (b[0] + v[0] / lv * d, b[1] + v[1] / lv * d)
            for k in range(n + 1):
                t = k / n
                o.append(tuple((1 - t) ** 2 * s[j] + 2 * t * (1 - t) * b[j] + t * t * e[j] for j in (0, 1)))
        out.append(o)
    return out


def merged(polys):
    """The same shape without outlines that cross themselves or each other (as fonts have)."""
    pts = [Vector(p) for poly in polys for p in poly]
    edges, at = [], 0
    for poly in polys:
        n = len(poly)
        edges += [(at + i, at + (i + 1) % n) for i in range(n)]
        at += n
    vs, _, tris, *_ = delaunay_2d_cdt(pts, edges, [], 0, 1e-5)

    def inside(x, y):
        w = 0
        for p in polys:
            for (x0, y0), (x1, y1) in zip(p, p[1:] + p[:1]):
                if (y0 <= y) != (y1 <= y) and x0 + (y - y0) / (y1 - y0) * (x1 - x0) > x:
                    w += 1 if y1 > y0 else -1
        return w != 0

    ways = set()
    for t in tris:
        if inside(sum(vs[i].x for i in t) / 3, sum(vs[i].y for i in t) / 3):
            ways |= {(t[i], t[(i + 1) % 3]) for i in range(3)}
    # the border: sides used by one kept triangle only
    nxt = {}
    for a, b in ways:
        if (b, a) not in ways:
            nxt.setdefault(a, []).append(b)
    out = []
    while nxt:
        start = a = next(iter(nxt))
        loop = []
        while a in nxt:
            loop.append(tuple(vs[a]))
            b = nxt[a].pop()
            if not nxt[a]:
                del nxt[a]
            a = b
            if a == start:
                break
        if len(loop) > 2:
            out.append(loop)
    return out


def rounded(x, y, w, h, r, n=14):
    pts = []
    for cx, cy, a0 in ((x + w - r, y + r, -90), (x + w - r, y + h - r, 0), (x + r, y + h - r, 90), (x + r, y + r, 180)):
        pts += [(cx + r * math.cos(math.radians(a0 + 90 * k / n)), cy + r * math.sin(math.radians(a0 + 90 * k / n))) for k in range(n + 1)]
    return pts


def circle(cx, cy, r, n=96):
    return [(cx + r * math.cos(k * math.tau / n), cy + r * math.sin(k * math.tau / n)) for k in range(n)]


def octagon(i, c, bottom):
    """The inner frame: a rectangle `i` from the edge with its corners cut by `c`."""
    r, b = 300 - i, bottom - i
    return [(i + c, i), (r - c, i), (r, i + c), (r, b - c), (r - c, b), (i + c, b), (i, b - c), (i, i + c)]


# ---------- solids ----------

def slab(polys, z0, z1, mat, bevel=0.8, res=4, grow=False):
    """Outlines (holes cut out) raised from z0 to z1 with rounded edges. `grow`: the edge
    goes outside the outline, which keeps the face of a fine shape (lettering) whole."""
    cu = bpy.data.curves.new("slab", "CURVE")
    cu.dimensions, cu.fill_mode = "2D", "BOTH"
    bevel = min(bevel, (z1 - z0) / 2)
    cu.extrude = max((z1 - z0) / 2 - bevel, 0) / 100
    cu.bevel_depth, cu.bevel_resolution, cu.offset = bevel / 100, res, 0 if grow else -bevel / 100
    for p in polys:
        s = cu.splines.new("POLY")
        s.points.add(len(p) - 1)
        for q, (x, y) in zip(s.points, p):
            q.co = (*P(x, y)[:2], 0, 1)
        s.use_cyclic_u = True
    return add(cu, mat, (z0 + z1) / 2)


def wire(pts, r, mat, closed=False, smooth=True):
    """A round gold wire through 3D points (x, y, z in sheet units)."""
    cu = bpy.data.curves.new("wire", "CURVE")
    cu.dimensions, cu.bevel_depth, cu.bevel_resolution, cu.use_fill_caps = "3D", r / 100, 3, True
    s = cu.splines.new("POLY")
    s.points.add(len(pts) - 1)
    for q, p in zip(s.points, pts):
        q.co = (*P(*p), 1)
    s.use_cyclic_u = closed
    return add(cu, mat, 0)


def add(data, mat, z):
    ob = bpy.data.objects.new(data.name, data)
    data.materials.append(mat)
    ob.location.z = z / 100
    bpy.context.collection.objects.link(ob)
    return ob


def mesh(verts, faces, mat, smooth=False):
    me = bpy.data.meshes.new("mesh")
    me.from_pydata([P(*v) for v in verts], [], faces)
    if smooth:
        me.shade_smooth()
    return add(me, mat, 0)


def dome(poly, z, h, mat, rings=26):
    """A cushion: the outline swelling to `h` above z (star-shaped outlines only)."""
    cx, cy = (max(p[a] for p in poly) + min(p[a] for p in poly) for a in (0, 1))
    cx, cy, n = cx / 2, cy / 2, len(poly)
    v, f = [], []
    for k in range(rings):
        t = k / rings
        v += [(cx + (x - cx) * (1 - t), cy + (y - cy) * (1 - t), z + h * math.sqrt(1 - (1 - t) ** 2)) for x, y in poly]
    v.append((cx, cy, z + h))
    for k in range(rings - 1):
        f += [(k * n + j, k * n + (j + 1) % n, (k + 1) * n + (j + 1) % n, (k + 1) * n + j) for j in range(n)]
    f += [((rings - 1) * n + j, (rings - 1) * n + (j + 1) % n, len(v) - 1) for j in range(n)]
    return mesh(v, f, mat, True)


def puffed(polys, z, h, mat):
    """Any outline inflated like a cushion: height grows with the distance to the edge."""
    ob = slab(polys, z, z + 0.4, mat, 0.1, 1)
    bpy.context.view_layer.update()
    me = bpy.data.meshes.new_from_object(ob.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    bpy.data.objects.remove(ob)
    ob = add(me, mat, z)
    m = ob.modifiers.new("r", "REMESH")
    m.mode, m.voxel_size = "VOXEL", 0.006
    ob.data.name = "puff"
    bpy.context.view_layer.update()
    me = bpy.data.meshes.new_from_object(ob.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    bpy.data.objects.remove(ob)
    edges = [(Vector(P(*a)[:2]), Vector(P(*b)[:2])) for p in polys for a, b in zip(p, p[1:] + p[:1])]
    import numpy as np
    A = np.array([a[:] for a, _ in edges])
    D = np.array([b[:] for _, b in edges]) - A
    co = np.empty(len(me.vertices) * 3)
    me.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3)
    L = (D ** 2).sum(1)
    dist = np.empty(len(co))
    for s in range(0, len(co), 4000):
        q = co[s:s + 4000, None, :2] - A[None]
        t = np.clip((q * D[None]).sum(2) / L, 0, 1)
        dist[s:s + 4000] = np.sqrt(((q - t[..., None] * D[None]) ** 2).sum(2)).min(1)
    r = h / 100
    up = np.sqrt(np.clip(1 - (1 - np.clip(dist / (r * 1.9), 0, 1)) ** 2, 0, 1)) * r
    co[:, 2] = np.where(co[:, 2] > 0, up, 0)
    me.vertices.foreach_set("co", co.ravel())
    me.shade_smooth()
    ob = add(me, mat, z)
    m = ob.modifiers.new("s", "SMOOTH")
    m.iterations, m.factor = 12, 0.5
    return ob


# ---------- materials ----------

def material(name, color, metal, rough, coat=0.0, grain=0.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = color
    b.inputs["Metallic"].default_value = metal
    b.inputs["Roughness"].default_value = rough
    b.inputs["Coat Weight"].default_value = coat
    b.inputs["Coat Roughness"].default_value = 0.06
    if not metal:
        b.inputs["Specular IOR Level"].default_value = 0.12  # deep colour, not a grey haze
    if grain:
        nt = m.node_tree
        c, mp, nz, bu = (nt.nodes.new(t) for t in ("ShaderNodeTexCoord", "ShaderNodeMapping", "ShaderNodeTexNoise", "ShaderNodeBump"))
        mp.inputs["Scale"].default_value = (6, 160, 6)
        mp.inputs["Rotation"].default_value = (0, 0, 0.5)
        nz.inputs["Scale"].default_value = 2.0
        bu.inputs["Strength"].default_value = grain
        bu.inputs["Distance"].default_value = 0.002
        nt.links.new(c.outputs["Object"], mp.inputs[0])
        nt.links.new(mp.outputs[0], nz.inputs["Vector"])
        nt.links.new(nz.outputs[0], bu.inputs["Height"])
        nt.links.new(bu.outputs[0], b.inputs["Normal"])
    return m


def foil(name, rough):
    """Polished gold running from pale to deep across each piece, as on the engraved art."""
    m = material(name, (1, 1, 1, 1), 1.0, rough)
    nt = m.node_tree
    tc, sep, mix, ramp = (nt.nodes.new(t) for t in ("ShaderNodeTexCoord", "ShaderNodeSeparateXYZ", "ShaderNodeMath", "ShaderNodeValToRGB"))
    mix.operation = "MULTIPLY_ADD"
    mix.inputs[1].default_value = 0.35
    e = ramp.color_ramp.elements
    e[0].position, e[0].color, e[1].position, e[1].color = 0.05, srgb("#d08a26"), 1.05, srgb("#fff2c2")
    e.new(0.55).color = srgb("#fbcb66")
    flip = nt.nodes.new("ShaderNodeMath")
    flip.operation = "MULTIPLY"
    flip.inputs[1].default_value = 0.8
    nt.links.new(tc.outputs["Generated"], sep.inputs[0])
    nt.links.new(sep.outputs["Y"], flip.inputs[0])
    nt.links.new(sep.outputs["X"], mix.inputs[0])
    nt.links.new(flip.outputs[0], mix.inputs[2])
    nt.links.new(mix.outputs[0], ramp.inputs[0])
    nt.links.new(ramp.outputs[0], nt.nodes["Principled BSDF"].inputs["Base Color"])
    return m


def lacquer(k, name, glow):
    """Deep coloured lacquer, brightest around the emblem (`glow`, sheet units)."""
    m = material(name, (0, 0, 0, 1), 0.0, 0.55, 0.22)
    nt = m.node_tree
    geo, sub, ln, ramp = (nt.nodes.new(t) for t in ("ShaderNodeTexCoord", "ShaderNodeVectorMath", "ShaderNodeVectorMath", "ShaderNodeValToRGB"))
    sub.operation, ln.operation = "SUBTRACT", "LENGTH"
    sub.inputs[1].default_value = P(150, glow)
    e = ramp.color_ramp.elements
    hi, mid, lo = (srgb(c) for c in LACQUER[k])
    e[0].position, e[0].color, e[1].position, e[1].color = 0.0, hi, 1.0, lo
    e.new(0.42).color = mid
    scale = nt.nodes.new("ShaderNodeMath")
    scale.operation = "MULTIPLY"
    scale.inputs[1].default_value = 1 / 2.5
    nt.links.new(geo.outputs["Object"], sub.inputs[0])
    nt.links.new(sub.outputs[0], ln.inputs[0])
    nt.links.new(ln.outputs["Value"], scale.inputs[0])
    nt.links.new(scale.outputs[0], ramp.inputs[0])
    nt.links.new(ramp.outputs[0], nt.nodes["Principled BSDF"].inputs["Base Color"])
    return m


def panel(loc, size, power, color=(1, 1, 1), aim=(0, 0, 0)):
    li = bpy.data.lights.new("panel", "AREA")
    li.shape, li.size, li.size_y, li.energy, li.color = "RECTANGLE", size[0], size[1], power, color
    ob = bpy.data.objects.new("panel", li)
    ob.location = loc
    ob.rotation_euler = (Vector(aim) - Vector(loc)).to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(ob)


# ---------- the cards ----------

BOTTOM = 394          # the face ends here; the card's own thickness shows below it
FLOOR = -26           # how deep the scene is set into the card


def build(k):
    gold = material("gold", srgb("#f0b95a"), 1.0, 0.20, grain=0.10)
    bright = foil("bright", 0.17)
    satin = foil("satin", 0.30)
    old = material("old", srgb("#c08a3a"), 1.0, 0.34, grain=0.2)
    glow = [128, 118, 150][k]
    face, deep = lacquer(k, "face", glow), lacquer(k, "deep", glow)
    dark = material("dark", srgb([ "#0a1a4a", "#3d0a14", "#06342a"][k]), 0.0, 0.5, 0.22)
    rock = material("rock", srgb("#0a4636"), 0.2, 0.5, 0.25)
    ink = material("ink", srgb("#070b16"), 0.0, 0.5, 0.15)

    # the slab: gold edge, seen again a little lower as the card's thickness
    slab([rounded(1, 7, 298, 392, 20), rounded(8, 9, 284, 380, 14)], -46, -8, old, 3.0, 5)
    hole = octagon(17, 40, BOTTOM)
    slab([rounded(4, 4, 292, BOTTOM - 8, 17), hole], FLOOR - 4, 0, face, 0.8)
    slab([rounded(1, 1, 298, BOTTOM - 1, 20), rounded(8, 8, 284, BOTTOM - 15, 14)], -14, 4, gold, 2.8, 6)
    slab([octagon(13, 41, BOTTOM), octagon(18.5, 39.4, BOTTOM)], FLOOR, 3.4, gold, 1.5, 5)
    slab([octagon(15, 40, BOTTOM)], FLOOR - 6, FLOOR, deep, 0.2, 1)
    wire([(x, y, FLOOR + 0.2) for x, y in octagon(22, 38.5, BOTTOM)], 0.5, gold, True)

    # corner marks on the raised part of the face
    for x, y, turn in ((25.5, 25.5, 1), (274.5, 25.5, 1), (25.5, BOTTOM - 25.5, -1), (274.5, BOTTOM - 25.5, -1)):
        if k == 0:
            m = placed(flatten(SPADE), -8.5, -8.5, 0.17)
        else:
            m = flatten("M0 -8L9 7L-9 7z" if k == 1 else "M-10 7L-4.6 -2.6L-1.8 0.9L1.8 -8L10 7z")
        slab(softened([[(x + a * turn * 0.72, y + b * turn * 0.72) for a, b in p] for p in m], 0.6), -0.5, 3.0, bright, 0.45)

    # the name, standing proud of the scene
    d, mid = NAME_PATHS[k]
    slab(softened(merged(placed(flatten(d), 150 - mid * 0.44, 61.5, 0.44)), 0.12), FLOOR + 6, 1, bright, 0.4, 4, True)

    # the level plate: the game writes the number on it (engrave_levels in src/app.rs)
    slab([rounded(88, 75, 124, 27, 13.5)], FLOOR, -6, gold, 2.6, 6)
    slab([rounded(91.6, 78.6, 116.8, 19.8, 9.9)], -9, -5.4, ink, 0.5)
    for x in (88, 212):
        dome(circle(x, 88.5, 3.4, 40), -8, 3.4, bright, 10)

    s, oy = [(0.90, 50), (0.87, 56), (0.92, 48)][k]
    ox = 150 - 150 * s
    X, Y = (lambda x: ox + x * s), (lambda y: oy + y * s)

    def rays(cx, cy, r0, r1, n):
        for i in range(n):
            a = i / n * math.tau
            e = r1 if i % 2 == 0 else r1 * 0.82
            c, t, w = math.cos(a), math.sin(a), 0.9 if i % 2 == 0 else 0.6
            pts = [(cx + c * r0 - t * w, cy + t * r0 + c * w), (cx + c * e, cy + t * e), (cx + c * r0 + t * w, cy + t * r0 - c * w)]
            slab([[(X(x), Y(y)) for x, y in pts]], FLOOR - 0.5, FLOOR + 0.7, old, 0.1, 1)

    def card(x, y, w, h, z, solid):
        o = rounded(X(x), Y(y), w * s, h * s, 2.6, 6)
        i = rounded(X(x) + 1.3, Y(y) + 1.3, w * s - 2.6, h * s - 2.6, 1.6, 6)
        slab([o] if solid else [o, i], z, z + 2.4, bright if solid else gold, 0.6, 3)
        if solid:
            j = rounded(X(x) + 2.6, Y(y) + 2.6, w * s - 5.2, h * s - 5.2, 1.2, 4)
            slab([rounded(X(x) + 2, Y(y) + 2, w * s - 4, h * s - 4, 1.4, 4), j], z + 2.0, z + 2.8, gold, 0.25, 2)
        else:
            slab([i], z, z + 1.5, dark, 0.1, 1)

    if k == 0:
        rays(150, 128, 66, 100, 40)
        c = lambda r: circle(X(150), Y(128), r * s)
        slab([c(62), c(55.5)], FLOOR, FLOOR + 12, gold, 2.6, 6)
        slab([c(57)], FLOOR, FLOOR + 3, dark, 0.2)
        slab([c(51.5), c(50)], FLOOR + 2, FLOOR + 4.2, gold, 0.5)
        puffed(placed(flatten(SPADE), X(150 - 38), Y(128 - 38), 0.76 * s), FLOOR + 5, 13, bright)
        for c_ in range(7):
            for r in range(c_ + 1):
                card(50 + c_ * 29, 224 + r * 11.5, 25, 35, FLOOR + 1 + r * 2.5, r == c_)
    elif k == 1:
        rays(150, 98, 40, 78, 32)
        slab([circle(X(150), Y(98), 37 * s), circle(X(150), Y(98), 34 * s)], FLOOR, FLOOR + 6, gold, 1.2)
        dome(circle(X(150), Y(98), 30 * s), FLOOR, 15, satin)
        for r in range(7):
            for c_ in range(r + 1):
                card(150 - (r + 1) * 15 + c_ * 30 + 1.5, 150 + r * 24, 27, 38, FLOOR + 1 + r * 2.8, r == 6)
    else:
        puffed(softened([[(X(x), Y(y)) for x, y in MOON()]], 1.2), FLOOR, 7, satin)
        for x, y in ((70, 84), (104, 118), (92, 70), (238, 128), (142, 86), (60, 140)):
            slab([[(X(x + a), Y(y + b)) for a, b in ((0, -6.6), (1.8, -1.8), (6.6, 0), (1.8, 1.8), (0, 6.6), (-1.8, 1.8), (-6.6, 0), (-1.8, -1.8))]], FLOOR, FLOOR + 3, bright, 0.8, 3)
        for x, top, half, z, h in ((84, 196, 54, 0, 12), (216, 196, 54, 0, 12), (150, 142, 76, 7, 17)):
            peak(X, Y, x, top, half, 284, FLOOR + z, h, rock, gold, bright)
        for c_ in range(10):
            card(46 + c_ * 21, 292, 19, 27, FLOOR + 14, True)


def MOON():
    a = [(202 + 30 * math.cos(t), 94 + 30 * math.sin(t)) for t in (math.radians(v) for v in range(25, 256, 5))]
    cx, cy, r = 214, 84, 27.5
    a0, a1 = math.atan2(a[-1][1] - cy, a[-1][0] - cx), math.atan2(a[0][1] - cy, a[0][0] - cx)
    if a0 < a1:
        a0 += math.tau
    return a + [(cx + r * math.cos(a0 + (a1 - a0) * t / 30), cy + r * math.sin(a0 + (a1 - a0) * t / 30)) for t in range(1, 30)]


def peak(X, Y, x, top, half, base, z, h, rock, gold, snow):
    """A mountain with two faces meeting in a ridge, ringed with gold contours."""
    H = base - top
    at = lambda u, t: (X(x + u * half * t), Y(top + H * t), z + 1 + h * (0.35 * (1 - t) + t * (1 - abs(u))))
    mesh([at(0, 0.0), at(-1, 1), at(0, 1), at(1, 1), (X(x - half), Y(base), z - 8), (X(x + half), Y(base), z - 8), (X(x), Y(top), z - 8), (X(x), Y(base), z - 8)],
         [(0, 1, 2), (0, 2, 3), (0, 6, 4, 1), (0, 3, 5, 6), (1, 4, 7, 2), (2, 7, 5, 3)], rock)
    lift = lambda p, d=0.3: (p[0], p[1], p[2] + d)
    wire([lift(at(-1, 1)), lift(at(0, 0)), lift(at(1, 1))], 1.25, gold)
    for i in range(1, 7):
        t = 0.26 + i * 0.115
        if t < 1:
            wire([lift(at(-1, t)), lift(at(0, min(t + 0.10, 1))), lift(at(1, t))], 0.42, gold)
    ps = [at(0, 0), at(-1, 0.25), at(-0.5, 0.20), at(0, 0.30), at(0.5, 0.20), at(1, 0.25)]
    mesh([lift(p, 0.9) for p in ps], [(0, 1, 2), (0, 2, 3), (0, 3, 4), (0, 4, 5)], snow)


def studio():
    """The lights, and what there is for the metal to reflect."""
    sc = bpy.context.scene
    # a studio for the metal to reflect: a bright band straight ahead, falling off to dark
    w = bpy.data.worlds.new("studio")
    w.use_nodes = True
    sc.world, nt = w, w.node_tree
    bg = nt.nodes.get("Background") or nt.nodes.new("ShaderNodeBackground")
    tc, sep, ramp = (nt.nodes.new(t) for t in ("ShaderNodeTexCoord", "ShaderNodeSeparateXYZ", "ShaderNodeValToRGB"))
    e = ramp.color_ramp.elements
    e[0].position, e[0].color, e[1].position, e[1].color = 0.0, (0.02, 0.02, 0.03, 1), 1.0, (0.55, 0.53, 0.50, 1)
    for at, v in ((0.30, 0.10), (0.40, 0.9), (0.50, 2.1), (0.60, 1.2), (0.70, 0.16), (0.85, 0.30)):
        e.new(at).color = (v, v * 0.97, v * 0.90, 1)
    wide = nt.nodes.new("ShaderNodeMapRange")
    wide.inputs["From Min"].default_value, wide.inputs["From Max"].default_value = -0.40, 0.40
    nt.links.new(tc.outputs["Generated"], sep.inputs[0])
    nt.links.new(sep.outputs["Y"], wide.inputs["Value"])
    nt.links.new(wide.outputs[0], ramp.inputs[0])
    nt.links.new(ramp.outputs[0], bg.inputs[0])
    bg.inputs[1].default_value = 0.8
    panel((-3.2, 4.2, 5.0), (1.6, 1.6), 430, (1.0, 0.94, 0.84))         # key: upper left, casts the shadows
    panel((4.5, -1.0, 3.0), (0.6, 4.0), 45, (0.72, 0.84, 1.0))           # cool rim from the right
    panel((0.0, -5.0, 2.5), (4.0, 0.6), 45, (1.0, 0.80, 0.55))           # warm kick from below


def shoot(path, width, height, units, samples):
    """Path-traces what is in front of the camera: `units` sheet units across."""
    sc = bpy.context.scene
    cam = bpy.data.cameras.new("cam")
    ob = bpy.data.objects.new("cam", cam)
    dist = 9.0
    ob.location = (0, 0, dist + 0.04)
    cam.sensor_fit, cam.sensor_width = "HORIZONTAL", 36
    cam.clip_end = 100
    cam.lens = 36 * dist / (units / 100)
    bpy.context.collection.objects.link(ob)
    sc.camera = ob

    r = sc.render
    r.engine, r.film_transparent = "CYCLES", True
    r.resolution_x, r.resolution_y, r.resolution_percentage = width, height, 100
    r.image_settings.file_format, r.image_settings.color_mode = "PNG", "RGBA"
    r.image_settings.compression = 100
    sc.view_settings.view_transform = "Khronos PBR Neutral"
    sc.view_settings.exposure = 0.45
    cy = sc.cycles
    cy.samples, cy.use_denoising, cy.max_bounces, cy.seed = samples, True, 8, 7
    path.parent.mkdir(parents=True, exist_ok=True)
    r.filepath = str(path)
    bpy.ops.render.render(write_still=True)


if __name__ == "__main__":
    for k in ONLY:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        build(k)
        studio()
        shoot(OUT / f"{NAMES[k]}.png", WIDTH, WIDTH * 4 // 3, 300, SAMPLES)
