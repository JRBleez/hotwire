"""Hotwire's Steam artwork: capsule, wide capsule, hero, logo.

Run from the repo root: python tools/steam-art.py  (needs fonttools brotli cairocffi numpy pillow)
Writes launcher/src-tauri/steam/{capsule,wide,hero}.jpg and logo.png.

Dark asphalt, the launcher's siren red/blue glow, the HOTWIRE wordmark (Archivo
Black Italic, as in the launcher) with its stars, and a red and a blue wire
twisting into a spark.
"""
import math
import random
import sys

import cairocffi as cairo
import numpy as np
from fontTools.pens.basePen import BasePen
from fontTools.ttLib import TTFont

def archivo_wide():
    """The launcher's Archivo italic at Black weight, a little wide."""
    from fontTools.varLib import instancer
    f = TTFont("launcher/src/fonts/archivo-italic-latin.woff2")
    f.flavor = None
    return instancer.instantiateVariableFont(f, {"wght": 900, "wdth": 112})


FONT = archivo_wide()
GLYPHS = FONT.getGlyphSet()
CMAP = FONT.getBestCmap()
UPM = FONT["head"].unitsPerEm

RED = (1.0, 0.188, 0.251)
BLUE = (0.184, 0.42, 1.0)
FG = (0.949, 0.949, 0.953)
BG = (0.043, 0.043, 0.047)


class CairoPen(BasePen):
    def __init__(self, ctx):
        super().__init__(GLYPHS)
        self.ctx = ctx

    def _moveTo(self, p):
        self.ctx.move_to(*p)

    def _lineTo(self, p):
        self.ctx.line_to(*p)

    def _curveToOne(self, a, b, c):
        self.ctx.curve_to(*a, *b, *c)

    def _closePath(self):
        self.ctx.close_path()


def text_width(text, size, track=0.06):
    units = sum(GLYPHS[CMAP[ord(c)]].width + track * UPM for c in text) - track * UPM
    return units * size / UPM


def text_path(ctx, text, x, baseline, size, track=0.06):
    s = size / UPM
    for c in text:
        g = GLYPHS[CMAP[ord(c)]]
        ctx.save()
        ctx.translate(x, baseline)
        ctx.scale(s, -s)
        g.draw(CairoPen(ctx))
        ctx.restore()
        x += (g.width + track * UPM) * s


def wordmark(ctx, cx, baseline, size, outline=True):
    """HOTWIRE centred on cx, white with the icon's black outline and a soft shadow."""
    w = text_width("HOTWIRE", size)
    x = cx - w / 2
    # shadow
    ctx.save()
    for i, a in enumerate([0.10, 0.08, 0.06, 0.04]):
        ctx.new_path()
        text_path(ctx, "HOTWIRE", x + size * 0.02, baseline + size * (0.03 + 0.015 * i), size)
        ctx.set_source_rgba(0, 0, 0, a * 3)
        ctx.set_line_width(size * (0.10 + 0.05 * i))
        ctx.set_line_join(cairo.LINE_JOIN_ROUND)
        ctx.stroke()
    ctx.restore()
    ctx.new_path()
    text_path(ctx, "HOTWIRE", x, baseline, size)
    if outline:
        ctx.set_source_rgb(0, 0, 0)
        ctx.set_line_width(size * 0.075)
        ctx.set_line_join(cairo.LINE_JOIN_ROUND)
        ctx.stroke_preserve()
    # a faint top-to-bottom sheen on the letters
    grad = cairo.LinearGradient(0, baseline - size * 0.75, 0, baseline)
    grad.add_color_stop_rgb(0, 1, 1, 1)
    grad.add_color_stop_rgb(1, 0.86, 0.86, 0.88)
    ctx.set_source(grad)
    ctx.fill()
    return w


