"""Icona della Regia video nativa (1/12/2026): una griglia di mapping arancio deformata su fondo
scuro arrotondato. Python puro: le funzioni PNG/ICO sono quelle della Console Audio.

    python make_icon.py   ->  icon.png (256 px, finestra) e icon.ico (collegamento sul desktop)
"""
import importlib.util
import math
from pathlib import Path

here = Path(__file__).parent
spec = importlib.util.spec_from_file_location("ci", here.parent.parent / "console-native" / "ui" / "make_icon.py")
ci = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ci)

ORANGE = (255, 176, 32)


def render(n):
    px = [[(0, 0, 0, 0)] * n for _ in range(n)]
    s = n / 256.0

    def put(x, y, c, a=1.0):
        if 0 <= x < n and 0 <= y < n and a > 0:
            r, g, b, a0 = px[y][x]
            a = min(1.0, a)
            na = a + a0 / 255 * (1 - a)
            mix = lambda u, v: int((v * a + u * a0 / 255 * (1 - a)) / na) if na else 0
            px[y][x] = (mix(r, c[0]), mix(g, c[1]), mix(b, c[2]), int(na * 255))

    R = 44 * s
    for y in range(n):
        for x in range(n):
            cx, cy = min(max(x + 0.5, R), n - R), min(max(y + 0.5, R), n - R)
            put(x, y, ci.BG, max(0.0, min(1.0, 0.5 - (math.hypot(x + 0.5 - cx, y + 0.5 - cy) - R))))
    # quadrilatero deformato (corner pin) con griglia 4x4
    c = [(52, 66), (204, 44), (214, 206), (40, 192)]
    c = [(x * s, y * s) for x, y in c]

    def pt(u, v):
        top = (c[0][0] + (c[1][0] - c[0][0]) * u, c[0][1] + (c[1][1] - c[0][1]) * u)
        bot = (c[3][0] + (c[2][0] - c[3][0]) * u, c[3][1] + (c[2][1] - c[3][1]) * u)
        return (top[0] + (bot[0] - top[0]) * v, top[1] + (bot[1] - top[1]) * v)

    # riempimento scuro dentro
    for j in range(200):
        for i in range(200):
            x, y = pt(i / 199, j / 199)
            put(int(x), int(y), ci.PANEL, 1.0)
    width = max(1.0, 5 * s)
    for k in range(5):
        a = k / 4
        for t in range(400):
            for (x, y) in (pt(a, t / 399), pt(t / 399, a)):
                for dx in range(-int(width / 2), int(width / 2) + 1):
                    for dy in range(-int(width / 2), int(width / 2) + 1):
                        put(int(x + dx), int(y + dy), ORANGE, 0.9 if k in (0, 4) else 0.55)
    # punti agli angoli
    for (x, y) in c:
        for dy in range(-int(14 * s), int(14 * s) + 1):
            for dx in range(-int(14 * s), int(14 * s) + 1):
                d = math.hypot(dx, dy)
                put(int(x + dx), int(y + dy), ORANGE, max(0.0, min(1.0, 11 * s - d + 0.5)))
    return px


if __name__ == "__main__":
    big = ci.png(render(256))
    (here / "icon.png").write_bytes(big)
    (here / "icon.ico").write_bytes(ci.ico([(256, big), (48, ci.png(render(48))), (32, ci.png(render(32))), (16, ci.png(render(16)))]))
    print("icon.png, icon.ico")
