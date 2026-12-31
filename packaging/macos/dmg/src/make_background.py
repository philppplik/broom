"""Build the Broom macOS DMG background ("Drag to Applications" design).

Writes:
  packaging/macos/dmg/background.png       (660x420, 1x - the file Tauri copies into the DMG)
  packaging/macos/dmg/background@2x.png    (1320x840, 2x)

Pure vector drawing with pycairo (no external images, no network). The artwork is
drawn at 1x and 2x from the same coordinates, so both files match pixel for pixel.
Run:  python packaging/macos/dmg/src/make_background.py
"""

from pathlib import Path

import cairo

HERE = Path(__file__).resolve().parent
OUT = HERE.parent
W, H = 660, 420

# Icon slots drawn by Finder on top of this background. Keep in sync with the
# dmg positions in app/src-tauri/tauri.conf.json and packaging/macos/dmg/README.md.
APP_X, APP_Y = 180, 170
FOLDER_X, FOLDER_Y = 480, 170

SANS = "Segoe UI"
MONO = "Consolas"

# Brand tokens (same as the desktop app / design board)
INK = (0x0E / 255, 0x10 / 255, 0x18 / 255)
ACCENT = (0x7E / 255, 0xA8 / 255, 0xE8 / 255)
ACCENT_SOFT = (0x93 / 255, 0xB9 / 255, 0xF0 / 255)
ACCENT2 = (0xE0 / 255, 0xB2 / 255, 0x78 / 255)
BRIGHT = (0xF3 / 255, 0xF6 / 255, 0xFF / 255)


def rgb(hexstr: str):
    hexstr = hexstr.lstrip("#")
    return tuple(int(hexstr[i : i + 2], 16) / 255 for i in (0, 2, 4))


def set_font(ctx, family, size, bold=False):
    ctx.select_font_face(
        family,
        cairo.FONT_SLANT_NORMAL,
        cairo.FONT_WEIGHT_BOLD if bold else cairo.FONT_WEIGHT_NORMAL,
    )
    ctx.set_font_size(size)


def text_width(ctx, text, spacing=0.0):
    if spacing == 0:
        return ctx.text_extents(text).x_advance
    w = sum(ctx.text_extents(ch).x_advance for ch in text)
    return w + spacing * (len(text) - 1)


def draw_text(ctx, text, x, y, family, size, color, bold=False, spacing=0.0, anchor="start", alpha=1.0):
    set_font(ctx, family, size, bold)
    w = text_width(ctx, text, spacing)
    if anchor == "middle":
        x -= w / 2
    elif anchor == "end":
        x -= w
    ctx.set_source_rgba(*color, alpha)
    if spacing == 0:
        ctx.move_to(x, y)
        ctx.show_text(text)
        return w
    cx = x
    for ch in text:
        ctx.move_to(cx, y)
        ctx.show_text(ch)
        cx += ctx.text_extents(ch).x_advance + spacing
    return w


def rounded_rect(ctx, x, y, w, h, r):
    ctx.new_sub_path()
    ctx.arc(x + w - r, y + r, r, -1.5708, 0)
    ctx.arc(x + w - r, y + h - r, r, 0, 1.5708)
    ctx.arc(x + r, y + h - r, r, 1.5708, 3.1416)
    ctx.arc(x + r, y + r, r, 3.1416, 4.7124)
    ctx.close_path()


def line(ctx, x1, y1, x2, y2, color, width, alpha=1.0, cap=cairo.LINE_CAP_ROUND, dash=None):
    ctx.save()
    ctx.set_source_rgba(*color, alpha)
    ctx.set_line_width(width)
    ctx.set_line_cap(cap)
    if dash:
        ctx.set_dash(dash)
    ctx.move_to(x1, y1)
    ctx.line_to(x2, y2)
    ctx.stroke()
    ctx.restore()


