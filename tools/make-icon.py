"""Draws Osrung's icon: the dozing sentry of the splash screen, in his helmet, under a night sky.

Writes assets/icon.png (256 px, used for the window) and assets/osrung.ico (16 to 256 px, which
the build embeds in the program). Needs Pillow:  python tools/make-icon.py
"""

from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
S = 2048  # drawn this large, then scaled down, for smooth edges


def px(v):
    """A position on a 256 grid, in drawing pixels."""
    return v * S / 256


def poly(d, pts, fill):
    d.polygon([(px(x), px(y)) for x, y in pts], fill=fill)


def gradient(size, top, bottom):
    img = Image.new("RGB", (size, size))
    d = ImageDraw.Draw(img)
    for y in range(size):
        f = y / (size - 1)
        d.line([(0, y), (size, y)], fill=tuple(round(a + (b - a) * f) for a, b in zip(top, bottom)))
    return img


def draw():
    # Night sky, as in the splash, clipped to a rounded square.
    img = gradient(S, (10, 16, 40), (52, 76, 122)).convert("RGBA")
    d = ImageDraw.Draw(img, "RGBA")
    for x, y, r in [(205, 40, 2.6), (170, 22, 1.8), (228, 92, 2.0), (30, 112, 1.8), (112, 20, 1.6)]:
        d.ellipse([px(x - r), px(y - r), px(x + r), px(y + r)], fill=(235, 240, 255, 230))
    d.ellipse([px(14), px(14), px(70), px(70)], fill=(250, 244, 214, 28))
    d.ellipse([px(26), px(26), px(58), px(58)], fill=(246, 240, 210, 255))
    d.ellipse([px(32), px(32), px(38), px(38)], fill=(226, 220, 192, 255))
    d.ellipse([px(46), px(44), px(51), px(49)], fill=(226, 220, 192, 255))

    steel, steel_hi, steel_lo = (176, 186, 200), (214, 222, 232), (112, 122, 140)
    ink = (38, 30, 36)

    # Shoulders in mail, under a red tabard.
    poly(d, [(36, 256), (50, 206), (92, 190), (164, 190), (206, 206), (220, 256)], (120, 128, 142))
    poly(d, [(98, 192), (158, 192), (170, 256), (86, 256)], (150, 44, 48))
    # Face.
    poly(d, [(80, 120), (176, 120), (172, 168), (150, 196), (106, 196), (84, 168)], (226, 170, 132))
    poly(d, [(84, 150), (172, 150), (172, 168), (150, 196), (106, 196), (84, 168)], (205, 148, 112))
    # Helmet: a dome, a brim, a nasal bar and cheek pieces.
    d.pieslice([px(62), px(34), px(194), px(170)], 180, 360, fill=steel)
    d.pieslice([px(62), px(34), px(194), px(170)], 180, 360, fill=steel)
    poly(d, [(62, 102), (194, 102), (194, 124), (62, 124)], steel)
    d.pieslice([px(78), px(44), px(150), px(112)], 190, 290, fill=steel_hi)
    poly(d, [(62, 102), (194, 102), (194, 112), (62, 112)], steel_lo)
    d.rounded_rectangle([px(120), px(36), px(136), px(124)], radius=px(4), fill=steel_hi)
    poly(d, [(118, 118), (138, 118), (136, 176), (128, 184), (120, 176)], steel)
    poly(d, [(122, 118), (128, 118), (128, 180), (122, 174)], steel_hi)
    poly(d, [(62, 118), (84, 118), (84, 166), (72, 150)], steel_lo)
    poly(d, [(194, 118), (172, 118), (172, 166), (184, 150)], steel_lo)
    # Plume.
    d.ellipse([px(112), px(14), px(144), px(46)], fill=(190, 52, 58))
    d.ellipse([px(118), px(18), px(132), px(32)], fill=(222, 96, 98))
    # Eyes, half shut: the lid is a heavy line over a sliver of eye.
    for cx in (100, 156):
        d.pieslice([px(cx - 12), px(128), px(cx + 12), px(152)], 0, 180, fill=(246, 244, 236))
        d.pieslice([px(cx - 6), px(134), px(cx + 6), px(146)], 0, 180, fill=ink)
        d.line([(px(cx - 14), px(130)), (px(cx + 14), px(130))], fill=ink, width=round(px(4.5)))
    # A small, contented mouth.
    d.arc([px(112), px(168), px(144), px(188)], 20, 160, fill=ink, width=round(px(3)))

    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, S - 1, S - 1], radius=px(48), fill=255)
    out = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    out.paste(img, (0, 0), mask)
    return out


def main():
    big = draw()
    assets = ROOT / "assets"
    big.resize((256, 256), Image.LANCZOS).save(assets / "icon.png", optimize=True)
    sizes = [16, 24, 32, 48, 64, 128, 256]
    frames = [big.resize((n, n), Image.LANCZOS) for n in sizes]
    frames[-1].save(assets / "osrung.ico", sizes=[(n, n) for n in sizes], append_images=frames[:-1])


main()