def star_path(ctx, cx, cy, r):
    for i in range(10):
        a = -math.pi / 2 + i * math.pi / 5
        rr = r if i % 2 == 0 else r * 0.45
        # lean the stars with the italic
        x = cx + rr * math.cos(a) - (rr * math.sin(a)) * 0.0
        y = cy + rr * math.sin(a)
        (ctx.move_to if i == 0 else ctx.line_to)(x, y)
    ctx.close_path()


def stars(ctx, cx, cy, r, filled=5, total=6):
    gap = r * 2.25
    x0 = cx - gap * (total - 1) / 2
    for i in range(total):
        ctx.new_path()
        star_path(ctx, x0 + i * gap, cy, r)
        ctx.set_source_rgb(0, 0, 0)
        ctx.set_line_width(r * 0.28)
        ctx.set_line_join(cairo.LINE_JOIN_ROUND)
        ctx.stroke_preserve()
        if i < filled:
            ctx.set_source_rgb(*FG)
        else:
            ctx.set_source_rgb(0.2, 0.2, 0.22)
        ctx.fill()


def glow(ctx, x, y, rx, ry, color, alpha):
    ctx.save()
    ctx.translate(x, y)
    ctx.scale(rx, ry)
    g = cairo.RadialGradient(0, 0, 0, 0, 0, 1)
    g.add_color_stop_rgba(0, *color, alpha)
    g.add_color_stop_rgba(0.45, *color, alpha * 0.45)
    g.add_color_stop_rgba(1, *color, 0)
    ctx.set_source(g)
    ctx.arc(0, 0, 1, 0, 2 * math.pi)
    ctx.fill()
    ctx.restore()


def background(ctx, w, h, red_at, blue_at, glow_r):
    ctx.set_source_rgb(*BG)
    ctx.paint()
    base = cairo.RadialGradient(w / 2, h * 0.45, 0, w / 2, h * 0.45, max(w, h) * 0.75)
    base.add_color_stop_rgb(0, 0.12, 0.12, 0.135)
    base.add_color_stop_rgb(1, 0.035, 0.035, 0.04)
    ctx.set_source(base)
    ctx.paint()
    glow(ctx, *red_at, glow_r[0], glow_r[1], RED, 0.55)
    glow(ctx, *blue_at, glow_r[0], glow_r[1], BLUE, 0.55)


def streaks(ctx, w, h, n, seed, alpha=0.06):
    """Thin slanted speed lines at the wordmark's italic angle."""
    rnd = random.Random(seed)
    slant = 0.21
    for _ in range(n):
        x = rnd.uniform(-0.2 * w, 1.1 * w)
        y = rnd.uniform(0, h)
        length = rnd.uniform(0.08, 0.3) * max(w, h)
        ctx.new_path()
        ctx.move_to(x, y)
        ctx.line_to(x + length * slant, y - length)
        ctx.set_line_width(rnd.uniform(0.6, 2.2) * max(w, h) / 900)
        ctx.set_source_rgba(1, 1, 1, rnd.uniform(0.3, 1) * alpha)
        ctx.stroke()


