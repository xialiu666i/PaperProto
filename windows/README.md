# PaperProto for Windows

pap.er 风格的 Windows 桌面壁纸应用（C# + WPF，.NET 8），功能对齐本仓库的 iOS 版原型与根目录的 [WINDOWS_PORT_SPEC.md](../WINDOWS_PORT_SPEC.md)。

> 个人学习原型，**非官方**，不商用、不上架。数据来自 pap.er 的公开只读接口（`api.paperapp.net`，备用 `paper.nsns.in`），壁纸内容版权归原作者（Unsplash 等）所有。

## 功能

- **壁纸首页**：Discover 栏目自适应多列瀑布流；「仅竖屏」开关；「随机」按钮（来源跟随设置）；「刷新」换一批（随机 1–24 页，记住上次那一批，重启后保持）；滚到底自动加载下一页
- **4K / 5K 角标**（pap.er 同款：长边 ≥ 5120 → 5K 蓝，≥ 3840 → 4K 橙），详情页显示精确分辨率
- **卡片**：心形收藏、hover 出现的「设为壁纸」一键设为桌面壁纸
- **详情页**：先 small 预览再原图；保存到本地（默认「图片」文件夹）；设为桌面壁纸；收藏；打开原图链接；`←` / `→` 切上一张 / 下一张，`Esc` 返回
- **收藏 / 已缓存**：收藏持久化；已缓存 = `%LOCALAPPDATA%\PaperProto\wallpapers\` 里下载过的原图（最近在前，上限 300 条），可预览、收藏、一键设壁纸
- **自动换壁纸**：托盘常驻 + 按间隔（30 分钟 / 1 / 2 / 4 / 6 / 12 / 24 小时）后台自动换；方向（不限 / 仅横屏 / 仅竖屏）；随机来源（在线随机 / 我的收藏）；最近 50 条历史去重；用「上次更换时间 + 间隔」判断到期，睡眠唤醒不漂移
- **多屏**：`所有显示器显示同一张`（Windows 8.1+ `IDesktopWallpaper`，居中裁剪铺满 Fill）
- **托盘**：双击显示主窗口；右键菜单：显示主窗口 / 立即换一张 / 暂停自动换壁纸（勾选）/ 退出；点窗口关闭按钮最小化到托盘
- **设置页**：随机来源、自动换壁纸（开关 / 间隔 / 方向 / 多屏 / 开机自启 / 状态 / 立即换一张）、壁纸库（收藏数、已缓存数、缓存大小、清除缓存、清空收藏）、关于
- **其他**：开机自启（`HKCU\...\Run`）、单实例（二次启动唤起已有窗口）、窗口位置大小记忆、深色标题栏、`Ctrl+R` 刷新

## 构建 / 运行

需要 [.NET 8 SDK](https://dotnet.microsoft.com/download/dotnet/8.0)（Windows 10 1809+ / Windows 11）。

```powershell
cd windows\PaperProto.Windows
dotnet run -c Release
```

调试构建：`dotnet build -c Debug`，产物在 `bin\Debug\net8.0-windows\PaperProto.exe`。

## 发布单文件 exe

```powershell
cd windows\PaperProto.Windows
dotnet publish -c Release -r win-x64 --self-contained true -p:PublishSingleFile=true -p:IncludeNativeLibrariesForSelfExtract=true -p:EnableCompressionInSingleFile=true -o ..\dist\win-x64
```

产出 `windows\dist\win-x64\PaperProto.exe`（自包含 .NET 运行时，无需另装 SDK，双击即可运行）。

也可以直接运行仓库里的脚本：`powershell -ExecutionPolicy Bypass -File windows\publish.ps1`。

## 数据存放位置

| 路径 | 内容 |
|---|---|
| `%APPDATA%\PaperProto\settings.json` | 设置（随机来源、仅竖屏、自动换壁纸、开机自启、起始页、窗口位置、上次更换时间、历史、暂停状态） |
| `%APPDATA%\PaperProto\favorites.json` | 收藏列表 |
| `%APPDATA%\PaperProto\cached.json` | 已缓存记录（最近在前，上限 300 条，带 time） |
| `%APPDATA%\PaperProto\lists.json` | 栏目列表缓存（接口失败时兜底） |
| `%LOCALAPPDATA%\PaperProto\wallpapers\<photoId>.jpg` | 原图缓存（设为壁纸 / 详情页加载后写入） |
| `%LOCALAPPDATA%\PaperProto\thumbs\` | 缩略图（`<id>-thumb.jpg`）与预览图（`<id>-small.jpg`）缓存 |

设置页「清除」会删除 `wallpapers\`、`thumbs\` 并清空 `cached.json`（不影响收藏）。

## 代码结构

```
PaperProto.Windows/
├─ App.xaml(.cs)            启动、单实例（Mutex + 命名事件唤起已有窗口）、全局异常兜底
├─ Models/                  PaperModels（Photo / PhotoURLs / PaperList）、AppSettings
├─ Services/
│  ├─ PaperApi.cs           GraphQL 客户端（主备双线路、POST、20s 超时）
│  ├─ ImageLoader.cs        缩略图 / 预览图内存 + 磁盘缓存、原图下载、WIC 解码
│  ├─ WallpaperService.cs   原图落盘、注册表填充方式、IDesktopWallpaper / SystemParametersInfo 设壁纸、另存
│  ├─ AutoWallpaperService.cs  自动换壁纸定时器（时间戳减法判断到期、历史去重、失败退避）
│  ├─ RandomPicker.cs       随机挑图（方向筛选、在线失败退回收藏）
│  ├─ SettingsService.cs / LibraryService.cs / CacheLibraryService.cs / JsonUtil.cs  本地持久化
│  ├─ AutoStartService.cs   HKCU Run 开机自启
│  └─ TrayService.cs        NotifyIcon 托盘图标与右键菜单
├─ ViewModels/              PhotoItem、FeedViewModel（刷新随机页 / 记住起始页 / 翻页 / 仅竖屏重置）
├─ Controls/                MasonryPanel（瀑布流）、WallpaperCard（卡片）、Spinner
├─ Views/                   MainWindow、FeedView、DetailView、FavoritesView、CachedView、SettingsView
├─ Themes/Theme.xaml        深色主题、按钮 / 开关 / 分段选择 / 下拉框 / 细滚动条样式
└─ Assets/                  app.ico（多尺寸）、appicon.png
```

## 对应 iOS 版参考

- 接口与筛选：`PaperProto/Model/PaperAPI.swift`、`PaperModels.swift`、`RandomPicker.swift`
- 列表状态机：`PaperProto/UI/FeedViewModel.swift`
- 图片缓存与清理：`PaperProto/Model/ImageLoader.swift`、`CacheLibraryStore.swift`
- 设置项与默认值：`PaperProto/Model/SettingsStore.swift`
- 界面截图：`Screenshots/preview/*.jpg`

## 声明

- 非官方个人学习原型，与 pap.er 官方无关；pap.er 的名称、图标与在线壁纸数据版权归原作者所有
- 仅供个人学习 / 自用，请勿商用或上架；如需公开发布，请替换为自有或已授权的内容源
