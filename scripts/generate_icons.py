"""Generate high-quality anti-aliased assets/icon.png and assets/icon.ico
for RustyPSA using only Python standard library modules."""

from __future__ import annotations

import math
import os
import struct
import zlib


def clamp(v: float, lo: float = 0.0, hi: float = 1.0) -> float:
    return lo if v < lo else (hi if v > hi else v)


def mix(a: float, b: float, t: float) -> float:
    return a + (b - a) * t


def mix_rgb(c1: tuple[float, float, float], c2: tuple[float, float, float], t: float) -> tuple[float, float, float]:
    t = clamp(t)
    return (mix(c1[0], c2[0], t), mix(c1[1], c2[1], t), mix(c1[2], c2[2], t))


def alpha_blend(
    dst: tuple[float, float, float, float],
    src_rgb: tuple[float, float, float],
    src_a: float,
) -> tuple[float, float, float, float]:
    sa = clamp(src_a)
    da = dst[3]
    out_a = sa + da * (1.0 - sa)
    if out_a <= 1e-6:
        return (0.0, 0.0, 0.0, 0.0)
    r = (src_rgb[0] * sa + dst[0] * da * (1.0 - sa)) / out_a
    g = (src_rgb[1] * sa + dst[1] * da * (1.0 - sa)) / out_a
    b = (src_rgb[2] * sa + dst[2] * da * (1.0 - sa)) / out_a
    return (r, g, b, out_a)


def sdf_rounded_rect(px: float, py: float, cx: float, cy: float, hw: float, hh: float, r: float) -> float:
    qx = abs(px - cx) - hw + r
    qy = abs(py - cy) - hh + r
    outside = math.hypot(max(qx, 0.0), max(qy, 0.0))
    inside = min(max(qx, qy), 0.0)
    return outside + inside - r


def point_in_poly(x: float, y: float, poly: list[tuple[float, float]]) -> bool:
    inside = False
    n = len(poly)
    j = n - 1
    for i in range(n):
        xi, yi = poly[i]
        xj, yj = poly[j]
        if ((yi > y) != (yj > y)) and (x < (xj - xi) * (y - yi) / (yj - yi + 1e-12) + xi):
            inside = not inside
        j = i
    return inside


def dist_to_segment(px: float, py: float, ax: float, ay: float, bx: float, by: float) -> float:
    abx = bx - ax
    aby = by - ay
    apx = px - ax
    apy = py - ay
    denom = abx * abx + aby * aby
    t = clamp((apx * abx + apy * aby) / denom) if denom > 1e-12 else 0.0
    cx = ax + t * abx
    cy = ay + t * aby
    return math.hypot(px - cx, py - cy)


def sdf_poly(px: float, py: float, poly: list[tuple[float, float]]) -> float:
    d_min = 1e9
    n = len(poly)
    for i in range(n):
        ax, ay = poly[i]
        bx, by = poly[(i + 1) % n]
        d = dist_to_segment(px, py, ax, ay, bx, by)
        if d < d_min:
            d_min = d
    return -d_min if point_in_poly(px, py, poly) else d_min


BOLT_POLY = [
    (139.0, 76.0),
    (95.0, 136.0),
    (124.0, 136.0),
    (115.0, 182.0),
    (163.0, 121.0),
    (133.0, 121.0),
]

NODES = [
    (128.0, 58.0, (34.0, 211.0, 238.0)),   # Cyan
    (67.4, 163.0, (59.0, 130.0, 246.0)),   # Blue
    (188.6, 163.0, (245.0, 158.0, 11.0)),  # Amber
]


