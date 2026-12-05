"""Draws DDownloader's icon (a white download arrow in a rounded blue tile) and writes every size
the app, the installer, the browser extension and the website use.

    python tools/icon/ddownloader_logo.py

Reads and writes:
- crates/app/assets/icons/app/mdm-<size>.png, mark-<size>.png and mdm.ico (the app's own)
- extension/icons/icon-<size>.png and icon-off-<size>.png
- art/DDownloader.png (the 1024 px master), art/DDownloader (macOS).png and art/icon-preview.png
- website/assets/logo-256.webp, logo-640.png, logo-64.png, apple-touch-icon.png, favicon-32.png
  and favicon.ico
- tools/installer/wizard/side-<w>x<h>.png and small-<n>.png (the Setup wizard's panels)
"""

import os
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parents[2]
APP = ROOT / "crates" / "app" / "assets" / "icons" / "app"
EXT = ROOT / "extension" / "icons"
WEB = ROOT / "website" / "assets"
ART = ROOT / "art"
WIZ = ROOT / "tools" / "installer" / "wizard"

TOP = (37, 99, 235)      # #2563EB
BOTTOM = (14, 165, 233)  # #0EA5E9
OFF_TOP = (148, 163, 184)
OFF_BOTTOM = (100, 116, 139)
SS = 4  # supersampling: drawn large, scaled down, so the edges stay smooth


def gradient(side: int, top, bottom) -> Image.Image:
    img = Image.new("RGB", (side, side))
    draw = ImageDraw.Draw(img)
    for y in range(side):
        t = y / max(1, side - 1)
        draw.line(
            [(0, y), (side, y)],
            fill=tuple(round(a + (b - a) * t) for a, b in zip(top, bottom)),
        )
    return img


