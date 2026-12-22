import math
import os
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ASSETS = os.path.join(ROOT, "assets")
MACOS = os.path.join(ROOT, "macos")
os.makedirs(ASSETS, exist_ok=True)
os.makedirs(MACOS, exist_ok=True)


def render_phoenix_icon(size: int) -> Image.Image:
    """High-res anti-aliased Phoenix Discord icon matching src/icon.rs."""
    scale = 2 if size <= 512 else 1
    s = size * scale
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    px = img.load()
    radius = s * 0.24
    half = s * 0.5

    for y in range(s):
        py = y + 0.5
        for x in range(s):
            p_x = x + 0.5
            cx = abs(p_x - half) - (half - radius)
            cy = abs(py - half) - (half - radius)
            ox = max(cx, 0.0)
            oy = max(cy, 0.0)
            dist = math.hypot(ox, oy) + min(max(cx, cy), 0.0) - radius
            if dist > 0.75:
                continue

            alpha = max(0.0, min(1.0, (0.75 - dist) / 1.5))
            # Diagonal gradient: Discord blurple (#5865F2) -> Phoenix ember (#FA1E4E blend)
            t = max(0.0, min(1.0, (p_x / s) * 0.55 + (py / s) * 0.45))
            r = 88.0 + (250.0 - 88.0) * (t * 0.52)
            g = 101.0 + (30.0 - 101.0) * (t * 0.42)
            b = 242.0 + (98.0 - 242.0) * (t * 0.36)

            # Subtle inner top sheen
            sheen = max(0.0, 1.0 - (py / (s * 0.55))) * 18.0
            r += sheen
            g += sheen
            b += sheen * 1.1

            # Inner emblem coordinates (-1..1)
            nx = (p_x - half) / half
            ny = (py - half) / half

            wing = (
                (nx * nx) / 0.42 + (ny * ny) / 0.30 < 1.0
                and not (ny > 0.30 and abs(nx) < 0.24)
            )
            # Tapered flame crest rising cleanly to a sleek peak at ny = -0.68
            flame = ny < -0.18 and ny > -0.68 and abs(nx) < (ny + 0.68) * 0.44
            left_eye = (nx + 0.22) ** 2 + (ny - 0.04) ** 2 < 0.017
            right_eye = (nx - 0.22) ** 2 + (ny - 0.04) ** 2 < 0.017

            if (wing or flame) and not left_eye and not right_eye:
                r, g, b = 250.0, 250.0, 255.0

            px[x, y] = (
                int(max(0, min(255, r))),
                int(max(0, min(255, g))),
                int(max(0, min(255, b))),
                int(max(0, min(255, alpha * 255.0))),
            )

    if scale > 1:
        img = img.resize((size, size), Image.Resampling.LANCZOS)
    return img


def load_font(size: int, bold: bool = False):
    candidates = (
        [
            r"C:\Windows\Fonts\segoeuib.ttf",
            r"C:\Windows\Fonts\calibrib.ttf",
            r"C:\Windows\Fonts\arialbd.ttf",
        ]
        if bold
        else [
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\calibri.ttf",
            r"C:\Windows\Fonts\arial.ttf",
        ]
    )
    for path in candidates:
        if os.path.exists(path):
            return ImageFont.truetype(path, size)
    return ImageFont.load_default()


