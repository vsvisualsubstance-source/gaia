"""Icona dell'app Show nativa (2/12/2026): tre tracce di una timeline con i blocchi (blu, arancio,
verde) e la testina rossa, su fondo scuro arrotondato. Stesse funzioni PNG/ICO della Console Audio.

    python make_icon.py   ->  icon.png (256 px, finestra) e icon.ico (collegamento sul desktop)
"""
import importlib.util
import math
from pathlib import Path

here = Path(__file__).parent
spec = importlib.util.spec_from_file_location("console_icon", here.parent.parent / "console-native" / "ui" / "make_icon.py")
ci = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ci)

BG, PANEL = ci.BG, ci.PANEL
A, B = ci.A, ci.B
G = (79, 209, 139)
RED = (255, 93, 93)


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

    def box(x0, y0, x1, y1, c):
        for y in range(int(y0 * s), int(y1 * s)):
            for x in range(int(x0 * s), int(x1 * s)):
                put(x, y, c, 1.0)

    R = 44 * s
    for y in range(n):
        for x in range(n):
            cx, cy = min(max(x + 0.5, R), n - R), min(max(y + 0.5, R), n - R)
            d = math.hypot(x + 0.5 - cx, y + 0.5 - cy) - R
            put(x, y, BG, max(0.0, min(1.0, 0.5 - d)))
    # tre tracce con i loro blocchi
    for (y, blocks) in ((52, ((36, 104, A), (112, 220, A))), (110, ((36, 150, B), (158, 220, B))), (168, ((36, 70, G), (78, 186, G)))):
        box(32, y, 224, y + 40, PANEL)
        for (x0, x1, c) in blocks:
            box(x0, y + 6, x1, y + 34, c)
    # testina
    box(122, 36, 134, 222, RED)
    box(112, 30, 144, 42, RED)
    return px


if __name__ == "__main__":
    big = ci.png(render(256))
    (here / "icon.png").write_bytes(big)
    (here / "icon.ico").write_bytes(ci.ico([(256, big), (48, ci.png(render(48))), (32, ci.png(render(32))), (16, ci.png(render(16)))]))
    print("icon.png, icon.ico")
