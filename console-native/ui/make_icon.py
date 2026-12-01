"""Icona della Console Audio nativa (1/12/2026): due piatti nei colori dei deck A (blu) e B
(arancio) con il crossfader in mezzo, su fondo scuro arrotondato. Python puro (zlib), niente PIL.

    python make_icon.py   ->  icon.png (256 px, finestra) e icon.ico (collegamento sul desktop)
"""
import math
import struct
import zlib
from pathlib import Path

BG = (21, 24, 29)
PANEL = (35, 40, 48)
A = (62, 166, 255)
B = (255, 122, 62)
FG = (232, 236, 242)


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

    def cover(d):
        # copertura del pixel da una distanza con segno (antialias di 1 px)
        return max(0.0, min(1.0, 0.5 - d))

    # fondo arrotondato
    R = 44 * s
    for y in range(n):
        for x in range(n):
            cx, cy = min(max(x + 0.5, R), n - R), min(max(y + 0.5, R), n - R)
            d = math.hypot(x + 0.5 - cx, y + 0.5 - cy) - R
            put(x, y, BG, cover(d))
    # due piatti
    for (cx, col) in ((78, A), (178, B)):
        cx, cy = cx * s, 104 * s
        for y in range(n):
            for x in range(n):
                d = math.hypot(x + 0.5 - cx, y + 0.5 - cy)
                put(x, y, col, cover(d - 45 * s))
                put(x, y, PANEL, cover(d - 34 * s))
                put(x, y, col, cover(d - 10 * s))
        # lancetta del piatto
        for t in range(int(32 * s)):
            ang = -0.9
            x, y = cx + math.sin(ang) * (12 * s + t), cy - math.cos(ang) * (12 * s + t)
            for dx in range(-int(3 * s), int(3 * s) + 1):
                for dy in range(-int(3 * s), int(3 * s) + 1):
                    put(int(x + dx), int(y + dy), FG, 0.9)
    # crossfader: binario e cappello
    y0, y1 = int(196 * s), int(204 * s)
    for y in range(y0, y1):
        for x in range(int(40 * s), int(216 * s)):
            put(x, y, PANEL, 1.0)
    for y in range(int(178 * s), int(222 * s)):
        for x in range(int(112 * s), int(144 * s)):
            put(x, y, FG, 1.0)
    for y in range(int(198 * s), int(202 * s)):
        for x in range(int(112 * s), int(144 * s)):
            put(x, y, BG, 1.0)
    return px


def png(px):
    n = len(px)
    raw = b"".join(b"\x00" + bytes(v for p in row for v in p) for row in px)
    chunk = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", n, n, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def ico(images):
    # ICO con dentro dei PNG (Windows Vista e dopo)
    head = struct.pack("<HHH", 0, 1, len(images))
    off = 6 + 16 * len(images)
    dirs, data = b"", b""
    for n, p in images:
        dirs += struct.pack("<BBBBHHII", n % 256, n % 256, 0, 0, 1, 32, len(p), off + len(data))
        data += p
    return head + dirs + data


if __name__ == "__main__":
    here = Path(__file__).parent
    big = png(render(256))
    (here / "icon.png").write_bytes(big)
    (here / "icon.ico").write_bytes(ico([(256, big), (48, png(render(48))), (32, png(render(32))), (16, png(render(16)))]))
    print("icon.png, icon.ico")
