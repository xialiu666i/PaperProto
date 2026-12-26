# 岚屿 Android

支持 Android 10 及以上。在手机上打开[已签名的 v1.0.0 安装包](https://github.com/xialiu666i/PaperProto/releases/download/v1.0.0/Lanyu-Android-1.0.0.apk)，按系统提示安装。

| 原图详情 | 设置壁纸 | 混搭图库 | 定时轮换 |
|---|---|---|---|
| ![原图详情](Screenshots/03-detail.jpg) | ![选择桌面或锁屏](Screenshots/06-sheet.jpg) | ![六个图库的可用状态](Screenshots/07-sources.jpg) | ![定时换壁纸设置](Screenshots/08-settings.jpg) |

## 使用

- 「发现」默认竖屏，点击「混搭」选择图库。具体主题由 Wallhaven 提供，回到「全部」恢复原选择。
- v0.5.2 起，「设置 → 外观 → 主题色跟随壁纸」默认开启。岚屿读取系统提供的壁纸颜色，单独更换锁屏时跟随锁屏，桌面更新后跟随桌面。关闭开关恢复青柠色。
- 「设为壁纸」可选择桌面、锁屏或同时设置。保存的原图位于相册的「岚屿」目录。
- 「设置」中可开启定时换壁纸，选择在线图库或收藏。首次更换在一个间隔后执行，后台由 WorkManager 调度。关闭「跟随发现页图库」即可独立选择轮换图库。

## 分屏轮换与云同步

- 在「设置 → 应用到」选择「桌面和锁屏」。开启「桌面与锁屏使用不同图片」后，可指定锁屏方案和单独的间隔。选择不同周期时由两个 WorkManager 任务分别调度。
- 在「壁纸库」导入相册图片或接收系统分享。长按或打开详情菜单可管理收藏夹、屏蔽和备份。选择「相似」可筛查本机有原图或缩略图的收藏。
- 「设置 → 壁纸库 → 云端同步」可连接 WebDAV 或岚屿服务。用手机相机扫描电脑或 iPhone 的配置二维码，核对地址及账号并输入应用密码。参见[三端同步说明](../README.md#云端同步)。
- 桌面小组件、快捷设置磁贴及通知栏可触发换图。系统动态壁纸入口可选择轮播已导入的本地图片。

## 壁纸主题色

| 油画壁纸 | 暖金色发现页 | 星空壁纸 | 蓝色发现页 |
|---|---|---|---|
| ![油画与暖金色按钮](Screenshots/09-warm-detail.jpg) | ![暖金色发现页](Screenshots/10-warm-feed.jpg) | ![星云与蓝色按钮](Screenshots/11-cool-detail.jpg) | ![蓝色发现页](Screenshots/12-cool-feed.jpg) |

## 构建与调试

从仓库的 `main` 分支获取完整源码。Gradle 会读取仓库根目录下的 [共享图录](../Resources/gallery.json) 和 [岚屿图标](../PaperProto/Assets.xcassets)。用 Android Studio 打开 `android/`，或准备 JDK 17、Android SDK 36 和 Build Tools 35.0.0，在 `android/` 下运行以下命令。

```sh
./gradlew :app:testDebugUnitTest :app:lintDebug :app:assembleDebug
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

通过 `adb logcat -s Lanyu` 查看图库请求、缓存、换图和更新检查日志。

## 发布与签名

1. 在 [app/build.gradle.kts](app/build.gradle.kts) 递增 `versionCode`，将 `versionName` 更新为发布版本号。
2. 运行 `./gradlew :app:assembleRelease`，用 Android SDK 的 `apksigner` 和原发布证书签署 `app/build/outputs/apk/release/app-release-unsigned.apk`。
3. 将签名包命名为 `Lanyu-Android-X.Y.Z.apk`，上传至对应的 `vX.Y.Z` 正式版，并将文件名、大小和 SHA-256 摘要写入 [三端更新清单](../README.md#软件更新)。
