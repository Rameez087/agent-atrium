"""Bake DM Sans Bold glyph coverage at compact and standard desktop sizes."""
from pathlib import Path
from PIL import ImageFont
import sys

data = bytearray()
for size in (11, 17, 33):
    font = ImageFont.truetype(sys.argv[1], size, layout_engine=ImageFont.Layout.BASIC)
    for code in range(32, 256):
        char = chr(code) if code < 127 or code >= 160 else "?"
        mask, (x, y) = font.getmask2(char, mode="L", anchor="ls")
        w, h = mask.size
        advance = round(font.getlength(char))
        data.extend([advance, w, h, x + 64, y + 64])
        data.extend(bytes(mask))
Path(__file__).with_name("type.bin").write_bytes(data)