def logo(ctx, x, y, size):
    """Broom logo, identical geometry to app/ui/logo.svg, scaled into a size x size box."""
    ctx.save()
    ctx.translate(x, y)
    ctx.scale(size / 128.0, size / 128.0)
    ctx.set_line_cap(cairo.LINE_CAP_ROUND)
    ctx.set_line_join(cairo.LINE_JOIN_ROUND)

    ctx.set_source_rgb(*ACCENT)
    ctx.set_line_width(9)
    ctx.move_to(103, 19)
    ctx.line_to(65, 73)
    ctx.stroke()

    ctx.set_source_rgb(*ACCENT2)
    ctx.move_to(103, 19)
    ctx.line_to(96, 28)
    ctx.stroke()

    ctx.move_to(50.5, 66.5)
    ctx.line_to(77.5, 85.5)
    ctx.line_to(66.7, 114.6)
    ctx.line_to(43.3, 107)
    ctx.line_to(26.7, 86.4)
    ctx.close_path()
    ctx.fill()

    ctx.set_source_rgb(*INK)
    ctx.set_line_width(3)
    for x1, y1, x2, y2 in ((57.3, 71, 33, 94), (64, 76.3, 50, 106), (70.7, 81.6, 60, 111)):
        ctx.move_to(x1, y1)
        ctx.line_to(x2, y2)
        ctx.stroke()

    ctx.set_source_rgb(*ACCENT)
    ctx.set_line_width(11)
    ctx.move_to(50.5, 66.5)
    ctx.line_to(77.5, 85.5)
    ctx.stroke()

    ctx.arc(34, 38, 3.2, 0, 6.2832)
    ctx.set_source_rgb(*ACCENT2)
    ctx.fill()
    ctx.arc(24, 56, 2.2, 0, 6.2832)
    ctx.set_source_rgb(*ACCENT)
    ctx.fill()
    ctx.arc(46, 26, 2.0, 0, 6.2832)
    ctx.set_source_rgb(*rgb("#e2e8fa"))
    ctx.fill()
    ctx.restore()


def radial(ctx, cx, cy, r, stops):
    g = cairo.RadialGradient(cx, cy, 0, cx, cy, r)
    for off, color, alpha in stops:
        g.add_color_stop_rgba(off, *color, alpha)
    ctx.set_source(g)
    ctx.paint()


def linear(ctx, x1, y1, x2, y2, stops):
    g = cairo.LinearGradient(x1, y1, x2, y2)
    for off, color, alpha in stops:
        g.add_color_stop_rgba(off, *color, alpha)
    ctx.set_source(g)
    ctx.paint()


