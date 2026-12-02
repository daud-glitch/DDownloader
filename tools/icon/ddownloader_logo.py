"""Draws DDownloader's icon (a white download arrow in a rounded blue tile) and writes every size
the app, the installer, the browser extension and the website use.

    python tools/icon/ddownloader_logo.py

Reads and writes:
- crates/app/assets/icons/app/mdm-<size>.png, mark-<size>.png and mdm.ico (the app's own)
- extension/icons/icon-<size>.png and icon-off-<size>.png
- art/DDownloader.png (the 1024 px master), art/DDownloader (macOS).png and art/icon-preview.png
- website/assets/logo-256.webp, logo-640.png, logo-64.png, apple-touch-icon.png, favicon-32.png
  and favicon.ico
"""

from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2]
APP = ROOT / "crates" / "app" / "assets" / "icons" / "app"
EXT = ROOT / "extension" / "icons"
WEB = ROOT / "website" / "assets"
ART = ROOT / "art"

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
    for d in (APP, EXT, WEB, ART):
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
    print("icons written")


if __name__ == "__main__":
    main()