def render_dmg_background(width: int = 1320, height: int = 800, icon_256: Image.Image = None) -> Image.Image:
    """Sleek Opera GX / Discord inspired Retina macOS DMG background (660x400 @2x)."""
    bg = Image.new("RGBA", (width, height), (10, 10, 14, 255))

    # Subtle ambient radial glows (Blurple left, Ember right)
    glow = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    gd.ellipse((-120, -140, 740, 680), fill=(88, 101, 242, 72))
    gd.ellipse((620, 160, 1480, 960), fill=(250, 30, 78, 56))
    glow = glow.filter(ImageFilter.GaussianBlur(130))
    bg = Image.alpha_composite(bg, glow)

    # Subtle tech dot grid
    dots = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    dd = ImageDraw.Draw(dots)
    for y in range(28, height, 40):
        for x in range(28, width, 40):
            dd.ellipse((x - 1, y - 1, x + 1, y + 1), fill=(255, 255, 255, 16))
    bg = Image.alpha_composite(bg, dots)

    draw = ImageDraw.Draw(bg)

    # Top title lockup
    if icon_256 is not None:
        mini = icon_256.resize((52, 52), Image.Resampling.LANCZOS)
        bg.alpha_composite(mini, (52, 46))

    font_title = load_font(38, bold=True)
    font_sub = load_font(22, bold=False)
    font_hint = load_font(24, bold=True)
    font_pill = load_font(18, bold=False)

    draw.text((122, 42), "Phoenix Discord", font=font_title, fill=(246, 247, 251, 255))
    draw.text((122, 88), "Native Rust Shell  ·  v0.2.0 Universal", font=font_sub, fill=(158, 164, 184, 255))

    # Feature pills top-right (drawn on an RGBA overlay so translucency composites cleanly)
    pill_layer = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    pld = ImageDraw.Draw(pill_layer)
    pills = ["WKWebView", "Low Idle RAM", "Official Login"]
    px_right = width - 52
    for label in reversed(pills):
        bbox = pld.textbbox((0, 0), label, font=font_pill)
        tw = bbox[2] - bbox[0]
        pw = tw + 30
        x0 = px_right - pw
        pld.rounded_rectangle((x0, 56, px_right, 92), radius=18, fill=(255, 255, 255, 22), outline=(255, 255, 255, 58), width=2)
        pld.text((x0 + 15, 62), label, font=font_pill, fill=(230, 234, 246, 255))
        px_right = x0 - 12
    bg = Image.alpha_composite(bg, pill_layer)
    draw = ImageDraw.Draw(bg)

    # Subtle glowing pads behind the two Finder icon drop targets (190,220 -> 380,440; 470,220 -> 940,440)
    pads = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    pd = ImageDraw.Draw(pads)
    for cx, cy, col in [(380, 430, (88, 101, 242, 46)), (940, 430, (250, 30, 78, 36))]:
        pd.rounded_rectangle((cx - 148, cy - 148, cx + 148, cy + 148), radius=48, fill=col, outline=(255, 255, 255, 36), width=2)
    bg = Image.alpha_composite(bg, pads)
    draw = ImageDraw.Draw(bg)

    # Glowing gradient drag arrow between x=556 and x=764 at y=430
    arrow_y = 430
    x_start, x_end = 562, 756
    segments = 24
    for i in range(segments):
        t = i / (segments - 1)
        cr = int(88 + (250 - 88) * t)
        cg = int(101 + (46 - 101) * t)
        cb = int(242 + (110 - 242) * t)
        sx = x_start + (x_end - 22 - x_start) * (i / segments)
        ex = x_start + (x_end - 22 - x_start) * ((i + 1) / segments) + 2
        draw.line((sx, arrow_y, ex, arrow_y), fill=(cr, cg, cb, 255), width=7)
    draw.polygon(
        [(x_end, arrow_y), (x_end - 28, arrow_y - 18), (x_end - 28, arrow_y + 18)],
        fill=(250, 46, 110, 255),
    )

    # Bottom instruction + Google-style gradient progress strip accent
    hint = "Drag Phoenix Discord into Applications to install"
    hb = draw.textbbox((0, 0), hint, font=font_hint)
    hw = hb[2] - hb[0]
    draw.text(((width - hw) // 2, 666), hint, font=font_hint, fill=(228, 232, 242, 255))

    # Bottom decorative gradient rail
    bar_w, bar_h = width, 8
    for x in range(bar_w):
        t = x / bar_w
        cr = int(88 + (250 - 88) * t)
        cg = int(101 + (30 - 101) * t)
        cb = int(242 + (78 - 242) * t)
        draw.line((x, height - bar_h, x, height), fill=(cr, cg, cb, 255))

    return bg


def main():
    print("Rendering phoenix-1024.png...")
    icon_1024 = render_phoenix_icon(1024)
    icon_1024.save(os.path.join(ASSETS, "phoenix-1024.png"))

    # Apple HIG macOS icon: 824x824 squircle centered on 1024x1024 transparent canvas with subtle shadow
    mac_canvas = Image.new("RGBA", (1024, 1024), (0, 0, 0, 0))
    mac_inner = icon_1024.resize((824, 824), Image.Resampling.LANCZOS)
    shadow = Image.new("RGBA", (1024, 1024), (0, 0, 0, 0))
    shadow_alpha = mac_inner.split()[3]
    black_pad = Image.new("RGBA", (824, 824), (0, 0, 0, 96))
    shadow.paste(black_pad, (100, 114), mask=shadow_alpha)
    shadow = shadow.filter(ImageFilter.GaussianBlur(22))
    mac_canvas = Image.alpha_composite(mac_canvas, shadow)
    mac_canvas.alpha_composite(mac_inner, (100, 100))
    mac_canvas.save(os.path.join(ASSETS, "phoenix-macos-1024.png"))

    icon_256 = icon_1024.resize((256, 256), Image.Resampling.LANCZOS)
    icon_256.save(os.path.join(ASSETS, "phoenix-256.png"))
    icon_128 = icon_1024.resize((128, 128), Image.Resampling.LANCZOS)
    icon_128.save(os.path.join(ASSETS, "phoenix-128.png"))

    # Multi-size Windows ICO
    ico_path = os.path.join(ASSETS, "phoenix.ico")
    icon_1024.save(
        ico_path,
        format="ICO",
        sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )
    print(f"Saved {ico_path}")

    # macOS Retina DMG background (1320x800 @2x) + standard (660x400)
    dmg_bg = render_dmg_background(1320, 800, icon_256)
    dmg_2x = os.path.join(MACOS, "dmg-background@2x.png")
    dmg_1x = os.path.join(MACOS, "dmg-background.png")
    dmg_bg.save(dmg_2x)
    dmg_bg.resize((660, 400), Image.Resampling.LANCZOS).save(dmg_1x)
    print(f"Saved {dmg_2x} and {dmg_1x}")


if __name__ == "__main__":
    main()
