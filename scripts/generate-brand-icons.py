#!/usr/bin/env python3
"""Regenerate brand/icons from brand/logo-mark.svg.

Requires cairosvg and Pillow: python3 -m pip install cairosvg pillow
"""
import io
import pathlib
import struct

import cairosvg
from PIL import Image, ImageDraw, ImageFont

ROOT = pathlib.Path(__file__).resolve().parents[1]
SOURCE = ROOT / "brand/logo-mark.svg"
OUT = ROOT / "brand/icons"
SIZES = (16, 32, 64, 128, 256, 512, 1024)


def render(size: int) -> Image.Image:
    data = cairosvg.svg2png(url=str(SOURCE), output_width=size, output_height=size)
    return Image.open(io.BytesIO(data)).convert("RGBA")


def icns(images: dict[int, Image.Image]) -> bytes:
    # PNG-backed ICNS entries; macOS accepts these since 10.7.
    kinds = {16: b"icp4", 32: b"icp5", 64: b"icp6", 128: b"ic07",
             256: b"ic08", 512: b"ic09", 1024: b"ic10"}
    body = b""
    for size, kind in kinds.items():
        buffer = io.BytesIO()
        images[size].save(buffer, format="PNG")
        payload = buffer.getvalue()
        body += kind + struct.pack(">I", len(payload) + 8) + payload
    return b"icns" + struct.pack(">I", len(body) + 8) + body


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    images = {}
    for size in SIZES:
        image = render(size)
        images[size] = image
        image.save(OUT / f"icon-{size}.png")
    images[512].save(OUT / "icon.png")
    images[256].save(OUT / "icon.ico", sizes=[(s, s) for s in (16, 32, 64, 128, 256)])
    (OUT / "icon.icns").write_bytes(icns(images))
    splash = Image.new("RGBA", (1280, 720), "#0c0a09")
    mark = render(480)
    splash.alpha_composite(mark, (400, 96))
    draw = ImageDraw.Draw(splash)
    bold = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"
    regular = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
    draw.text((640, 620), "Cortex", font=ImageFont.truetype(bold, 64),
              fill="#e7e5e4", anchor="mm")
    draw.text((640, 678), "كورتكس · لغة برمجة كاملة", font=ImageFont.truetype(regular, 34),
              fill="#a8a29e", anchor="mm", direction="rtl", language="ar")
    splash.save(OUT / "splash.png")
    print(f"wrote {len(SIZES)} PNGs, icon.ico, icon.icns and splash.png")


if __name__ == "__main__":
    main()
