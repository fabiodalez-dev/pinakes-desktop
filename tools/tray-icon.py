#!/usr/bin/env python3
"""The icon beside the clock, drawn from the logo: `python3 tools/tray-icon.py` rewrites app/icons/tray.rgba.

The file is the white sign of app/icons/source.png alone, black on nothing, 66 points a side, as raw RGBA: the window
reads it as it is (app/src/tray.rs), and macOS colours it as the menu bar wants. It needs Pillow, and is run by hand
only when the logo changes. `--preview` also writes how it looks on a light and on a dark bar, in target/."""
import sys
from pathlib import Path
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SIDE, EDGE = 66, 4

logo = Image.open(ROOT / 'app/icons/source.png').convert('RGBA')
sign = Image.new('L', logo.size, 0)
src, out = logo.load(), sign.load()
for y in range(logo.size[1]):
    for x in range(logo.size[0]):
        r, g, b, a = src[x, y]
        # the sign is the white of the square: as opaque as the point is white, and nothing where the square is not
        if a >= 250 and min(r, g, b) >= 60:
            out[x, y] = min(255, int((min(r, g, b) - 60) * 255 / 180))
sign = sign.crop(sign.getbbox())
k = (SIDE - 2 * EDGE) / max(sign.size)
sign = sign.resize((max(1, round(sign.size[0] * k)), max(1, round(sign.size[1] * k))), Image.LANCZOS)
alpha = Image.new('L', (SIDE, SIDE), 0)
alpha.paste(sign, ((SIDE - sign.size[0]) // 2, (SIDE - sign.size[1]) // 2))
black = Image.new('L', (SIDE, SIDE), 0)
(ROOT / 'app/icons/tray.rgba').write_bytes(Image.merge('RGBA', (black, black, black, alpha)).tobytes())
if '--preview' in sys.argv:
    for name, bar, ink in (('light', (236, 236, 236), (0, 0, 0)), ('dark', (40, 40, 40), (255, 255, 255))):
        big = alpha.resize((SIDE * 4, SIDE * 4), Image.NEAREST)
        shot = Image.new('RGB', big.size, bar)
        shot.paste(Image.new('RGB', big.size, ink), (0, 0), big)
        shot.save(ROOT / f'target/tray-{name}.png')
