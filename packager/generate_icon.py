"""Generate the Windows, macOS, and UI app icons (Scheme 4: Porcelain White & Azure Copy Cards)."""

import math
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

SIZE = 1024
SCALE = 2  # 2x supersampling for crisp anti-aliased edges
HI = SIZE * SCALE
BOUNDS = (104, 104, 920, 920)
CORNER_RADIUS = 176


def _lerp_rgb(c0: tuple[int, int, int], c1: tuple[int, int, int], t: float) -> tuple[int, int, int]:
    t = max(0.0, min(1.0, t))
    return tuple(round(c0[k] + (c1[k] - c0[k]) * t) for k in range(3))


def _make_gradient(
    width: int,
    height: int,
    c0: tuple[int, int, int],
    c1: tuple[int, int, int],
    alpha: int = 255,
    diagonal: bool = False,
) -> Image.Image:
    grid = 96
    grad = Image.new("RGBA", (grid, grid))
    px = grad.load()
    for y in range(grid):
        for x in range(grid):
            t = 0.5 * (x / (grid - 1)) + 0.5 * (y / (grid - 1)) if diagonal else (y / (grid - 1))
            r, g, b = _lerp_rgb(c0, c1, t)
            px[x, y] = (r, g, b, alpha)
    return grad.resize((width, height), Image.Resampling.BICUBIC)


def _draw_round_c_mask(
    size: int,
    cx: float,
    cy: float,
    radius: float,
    thickness: float,
    gap_half_deg: float = 44.0,
) -> Image.Image:
    """Draw a smooth round-capped C arc into an L mask at the given canvas size."""
    mask = Image.new("L", (size, size), 0)
    draw = ImageDraw.Draw(mask)

    # Thick ring sector from gap_half_deg to (360 - gap_half_deg)
    r_out = radius + thickness / 2.0
    r_in = radius - thickness / 2.0
    draw.pieslice(
        (cx - r_out, cy - r_out, cx + r_out, cy + r_out),
        start=gap_half_deg,
        end=360.0 - gap_half_deg,
        fill=255,
    )
    draw.ellipse((cx - r_in, cy - r_in, cx + r_in, cy + r_in), fill=0)

    # Round end-caps at both arc terminals
    cap_r = thickness / 2.0
    for deg in (gap_half_deg, 360.0 - gap_half_deg):
        rad = math.radians(deg)
        px = cx + radius * math.cos(rad)
        py = cy + radius * math.sin(rad)
        draw.ellipse((px - cap_r, py - cap_r, px + cap_r, py + cap_r), fill=255)

    return mask


def _render_card_icon(canvas_size: int, bounds: tuple[int, int, int, int], corner_radius: int, bold_small: bool = False) -> Image.Image:
    """Render Scheme 4 (porcelain white tile + translucent sky back card + bright azure front C-card)."""
    hi = canvas_size * SCALE
    s = SCALE
    bx0, by0, bx1, by1 = bounds
    bw = bx1 - bx0
    bh = by1 - by0

    # 1. Porcelain white rounded-square base tile with subtle hairline border
    tile_mask_hi = Image.new("L", (hi, hi), 0)
    ImageDraw.Draw(tile_mask_hi).rounded_rectangle(
        (bx0 * s, by0 * s, bx1 * s, by1 * s), radius=corner_radius * s, fill=255
    )
    tile_mask = tile_mask_hi.resize((canvas_size, canvas_size), Image.Resampling.LANCZOS)

    bg_grad = _make_gradient(bw + 1, bh + 1, (255, 255, 255), (236, 243, 255), diagonal=False)
    icon = Image.new("RGBA", (canvas_size, canvas_size), (0, 0, 0, 0))
    grad_canvas = Image.new("RGBA", (canvas_size, canvas_size), (0, 0, 0, 0))
    grad_canvas.paste(bg_grad, (bx0, by0))
    icon.paste(grad_canvas, (0, 0), mask=tile_mask)

    # Subtle outer border (#CBD5E1) so white tile stays crisp on light taskbars
    border_w = max(2, round(bw * 0.018))
    border_hi = Image.new("L", (hi, hi), 0)
    ImageDraw.Draw(border_hi).rounded_rectangle(
        (bx0 * s + border_w, by0 * s + border_w, bx1 * s - border_w, by1 * s - border_w),
        radius=max(1, corner_radius * s - border_w),
        outline=255,
        width=border_w * s,
    )
    border_mask = ImageChops.multiply(
        border_hi.resize((canvas_size, canvas_size), Image.Resampling.LANCZOS),
        tile_mask,
    )
    border_layer = Image.new("RGBA", (canvas_size, canvas_size), (203, 213, 225, 255))
    border_layer.putalpha(border_mask)
    icon = Image.alpha_composite(icon, border_layer)

    # Helper to convert normalized [0..1] tile coords to hi-res canvas coords
    def tx(u: float) -> float:
        return (bx0 + u * bw) * s

    def ty(v: float) -> float:
        return (by0 + v * bh) * s

    # 2. Translucent sky-blue back sheet (copy layer)
    back_box = (tx(0.18), ty(0.16), tx(0.62), ty(0.67))
    back_r = round(bw * 0.115 * s)
    back_mask_hi = Image.new("L", (hi, hi), 0)
    ImageDraw.Draw(back_mask_hi).rounded_rectangle(back_box, radius=back_r, fill=255)
    back_mask = back_mask_hi.resize((canvas_size, canvas_size), Image.Resampling.LANCZOS)

    back_grad = _make_gradient(canvas_size, canvas_size, (56, 189, 248), (2, 132, 199), alpha=96, diagonal=True)
    back_layer = Image.new("RGBA", (canvas_size, canvas_size), (0, 0, 0, 0))
    back_layer.paste(back_grad, (0, 0), mask=back_mask)
    icon = Image.alpha_composite(icon, back_layer)

    # 3. Bright azure front card (slightly larger when bold_small=True for 16px/32px clarity)
    if bold_small:
        front_box = (tx(0.28), ty(0.25), tx(0.84), ty(0.84))
    else:
        front_box = (tx(0.32), ty(0.29), tx(0.82), ty(0.83))
    front_r = round(bw * 0.125 * s)
    front_mask_hi = Image.new("L", (hi, hi), 0)
    ImageDraw.Draw(front_mask_hi).rounded_rectangle(front_box, radius=front_r, fill=255)
    front_mask = front_mask_hi.resize((canvas_size, canvas_size), Image.Resampling.LANCZOS)

    # Soft shadow under front blue card
    sh_alpha = front_mask.filter(ImageFilter.GaussianBlur(radius=round(bw * 0.025)))
    sh_alpha = sh_alpha.point(lambda a: int(a * 0.24))
    sh_shifted = Image.new("L", (canvas_size, canvas_size), 0)
    sh_shifted.paste(sh_alpha, (0, round(bw * 0.018)))
    sh_shifted = ImageChops.multiply(sh_shifted, tile_mask)
    sh_layer = Image.new("RGBA", (canvas_size, canvas_size), (14, 116, 210, 0))
    sh_layer.putalpha(sh_shifted)
    icon = Image.alpha_composite(icon, sh_layer)

    # Front card gradient (#0EA5E9 -> #2563EB)
    front_grad = _make_gradient(canvas_size, canvas_size, (14, 165, 233), (37, 99, 235), alpha=255, diagonal=True)
    front_layer = Image.new("RGBA", (canvas_size, canvas_size), (0, 0, 0, 0))
    front_layer.paste(front_grad, (0, 0), mask=front_mask)
    icon = Image.alpha_composite(icon, front_layer)

    # 4. Crisp white rounded-cap C arc centered in the front card
    fx0, fy0, fx1, fy1 = front_box
    fcx = (fx0 + fx1) / 2.0 + (fx1 - fx0) * 0.03
    fcy = (fy0 + fy1) / 2.0
    c_radius = (fx1 - fx0) * (0.285 if bold_small else 0.275)
    c_thick = (fx1 - fx0) * (0.195 if bold_small else 0.175)
    c_mask_hi = _draw_round_c_mask(hi, fcx, fcy, c_radius, c_thick, gap_half_deg=44.0)
    c_mask = c_mask_hi.resize((canvas_size, canvas_size), Image.Resampling.LANCZOS)

    c_layer = Image.new("RGBA", (canvas_size, canvas_size), (255, 255, 255, 255))
    c_layer.putalpha(c_mask)
    icon = Image.alpha_composite(icon, c_layer)
    return icon


