"""Draw the Agent Atrium desktop icon at the sizes Windows requests."""
import struct
import sys
from pathlib import Path

PIXELS = (
    "................",
    ".##############.",
    ".##############.",
    ".###P######P###.",
    ".##PPP####PPP##.",
    ".##PPPPPPPPPP##.",
    ".##PMPPPPPPMP##.",
    ".##PMPPPPPPMP##.",
    ".##PPPPPPPPPP##.",
    ".###PPMMMMPP###.",
    ".#####PPPP#####.",
    ".####AAAAAA####.",
    ".###AAAAAAAA###.",
    ".##############.",
    ".##############.",
    "................",
)
COLORS = {
    ".": (0, 0, 0, 0),
    "#": (35, 38, 53, 255),
    "P": (253, 183, 201, 255),
    "M": (102, 53, 81, 255),
    "A": (114, 219, 196, 255),
}


def image(size):
    scale = size // 16
    rgba = bytes(channel for row in reversed(PIXELS) for _ in range(scale)
                 for pixel in row for _ in range(scale)
                 for channel in COLORS[pixel])
    bgra = b"".join(bytes((blue, green, red, alpha))
                    for red, green, blue, alpha in struct.iter_unpack("4B", rgba))
    header = struct.pack("<IiiHHIIiiII", 40, size, 2 * size, 1, 32, 0, len(bgra), 0, 0, 0, 0)
    mask = bytes(size * ((size + 31) // 32) * 4)
    return header + bgra + mask


sizes = (16, 32, 48, 64)
images = [image(size) for size in sizes]
offset = 6 + 16 * len(images)
directory = []
for size, data in zip(sizes, images):
    directory.append(struct.pack("<BBBBHHII", size, size, 0, 0, 1, 32, len(data), offset))
    offset += len(data)
Path(sys.argv[1]).write_bytes(struct.pack("<HHH", 0, 1, len(images)) + b"".join(directory + images))
