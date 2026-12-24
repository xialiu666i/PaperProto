# PaperProto — pap.er 的 iOS 原型

复刻 macOS 版 pap.er（优雅壁纸）核心体验的个人自用 iOS 原型：SwiftUI 原生实现，读取 pap.er 的公开 GraphQL 接口。

**下载**：[Releases](https://github.com/xialiu666i/PaperProto/releases/latest) 提供未签名 IPA（`PaperProto-0.1.0.ipa`），用 AltStore / SideStore / Sideloadly 等工具以你自己的 Apple ID 重签安装，或按下方说明用 Xcode 自行构建。

## 截图

| 壁纸首页（4K/5K 角标 · 仅竖屏） | 详情页（一键设为壁纸） | 锁屏预览 |
|---|---|---|
| ![](Screenshots/preview/01-feed.jpg) | ![](Screenshots/preview/10-detail-button.jpg) | ![](Screenshots/preview/03-lock-preview.jpg) |
| **桌面预览** | **设置页（自动换壁纸）** | **已缓存图片** |
| ![](Screenshots/preview/04-home-preview.jpg) | ![](Screenshots/preview/07-settings.jpg) | ![](Screenshots/preview/09-cached-images.jpg) |
| **一键设为壁纸引导** | **设为壁纸说明** | **桌面图标** |
| ![](Screenshots/preview/08-onetap-guide.jpg) | ![](Screenshots/preview/05-set-wallpaper-guide.jpg) | ![](Screenshots/preview/06-home-icon-name.jpg) |

## 已实现

- **壁纸首页**：底部 3 个 Tab（壁纸 / 收藏 / 设置）；「壁纸」页是单个瀑布流（发现栏目），顶部只有一个「仅竖屏」开关（默认开，开 = 接口 `filters.orien=portrait` 只显示竖屏壁纸，关 = 全部方向），触底自动翻页；**下拉刷新换一批**（随机请求一页，接口游标即页码；刷新到的那一页会记在 `paper.home.startCursor`，退出重开 App 仍显示同一批；切换「仅竖屏」会重置回第一页）
- **分辨率角标**（pap.er 同款）：卡片左上角与详情页显示 4K（橙色字）/ 5K（蓝色字）角标，长边 ≥ 5120 记 5K、≥ 3840 记 4K，其余不显示；详情页同时显示精确分辨率
- **App 图标**：使用 pap.er 原图标（黑底白「p.」），桌面名称 pap.er
- **随机壁纸**：右上角「随机」按钮（shuffle 图标 + 文字），来源按设置页「随机来源」，是否仅竖屏跟随首页的「仅竖屏」开关，直接打开详情
- **设置页**（参考 macOS 版 pap.er）：
  - 随机壁纸：随机来源（在线随机 / 我的收藏）
  - 自动换壁纸：仅竖屏（只控制「pap.er 自动换壁纸」快捷指令）；「一键添加『pap.er 自动换壁纸』快捷指令」把内置的已签名快捷指令交给快捷指令 App 导入；「怎么让它定时自动换」4 步引导（教用户去快捷指令里手动加「特定时间」触发条件）
  - 壁纸库：收藏数量、已缓存图片入口、图片缓存大小/清除、清空收藏
  - 关于：版本、数据来源、服务线路
- **详情页**：原图预览 + 三种模式切换（原图 / 锁屏 / 桌面）
  - 锁屏预览：灵动岛、日期、9:41 时钟、手电筒/相机按钮、底部指示条
  - 桌面预览：灵动岛、应用图标网格、页面指示点、Dock
- **一键设为壁纸（当前这张）**：详情页点「一键设为壁纸」→ 首次引导导入内置的「pap.er 一键设壁纸」快捷指令（一次）；之后通过 `shortcuts://run-shortcut?name=…&input=text&text=<原图URL>` 把当前这张原图交给快捷指令（获取 URL 内容 → 设置壁纸照片），直接换成壁纸
- **已缓存图片**：设置 → 壁纸库 → 已缓存图片，列出原图已缓存到本机的壁纸（最近在前），可点开预览、点心形或长按设为收藏、进详情页一键设为壁纸；「清除图片缓存」会一并清空记录
- **保存到相册**：原始文件直接交给系统写相册（不降采样、不在 App 内存里解码 5K/8K 大图）
- **设为壁纸说明页**：说明 iOS 限制，给出「存相册 → 系统墙纸 → 快捷指令自动换壁纸」步骤
- **App Intents（快捷指令动作）**：「随机壁纸」——无参数，执行时读取 App 设置页的「随机来源」与「仅竖屏」开关取图，输出图片文件
- **收藏**：本地持久化（UserDefaults），收藏页同样瀑布流
- **分享**：分享原图来源链接（Unsplash 等）

## 自动换壁纸（快捷指令，含息屏）

iOS 不允许 App 自己创建自动化定时任务，也不能直接改壁纸。做法：

App 设置页的「自动换壁纸」卡片里有 4 步引导；`.shortcut` 文件里只能放动作，**时间触发（自动化）没法由 App 预置**，需要用户在快捷指令 App 里手动加一次：

1. 点「一键添加『pap.er 自动换壁纸』快捷指令」→ 分享面板选「快捷指令」→ 确认添加（只需一次）
   - 内置快捷指令 `Resources/pap.er-auto.shortcut`：动作 1 = pap.er 的 App Intent「随机壁纸」（按 App 设置页的随机来源 + 仅竖屏）、动作 2 = 系统「设置壁纸（照片）」设为锁屏（墙纸槽位需在快捷指令里选一次照片墙纸）
   - 由 `Design/make_shortcut.py auto` 生成未签名 plist，再用 macOS `shortcuts sign -m anyone` 签名
2. 打开「快捷指令」App → 点开「pap.er 自动换壁纸」→ 添加触发条件 → 选「特定时间」、重复选「每天」。一条触发条件只能设一天里的一个时间点（最小粒度是每天一次）；想一天换几次就给同一条快捷指令多加几条触发条件（iOS 27 支持同一快捷指令挂多个「特定时间」）
3. 确认「运行前确认」已关闭（立即运行），ⓘ → 隐私 →「锁定时允许运行」已开启
4. 之后到点会在后台自动随机换壁纸，息屏/锁屏也会运行（设备需开机；重启后需先解锁一次）

另外 iOS 27.3 存在系统问题：快捷指令里 App 提供的动作分区整体消失，因此不依赖手动搜索动作，改为导入内置签名快捷指令。

## 与 macOS 版的差异（iOS 系统限制）

| macOS pap.er | iOS 原型 |
|---|---|
| 一键设为桌面 | 系统不开放 API，只能保存到相册后到「设置 → 墙纸」里选，或走内置的「一键设壁纸」快捷指令 |
| 每小时/每天自动换壁纸 | App 不能后台改壁纸，需用「快捷指令」个人自动化（设置壁纸动作） |
| 多屏统一 | iPhone 单屏，不适用 |
| 隐藏刘海 | 不适用，改为灵动岛适配预览 |
| 菜单栏常驻 | 普通 App + Tab 栏 |

## 工程结构

```
PaperProto/
├── project.yml                     # XcodeGen 配置（把 DEVELOPMENT_TEAM / bundle id 换成你自己的）
├── Design/make_icon.py             # 从本机 pap.er.app 提取图标并生成 App 图标（PIL）
├── Design/make_shortcut.py         # 生成两条快捷指令（未签名，auto / set）
├── Resources/pap.er-auto.shortcut  # 已签名的内置快捷指令（随机自动换）
├── Resources/pap.er-set.shortcut   # 已签名的内置快捷指令（一键设当前这张）
└── PaperProto/
    ├── App/PaperProtoApp.swift
    ├── Model/
    │   ├── PaperModels.swift       # Photo / List 数据模型 + 4K/5K 分级 + 栏目 ID
    │   ├── PaperAPI.swift          # GraphQL 客户端（主备双线路）
    │   ├── ImageLoader.swift       # 图片缓存（NSCache + 磁盘 + 降采样解码）+ 缓存清理
    │   ├── LibraryStore.swift      # 收藏本地存储
    │   ├── CacheLibraryStore.swift # 已缓存图片记录
    │   ├── SettingsStore.swift     # 设置（随机来源 / 仅竖屏 / 更换间隔 / 时间表）
    │   └── RandomPicker.swift      # 随机取图（在线 / 收藏，仅竖屏筛选）
    ├── Intents/
    │   └── WallpaperIntents.swift  # 快捷指令动作「随机壁纸」（读取 App 设置）+ AppShortcuts
    └── UI/
        ├── RootView.swift          # 3 个 Tab + 调试启动入口
        ├── HomeView.swift          # 壁纸首页（仅竖屏开关 + 单瀑布流 + 下拉刷新）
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
        └── Theme.swift             # 颜色/玻璃按钮/触感/开关/分辨率角标
```

## 构建与安装（真机）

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

## 调试入口（环境变量，仅原型用）

- `PAPER_DEMO=lock` / `home` / `original`：启动后直接打开随机壁纸详情页并进入对应预览模式
- `PAPER_DEMO=guide`：启动后直接展开「设为壁纸」说明页
- `PAPER_DEMO=onetap`：启动后直接展开「一键设为壁纸」引导页
- `PAPER_DEMO=settings`：启动后直接切到设置页
- `PAPER_DEMO=cached` / `cachedetail`：直接进入「已缓存图片」页面 / 再自动点开第一张
- `PAPER_DEMO=refresh`：启动后自动触发两次下拉刷新逻辑
- `PAPER_DEMO=intent`：直接执行一次「随机壁纸」Intent 并在控制台输出结果（验证快捷指令动作逻辑）

通过 `DEVICECTL_CHILD_PAPER_DEMO=lock xcrun devicectl device process launch ...` 传入。

## Windows 版

Windows 桌面版已实现（C# + WPF，.NET 8），源码与使用说明见 [`windows/README.md`](windows/README.md)：托盘常驻、瀑布流首页、4K/5K 角标、详情页、收藏 / 已缓存、多屏统一设壁纸、按间隔自动换壁纸（30 分钟 – 24 小时）、开机自启、单实例。

```powershell
cd windows\PaperProto.Windows
dotnet run -c Release
# 或发布单文件 exe（无需另装 .NET SDK）
powershell -ExecutionPolicy Bypass -File windows\publish.ps1
```

实现规格与验收清单见 [WINDOWS_PORT_SPEC.md](WINDOWS_PORT_SPEC.md)。

## 数据来源与声明

- 本项目是**非官方的个人学习原型**，与 pap.er 官方无关。
- App 图标、名称、品牌与在线壁纸数据来自 macOS 版 pap.er（`paperapp.net`）及其内容来源（如 Unsplash），版权归原作者所有；**仅供个人学习/自用，请勿上架 App Store 或用于商业用途**。若要上架，需要替换为自有或已授权的内容源（Unsplash / Pexels / Wallhaven 等 API）并处理审核与版权问题。
- 接口：主 `https://api.paperapp.net/graphql`、备 `https://paper.nsns.in/graphql`（只读查询）。
- `Resources/` 里的快捷指令由本机 `shortcuts sign -m anyone` 用个人 Apple ID 签名；其他设备若导入失败，可用 `Design/make_shortcut.py` 重新生成并签名。