def build_macos_icon() -> Image.Image:
    """macOS HIG app icon (1024x1024 with ~10% transparent outer margin)."""
    return _render_card_icon(SIZE, BOUNDS, CORNER_RADIUS, bold_small=False)


def build_windows_icon(bold_small: bool = False) -> Image.Image:
    """Windows full-bleed app icon (0% outer margin so it aligns with Windows icons)."""
    return _render_card_icon(SIZE, (0, 0, SIZE - 1, SIZE - 1), 224, bold_small=bold_small)


def build_tray_template() -> Image.Image:
    """macOS menu bar monochrome template icon (32x32): clean double-card + crisp C cutout."""
    hi = 256
    mask = Image.new("L", (hi, hi), 0)
    draw = ImageDraw.Draw(mask)

    # Back card sleek L-frame (top-left)
    draw.rounded_rectangle((28, 22, 166, 174), radius=30, outline=255, width=22)
    # Clear area behind front card + generous gap
    draw.rounded_rectangle((74, 62, 232, 236), radius=34, fill=0)

    # Front solid card with crisp C carved out (negative space)
    draw.rounded_rectangle((90, 78, 226, 230), radius=30, fill=255)
    c_cut = _draw_round_c_mask(hi, cx=162, cy=154, radius=34, thickness=22, gap_half_deg=44.0)
    mask = ImageChops.subtract(mask, c_cut)

    glyph = mask.crop(mask.getbbox())
    glyph.thumbnail((28, 28), Image.Resampling.LANCZOS)
    alpha = Image.new("L", (32, 32), 0)
    alpha.paste(glyph, ((32 - glyph.width) // 2, (32 - glyph.height) // 2))
    template = Image.new("RGBA", (32, 32), (0, 0, 0, 0))
    template.putalpha(alpha)
    return template


if __name__ == "__main__":
    output = Path(__file__).parent
    root = output.parent

    macos_icon = build_macos_icon()
    win_icon = build_windows_icon(bold_small=False)
    win_small_icon = build_windows_icon(bold_small=True)

    macos_icon.save(output / "icon.icns")
    win_icon.save(
        output / "icon.ico",
        sizes=[(size, size) for size in (16, 24, 32, 48, 64, 128, 256)],
    )
    (output / "tray-macos.rgba").write_bytes(build_tray_template().tobytes())
    (output / "tray-color.rgba").write_bytes(
        win_small_icon.resize((32, 32), Image.Resampling.LANCZOS).tobytes()
    )

    # Export crisp PNG for Slint UI header & runtime window/taskbar icon
    ui_icon = root / "assets" / "icons" / "app-icon.png"
    win_icon.resize((128, 128), Image.Resampling.LANCZOS).save(ui_icon)
