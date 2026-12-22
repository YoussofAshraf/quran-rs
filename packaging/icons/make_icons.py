#!/usr/bin/env python3
"""Render the app icon (same drawing as app_icon_rgba in src/app/icons.rs)
to PNGs and a Windows .ico. Standard library only. Run from this folder."""
import struct, zlib

SS = 4  # supersampling per axis


def sample(fx, fy):
    r = 0.2
    dx = abs(fx - 0.5) - (0.5 - r)
    dy = abs(fy - 0.5) - (0.5 - r)
    if (max(dx, 0) ** 2 + max(dy, 0) ** 2) ** 0.5 > r:
        return (0, 0, 0, 0)
    c = (0x32, 0x99, 0x75, 255)
    page_top = 0.30 + abs(fx - 0.5) * -0.08
    if 0.2 < fx < 0.8 and page_top < fy < 0.74 and abs(fx - 0.5) > 0.025:
        c = (0xF4, 0xEF, 0xE4, 255)
        row = ((fy - 0.38) / 0.07) % 1.0
        if 0.38 < fy < 0.68 and row < 0.28 and 0.07 < abs(fx - 0.5) < 0.24:
            c = (0x8A, 0x9A, 0x8F, 255)
    return c


def render(size):
    out = bytearray()
    n = SS * SS
    for y in range(size):
        out.append(0)  # PNG filter: none
        for x in range(size):
            acc = [0, 0, 0, 0]
            for j in range(SS):
                for i in range(SS):
                    p = sample((x + (i + 0.5) / SS) / size, (y + (j + 0.5) / SS) / size)
                    a = p[3]
                    acc[0] += p[0] * a
                    acc[1] += p[1] * a
                    acc[2] += p[2] * a
                    acc[3] += a
            a = acc[3]
            if a:
                out += bytes((acc[0] // a, acc[1] // a, acc[2] // a, a // n))
            else:
                out += b"\0\0\0\0"
    return bytes(out)


def png(size):
    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    ihdr = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr)
            + chunk(b"IDAT", zlib.compress(render(size), 9)) + chunk(b"IEND", b""))


pngs = {}
for s in (16, 32, 48, 64, 128, 256, 512, 1024):
    pngs[s] = png(s)
    with open(f"quran-{s}.png", "wb") as f:
        f.write(pngs[s])

# .ico with PNG-compressed entries (Vista and later).
sizes = (16, 32, 48, 64, 128, 256)
head = struct.pack("<HHH", 0, 1, len(sizes))
offset = 6 + 16 * len(sizes)
entries, data = b"", b""
for s in sizes:
    d = pngs[s]
    entries += struct.pack("<BBBBHHII", s % 256, s % 256, 0, 0, 1, 32, len(d), offset + len(data))
    data += d
with open("quran.ico", "wb") as f:
    f.write(head + entries + data)