def paint(ctx):
    # base gradient
    linear(ctx, 0.08 * W, 0, 0.92 * W, H, [
        (0.0, rgb("#182034"), 1),
        (0.5, rgb("#101627"), 1),
        (1.0, rgb("#0a0d17"), 1),
    ])
    # brand glows
    radial(ctx, 0.26 * W, 0.30 * H, 0.62 * W, [
        (0.0, ACCENT, 0.30),
        (0.55, ACCENT, 0.07),
        (1.0, ACCENT, 0.0),
    ])
    radial(ctx, 0.77 * W, 0.76 * H, 0.58 * W, [
        (0.0, ACCENT2, 0.20),
        (0.6, ACCENT2, 0.04),
        (1.0, ACCENT2, 0.0),
    ])

    # subtle dot lattice
    ctx.set_source_rgba(1, 1, 1, 0.06)
    for y in range(10, H, 18):
        for x in range(10, W, 18):
            ctx.arc(x, y, 0.9, 0, 6.2832)
            ctx.fill()

    # soft light pool under each icon slot (Finder draws the real icons on top)
    radial(ctx, APP_X, APP_Y, 104, [
        (0.0, rgb("#9dc0f5"), 0.20),
        (0.62, ACCENT, 0.07),
        (1.0, ACCENT, 0.0),
    ])
    radial(ctx, FOLDER_X, FOLDER_Y, 104, [
        (0.0, ACCENT2, 0.16),
        (0.62, ACCENT2, 0.05),
        (1.0, ACCENT2, 0.0),
    ])

    # top sheen + vignette
    ctx.save()
    ctx.rectangle(0, 0, W, 120)
    ctx.clip()
    linear(ctx, 0, 0, 0, 120, [(0.0, (1, 1, 1), 0.07), (1.0, (1, 1, 1), 0.0)])
    ctx.restore()
    radial(ctx, 0.5 * W, 0.46 * H, 0.78 * max(W, H), [
        (0.55, (0, 0, 0), 0.0),
        (1.0, (0, 0, 0), 0.42),
    ])

    # ---- top bar
    logo(ctx, 26, 15, 20)
    draw_text(ctx, "BROOM", 54, 30, SANS, 12.5, rgb("#dbe2f6"), bold=True, spacing=2.4)
    # version pill
    ctx.save()
    rounded_rect(ctx, 128, 19, 40, 14, 7)
    ctx.set_source_rgba(1, 1, 1, 0.06)
    ctx.fill_preserve()
    ctx.set_source_rgba(1, 1, 1, 0.14)
    ctx.set_line_width(0.8)
    ctx.stroke()
    ctx.restore()
    draw_text(ctx, "3.7.0", 148, 29, MONO, 8.5, rgb("#a7b2d2"), anchor="middle")
    draw_text(ctx, "macOS 12+ · Apple silicon + Intel", 634, 29.5, MONO, 8.5, rgb("#7f8bb0"), spacing=0.6, anchor="end")
    line(ctx, 26, 46, 634, 46, (1, 1, 1), 1, alpha=0.07, cap=cairo.LINE_CAP_BUTT)

    # ---- headline
    draw_text(ctx, "Drag Broom into Applications", W / 2, 80, SANS, 23.5, BRIGHT, bold=True, spacing=-0.2, anchor="middle")
    draw_text(
        ctx,
        "Then open it from Launchpad. Nothing else on your Mac is changed.",
        W / 2,
        101,
        SANS,
        11.5,
        rgb("#a7b1cf"),
        anchor="middle",
    )

    # ---- arrow between the two icon slots
    line(ctx, 266, APP_Y, 392, APP_Y, ACCENT, 9, alpha=0.22)
    line(ctx, 266, APP_Y, 392, APP_Y, ACCENT_SOFT, 2.6, dash=[0.1, 9.2])
    ctx.save()
    ctx.set_source_rgba(*ACCENT_SOFT, 1)
    ctx.set_line_width(2.6)
    ctx.set_line_cap(cairo.LINE_CAP_ROUND)
    ctx.set_line_join(cairo.LINE_JOIN_ROUND)
    ctx.move_to(390, APP_Y - 11)
    ctx.line_to(403, APP_Y)
    ctx.line_to(390, APP_Y + 11)
    ctx.stroke()
    ctx.restore()
    draw_text(ctx, "DRAG TO INSTALL", W / 2, APP_Y + 31, MONO, 8.5, ACCENT_SOFT, bold=True, spacing=2.6, anchor="middle", alpha=0.92)

    # ---- footer hint (kept above y=380 so a Finder title bar can never clip it)
    line(ctx, 110, 344, 550, 344, (1, 1, 1), 1, alpha=0.08, cap=cairo.LINE_CAP_BUTT)
    draw_text(
        ctx,
        "Broom 3.7.0 · MIT · no telemetry · one app, every module",
        W / 2,
        366,
        MONO,
        9,
        rgb("#8d98b9"),
        spacing=0.4,
        anchor="middle",
    )


def render(path: Path, scale: int):
    surface = cairo.ImageSurface(cairo.FORMAT_ARGB32, W * scale, H * scale)
    ctx = cairo.Context(surface)
    ctx.scale(scale, scale)
    ctx.set_antialias(cairo.ANTIALIAS_BEST)
    paint(ctx)
    surface.write_to_png(str(path))


def main():
    render(OUT / "background.png", 1)
    render(OUT / "background@2x.png", 2)
    try:
        from PIL import Image

        for name in ("background.png", "background@2x.png"):
            with Image.open(OUT / name) as im:
                print(f"{name}: {im.size[0]}x{im.size[1]} mode={im.mode}")
    except Exception as exc:  # Pillow is optional, dimensions are fixed above anyway
        print("wrote PNGs (no Pillow check:", exc, ")")


if __name__ == "__main__":
    main()
