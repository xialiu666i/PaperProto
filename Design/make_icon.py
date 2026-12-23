#!/usr/bin/env python3
"""生成 PaperProto 的 1024x1024 App 图标：两张错落叠放的「壁纸卡片」"""
import math
from PIL import Image, ImageDraw, ImageFilter

SIZE = 1024
OUT = "PaperProto/Assets.xcassets/AppIcon.appiconset/appicon.png"


def vgrad(top, bottom, size=(8, 256)):
    w, h = size
    col = Image.new("RGB", (1, h))
    for y in range(h):
        t = y / (h - 1)
        col.putpixel((0, y), tuple(int(top[i] + (bottom[i] - top[i]) * t) for i in range(3)))
    return col.resize((w, h), Image.BICUBIC)


def rounded_mask(w, h, radius):
    mask = Image.new("L", (w, h), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, w - 1, h - 1], radius=radius, fill=255)
    return mask


def card(w, h, radius, top, bottom):
    img = vgrad(top, bottom, (w, h)).convert("RGBA")
    img.putalpha(rounded_mask(w, h, radius))
    return img


def paste_with_shadow(canvas, img, center, angle, shadow_alpha=110, shadow_blur=26, shadow_offset=(0, 18)):
    rotated = img.rotate(angle, resample=Image.BICUBIC, expand=True)
    rw, rh = rotated.size
    # 阴影
    shadow = Image.new("RGBA", (rw, rh), (0, 0, 0, 0))
    shadow.paste((0, 0, 0, shadow_alpha), (0, 0), rotated.split()[3])
    shadow = shadow.filter(ImageFilter.GaussianBlur(shadow_blur))
    x = int(center[0] - rw / 2)
    y = int(center[1] - rh / 2)
    canvas.alpha_composite(shadow, (x + shadow_offset[0], y + shadow_offset[1]))
    canvas.alpha_composite(rotated, (x, y))


def build_front_card():
    w, h = 560, 720
    img = card(w, h, 56, (255, 138, 91), (94, 63, 168))
    draw = ImageDraw.Draw(img)

    # 渐变天空上再叠一层日落暖光
    glow = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    for i in range(180):
        r = 300 - i * 1.5
        alpha = int(6 + i * 0.5)
        gd.ellipse([w * 0.62 - r, h * 0.34 - r, w * 0.62 + r, h * 0.34 + r], fill=(255, 220, 150, min(alpha, 90)))
    img.alpha_composite(glow.filter(ImageFilter.GaussianBlur(10)))

    # 太阳
    draw = ImageDraw.Draw(img)
    cx, cy, r = w * 0.64, h * 0.35, 74
    draw.ellipse([cx - r, cy - r, cx + r, cy + r], fill=(255, 243, 214, 255))

    # 远山
    draw.polygon([(0, h * 0.72), (w * 0.30, h * 0.50), (w * 0.58, h * 0.70), (w * 0.80, h * 0.56), (w, h * 0.68), (w, h), (0, h)], fill=(84, 48, 128, 235))
    # 近山
    draw.polygon([(0, h * 0.86), (w * 0.22, h * 0.68), (w * 0.52, h * 0.84), (w * 0.74, h * 0.72), (w, h * 0.84), (w, h), (0, h)], fill=(46, 27, 84, 255))

    # 重新裁回圆角
    img.putalpha(rounded_mask(w, h, 56))
    return img


def build_back_card():
    w, h = 520, 660
    img = card(w, h, 52, (86, 214, 199), (46, 96, 196))
    draw = ImageDraw.Draw(img)
    # 几颗星点
    for (sx, sy, sr) in [(0.22, 0.2, 7), (0.34, 0.32, 4), (0.7, 0.16, 5), (0.78, 0.42, 3)]:
        draw.ellipse([w * sx - sr, h * sy - sr, w * sx + sr, h * sy + sr], fill=(255, 255, 255, 210))
    img.putalpha(rounded_mask(w, h, 52))
    return img


def main():
    canvas = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 255))
    bg = vgrad((20, 24, 38), (8, 9, 14), (SIZE, SIZE)).convert("RGBA")
    canvas.alpha_composite(bg)

    # 背景柔光
    halo = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    hd = ImageDraw.Draw(halo)
    hd.ellipse([120, 120, 904, 904], fill=(255, 160, 110, 36))
    halo = halo.filter(ImageFilter.GaussianBlur(120))
    canvas.alpha_composite(halo)

    back = build_back_card()
    paste_with_shadow(canvas, back, (SIZE * 0.60, SIZE * 0.47), -11, shadow_alpha=120)
    front = build_front_card()
    paste_with_shadow(canvas, front, (SIZE * 0.45, SIZE * 0.53), 7, shadow_alpha=150)

    # 去掉透明通道，App Store 图标不允许透明
    canvas.convert("RGB").save(OUT, "PNG")
    print("saved", OUT)


if __name__ == "__main__":
    main()