def shape(draw: ImageDraw.ImageDraw, side: int, ink, bold: float = 1.0) -> None:
    """The mark: a downward arrow over a landing bar, in `ink`. `bold` thickens it (the tray's
    mark, which is shown at 16 px on its own, is drawn thicker)."""
    w = side
    stem_w = round(w * 0.155 * bold)
    stem_top = round(w * 0.235)
    stem_bottom = round(w * 0.545)
    cx = w // 2
    draw.rounded_rectangle(
        [cx - stem_w // 2, stem_top, cx + stem_w // 2, stem_bottom],
        radius=stem_w // 2,
        fill=ink,
    )
    head_half = round(w * 0.245 * bold)
    head_top = round(w * 0.475)
    head_tip = round(w * 0.715)
    draw.polygon(
        [(cx - head_half, head_top), (cx + head_half, head_top), (cx, head_tip)],
        fill=ink,
    )
    bar_half = round(w * 0.235 * bold)
    bar_top = round(w * 0.795)
    bar_bottom = round(w * 0.875)
    draw.rounded_rectangle(
        [cx - bar_half, bar_top, cx + bar_half, bar_bottom],
        radius=(bar_bottom - bar_top) // 2,
        fill=ink,
    )


def tile(side: int, top=TOP, bottom=BOTTOM, mark_only=False) -> Image.Image:
    """The icon at `side` pixels; `mark_only`: white shape on nothing (the tray's)."""
    big = side * SS
    if mark_only:
        img = Image.new("RGBA", (big, big), (0, 0, 0, 0))
        shape(ImageDraw.Draw(img), big, (255, 255, 255, 255), bold=1.25)
        return img.resize((side, side), Image.LANCZOS)

    img = gradient(big, top, bottom).convert("RGBA")
    mask = Image.new("L", (big, big), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        [0, 0, big - 1, big - 1], radius=round(big * 0.225), fill=255
    )
    img.putalpha(mask)
    shape(ImageDraw.Draw(img), big, (255, 255, 255, 255))
    return img.resize((side, side), Image.LANCZOS)


def square(side: int) -> Image.Image:
    """Full-bleed (no rounding), for the systems that round the icon themselves."""
    big = side * SS
    img = gradient(big, TOP, BOTTOM).convert("RGBA")
    shape(ImageDraw.Draw(img), big, (255, 255, 255, 255))
    return img.resize((side, side), Image.LANCZOS)


def off(side: int) -> Image.Image:
    """The extension's grey icon: the app is turned off."""
    big = side * SS
    img = gradient(big, OFF_TOP, OFF_BOTTOM).convert("RGBA")
    mask = Image.new("L", (big, big), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        [0, 0, big - 1, big - 1], radius=round(big * 0.225), fill=255
    )
    img.putalpha(mask)
    shape(ImageDraw.Draw(img), big, (255, 255, 255, 210))
    return img.resize((side, side), Image.LANCZOS)


# ---- the installer's wizard panels -------------------------------------------------------------
# The image areas' sizes at 100, 125, 150, 175, 200, 225 and 250% (Inno Setup 6.6 and later, its
# help: WizardImageFile, WizardSmallImageFile): Setup picks the one nearest the screen's scale.

WIZARD_SIDE = [(202, 386), (269, 515), (336, 643), (403, 772), (430, 824), (498, 953), (534, 1022)]
WIZARD_SMALL = [58, 77, 97, 116, 124, 143, 159]
PANEL_SS = 3  # drawn large, scaled down, so the edges and the name stay smooth

# The panel's far-off lights, on the 164x314 grid of its aspect: (x, y, radius, opacity).
PANEL_LIGHTS = [(24, 34, 2.0, 0.16), (128, 22, 1.6, 0.14), (92, 58, 1.2, 0.11),
                (141, 97, 1.9, 0.14), (31, 133, 1.3, 0.11), (118, 169, 1.5, 0.12),
                (52, 215, 1.2, 0.10), (147, 245, 1.7, 0.12), (18, 269, 1.4, 0.10),
                (74, 15, 1.1, 0.10), (152, 300, 1.9, 0.13), (66, 300, 1.0, 0.09)]

# The panel's two lines: the program's name, and whose it is.
NAME, NAME_BY = "DDownloader", "by Muhammad Daud"

# Where the mark's ink starts and ends in its square (ddownloader_logo.shape: the stem's top at
# 23.5% of it, the landing bar's foot at 87.5%), and so where its middle is.
MARK_TOP, MARK_FOOT = 0.235, 0.875


def panel_gradient(w: int, h: int) -> Image.Image:
    """The tile's blue over the whole panel: #2563EB at its top, #0EA5E9 at its foot."""
    img = Image.new("RGB", (w, h))
    draw = ImageDraw.Draw(img)
    for y in range(h):
        t = y / max(1, h - 1)
        draw.line([(0, y), (w, y)], fill=tuple(round(a + (b - a) * t) for a, b in zip(TOP, BOTTOM)))
    return img


def panel_font(px: int, bold: bool = True):
    """Segoe UI Bold (or Regular), where the fonts are; the default face where they aren't."""
    for name in ("segoeuib.ttf", "arialbd.ttf", "seguisb.ttf") if bold else ("segoeui.ttf", "arial.ttf"):
        font = Path(os.environ.get("WINDIR", r"C:\Windows")) / "Fonts" / name
        if font.exists():
            return ImageFont.truetype(str(font), px)
    return ImageFont.load_default(px)


def wizard_side(w: int, h: int) -> Image.Image:
    """The Welcome and Finished pages' tall panel: the tile's blue, the mark in the middle of it
    and DDownloader's name under it, in a haze of its own light. No other words: the wizard's
    own are translated."""
    size = (w * PANEL_SS, h * PANEL_SS)
    img = panel_gradient(*size).convert("RGBA")
    k = min(size[0] / 164, size[1] / 314)

    # The lights, soft as an out-of-focus night.
    lights = Image.new("RGBA", size, (0, 0, 0, 0))
    draw = ImageDraw.Draw(lights)
    for x, y, r, opacity in PANEL_LIGHTS:
        cx, cy, rr = x * size[0] / 164, y * size[1] / 314, r * k
        draw.ellipse([cx - rr, cy - rr, cx + rr, cy + rr],
                     fill=(255, 255, 255, round(255 * opacity)))
    img.alpha_composite(lights.filter(ImageFilter.GaussianBlur(max(1.0, size[0] * 0.006))))

    # The mark, the name under it and whose it is, measured by their ink and set in the middle
    # together.
    mark_px = round(size[0] * 0.46)
    ink_h = round(mark_px * (MARK_FOOT - MARK_TOP))
    name_font = panel_font(max(1, round(size[0] * 0.088)))
    by_font = panel_font(max(1, round(size[0] * 0.05)), bold=False)
    name_box, by_box = name_font.getbbox(NAME), by_font.getbbox(NAME_BY)
    name_w, name_h = name_box[2] - name_box[0], name_box[3] - name_box[1]
    by_w, by_h = by_box[2] - by_box[0], by_box[3] - by_box[1]
    gap = round(size[1] * 0.05)
    by_gap = round(size[1] * 0.008)
    ink_top = round((size[1] - (ink_h + gap + name_h + by_gap + by_h)) / 2)

    # The haze the mark comes down into.
    haze = Image.new("RGBA", size, (0, 0, 0, 0))
    r = size[0] * 0.5
    cy = ink_top + ink_h / 2
    ImageDraw.Draw(haze).ellipse([size[0] / 2 - r, cy - r, size[0] / 2 + r, cy + r],
                                 fill=(255, 255, 255, 44))
    img.alpha_composite(haze.filter(ImageFilter.GaussianBlur(size[0] * 0.13)))

    mark = Image.new("RGBA", (mark_px, mark_px), (0, 0, 0, 0))
    shape(ImageDraw.Draw(mark), mark_px, (255, 255, 255, 255))
    img.alpha_composite(mark, (round((size[0] - mark_px) / 2), round(ink_top - mark_px * MARK_TOP)))
    draw = ImageDraw.Draw(img)
    draw.text(
        (round((size[0] - name_w) / 2) - name_box[0], round(ink_top + ink_h + gap) - name_box[1]),
        NAME, font=name_font, fill=(255, 255, 255, 238),
    )
    draw.text(
        (
            round((size[0] - by_w) / 2) - by_box[0],
            round(ink_top + ink_h + gap + name_h + by_gap) - by_box[1],
        ),
        NAME_BY, font=by_font, fill=(255, 255, 255, 222),
    )
    return img.convert("RGB").resize((w, h), Image.LANCZOS)


def write_wizard() -> None:
    """The installer's panels: the tall one for the Welcome and Finished pages, the tile for the
    header of every page."""
    WIZ.mkdir(parents=True, exist_ok=True)
    for old in WIZ.glob("*.png"):
        old.unlink()
    for w, h in WIZARD_SIDE:
        wizard_side(w, h).save(WIZ / f"side-{w}x{h}.png", optimize=True)
    for n in WIZARD_SMALL:
        tile(n).save(WIZ / f"small-{n}.png", optimize=True)


def preview(sides) -> Image.Image:
    """A sheet: every size at 1:1 on white, so the small ones can be judged by eye."""
    pad = 12
    width = sum(s + pad for s in sides) + pad
    height = max(sides) + 2 * pad
    sheet = Image.new("RGBA", (width, height), (255, 255, 255, 255))
    x = pad
    for s in sides:
        sheet.alpha_composite(tile(s), (x, pad + (max(sides) - s) // 2))
        x += s + pad
    return sheet


def main() -> None:
    for d in (APP, EXT, WEB, ART, WIZ):
        d.mkdir(parents=True, exist_ok=True)

    app_sides = [16, 20, 24, 32, 40, 48, 64, 128, 256]
    for s in app_sides:
        tile(s).save(APP / f"mdm-{s}.png")
    for s in [16, 20, 24, 32, 40, 48]:
        tile(s, mark_only=True).save(APP / f"mark-{s}.png")
    imgs = [tile(s) for s in app_sides]
    imgs[-1].save(
        APP / "mdm.ico",
        sizes=[(s, s) for s in reversed(app_sides)],
        append_images=imgs[:-1][::-1],
    )

    for s in [16, 24, 32, 48, 128]:
        tile(s).save(EXT / f"icon-{s}.png")
    for s in [16, 24, 32]:
        off(s).save(EXT / f"icon-off-{s}.png")

    tile(1024).save(ART / "DDownloader.png")
    square(1024).save(ART / "DDownloader (macOS).png")
    preview(app_sides).save(ART / "icon-preview.png")

    tile(256).save(WEB / "logo-256.webp", lossless=True)
    tile(640).save(WEB / "logo-640.png")
    tile(64).save(WEB / "logo-64.png")
    square(180).save(WEB / "apple-touch-icon.png")
    tile(32).save(WEB / "favicon-32.png")
    ico = [tile(s) for s in [16, 32, 48, 64]]
    ico[-1].save(
        WEB / "favicon.ico",
        sizes=[(s, s) for s in [16, 32, 48, 64]],
        append_images=ico[:-1],
    )

    write_wizard()
    print("icons written")


if __name__ == "__main__":
    main()
