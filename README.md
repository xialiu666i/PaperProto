# 岚屿

<img src="windows/PaperProto.Windows/Assets/appicon.png" alt="岚屿图标" width="80">

岚屿是一款用于浏览、收藏和更换壁纸的个人应用。iOS 版采用 SwiftUI，Windows 版采用 WPF、.NET 8 和 Rust。两端都支持多源混搭、独立轮换和跟随系统外观。

## 图库和筛选

- **发现页**点击「混搭图库」可多选摄影、Wallhaven、维基精选、NASA、ESO 星空和大都会艺术。查看具体主题时临时使用 Wallhaven，切回「全部」恢复混搭。
- **轮换图库**默认跟随发现页。在「设置」中选择在线随机，关闭「跟随发现页」即可为后台轮换单独勾选图库。独立轮换沿用清晰度和轮换比例，忽略发现页的主题。收藏模式只按比例和清晰度筛选。
- **图源检测**会检查候选图、缩略图及大图文件头，隐藏本次不可用的来源。结果缓存 10 分钟，可随时点「重新检测」。检测过程保留已保存的选择。
- **外观**默认跟随系统，也可以在设置中固定为浅色或深色。
- **4K+** 按原图长边至少 3840 像素筛选。「最新」适用于支持时间排序的图库，馆藏按精选目录浏览。

## 下载与运行

