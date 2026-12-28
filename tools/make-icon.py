"""Draws Osrung's icon: a screen showing a crescent moon, on the dark tile the other CodeGator apps use.

Writes assets/icon.png (256 px, used for the window) and assets/osrung.ico (16 to 256 px, which
the build embeds in the program). Needs Pillow:  python tools/make-icon.py
"""

from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
S = 1024  # drawn this large, then scaled down, for smooth edges

GROUND = (22, 34, 44, 255)
FRAME = (96, 140, 200, 255)
ACCENT = (250, 210, 30, 255)


def draw():
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([48, 48, S - 48, S - 48], 190, fill=GROUND)

    # The monitor: a frame, with its stand and foot.
    d.rounded_rectangle([160, 210, S - 160, 690], 70, fill=FRAME)
    d.rectangle([450, 690, 574, 780], fill=FRAME)
    d.rounded_rectangle([340, 760, S - 340, 820], 30, fill=FRAME)

    # The screen, holding a crescent moon: a disc with a second disc of screen colour cut from it.
    screen = (22, 34, 44, 255)
    d.rounded_rectangle([212, 262, S - 212, 638], 36, fill=screen)
    moon = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    m = ImageDraw.Draw(moon)
    cx, cy, r = 470, 450, 130
    m.ellipse([cx - r, cy - r, cx + r, cy + r], fill=ACCENT)
    m.ellipse([cx - r + 85, cy - r - 50, cx + r + 85, cy + r - 50], fill=(0, 0, 0, 0))
    img.alpha_composite(moon)
    # Cutting with a transparent disc would punch through the tile, so the cut is redrawn flat:
    d.ellipse([cx - r + 85, cy - r - 50, cx + r + 85, cy + r - 50], fill=screen)
    # A star beside it, a four-point sparkle.
    sx, sy, a, b = 700, 380, 56, 14
    d.polygon([(sx, sy - a), (sx + b, sy - b), (sx + a, sy), (sx + b, sy + b),
               (sx, sy + a), (sx - b, sy + b), (sx - a, sy), (sx - b, sy - b)], fill=ACCENT)
    return img


def main():
    big = draw()
    assets = ROOT / "assets"
    big.resize((256, 256), Image.LANCZOS).save(assets / "icon.png", optimize=True)
    sizes = [16, 24, 32, 48, 64, 128, 256]
    frames = [big.resize((n, n), Image.LANCZOS) for n in sizes]
    frames[-1].save(assets / "osrung.ico", sizes=[(n, n) for n in sizes], append_images=frames[:-1])


main()
