# 岚屿 for Windows

岚屿使用 WPF 和 .NET 8 构建界面，Rust 负责瀑布流布局、可见范围、解码尺寸、壁纸取色以及任务栏和托盘交互。在线图库支持六源混搭，图片版权归原作者所有。实现细节见 [Windows 版规格](../WINDOWS_PORT_SPEC.md)。

## 界面预览

以下为 CrossOver 环境中的 WPF 离屏渲染，示例来自 ESO、大都会艺术博物馆和 Wallhaven。

| 浅色 · 星空与艺术混搭 | 深色 · 星空与艺术混搭 |
|---|---|
| ![](Screenshots/05-light.jpg) | ![](Screenshots/06-dark.jpg) |

| 发现（自然 · 超宽屏 · 4K+） | 详情页（保存到本地 / 设为桌面壁纸） |
|---|---|
| ![](Screenshots/01-feed.jpg) | ![](Screenshots/02-detail.jpg) |
| **设置（超宽屏自动轮换）** | **外观（主题色跟随壁纸 · 同步 Windows 主题色）· 壁纸库 / 缓存位置** |
| ![](Screenshots/03-settings.jpg) | ![](Screenshots/04-appearance-cache.jpg) |

## 功能

- **发现页**点击「混搭图库」可多选摄影、Wallhaven、维基精选、NASA、ESO 星空和大都会艺术。查看具体主题时临时使用 Wallhaven，切回「全部」恢复混搭。
- **轮换图库**默认跟随发现页。在「设置」中选择在线随机，关闭「跟随发现页」即可为后台轮换单独勾选图库。独立轮换沿用清晰度和轮换比例，忽略发现页的主题。收藏模式只按比例和清晰度筛选。
- **图源检测**会检查候选图、缩略图及大图文件头，隐藏本次不可用的来源。结果缓存 10 分钟，可随时点「重新检测」。检测过程保留已保存的选择。
- **外观**默认跟随系统，也可以在设置中固定为浅色或深色。
- **4K+** 按原图长边至少 3840 像素筛选。「最新」适用于支持时间排序的图库，馆藏按精选目录浏览。

