#!/usr/bin/env python3
"""从岚屿 iOS 图标母版导出圆角版的应用内标志和 Windows 多尺寸图标。"""
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "PaperProto/Assets.xcassets"
MASTER = ASSETS / "AppIcon.appiconset/appicon.png"
BRAND = ASSETS / "Brand.imageset/brand.png"
WINDOWS = ROOT / "windows/PaperProto.Windows/Assets"

SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
CORNER_RATIO = 0.225  # 圆角半径占边长的比例，接近 iOS 图标的观感


def rounded_icon(master: Image.Image, size: int) -> Image.Image:
    """iOS 的 AppIcon 母版是方形不透明图（系统会自己裁圆角），
    这里裁成透明圆角的 PNG 给品牌位和 Windows 图标用（任务栏 / 托盘 / 标题栏）。"""
    scale = 4  # 超采样后缩小，让圆角边缘抗锯齿
    big = size * scale
    img = master.convert("RGBA").resize((big, big), Image.LANCZOS)
    mask = Image.new("L", (big, big), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        [0, 0, big - 1, big - 1], radius=round(big * CORNER_RATIO), fill=255)
    img.putalpha(mask)
    return img.resize((size, size), Image.LANCZOS)


def main():
    master = Image.open(MASTER)
    # 应用内标志（iOS Brand.imageset / Windows 标题栏与 README）
    brand = rounded_icon(master, 128)
    brand.save(BRAND)
    brand.save(WINDOWS / "appicon.png")
    # Windows 多尺寸 ICO（PNG 压缩帧，32 位带透明圆角）
    rounded_icon(master, 256).save(
        WINDOWS / "app.ico", format="ICO", sizes=[(s, s) for s in SIZES])
    print("已导出岚屿圆角图标", SIZES)


if __name__ == "__main__":
    main()
