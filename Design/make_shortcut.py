#!/usr/bin/env python3
"""
生成两条 pap.er 快捷指令（未签名 plist），随后用 macOS 的 `shortcuts sign` 签名：

    # 1) 自动换壁纸：随机竖屏壁纸 → 设为锁屏壁纸（设置页「一键添加」用）
    python3 Design/make_shortcut.py auto /tmp/pap.er-auto-unsigned.shortcut
    shortcuts sign -i /tmp/pap.er-auto-unsigned.shortcut -o Resources/pap.er-auto.shortcut -m anyone

    # 2) 一键设壁纸：接收「快捷指令输入」里的图片 URL → 下载 → 设为锁屏壁纸（详情页「一键设为壁纸」用）
    python3 Design/make_shortcut.py set /tmp/pap.er-set-unsigned.shortcut
    shortcuts sign -i /tmp/pap.er-set-unsigned.shortcut -o Resources/pap.er-set.shortcut -m anyone
"""
import plistlib
import sys
import uuid

BUNDLE_ID = "com.xialiu.PaperProto"
TEAM_ID = "CG3G9Z54FT"
APP_NAME = "pap.er"
INTENT_NAME = "RandomWallpaperIntent"


def wallpaper_action(input_ref: dict, location: str = "Lock Screen") -> dict:
    return {
        "WFWorkflowActionIdentifier": "is.workflow.actions.wallpaper.set",
        "WFWorkflowActionParameters": {
            "UUID": str(uuid.uuid4()).upper(),
            "WFInput": input_ref,
            "WFWallpaperLocation": location,
            "WFWallpaperShowPreview": False,
            "WFWallpaperPerspectiveZoom": False,
            "WFWallpaperSmartCrop": False,
            "WFWallpaperLegibilityBlur": False,
        },
    }


def action_output_ref(action_uuid: str, name: str) -> dict:
    return {
        "Value": {
            "OutputUUID": action_uuid,
            "Type": "ActionOutput",
            "OutputName": name,
        },
        "WFSerializationType": "WFTextTokenAttachment",
    }


def root(actions: list, name: str) -> dict:
    return {
        "WFWorkflowActions": actions,
        "WFWorkflowClientVersion": "2700.0.4",
        "WFWorkflowClientRelease": "26A0000a",
        "WFWorkflowMinimumClientVersion": 900,
        "WFWorkflowMinimumClientVersionString": "900",
        "WFWorkflowIcon": {
            "WFWorkflowIconGlyphNumber": 61440,
            "WFWorkflowIconStartColor": 431817727,
        },
        "WFWorkflowName": name,
        "WFWorkflowImportQuestions": [],
        "WFWorkflowTypes": [],
        "WFWorkflowInputContentItemClasses": [],
        "WFWorkflowOutputContentItemClasses": [],
        "WFWorkflowHasOutputFallback": False,
    }


def build_auto(location: str = "Lock Screen") -> dict:
    """随机竖屏壁纸（pap.er 的 App Intent）→ 设为壁纸"""
    intent_uuid = str(uuid.uuid4()).upper()
    random_wallpaper = {
        "WFWorkflowActionIdentifier": f"{BUNDLE_ID}.{INTENT_NAME}",
        "WFWorkflowActionParameters": {
            "UUID": intent_uuid,
            "ShowWhenRun": False,
            "AppIntentDescriptor": {
                "BundleIdentifier": BUNDLE_ID,
                "Name": APP_NAME,
                "AppIntentIdentifier": INTENT_NAME,
                "TeamIdentifier": TEAM_ID,
            },
        },
    }
    return root(
        [random_wallpaper, wallpaper_action(action_output_ref(intent_uuid, "随机壁纸"), location)],
        "pap.er 自动换壁纸",
    )


def build_set(location: str = "Lock Screen") -> dict:
    """快捷指令输入（图片 URL 文本）→ 获取 URL 内容 → 设为壁纸"""
    download_uuid = str(uuid.uuid4()).upper()
    download = {
        "WFWorkflowActionIdentifier": "is.workflow.actions.downloadurl",
        "WFWorkflowActionParameters": {
            "UUID": download_uuid,
            "WFURL": {
                "Value": {
                    "string": "\ufffc",
                    "attachmentsByRange": {
                        "{0, 1}": {"Type": "ExtensionInput"},
                    },
                },
                "WFSerializationType": "WFTextTokenString",
            },
            "WFHTTPMethod": "GET",
        },
    }
    return root(
        [download, wallpaper_action(action_output_ref(download_uuid, "Contents of URL"), location)],
        "pap.er 一键设壁纸",
    )


def main():
    kind = sys.argv[1] if len(sys.argv) > 1 else "auto"
    out = sys.argv[2] if len(sys.argv) > 2 else f"/tmp/pap.er-{kind}-unsigned.shortcut"
    location = sys.argv[3] if len(sys.argv) > 3 else "Lock Screen"
    data = build_auto(location) if kind == "auto" else build_set(location)
    with open(out, "wb") as f:
        plistlib.dump(data, f, fmt=plistlib.FMT_XML)
    print("wrote", out)


if __name__ == "__main__":
    main()
