"""The game's club (three r20 circles and a stem) as one outline; its SVG path uses arcs,
which home_cards.flatten doesn't read."""
import math

from home_cards import flatten


def club():
    arc = lambda cx, cy, a, b: [(cx + 20 * math.cos(math.radians(a + (b - a) * k / 40)), cy + 20 * math.sin(math.radians(a + (b - a) * k / 40))) for k in range(41)]
    half = arc(50, 26, -90, 30) + arc(70.6, 55.7, -100, 125) + flatten("M59 72c1 9 5 16 12 22z")[0]
    return [half + [(100 - x, y) for x, y in reversed(half)][:-1]]
