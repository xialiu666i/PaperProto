#!/usr/bin/env python3
"""从岚屿 iOS 图标母版导出应用内标志和 Windows 多尺寸图标。"""
from pathlib import Path
import shutil
import struct
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "PaperProto/Assets.xcassets"
MASTER = ASSETS / "AppIcon.appiconset/appicon.png"
WINDOWS = ROOT / "windows/PaperProto.Windows/Assets"


def main():
    # Xcode 的 AppIcon 不可作为普通图片加载，单独导出一份供两端标题栏使用。
    logo = ASSETS / "Brand.imageset/brand.png"
    subprocess.run(["sips", "-Z", "128", MASTER, "--out", logo], check=True)
    shutil.copyfile(logo, WINDOWS / "appicon.png")

    # 用系统工具生成 ICO 中各档 PNG，避免托盘直接缩放大图。
    sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
    with TemporaryDirectory() as folder:
        header = struct.pack("<HHH", 0, 1, len(sizes))
        offset = len(header) + 16 * len(sizes)
        frames = []
        for size in sizes:
            frame = Path(folder) / f"{size}.png"
            subprocess.run(["sips", "-Z", str(size), MASTER, "--out", frame],
                           check=True, stdout=subprocess.DEVNULL)
            data = frame.read_bytes()
            # ICO 的宽高各占一个字节，256 以 0 表示。
            side = size % 256
            header += struct.pack("<BBBBHHII", side, side, 0, 0, 1, 32, len(data), offset)  # PNG 帧按 32 位登记，否则 WPF 无法解码
            frames.append(data)
            offset += len(data)
        (WINDOWS / "app.ico").write_bytes(header + b"".join(frames))
    print("已导出岚屿图标", sizes)


if __name__ == "__main__":
    main()
