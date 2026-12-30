#!/usr/bin/env python3
"""Render Parallax extension PNGs and the Windows executable resource from the site icon."""
import argparse
import struct
import zlib
from pathlib import Path
from xml.etree import ElementTree as ET

TRACKER = Path(__file__).resolve().parents[2]
CANONICAL = TRACKER / "crates/server/static/parallax-icon.svg"
EXTENSION_ICONS = Path(__file__).resolve().parents[1] / "src/icons"
WINDOWS_ICON = TRACKER / "packaging/parallax-icon.res"
SIZES = (16, 32, 48, 128)
WINDOWS_SIZES = (16, 24, 32, 48, 64, 256)


def read_icon():
    svg = ET.parse(CANONICAL).getroot()
    if svg.get("viewBox") != "0 0 64 64":
        raise ValueError("the Parallax icon must use its 64-unit canvas")
    shapes = []
    for rect in svg.findall("{http://www.w3.org/2000/svg}rect"):
        cx, cy = (float(rect.get(axis, "0")) for axis in ("x", "y"))
        w, h, r = (float(rect.get(axis, "0")) for axis in ("width", "height", "rx"))
        shapes.append((cx, cy, w, h, r, bytes.fromhex(rect.attrib["fill"].lstrip("#"))))
    paths = svg.findall("{http://www.w3.org/2000/svg}path")
    if len(shapes) != 3 or len(paths) != 1:
        raise ValueError("expected the background, two squares and their overlap in the Parallax icon")
    # The one path is where the two squares overlap, so it is drawn as exactly that.
    return shapes, bytes.fromhex(paths[0].attrib["fill"].lstrip("#"))


def inside(shape, x, y):
    cx, cy, w, h, radius, _ = shape
    if not (cx <= x < cx + w and cy <= y < cy + h):
        return False
    dx = x - min(max(x, cx + radius), cx + w - radius)
    dy = y - min(max(y, cy + radius), cy + h - radius)
    return dx * dx + dy * dy <= radius * radius


def sample(icon, x, y):
    (background, back, front), overlap = icon
    if not inside(background, x, y):
        return None
    on_back, on_front = inside(back, x, y), inside(front, x, y)
    if on_back and on_front:
        return overlap
    if on_front:
        return front[5]
    return back[5] if on_back else background[5]


def render(shapes, size):
    rows = []
    offsets = (0.25, 0.75)
    for y in range(size):
        row = bytearray([0])  # PNG filter: none.
        for x in range(size):
            subpixels = [
                pixel
                for dy in offsets
                for dx in offsets
                if (pixel := sample(shapes, (x + dx) * 64 / size, (y + dy) * 64 / size)) is not None
            ]
            if not subpixels:
                row.extend((0, 0, 0, 0))
                continue
            count = len(subpixels)
            row.extend(round(sum(p[channel] for p in subpixels) / count) for channel in range(3))
            row.append(round(count * 255 / 4))
        rows.append(bytes(row))
    return rows


def png(rows, size):
    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(b"".join(rows), 9)) + chunk(b"IEND", b"")


def windows_resource(images):
    # Microsoft .res file header then individual RT_ICON entries and the RT_GROUP_ICON index.
    def resource(kind, key, body):
        language, flags = (0x0409, 0x1010) if kind else (0, 0)
        header = struct.pack("<IIHHHHIHHII", len(body), 32, 0xFFFF, kind, 0xFFFF, key, 0, flags, language, 0, 0)
        return header + body + b"\0" * (-len(body) % 4)

    group = bytearray(struct.pack("<HHH", 0, 1, len(images)))
    data = bytearray(resource(0, 0, b""))
    for key, (size, image) in enumerate(images, 1):
        data.extend(resource(3, key, image))
        group.extend(struct.pack("<BBBBHHIH", size % 256, size % 256, 0, 0, 1, 32, len(image), key))
    data.extend(resource(14, 1, group))
    return bytes(data)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true", help="only check that checked-in assets match")
    args = parser.parse_args()
    shapes = read_icon()
    images = {size: png(render(shapes, size), size) for size in sorted(set(SIZES + WINDOWS_SIZES))}
    outputs = {EXTENSION_ICONS / f"icon-{size}.png": images[size] for size in SIZES}
    outputs[WINDOWS_ICON] = windows_resource([(size, images[size]) for size in WINDOWS_SIZES])
    for path, data in outputs.items():
        if args.check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"outdated icon: {path}")
        else:
            path.write_bytes(data)


if __name__ == "__main__":
    main()