def render_icon(size: int) -> bytes:
    """Render RGBA8 pixel buffer for the given icon size (square)."""
    buf = bytearray(size * size * 4)
    scale = 256.0 / size

    for y in range(size):
        py = (y + 0.5) * scale
        for x in range(size):
            px = (x + 0.5) * scale

            col: tuple[float, float, float, float] = (0.0, 0.0, 0.0, 0.0)

            # Base rounded squircle
            d_bg = sdf_rounded_rect(px, py, 128.0, 128.0, 114.0, 114.0, 50.0)
            a_bg = clamp(0.5 - d_bg / (scale * 0.85))
            if a_bg > 0.0:
                diag = clamp((px + py) / 512.0)
                if diag < 0.55:
                    bg_rgb = mix_rgb((11.0, 18.0, 32.0), (15.0, 23.0, 42.0), diag / 0.55)
                else:
                    bg_rgb = mix_rgb((15.0, 23.0, 42.0), (30.0, 27.0, 75.0), (diag - 0.55) / 0.45)
                col = alpha_blend(col, bg_rgb, a_bg)

                # Subtle inner glow near bottom-right and top-left
                grad_t = clamp((px * 0.55 + py * 0.45) / 256.0)
                ring_grad = (
                    mix_rgb((34.0, 211.0, 238.0), (59.0, 130.0, 246.0), grad_t * 2.0)
                    if grad_t < 0.5
                    else mix_rgb((59.0, 130.0, 246.0), (245.0, 158.0, 11.0), (grad_t - 0.5) * 2.0)
                )

                # Border stroke
                d_border = abs(d_bg + 2.0) - 1.8
                a_border = clamp(0.5 - d_border / max(scale * 0.7, 0.6)) * 0.48
                if a_border > 0.0:
                    col = alpha_blend(col, ring_grad, a_border)

                # Subtle dashed outer reference circle
                dist_c = math.hypot(px - 128.0, py - 128.0)
                d_dash = abs(dist_c - 84.0) - 1.2
                if d_dash < scale:
                    ang = math.atan2(py - 128.0, px - 128.0)
                    if ((ang + math.pi) * 12.0) % (2.0 * math.pi) < math.pi * 0.95:
                        a_dash = clamp(0.5 - d_dash / max(scale * 0.8, 0.7)) * 0.35
                        col = alpha_blend(col, (100.0, 116.0, 139.0), a_dash)

                # Main glowing 3-phase bus ring
                d_ring = abs(dist_c - 70.0) - 5.2
                if d_ring < 18.0:
                    glow = math.exp(-max(d_ring, 0.0) * 0.28) * 0.32
                    col = alpha_blend(col, ring_grad, glow)
                a_ring = clamp(0.5 - d_ring / max(scale * 0.75, 0.65))
                if a_ring > 0.0:
                    col = alpha_blend(col, ring_grad, a_ring)

                # Three phase busbar nodes
                for nx, ny, nrgb in NODES:
                    dn = math.hypot(px - nx, py - ny)
                    a_n_out = clamp(0.5 - (dn - 10.5) / max(scale * 0.75, 0.65))
                    if a_n_out > 0.0:
                        col = alpha_blend(col, (11.0, 18.0, 32.0), a_n_out)
                    a_n_in = clamp(0.5 - (dn - 7.4) / max(scale * 0.75, 0.65))
                    if a_n_in > 0.0:
                        col = alpha_blend(col, nrgb, a_n_in)

                # Lightning bolt with amber glow
                d_bolt = sdf_poly(px, py, BOLT_POLY)
                if d_bolt < 16.0:
                    glow_b = math.exp(-max(d_bolt, 0.0) * 0.24) * 0.30
                    col = alpha_blend(col, (245.0, 158.0, 11.0), glow_b)

                a_bolt_outline = clamp(0.5 - (d_bolt - 2.6) / max(scale * 0.75, 0.65))
                if a_bolt_outline > 0.0:
                    col = alpha_blend(col, (11.0, 18.0, 32.0), a_bolt_outline)

                a_bolt = clamp(0.5 - d_bolt / max(scale * 0.75, 0.65))
                if a_bolt > 0.0:
                    bt = clamp((py - 76.0) / 106.0)
                    if bt < 0.5:
                        bolt_rgb = mix_rgb((254.0, 240.0, 138.0), (245.0, 158.0, 11.0), bt * 2.0)
                    else:
                        bolt_rgb = mix_rgb((245.0, 158.0, 11.0), (249.0, 115.0, 22.0), (bt - 0.5) * 2.0)
                    col = alpha_blend(col, bolt_rgb, a_bolt)

            idx = (y * size + x) * 4
            buf[idx] = int(clamp(col[0], 0.0, 255.0))
            buf[idx + 1] = int(clamp(col[1], 0.0, 255.0))
            buf[idx + 2] = int(clamp(col[2], 0.0, 255.0))
            buf[idx + 3] = int(clamp(col[3] * 255.0, 0.0, 255.0))

    return bytes(buf)


def encode_png(rgba: bytes, width: int, height: int) -> bytes:
    def chunk(ctype: bytes, data: bytes) -> bytes:
        crc = zlib.crc32(ctype + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + ctype + data + struct.pack(">I", crc)

    raw = bytearray()
    stride = width * 4
    for y in range(height):
        raw.append(0)  # Filter type None
        raw.extend(rgba[y * stride : (y + 1) * stride])

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    idat = zlib.compress(bytes(raw), level=9)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", idat) + chunk(b"IEND", b"")


def encode_ico(sizes: list[int]) -> bytes:
    entries: list[tuple[int, bytes]] = []
    for s in sizes:
        png = encode_png(render_icon(s), s, s)
        entries.append((s, png))

    # ICONDIR header
    out = bytearray(struct.pack("<HHH", 0, 1, len(entries)))
    offset = 6 + 16 * len(entries)
    dir_entries = bytearray()
    image_data = bytearray()
    for s, png in entries:
        w_byte = 0 if s >= 256 else s
        h_byte = 0 if s >= 256 else s
        dir_entries.extend(struct.pack("<BBBBHHII", w_byte, h_byte, 0, 0, 1, 32, len(png), offset))
        image_data.extend(png)
        offset += len(png)
    out.extend(dir_entries)
    out.extend(image_data)
    return bytes(out)


def main() -> None:
    os.makedirs("assets", exist_ok=True)
    png_256 = encode_png(render_icon(256), 256, 256)
    with open("assets/icon.png", "wb") as f:
        f.write(png_256)
    print(f"Wrote assets/icon.png ({len(png_256)} bytes)")

    ico = encode_ico([16, 24, 32, 48, 64, 128, 256])
    with open("assets/icon.ico", "wb") as f:
        f.write(ico)
    print(f"Wrote assets/icon.ico ({len(ico)} bytes)")


if __name__ == "__main__":
    main()
