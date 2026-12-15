"""Generate the Windows and macOS app icons with Pillow."""

from pathlib import Path

from PIL import Image, ImageDraw

SIZE = 1024
BOUNDS = (104, 104, 920, 920)
BLUE = "#1000ef"
WHITE = "#ffffff"


def build_mark():
    mask = Image.new("L", (SIZE, SIZE))
    draw = ImageDraw.Draw(mask)
    # Join two diagonally cut terminals to the left half of a ring.
    draw.pieslice((240, 260, 740, 760), 90, 270, fill=255)
    draw.polygon(((489, 260), (785, 260), (669, 376), (489, 376)), fill=255)
    draw.polygon(((489, 644), (653, 644), (769, 760), (489, 760)), fill=255)
    draw.pieslice((356, 376, 624, 644), 90, 270, fill=0)
    return mask


def build_icon(mark):
    icon = Image.new("RGBA", mark.size)
    ImageDraw.Draw(icon).rounded_rectangle(BOUNDS, radius=170, fill=BLUE)
    icon.paste(WHITE, mask=mark)
    return icon


def build_tray_template(mark):
    glyph = mark.crop(mark.getbbox())
    glyph.thumbnail((28, 28), Image.Resampling.LANCZOS)
    alpha = Image.new("L", (32, 32))
    alpha.paste(glyph, ((32 - glyph.width) // 2, (32 - glyph.height) // 2))
    template = Image.new("RGBA", alpha.size)
    template.putalpha(alpha)
    return template


if __name__ == "__main__":
    output = Path(__file__).parent
    mark = build_mark()
    icon = build_icon(mark)
    icon.save(output / "icon.icns")
    icon.save(
        output / "icon.ico",
        sizes=[(size, size) for size in (16, 24, 32, 48, 64, 128, 256)],
    )
    (output / "tray-macos.rgba").write_bytes(build_tray_template(mark).tobytes())
    (output / "tray-color.rgba").write_bytes(
        icon.resize((32, 32), Image.Resampling.LANCZOS).tobytes()
    )