在 [GitHub Releases](https://github.com/xialiu666i/PaperProto/releases/latest) 下载对应平台的附件。

- **iOS 26 及以上**可下载未签名 IPA，用 AltStore、SideStore 或 Sideloadly 等工具以自己的 Apple ID 重签安装。也可以按下方说明用 Xcode 自行构建。
- **Windows x64** 可直接运行单文件 EXE，已包含 .NET 运行时。自行构建见 [Windows 说明](windows/README.md)。

## 软件更新

从 v0.3.0 起，岚屿启动时会检查 GitHub 最新正式版。持续运行期间，每隔 24 小时回到前台时会再次检查。发现新版后「设置」会显示提示，也可以在设置页底部手动检查或查看发布页。

- **Windows** 单文件版点「立即更新」并确认后开始下载，可随时取消。校验文件大小和 SHA-256 后，岚屿会在原位置替换程序并重启，旧版保存在同目录的 `.lanyu-backup` 文件中。若目录不可写，可从发布页手动更新。
- **iOS** 点「下载」获取新版 IPA，用原 Apple ID 和应用标识重签后覆盖安装。
- **发布新版本**时使用 `vX.Y.Z` 标签，附件按 `Lanyu-Windows-X.Y.Z-x64.exe` 和 `Lanyu-iOS-X.Y.Z-unsigned.ipa` 命名。随包上传 `Lanyu-update.json` 作为 GitHub API 限流时的备用清单，保留该 Release 的 `tag_name`、`draft`、`prerelease` 和 `assets` 字段。每个附件包含 `name`、`size` 和 `digest`（`sha256:` 加十六进制摘要）。

## 界面预览

### Windows

以下为 CrossOver 环境中的 WPF 离屏渲染，示例来自 ESO、大都会艺术博物馆和 Wallhaven。

| 浅色 · 星空与艺术混搭 | 深色 · 星空与艺术混搭 |
|---|---|
| ![](windows/Screenshots/05-light.jpg) | ![](windows/Screenshots/06-dark.jpg) |

| 发现（自然 · 超宽屏 · 4K+） | 详情页（保存到本地 / 设为桌面壁纸） |
|---|---|
| ![](windows/Screenshots/01-feed.jpg) | ![](windows/Screenshots/02-detail.jpg) |
| **设置（超宽屏自动轮换）** | **外观（主题色跟随壁纸 · 同步 Windows 主题色）· 壁纸库 / 缓存位置** |
| ![](windows/Screenshots/03-settings.jpg) | ![](windows/Screenshots/04-appearance-cache.jpg) |

## iOS 版功能

- **发现页**提供全部方向、竖屏、横屏和超宽屏，默认竖屏。下拉刷新会随机换一批，重启后保留上次起始页。切换方向后回到第一页，滚动到底部自动翻页。
- **分辨率角标**按长边标注。3840–5119 像素显示白色 4K，5120 像素及以上显示青柠色 5K。详情页显示精确分辨率。
- **随机一张**根据设置里的随机来源和发现页的方向打开预览。
- **设置页**：
  - 随机壁纸：随机来源（在线随机 / 我的收藏）
  - 自动换壁纸：独立设置轮换比例；「添加『岚屿 自动换壁纸』」把内置的已签名快捷指令交给快捷指令 App 导入；「如何定时更换？」4 步引导（教用户去快捷指令里手动加「特定时间」触发条件）
  - 壁纸库：收藏数量、已缓存图片入口、图片缓存大小/清除、清空收藏
  - 关于：版本和图片来源
- **详情页**：原图预览 + 三种模式切换（原图 / 锁屏 / 桌面）
  - 锁屏显示当前日期、实时大时钟和底部手电筒、相机样式。桌面显示两排带名称的图标、当日日历、时钟和玻璃 Dock。
  - 轻点壁纸可隐藏或显示切换栏。选「原图」可返回详情，继续收藏、分享或保存。
- **一键设为壁纸（当前这张）**：详情页点「设为壁纸」→ 首次引导导入内置的「岚屿 一键设壁纸」快捷指令（一次）；之后通过 `shortcuts://run-shortcut?name=…&input=text&text=<原图URL>` 把当前这张原图交给快捷指令（获取 URL 内容 → 设置壁纸照片），直接换成壁纸
- **已缓存图片**：设置 → 壁纸库 → 已缓存图片，列出原图已缓存到本机的壁纸（最近在前），可点开预览、点心形或长按设为收藏、进详情页一键设为壁纸；「清除图片缓存」会一并清空记录
- **保存到相册**：原始文件直接交给系统写相册（不降采样、不在 App 内存里解码 5K/8K 大图）
- **设为壁纸说明页**：说明 iOS 限制，给出「存相册 → 系统墙纸 → 快捷指令自动换壁纸」步骤
- **App Intents（快捷指令动作）**：「随机壁纸」——无参数，执行时读取 App 设置页的「随机来源」与「轮换比例」取图，输出图片文件
- **收藏**：本地持久化（UserDefaults），收藏页同样瀑布流
- **分享**：分享原图来源链接（Unsplash 等）

## iOS 自动换壁纸（快捷指令，含息屏）

iOS 不允许 App 自己创建自动化定时任务，也不能直接改壁纸。做法：

App 设置页的「自动换壁纸」卡片里有 4 步引导；`.shortcut` 文件里只能放动作，**时间触发（自动化）没法由 App 预置**，需要用户在快捷指令 App 里手动加一次：

1. 点「添加『岚屿 自动换壁纸』」→ 分享面板选「快捷指令」→ 确认添加（只需一次）
   - 内置快捷指令 `Resources/lanyu-auto.shortcut`：动作 1 = 岚屿的 App Intent「随机壁纸」（按 App 设置页的随机来源 + 轮换比例）、动作 2 = 系统「设置壁纸（照片）」设为锁屏（墙纸槽位需在快捷指令里选一次照片墙纸）
   - 由 `Design/make_shortcut.py auto` 生成未签名 plist，再用 macOS `shortcuts sign -m anyone` 签名
2. 打开「快捷指令」App → 点开「岚屿 自动换壁纸」→ 添加触发条件 → 选「特定时间」、重复选「每天」。一条触发条件只能设一天里的一个时间点（最小粒度是每天一次）；想一天换几次就给同一条快捷指令多加几条触发条件（iOS 27 支持同一快捷指令挂多个「特定时间」）
3. 确认「运行前确认」已关闭（立即运行），ⓘ → 隐私 →「锁定时允许运行」已开启
4. 之后到点会在后台自动随机换壁纸，息屏/锁屏也会运行（设备需开机；重启后需先解锁一次）

另外 iOS 27.3 存在系统问题：快捷指令里 App 提供的动作分区整体消失，因此不依赖手动搜索动作，改为导入内置签名快捷指令。

## iOS 系统限制

| 功能 | iOS 实现 |
|---|---|
| 一键设为桌面 | 系统不开放 API，只能保存到相册后到「设置 → 墙纸」里选，或走内置的「一键设壁纸」快捷指令 |
| 每小时/每天自动换壁纸 | App 不能后台改壁纸，需用「快捷指令」个人自动化（设置壁纸动作） |
| 多屏统一 | iPhone 单屏，不适用 |
| 隐藏刘海 | 不适用，改为灵动岛适配预览 |
| 菜单栏常驻 | 普通 App + Tab 栏 |

## 工程结构

```
PaperProto/
├── windows/                        # Windows 版（WPF、.NET 8、Rust）
│   ├── PaperProto.Windows/         # 源码：Models / Services / ViewModels / Controls / Views / Themes
│   ├── Screenshots/                # Windows 版界面截图
│   ├── publish.ps1                 # 发布单文件 exe（windows\dist\win-x64\岚屿.exe）
│   └── README.md                   # Windows 版说明（功能 / 构建 / 数据位置 / 代码结构）
├── project.yml                     # XcodeGen 配置（把 DEVELOPMENT_TEAM / bundle id 换成你自己的）
├── Design/make_icon.py             # 从 iOS 图标母版导出应用内标志及 Windows ICO
├── Design/make_shortcut.py         # 生成两条快捷指令（未签名，auto / set）
├── Resources/lanyu-auto.shortcut  # 已签名的内置快捷指令（随机自动换）
├── Resources/lanyu-set.shortcut   # 已签名的内置快捷指令（一键设当前这张）
└── PaperProto/
    ├── App/PaperProtoApp.swift
    ├── Model/
    │   ├── PaperModels.swift       # Photo / List 数据模型 + 4K/5K 分级 + 栏目 ID
    │   ├── Collections.swift       # 精选图录、维基共享资源、NASA 和图源检测
    │   ├── Gallery.swift           # 来源、主题、比例、清晰度、排序和混排
    │   ├── PaperAPI.swift          # GraphQL 客户端（主备双线路）
    │   ├── ImageLoader.swift       # 图片缓存（NSCache + 磁盘 + 降采样解码）+ 缓存清理
    │   ├── LibraryStore.swift      # 收藏本地存储
    │   ├── CacheLibraryStore.swift # 已缓存图片记录
    │   ├── SettingsStore.swift     # 设置（图库筛选 / 随机来源 / 轮换比例）
    │   └── RandomPicker.swift      # 随机取图（在线 / 收藏，仅竖屏筛选）
    ├── Intents/
    │   └── WallpaperIntents.swift  # 快捷指令动作「随机壁纸」（读取 App 设置）+ AppShortcuts
    └── UI/
        ├── RootView.swift          # 3 个 Tab + 调试启动入口
        ├── HomeView.swift          # 壁纸首页（主题、方向筛选 + 单瀑布流 + 下拉刷新）
        ├── FeedViewModel.swift     # 分页 / 随机页刷新 / 记住刷新页 / 列分配
        ├── WallpaperCell.swift     # 卡片（含 4K/5K 角标）
        ├── WallpaperDetailView.swift
        ├── OneTapWallpaperSheet.swift # 一键设为壁纸引导
        ├── Previews.swift          # 锁屏 / 桌面预览
        ├── SetWallpaperGuide.swift # 设为壁纸说明
        ├── FavoritesView.swift
        ├── SettingsView.swift      # 设置页
        ├── CachedImagesView.swift  # 已缓存图片
        ├── RemoteImage.swift       # 带缓存的异步图片视图
        ├── Masonry.swift           # 两列瀑布流分配
        └── Theme.swift             # 品牌色/图标按钮/触感/分辨率角标
```

## iOS 构建与安装（真机）

```bash
cd PaperProto
xcodegen generate
xcodebuild -project PaperProto.xcodeproj -scheme PaperProto \
  -destination 'generic/platform=iOS' -allowProvisioningUpdates \
  -derivedDataPath ~/Library/Developer/Xcode/DerivedData/PaperProto build

xcrun devicectl device install app --device <你的设备UDID> \
  ~/Library/Developer/Xcode/DerivedData/PaperProto/Build/Products/Debug-iphoneos/PaperProto.app
xcrun devicectl device process launch --device <你的设备UDID> com.xialiu.PaperProto
```

在 `project.yml` 里把 `DEVELOPMENT_TEAM` 和 `PRODUCT_BUNDLE_IDENTIFIER` 换成你自己的。免费 Apple ID 签名 7 天有效；注意 iOS 同一台设备最多 3 个免费签名 App。

## iOS 调试入口（环境变量）

- `PAPER_DEMO=lock` / `home` / `original`：启动后直接打开随机壁纸详情页并进入对应预览模式
- `PAPER_DEMO=guide`：启动后直接展开「设为壁纸」说明页
- `PAPER_DEMO=onetap`：启动后直接展开「一键设为壁纸」引导页
- `PAPER_DEMO=settings`：启动后直接切到设置页
- `PAPER_DEMO=cached` / `cachedetail`：直接进入「已缓存图片」页面 / 再自动点开第一张
- `PAPER_DEMO=refresh`：启动后自动触发两次下拉刷新逻辑
- `PAPER_DEMO=intent`：直接执行一次「随机壁纸」Intent 并在控制台输出结果（验证快捷指令动作逻辑）

通过 `DEVICECTL_CHILD_PAPER_DEMO=lock xcrun devicectl device process launch ...` 传入。

## Windows 版

Windows 桌面版使用 WPF 和 .NET 8，Rust 负责瀑布流布局、可见范围、图片缩放尺寸和壁纸主色计算。

- **带鱼屏**可在「发现 → 超宽屏」浏览 21:9 和 32:9 壁纸。选择「设置 → 自动换壁纸 → 轮换比例 → 超宽屏」后，定时轮换和「立即换一张」会按超宽主屏的比例选图。收藏和在线图库使用相同的匹配规则。没有合适图片时保留当前桌面。
- **发现页**显示自适应多列瀑布流，顶部可选「全部 / 横屏 / 竖屏 / 超宽屏」。「随机一张」按设置中的来源取图。「换一批」随机选择 1–24 页，重启后保留上次的起始页。触底自动加载下一页；`Ctrl+R` 刷新
- **卡片与详情**：4K / 5K 角标（4K 白色、5K 青柠色）、心形收藏、hover「设为壁纸」；详情页先 small 预览再原图，显示精确分辨率，可**保存到本地**（默认「图片」文件夹）、**设为桌面壁纸**、收藏、打开原图链接，`←` / `→` 切图、`Esc` 返回
- **主题色跟随壁纸**：从当前桌面壁纸提取主色（按色相分桶、饱和度 × 明度加权），应用到开关、分段选中项、主按钮、侧栏选中项、标题栏氛围光；更换壁纸（App 内或系统里）后自动更新，设置 → 外观 可查看色值 / 重新提取
- **同步 Windows 主题色**默认开启。手动或自动换图时，岚屿会把壁纸主色写入 Windows 的「个性化 → 颜色」。在岚屿「设置 → 外观」关闭同步可恢复原配色及自动取色设置。任务栏、开始菜单和窗口边框是否着色由 Windows 的显示选项决定。
- **自绘标题栏**：窗口顶部与侧栏 / 内容区融为一体（无系统灰色标题栏），标题栏带壁纸主题色氛围光；自绘最小化 / 最大化 / 关闭按钮，支持拖拽、双击最大化、贴边分屏、最大化不遮挡任务栏
- **设为桌面壁纸**：注册表填充方式 + `IDesktopWallpaper`（**多屏：所有显示器显示同一张**）/ `SystemParametersInfo` 兜底，失败自动重试
- **自动换壁纸**：托盘常驻，按间隔（30 分钟 / 1 / 2 / 4 / 6 / 12 / 24 小时）后台自动更换；比例（不限 / 横屏 / 竖屏 / 超宽屏）、随机来源（在线图库 / 我的收藏）、最近 50 条历史去重、失败退避；用「上次更换时间 + 间隔」判断到期，睡眠唤醒不漂移
- **托盘**：双击显示主窗口；右键菜单「打开岚屿 / 立即换一张 / 暂停自动换壁纸（勾选）/ 退出」；点关闭按钮最小化到托盘继续运行
- **壁纸库**：收藏、已缓存图片（可预览 / 收藏 / 一键设壁纸）、图片缓存大小与清除、清空收藏；**缓存位置可更改**（支持跨盘，更改时自动迁移已缓存文件并修正桌面壁纸路径，可一键恢复默认 `%LOCALAPPDATA%\PaperProto`）
- **其他**：开机自启（HKCU Run）、单实例（二次启动唤起已有窗口）、窗口位置 / 大小记忆

从源码构建需要 .NET 8 SDK、Rust 的 x64 MSVC 工具链和 Visual Studio C++ 生成工具。在仓库根目录运行下列命令。

```powershell
dotnet run --project windows\PaperProto.Windows -c Release
# 或发布单文件 exe
powershell -ExecutionPolicy Bypass -File windows\publish.ps1
```

详细说明（数据存放位置、代码结构等）见 [`windows/README.md`](windows/README.md)；实现规格与验收清单见 [WINDOWS_PORT_SPEC.md](WINDOWS_PORT_SPEC.md)。

## 数据来源与声明

- 摄影、Wallhaven、维基共享资源和 NASA 通过在线接口获取。ESO 星空和大都会艺术使用共享的精选图录（117 张天文图像、75 件公版作品），只收录尺寸、署名和官方链接。详情页可打开或分享作品来源。
- 壁纸版权归原作者所有。本项目供个人学习和自用，公开发布或商用前请取得相应授权。
- `Resources/` 里的快捷指令由本机 `shortcuts sign -m anyone` 用个人 Apple ID 签名；其他设备若导入失败，可用 `Design/make_shortcut.py` 重新生成并签名。
