# PaperProto for Windows

pap.er 风格的 Windows 桌面壁纸应用（C# + WPF，.NET 8），功能对齐本仓库的 iOS 版原型与根目录的 [WINDOWS_PORT_SPEC.md](../WINDOWS_PORT_SPEC.md)。

> 个人学习原型，**非官方**，不商用、不上架。数据来自 pap.er 的公开只读接口（`api.paperapp.net`，备用 `paper.nsns.in`），壁纸内容版权归原作者（Unsplash 等）所有。

## 截图

| 壁纸首页（瀑布流 · 4K/5K 角标 · 主题色跟随壁纸 · 自绘标题栏） | 详情页（保存到本地 / 设为桌面壁纸） |
|---|---|
| ![](Screenshots/01-feed.jpg) | ![](Screenshots/02-detail.jpg) |
| **设置页（自动换壁纸 · 随机来源）** | **外观（主题色跟随壁纸 · 同步 Windows 主题色）· 壁纸库 / 缓存位置** |
| ![](Screenshots/03-settings.jpg) | ![](Screenshots/04-appearance-cache.jpg) |

## 功能

- **壁纸首页**：Discover 栏目自适应多列瀑布流；「仅竖屏」开关；「随机」按钮（来源跟随设置）；「刷新」换一批（随机 1–24 页，记住上次那一批，重启后保持）；滚到底自动加载下一页
- **4K / 5K 角标**（pap.er 同款：长边 ≥ 5120 → 5K 蓝，≥ 3840 → 4K 橙），详情页显示精确分辨率
- **卡片**：心形收藏、hover 出现的「设为壁纸」一键设为桌面壁纸
- **详情页**：先 small 预览再原图；保存到本地（默认「图片」文件夹）；设为桌面壁纸；收藏；打开原图链接；`←` / `→` 切上一张 / 下一张，`Esc` 返回
- **主题色跟随壁纸**：从当前桌面壁纸提取主色（忽略过暗 / 接近灰的像素，按色相分 12 个桶、按饱和度 × 明度加权取权重最高的桶，再把饱和度 / 亮度调整到适合深色界面的范围；文字颜色按 WCAG 对比度自动取黑或白）。应用到开关打开态、分段选中项、主按钮、侧栏选中项与标题栏氛围光；设置壁纸后（卡片 / 详情 / 自动换壁纸 / 托盘）以及窗口回到前台时自动重新提取；灰度 / 很暗的壁纸回退默认白色主题。设置 → 外观 可查看色值与「重新提取」
- **同步 Windows 主题色**：把壁纸主题色写入 Windows 系统主题色（`HKCU\Software\Microsoft\Windows\DWM` 的 `AccentColor` / `ColorizationColor` / `ColorizationAfterglow` / `AutoColorization`，`Explorer\Accent` 的 `AccentColorMenu` / `StartColorMenu`，并广播 `WM_SETTINGCHANGE` / `WM_DWMCOLORIZATIONCOLORCHANGED`），任务栏 / 开始菜单 / 窗口高亮等系统 UI 跟着壁纸变色。首次写入前把原值备份到 `system-accent-backup.json`；设置 → 外观 关闭「同步 Windows 主题色」时恢复原系统主题色
- **自绘标题栏**：去掉系统标题栏，窗口顶部与侧栏 / 内容区融为一体（侧栏氛围光贯穿到窗口顶部）；自绘最小化 / 最大化 / 关闭按钮（关闭 = 最小化到托盘，hover 变红）；支持拖拽、双击最大化 / 还原、贴边分屏，最大化时限制在显示器工作区内不遮挡任务栏
- **收藏 / 已缓存**：收藏持久化；已缓存 = 缓存位置 `wallpapers\` 里下载过的原图（最近在前，上限 300 条），可预览、收藏、一键设壁纸
- **自动换壁纸**：托盘常驻 + 按间隔（30 分钟 / 1 / 2 / 4 / 6 / 12 / 24 小时）后台自动换；方向（不限 / 仅横屏 / 仅竖屏）；随机来源（在线随机 / 我的收藏）；最近 50 条历史去重；用「上次更换时间 + 间隔」判断到期，睡眠唤醒不漂移
- **多屏**：`所有显示器显示同一张`（Windows 8.1+ `IDesktopWallpaper`，居中裁剪铺满 Fill）
- **缓存位置可更改**：设置 → 壁纸库 → 缓存位置 →「更改…」选择任意文件夹（支持跨盘），已缓存的原图 / 缩略图会迁移过去，桌面壁纸路径同步修正；「恢复默认」改回 `%LOCALAPPDATA%\PaperProto`
- **托盘**：双击显示主窗口；右键菜单：显示主窗口 / 立即换一张 / 暂停自动换壁纸（勾选）/ 退出；点窗口关闭按钮最小化到托盘
- **设置页**：随机来源、自动换壁纸（开关 / 间隔 / 方向 / 多屏 / 开机自启 / 状态 / 立即换一张）、外观（主题色跟随壁纸）、壁纸库（收藏数、已缓存数、缓存大小、清除缓存、缓存位置、清空收藏）、关于
- **其他**：开机自启（`HKCU\...\Run`）、单实例（二次启动唤起已有窗口）、窗口位置大小记忆、`Ctrl+R` 刷新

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

设置 / 收藏 / 记录固定在 `%APPDATA%\PaperProto`；原图与缩略图缓存在**缓存位置**下（默认 `%LOCALAPPDATA%\PaperProto`，可在 设置 → 壁纸库 → 缓存位置 更改到任意文件夹，对应 `settings.json` 的 `cacheDir`）。

| 路径 | 内容 |
|---|---|
| `%APPDATA%\PaperProto\settings.json` | 设置（随机来源、仅竖屏、自动换壁纸、开机自启、起始页、窗口位置、上次更换时间、历史、暂停状态、缓存位置 `cacheDir`、同步 Windows 主题色 `syncSystemAccent`） |
| `%APPDATA%\PaperProto\favorites.json` | 收藏列表 |
| `%APPDATA%\PaperProto\cached.json` | 已缓存记录（最近在前，上限 300 条，带 time） |
| `%APPDATA%\PaperProto\lists.json` | 栏目列表缓存（接口失败时兜底） |
| `%APPDATA%\PaperProto\system-accent-backup.json` | 同步 Windows 主题色前的原始系统主题色（关闭同步时用于恢复） |
| `<缓存位置>\wallpapers\<photoId>.jpg` | 原图缓存（设为壁纸 / 详情页加载后写入） |
| `<缓存位置>\thumbs\` | 缩略图（`<id>-thumb.jpg`）与预览图（`<id>-small.jpg`）缓存 |

设置页「清除」会删除当前缓存位置下的 `wallpapers\`、`thumbs\` 并清空 `cached.json`（不影响收藏）。更改缓存位置时会把两个子目录里已有的文件迁移到新位置（跨盘时复制后删除源文件；被占用的文件如当前桌面壁纸会在重新应用后删除），旧目录清空后自动移除。

## 代码结构

```
PaperProto.Windows/
├─ App.xaml(.cs)            启动、单实例（Mutex + 命名事件唤起已有窗口）、主题色初始化、全局异常兜底
├─ Models/                  PaperModels（Photo / PhotoURLs / PaperList）、AppSettings
├─ Services/
│  ├─ PaperApi.cs           GraphQL 客户端（主备双线路、POST、20s 超时）
│  ├─ ImageLoader.cs        缩略图 / 预览图内存 + 磁盘缓存、原图下载、WIC 解码
│  ├─ WallpaperService.cs   原图落盘、注册表填充方式、IDesktopWallpaper / SystemParametersInfo 设壁纸、另存
│  ├─ AutoWallpaperService.cs  自动换壁纸定时器（时间戳减法判断到期、历史去重、失败退避）
│  ├─ RandomPicker.cs       随机挑图（方向筛选、在线失败退回收藏）
│  ├─ ThemeService.cs       主题色：从当前桌面壁纸提取主色 → AccentBrush / AccentForegroundBrush / AccentSoftBrush / AccentGlowBrush
│  ├─ SystemAccentService.cs  同步 Windows 系统主题色（写 DWM / Explorer Accent 注册表 + 广播，备份 / 恢复原值）
│  ├─ CacheLocationService.cs  缓存位置更改（迁移文件、修正桌面壁纸路径、恢复默认）
│  ├─ SettingsService.cs / LibraryService.cs / CacheLibraryService.cs / JsonUtil.cs  本地持久化
│  ├─ AppPaths.cs           路径约定（缓存根目录可切换）
│  ├─ AutoStartService.cs   HKCU Run 开机自启
│  └─ TrayService.cs        NotifyIcon 托盘图标与右键菜单
├─ ViewModels/              PhotoItem、FeedViewModel（刷新随机页 / 记住起始页 / 翻页 / 仅竖屏重置）
├─ Controls/                MasonryPanel（瀑布流）、WallpaperCard（卡片）、Spinner
├─ Views/                   MainWindow（自绘标题栏 + WindowChrome）、FeedView、DetailView、FavoritesView、CachedView、SettingsView
├─ Themes/Theme.xaml        深色主题、主题色资源、按钮 / 开关 / 分段选择 / 下拉框 / 细滚动条样式
├─ Assets/                  app.ico（多尺寸）、appicon.png
└─ Screenshots/             界面截图（README 用）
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