- **带鱼屏**可在「发现 → 超宽屏」浏览 21:9 和 32:9 壁纸。选择「设置 → 自动换壁纸 → 轮换比例 → 超宽屏」后，定时轮换和「立即换一张」会按超宽主屏的比例选图。收藏和在线图库使用相同的匹配规则。没有合适图片时保留当前桌面。
- **发现页**显示自适应多列瀑布流，顶部可选「全部 / 横屏 / 竖屏 / 超宽屏」。「随机一张」按设置中的来源取图。「换一批」随机选择 1–24 页，重启后保留上次的起始页。滚到底自动加载下一页
- **4K / 5K 角标**（长边 ≥ 5120 显示青柠色 5K，3840–5119 显示白色 4K），详情页显示精确分辨率
- **卡片**：心形收藏、hover 出现的「设为壁纸」一键设为桌面壁纸
- **详情页**：先 small 预览再原图；保存到本地（默认「图片」文件夹）；设为桌面壁纸；收藏；打开原图链接；`←` / `→` 切上一张 / 下一张，`Esc` 返回
- **主题色跟随壁纸**会从刚设置的文件提取主色，应用到按钮、选中项和标题栏。灰度或极暗的图片使用中性灰。窗口回到前台时会检查桌面壁纸的变化。可在「设置 → 外观」查看色值或重新提取。
- **同步 Windows 主题色**默认开启。岚屿使用自己的取色结果，因此 Windows 的「个性化 → 颜色 → 主题色」会显示为「手动」。手动换图和自动轮换都会更新该颜色及 Explorer 调色板。首次同步前将原始配色和自动取色设置备份到 %APPDATA%\PaperProto\system-accent-backup.json，关闭同步时恢复。
- 如需在开始菜单和任务栏显示主题色，请到 Windows「个性化 → 颜色」选择深色 Windows 模式并开启对应选项。标题栏和窗口边框有独立的显示选项。
- **自绘标题栏**：去掉系统标题栏，窗口顶部与侧栏 / 内容区融为一体（侧栏氛围光贯穿到窗口顶部）；自绘最小化 / 最大化 / 关闭按钮（关闭 = 最小化到托盘，hover 变红）；支持拖拽、双击最大化 / 还原、贴边分屏，最大化时限制在显示器工作区内不遮挡任务栏
- **收藏 / 已缓存**：收藏持久化；已缓存 = 缓存位置 `wallpapers\` 里下载过的原图（最近在前，上限 300 条），可预览、收藏、一键设壁纸
- **自动换壁纸**：托盘常驻 + 按间隔（30 分钟 / 1 / 2 / 4 / 6 / 12 / 24 小时）后台自动换；比例（不限 / 横屏 / 竖屏 / 超宽屏）；随机来源（在线图库 / 我的收藏）；最近 50 条历史去重；用「上次更换时间 + 间隔」判断到期，睡眠唤醒不漂移
- **多屏**：`所有显示器显示同一张`（Windows 8.1+ `IDesktopWallpaper`，居中裁剪铺满 Fill）
- **缓存位置可更改**：设置 → 壁纸库 → 缓存位置 →「更改…」选择任意文件夹（支持跨盘），已缓存的原图 / 缩略图会迁移过去，桌面壁纸路径同步修正；「恢复默认」改回 `%LOCALAPPDATA%\PaperProto`
- **托盘**：双击显示主窗口；右键菜单：打开岚屿 / 立即换一张 / 暂停自动换壁纸（勾选）/ 退出；点窗口关闭按钮最小化到托盘
- **设置页**：随机来源、自动换壁纸（开关 / 间隔 / 方向 / 多屏 / 开机自启 / 状态 / 立即换一张）、外观（主题色跟随壁纸）、壁纸库（收藏数、已缓存数、缓存大小、清除缓存、缓存位置、清空收藏）、关于
- **其他**：开机自启（`HKCU\...\Run`）、单实例（二次启动唤起已有窗口）、窗口位置大小记忆、`Ctrl+R` 刷新

## 浏览时的内存占用

发现、收藏和缓存页会复用卡片，只加载视口及上下各 30% 屏高的内容。滚动时用二分查找定位可见范围，列表或宽度变化时重新布局。滚出预取区时释放对应位图，切页或隐藏到托盘时取消待加载的图片。原图和缩略图流式写入磁盘，图片预览按显示尺寸解码，保存和设为壁纸使用原分辨率文件。

## 构建 / 运行

直接运行发布版 EXE 即可，Rust 库已随程序打包。自行编译需要 [.NET 8 SDK](https://dotnet.microsoft.com/download/dotnet/8.0)、[Rust](https://rustup.rs/) 的 x86_64-pc-windows-msvc 目标和 Visual Studio 的「使用 C++ 的桌面开发」生成工具。MSBuild 会自动调用 Cargo 编译 `../lanyu-core`。

```powershell
cd windows\PaperProto.Windows
dotnet run -c Release
```

调试构建：`dotnet build -c Debug`，产物在 `bin\Debug\net8.0-windows\岚屿.exe`。

## 发布单文件 exe

```powershell
cd windows\PaperProto.Windows
dotnet publish -c Release -r win-x64 --self-contained true -p:PublishSingleFile=true -p:IncludeNativeLibrariesForSelfExtract=true -p:EnableCompressionInSingleFile=false -o ..\dist\win-x64
```

产出 `windows\dist\win-x64\岚屿.exe`。单文件包含 .NET 运行时与 Rust 库。发布时关闭单文件压缩，以较大的下载体积换取较低的运行内存。

也可以直接运行仓库里的脚本：`powershell -ExecutionPolicy Bypass -File windows\publish.ps1`。

## 数据存放位置

设置 / 收藏 / 记录固定在 `%APPDATA%\PaperProto`；原图与缩略图缓存在**缓存位置**下（默认 `%LOCALAPPDATA%\PaperProto`，可在 设置 → 壁纸库 → 缓存位置 更改到任意文件夹，对应 `settings.json` 的 `cacheDir`）。

| 路径 | 内容 |
|---|---|
| `%APPDATA%\PaperProto\settings.json` | 设置（随机来源、发现页比例、轮换比例、自动换壁纸、开机自启、起始页、窗口位置、上次更换时间、历史、暂停状态、缓存位置 `cacheDir`、同步 Windows 主题色 `syncSystemAccent`） |
| `%APPDATA%\PaperProto\favorites.json` | 收藏列表 |
| `%APPDATA%\PaperProto\cached.json` | 已缓存记录（最近在前，上限 300 条，带 time） |
| `%APPDATA%\PaperProto\system-accent-backup.json` | 同步 Windows 主题色前的原始系统主题色（关闭同步时用于恢复） |
| `<缓存位置>\wallpapers\<photoId>.jpg` | 原图缓存（设为壁纸 / 详情页加载后写入） |
| `<缓存位置>\thumbs\` | 缩略图（`<id>-thumb.jpg`）与预览图（`<id>-small.jpg`）缓存 |

设置页「清除」会删除当前缓存位置下的 `wallpapers\`、`thumbs\` 并清空 `cached.json`（不影响收藏）。更改缓存位置时会把两个子目录里已有的文件迁移到新位置（跨盘时复制后删除源文件；被占用的文件如当前桌面壁纸会在重新应用后删除），旧目录清空后自动移除。

## 代码结构

```
PaperProto.Windows/
├─ App.xaml(.cs)            启动、单实例（Mutex + 命名事件唤起已有窗口）、主题色初始化、全局异常兜底
├─ Models/                  PaperModels（PaperPhoto / PhotoURLs / PhotoPage）、AppSettings
├─ Services/
│  ├─ Collections.cs       维基共享资源、NASA、精选图录和图源检测
│  ├─ WallpaperApi.cs       综合图库、精选摄影与 Wallhaven，分页、筛选和随机
│  ├─ ImageLoader.cs        按视口请求缩略图、流式下载和 WIC 降采样解码
│  ├─ WallpaperService.cs   原图落盘、注册表填充方式、IDesktopWallpaper / SystemParametersInfo 设壁纸、另存
│  ├─ AutoWallpaperService.cs  自动换壁纸定时器（时间戳减法判断到期、历史去重、失败退避）
│  ├─ RandomPicker.cs       随机挑图（方向筛选、在线失败退回收藏）
│  ├─ ThemeService.cs       主题色：从当前桌面壁纸提取主色 → AccentBrush / AccentForegroundBrush / AccentSoftBrush / AccentGlowBrush
│  ├─ SystemAccentService.cs  同步 Windows 系统主题色（写 DWM / Explorer Accent 注册表 + 广播，备份 / 恢复原值）
│  ├─ CacheLocationService.cs  缓存位置更改（迁移文件、修正桌面壁纸路径、恢复默认）
│  ├─ SettingsService.cs / LibraryService.cs / CacheLibraryService.cs / JsonUtil.cs  本地持久化
│  ├─ AppPaths.cs           路径约定（缓存根目录可切换）
│  ├─ AutoStartService.cs   HKCU Run 开机自启
│  └─ TrayService.cs        任务栏、托盘及右键菜单的原生消息处理
├─ ViewModels/              PhotoItem、FeedViewModel（刷新随机页 / 记住起始页 / 翻页 / 切换比例重置）
├─ Controls/                MasonryPanel（瀑布流）、WallpaperCard（卡片）、Spinner
├─ Views/                   MainWindow（自绘标题栏 + WindowChrome）、FeedView、DetailView、FavoritesView、CachedView、SettingsView
├─ Themes/Theme.xaml        浅色和深色主题、壁纸主题色资源、按钮 / 开关 / 分段选择 / 下拉框 / 细滚动条样式
├─ Assets/                  app.ico（多尺寸）、appicon.png
└─ Screenshots/             界面截图（README 用）
```

## 内容使用

本项目供个人学习和自用。公开发布或商用前请取得相应内容授权。