def grain(surface, amount=10, seed=7):
    """Asphalt grain: a little noise on every pixel."""
    w, h = surface.get_width(), surface.get_height()
    surface.flush()
    buf = np.ndarray((h, surface.get_stride() // 4, 4), np.uint8, surface.get_data())[:, :w]
    rng = np.random.default_rng(seed)
    noise = rng.integers(-amount, amount + 1, (h, w, 1), dtype=np.int16)
    rgb = buf[:, :, :3].astype(np.int16) + noise
    buf[:, :, :3] = np.clip(rgb, 0, 255).astype(np.uint8)
    surface.mark_dirty()


def vignette(ctx, w, h, strength=0.6):
    v = cairo.RadialGradient(w / 2, h / 2, min(w, h) * 0.35, w / 2, h / 2, max(w, h) * 0.8)
    v.add_color_stop_rgba(0, 0, 0, 0, 0)
    v.add_color_stop_rgba(1, 0, 0, 0, strength)
    ctx.set_source(v)
    ctx.paint()


def wire(ctx, pts, color, width):
    """An insulated wire along a cubic path: dark edge, colour, highlight."""
    def path():
        ctx.new_path()
        ctx.move_to(*pts[0])
        for i in range(1, len(pts), 3):
            ctx.curve_to(*pts[i], *pts[i + 1], *pts[i + 2])
    ctx.set_line_cap(cairo.LINE_CAP_ROUND)
    ctx.set_line_join(cairo.LINE_JOIN_ROUND)
    path()
    ctx.set_source_rgba(0, 0, 0, 0.55)
    ctx.set_line_width(width * 1.5)
    ctx.stroke()
    path()
    dark = tuple(c * 0.55 for c in color)
    ctx.set_source_rgb(*dark)
    ctx.set_line_width(width)
    ctx.stroke()
    path()
    ctx.set_source_rgb(*color)
    ctx.set_line_width(width * 0.7)
    ctx.stroke()
    path()
    ctx.set_source_rgba(1, 1, 1, 0.35)
    ctx.set_line_width(width * 0.16)
    ctx.stroke()


def copper(ctx, a, b, width):
    """The stripped end: a short copper strand from a to b."""
    ctx.set_line_cap(cairo.LINE_CAP_ROUND)
    ctx.new_path()
    ctx.move_to(*a)
    ctx.line_to(*b)
    ctx.set_source_rgb(0.42, 0.24, 0.1)
    ctx.set_line_width(width * 0.55)
    ctx.stroke()
    ctx.new_path()
    ctx.move_to(*a)
    ctx.line_to(*b)
    ctx.set_source_rgb(0.93, 0.6, 0.3)
    ctx.set_line_width(width * 0.32)
    ctx.stroke()


def spark(ctx, x, y, r, seed=3):
    """A hot white-gold spark with rays and a few flying bits."""
    rnd = random.Random(seed)
    glow(ctx, x, y, r * 3.2, r * 3.2, (1.0, 0.55, 0.2), 0.45)
    glow(ctx, x, y, r * 1.6, r * 1.6, (1.0, 0.85, 0.55), 0.8)
    ctx.set_line_cap(cairo.LINE_CAP_ROUND)
    for i in range(14):
        a = i * 2 * math.pi / 14 + rnd.uniform(-0.15, 0.15)
        ln = r * rnd.uniform(1.1, 2.6)
        ctx.new_path()
        ctx.move_to(x, y)
        ctx.line_to(x + ln * math.cos(a), y + ln * math.sin(a))
        ctx.set_source_rgba(1, 0.93, 0.75, 0.85)
        ctx.set_line_width(r * rnd.uniform(0.05, 0.12))
        ctx.stroke()
    for _ in range(26):
        a = rnd.uniform(0, 2 * math.pi)
        d = r * rnd.uniform(1.4, 4.2)
        px, py = x + d * math.cos(a), y + d * math.sin(a) + r * 0.6
        tail = r * rnd.uniform(0.2, 0.6)
        ctx.new_path()
        ctx.move_to(px, py)
        ctx.line_to(px - tail * math.cos(a), py - tail * math.sin(a))
        ctx.set_source_rgba(1, rnd.uniform(0.6, 0.9), 0.4, rnd.uniform(0.5, 1))
        ctx.set_line_width(r * 0.07)
        ctx.stroke()
    core = cairo.RadialGradient(x, y, 0, x, y, r * 0.55)
    core.add_color_stop_rgba(0, 1, 1, 1, 1)
    core.add_color_stop_rgba(0.6, 1, 0.97, 0.85, 0.9)
    core.add_color_stop_rgba(1, 1, 0.8, 0.5, 0)
    ctx.set_source(core)
    ctx.arc(x, y, r * 0.55, 0, 2 * math.pi)
    ctx.fill()


def wires_to_spark(ctx, s, sx, sy, red_from, blue_from, width, bend):
    """Red wire from red_from, blue from blue_from, crossing once, tips meeting at the spark."""
    gap = width * 0.9
    rx, ry = red_from
    bx, by = blue_from
    red_end = (sx - gap * 2.0, sy + gap * 0.5)
    blue_end = (sx + gap * 2.0, sy + gap * 0.5)
    wire(ctx, [(rx, ry), (rx + bend[0], ry + bend[1]), (red_end[0] - bend[2], red_end[1] + bend[3]), red_end], RED, width)
    wire(ctx, [(bx, by), (bx - bend[0], by + bend[1]), (blue_end[0] + bend[2], blue_end[1] + bend[3]), blue_end], BLUE, width)
    copper(ctx, red_end, (sx - gap * 0.25, sy), width)
    copper(ctx, blue_end, (sx + gap * 0.25, sy), width)
    spark(ctx, sx, sy, width * 1.6 * s)


def new(w, h, alpha=False):
    surface = cairo.ImageSurface(cairo.FORMAT_ARGB32 if alpha else cairo.FORMAT_RGB24, w, h)
    return surface, cairo.Context(surface)


def capsule():
    w, h = 600, 900
    surface, ctx = new(w, h)
    background(ctx, w, h, (40, 520), (560, 520), (380, 520))
    streaks(ctx, w, h, 40, 1)
    wires_to_spark(ctx, 1, w / 2, 300, (-30, 920), (630, 920), 26, (80, -380, 110, 150))
    size = 520 / text_width("HOTWIRE", 1)
    wordmark(ctx, w / 2 - 4, 640, size)
    stars(ctx, w / 2, 690, 16)
    vignette(ctx, w, h, 0.55)
    grain(surface, 6)
    surface.write_to_png("capsule.png")


def wide():
    w, h = 920, 430
    surface, ctx = new(w, h)
    background(ctx, w, h, (90, 230), (830, 230), (420, 300))
    streaks(ctx, w, h, 40, 2)
    wires_to_spark(ctx, 1, w / 2, 120, (-30, 210), (950, 210), 18, (220, -40, 150, 120))
    wordmark(ctx, w / 2 - 5, 300, 132)
    stars(ctx, w / 2, 350, 14)
    vignette(ctx, w, h, 0.5)
    grain(surface, 6)
    surface.write_to_png("wide.png")


def hero():
    w, h = 3840, 1240
    surface, ctx = new(w, h)
    background(ctx, w, h, (800, 640), (3300, 560), (1500, 900))
    streaks(ctx, w, h, 120, 3, 0.05)
    # Steam puts the logo over the left; the spark sits on the right.
    wires_to_spark(ctx, 1, 2780, 560, (1900, 1300), (3900, 1100), 64, (500, -420, 420, 300))
    vignette(ctx, w, h, 0.5)
    grain(surface, 5)
    surface.write_to_png("hero.png")


def logo():
    size = 300
    w = int(text_width("HOTWIRE", size) + size * 0.7)
    h = int(size * 1.5)
    surface, ctx = new(w, h, alpha=True)
    wordmark(ctx, w / 2 - size * 0.04, size * 0.98, size)
    stars(ctx, w / 2, size * 1.24, size * 0.12)
    surface.write_to_png("logo.png")


if __name__ == "__main__":
    import os
    from PIL import Image
    out = "launcher/src-tauri/steam"
    os.makedirs(out, exist_ok=True)
    os.chdir(out)
    capsule()
    wide()
    hero()
    logo()
    for name in ["capsule", "wide", "hero"]:
        Image.open(name + ".png").convert("RGB").save(name + ".jpg", quality=90, subsampling=0)
        os.remove(name + ".png")
    lg = Image.open("logo.png")
    lg.resize((1280, round(lg.height * 1280 / lg.width)), Image.LANCZOS).save("logo.png")
    print("done")
