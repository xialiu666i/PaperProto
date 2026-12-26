# 岚屿

<img src="windows/assets/appicon.png" alt="岚屿图标" width="80">

岚屿是一款用于浏览、收藏和更换壁纸的个人应用。Android、iOS 和 Windows 三端都支持混搭图库、独立轮换和跟随系统外观。Android 版采用 Kotlin 和 Jetpack Compose，iOS 版采用 SwiftUI，Windows 版采用 Rust 和原生 Win32 界面。

## 下载与运行

| 平台 | 安装包 | 安装方式 |
|---|---|---|
| Android 10 及以上 | [已签名 APK v1.0.0](https://github.com/xialiu666i/PaperProto/releases/download/v1.0.0/Lanyu-Android-1.0.0.apk) | 在手机上打开 APK，按系统提示安装。 |
| iOS 26 及以上 | [未签名 IPA v1.0.1](https://github.com/xialiu666i/PaperProto/releases/download/v1.0.1/Lanyu-iOS-1.0.1-unsigned.ipa) | 用 AltStore、SideStore 或 Sideloadly 等工具以自己的 Apple ID 重签安装。 |
| Windows x64 | [单文件 EXE v1.0.1](https://github.com/xialiu666i/PaperProto/releases/download/v1.0.1/Lanyu-Windows-1.0.1-x64.exe) | 下载后直接运行。 |

[最新正式版](https://github.com/xialiu666i/PaperProto/releases/latest) · [Android 构建说明](android/README.md) · [iOS 构建说明](#ios-构建与安装真机) · [Windows 构建说明](windows/README.md)

## 图库和筛选

- **发现页**点击「混搭图库」可多选摄影、Wallhaven、维基精选、NASA、ESO 星空和大都会艺术。查看具体主题时临时使用 Wallhaven，切回「全部」恢复混搭。
- **轮换图库**默认跟随发现页。在「设置」中选择在线随机，关闭「跟随发现页」即可为后台轮换单独勾选图库。独立轮换沿用清晰度和轮换比例，忽略发现页的主题。收藏模式只按比例和清晰度筛选。
- **图源检测**会检查候选图、缩略图及大图文件头，取图时跳过暂不可用的来源。结果缓存 10 分钟，可随时点「重新检测」。检测过程保留已保存的选择。
- **外观**默认跟随系统，也可以在设置中固定为浅色或深色。
- **壁纸主题色**从 Android 和 iOS v0.5.2 起默认开启。按钮、选中项和导航会跟随壁纸变色。关闭「设置 → 外观 → 主题色跟随壁纸」可恢复青柠色。
- **4K+** 按原图长边至少 3840 像素筛选。「最新」适用于支持时间排序的图库，馆藏按精选目录浏览。

## 壁纸库与轮换方案

- 在「壁纸库」导入相册或电脑文件夹中的图片，创建收藏夹，选择封面或批量移入图片。选中收藏夹后点「加入轮换」。多选时从这些收藏夹合并取图。取消收藏后可从「最近删除」找回。
- 「今日精选」每天从本机已有候选中选取最多 12 张。「相似」比较本机有原图或缩略图的收藏，结合画面明暗变化和平均颜色列出候选，点开复核后可自行移除。
- 「历史」和「常用」使用最近 300 条换图与取图记录。使用统计按日期和收藏作者浏览，按同一设备相邻的换图记录估算时长。iOS 快捷指令输出单独计数。
- 在发现页按关键词、主题、风格、颜色或最低分辨率筛选。「保留画面」按屏幕比例计算，要求裁剪后至少保留 90% 的图像。「无需放大」要求原图宽高均达到屏幕像素数。
- 在设置中保存当前轮换方案，到另一台设备同步后点按方案即可应用。可选分时、工作日与周末、系统深浅色或按收藏偏好混搭。偏好模式给每个已选图库一票，前四张有效在线收藏各增加一票。可选择优先使用新图，或在留存记录内避开近 7 天、30 天使用过的壁纸。

## 云端同步

1. 准备一个支持条件写入的 HTTPS WebDAV 目录，或按[岚屿同步服务部署说明](server/README.md)启动自己的服务。每组需要互通的设备使用同一账号和目录。
2. 在「设置 → 云端同步」中输入目录地址、账号、应用密码和设备名称。Windows 和 iPhone 可展示二维码，手机扫码填入地址与账号，核对后再输入密码。凭据分别由 Windows 凭据管理器、iOS 钥匙串和 Android Keystore 保护。
3. 首次同步按记录合并收藏、收藏夹、封面、屏蔽、使用历史、设备和已保存的方案。离线编辑也会参与合并。屏幕比例、轮换间隔、自启与系统权限由各设备设置。
4. 需要在其他设备使用本地图片时，在发送端与接收端都开启「同步本地原图」。在线图片可用「备份原图」保存本地副本。导入文件与缓存分开保存，单张上限为 64 MiB。部分相机格式导入时转换为 JPEG。恢复时按文件内容核对 SHA-256。
5. 在壁纸操作菜单中选择设备，加入待换队列。目标设备按轮换比例、屏蔽和清晰度条件取图。允许遥控的设备还可接收上一张、下一张、指定图片。移除设备会隐藏其列表记录，再次同步后会重新出现。

| 接收端 | 处理时机 |
|---|---|
| Windows | 开启遥控后，自建服务通过长轮询通知，普通 WebDAV 每 30 秒检查版本。 |
| Android | 手动同步、自动同步或运行已启用的轮换任务时检查遥控指令。 |
| iPhone | 在「随机壁纸」快捷指令中消费待换队列，配合系统的「设置壁纸」动作使用。 |

云端文件包括 `lanyu-v1.json` 和可选的原图。同步目录需支持 ETag、If-Match、If-None-Match 与 412 冲突响应。自建服务可通过服务器命令将图库记录备份到 OneDrive、Supabase Storage 或 Secret Gist，原图另随服务数据卷备份。

## 软件更新

从 v0.3.0 起，岚屿启动时会检查 GitHub 最新正式版。持续运行期间，每隔 24 小时回到前台时会再次检查。发现新版后「设置」会显示提示，也可以在设置页底部手动检查或查看发布页。

- **Windows** 单文件版点「立即更新」并确认后开始下载，可随时取消。校验文件大小和 SHA-256 后，岚屿会在原位置替换程序并重启，旧版保存在同目录的 `.lanyu-backup` 文件中。若目录不可写，可从发布页手动更新。
- **iOS** 点「下载」获取新版 IPA，用原 Apple ID 和应用标识重签后覆盖安装。
- **Android** 在「设置 → 关于岚屿」点「检查更新」。发现新版后点「下载」获取已签名 APK，打开文件即可覆盖安装。
- **发布新版本**时使用 `vX.Y.Z` 标签，附件按 `Lanyu-Android-X.Y.Z.apk`、`Lanyu-iOS-X.Y.Z-unsigned.ipa` 和 `Lanyu-Windows-X.Y.Z-x64.exe` 命名。随包上传 `Lanyu-update.json` 作为 GitHub API 限流时的备用清单，保留该 Release 的 `tag_name`、`draft`、`prerelease` 和 `assets` 字段。每个附件包含 `name`、`size` 和 `digest`（`sha256:` 加十六进制摘要）。

## 界面预览

### Android

以下截图来自 Android 16 模拟器。更多界面见 [Android 版说明](android/README.md)。

| 发现 · 浅色 | 发现 · 深色 | 锁屏预览 | 桌面预览 |
|---|---|---|---|
| ![浅色发现页](android/Screenshots/01-light.jpg) | ![深色发现页](android/Screenshots/02-dark.jpg) | ![锁屏预览](android/Screenshots/04-lock.jpg) | ![桌面预览](android/Screenshots/05-home.jpg) |

### Windows

以下是 Rust 客户端在 CrossOver 中的实际界面。

| 浅色 · 自然 | 深色 · 自然 |
|---|---|
| ![](windows/Screenshots/05-light.jpg) | ![](windows/Screenshots/06-dark.jpg) |

| 发现（摄影与 Wallhaven · 超宽屏） | 详情页（保存到本地 / 设为桌面壁纸） |
|---|---|
| ![](windows/Screenshots/01-feed.jpg) | ![](windows/Screenshots/02-detail.jpg) |
| **外观与定时轮换** | **缓存与软件更新** |
| ![](windows/Screenshots/03-settings.jpg) | ![](windows/Screenshots/04-appearance-cache.jpg) |

## Android 版功能

- 选择「桌面和锁屏」并开启「桌面与锁屏使用不同图片」，即可为锁屏指定保存过的方案和独立间隔。可设置充电、网络和电量条件，或开启预下载与离线缓存。
- 从系统分享图片到岚屿，或在「设置 → 壁纸库」选择本地动态壁纸。桌面小组件、快捷设置磁贴和可选的通知栏按钮可快速换图。

- **主题色**首次取自系统桌面。单独更换锁屏后，岚屿跟随锁屏颜色，直到桌面再次更新。手动换图、定时轮换和在系统中更换壁纸都会触发取色。
- **发现页**默认显示竖屏壁纸，下拉换一批，滑到底部自动翻页。轻点爱心可收藏，点「随机一张」会按当前比例和清晰度打开预览。
- **详情页**可切换「原图 / 锁屏 / 桌面」，轻点图片可隐藏操作栏。回到「原图」点「设为壁纸」，选择桌面、锁屏或同时设置两处。
- 在「设置」中选择在线随机或我的收藏，指定「应用到」和「轮换比例」。开启**定时换壁纸**后，可选 30 分钟或 1、2、4、6、12、24 小时。首次更换在所选间隔后执行，省电模式下可能延迟。点「立即换一张」可直接按轮换设置换图。
- **保存原图**会将文件存入相册的「岚屿」目录。「设置 → 壁纸库」可查看已缓存图片，清理缓存后仍可从收藏中重新下载。

## iOS 版功能

- 在锁屏或桌面预览中拖动调整构图，点击取景器自动定位主体，或点「保存裁剪版」写入相册。「景深预览」用本机 Vision 在时钟前叠加主体，导出文件只含裁剪后的壁纸。
- 支持桌面和锁屏小组件、控制中心入口、相册多选及从文件打开图片。快捷指令还可按收藏夹名称取图或导入图片。

- **主题色**取自岚屿经手的壁纸。一键换图在快捷指令成功返回后更新，自动轮换在「随机壁纸」动作输出图片时更新。若在系统「设置」中单独更换墙纸，配色会保留到下次通过岚屿换图。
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
- **一键设为壁纸**时，在线图片首次按提示导入「岚屿 一键设壁纸」快捷指令。之后在详情页点「设为壁纸」，岚屿会通过 `shortcuts://x-callback-url/run-shortcut` 传入原图链接，快捷指令下载图片并设置墙纸。
- **已缓存图片**：设置 → 壁纸库 → 已缓存图片，列出原图已缓存到本机的壁纸（最近在前），可点开预览、点心形或长按设为收藏、进详情页一键设为壁纸；「清除图片缓存」会一并清空记录
- **保存到相册**：原始文件直接交给系统写相册（不降采样、不在 App 内存里解码 5K/8K 大图）
- **设为壁纸说明页**：说明 iOS 限制，给出「存相册 → 系统墙纸 → 快捷指令自动换壁纸」步骤
- **App Intents（快捷指令动作）**：「随机壁纸」——无参数，执行时读取 App 设置页的「随机来源」与「轮换比例」取图，输出图片文件
- **收藏**保存在应用支持目录的独立壁纸库中，首次启动时自动迁移旧版收藏。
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
├── android/                        # Android 版（Kotlin / Jetpack Compose）
│   ├── app/src/main/               # 图库、界面、原图缓存、壁纸设置与定时轮换
│   ├── app/src/test/               # 筛选、混排、轮换与版本比较测试
│   ├── Screenshots/                # Android 版界面截图
│   └── README.md                   # 构建、安装和签名说明
├── windows/                        # Windows 版（Rust / Win32）
│   ├── src/                        # 托盘、轮换任务、界面、图库和系统服务
│   ├── Screenshots/                # Windows 版界面截图
│   ├── publish.ps1                 # 发布单文件 exe（windows\dist\win-x64\岚屿.exe）
│   └── README.md                   # Windows 版说明（功能 / 构建 / 数据位置 / 代码结构）
├── server/                         # Rust 自建同步服务和第三方备份
├── LanyuWidget/                    # iOS 小组件与控制中心扩展
├── project.yml                     # XcodeGen 配置（把 DEVELOPMENT_TEAM / bundle id 换成你自己的）
├── Design/make_icon.py             # 从 iOS 图标母版导出应用内标志及 Windows ICO
├── Design/make_shortcut.py         # 生成两条快捷指令（未签名，auto / set）
├── Resources/gallery.json          # 三端共享的 ESO 星空与大都会艺术图录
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
    │   ├── SettingsStore.swift     # 设置、壁纸主题色和快捷指令回调
    │   ├── WallpaperAccent.swift   # 壁纸缩略采样、主色提取和浅深色对比度
    │   └── RandomPicker.swift      # 按轮换规则、画面比例和清晰度取图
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

在 `project.yml` 中为主应用和小组件分别指定自己的 `DEVELOPMENT_TEAM` 和 `PRODUCT_BUNDLE_IDENTIFIER`。扩展标识应以主应用标识加点开头。免费 Apple ID 签名 7 天有效；注意 iOS 同一台设备最多 3 个免费签名 App。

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

Windows 桌面版由 Rust 实现。启用「设置 → 开机自启」后，登录只运行托盘进程。开启「定时换壁纸」并选好间隔后，程序到点启动一次换图任务，完成后任务退出。双击托盘可打开图库，关闭窗口后界面进程退出，托盘继续计时。

- **带鱼屏**可在「发现 → 超宽屏」浏览 21:9 和 32:9 壁纸。选择「设置 → 自动换壁纸 → 轮换比例 → 超宽屏」后，定时轮换和「立即换一张」会按超宽主屏的比例选图。收藏和在线图库使用相同的匹配规则。没有合适图片时保留当前桌面。
- **发现页**显示自适应多列瀑布流，顶部可选「全部 / 横屏 / 竖屏 / 超宽屏」。「随机一张」按设置中的来源取图。「换一批」随机选择 1–24 页，重启后保留上次的起始页。触底自动加载下一页；`Ctrl+R` 刷新
- **卡片与详情**：4K / 5K 角标（4K 白色、5K 青柠色）、心形收藏、hover「设为壁纸」；详情页先展示已加载的缩略图再切换到原图预览，显示精确分辨率，可**保存到本地**、**设为桌面壁纸**、收藏、打开原图链接，`←` / `→` 切图、`Esc` 返回
- **主题色跟随壁纸**：从当前桌面壁纸提取主色（按色相分桶、饱和度 × 明度加权），应用到开关、分段选中项、主按钮、侧栏选中项、标题栏氛围光；更换壁纸（App 内或系统里）后自动更新，设置 → 外观 可查看色值 / 重新提取
- **同步 Windows 主题色**默认开启。手动或自动换图时，岚屿会把壁纸主色写入 Windows 的「个性化 → 颜色」。在岚屿「设置 → 外观」关闭同步可恢复原配色及自动取色设置。任务栏、开始菜单和窗口边框是否着色由 Windows 的显示选项决定。
- **多屏**支持所有显示器共用一张，也可从「设置 → 桌面工具」为不同显示器分配轮换收藏夹。详情页可直接指定显示器、按屏幕比例预览并拖动调整裁剪位置。
- **自动换壁纸**：托盘常驻，按间隔（30 分钟 / 1 / 2 / 4 / 6 / 12 / 24 小时）后台自动更换；比例（不限 / 横屏 / 竖屏 / 超宽屏）、随机来源（在线图库 / 我的收藏）、最近 50 条历史去重、失败退避；用「上次更换时间 + 间隔」判断到期，睡眠唤醒不漂移
- **托盘**可预览当前壁纸、恢复上一张、立即换图、切换方案或暂停轮换。桌面工具可开启全局快捷键、右键换图、本地文件夹监听、亮度和柔焦设置。
- **壁纸库**：收藏、已缓存图片（可预览 / 收藏 / 一键设壁纸）、图片缓存大小与清除、清空收藏；**缓存位置可更改**（支持跨盘，更改时自动迁移已缓存文件并修正桌面壁纸路径，可一键恢复默认 `%LOCALAPPDATA%\PaperProto`）
- **其他**：开机自启（HKCU Run）、单实例（二次启动唤起已有窗口）、窗口位置 / 大小记忆

从源码构建需要 Rust 的 x64 MSVC 工具链、Visual Studio C++ 生成工具和 Windows SDK。在仓库根目录运行以下命令。

```powershell
cargo run --release --locked --manifest-path windows\Cargo.toml
# 或发布单文件 exe
powershell -ExecutionPolicy Bypass -File windows\publish.ps1
```

详细说明（数据存放位置、代码结构等）见 [`windows/README.md`](windows/README.md)；实现规格与验收清单见 [WINDOWS_PORT_SPEC.md](WINDOWS_PORT_SPEC.md)。

## 数据来源与声明

- 摄影、Wallhaven、维基共享资源和 NASA 通过在线接口获取。ESO 星空和大都会艺术使用共享的精选图录（117 张天文图像、75 件公版作品），只收录尺寸、署名和官方链接。详情页可打开或分享作品来源。
- 壁纸版权归原作者所有。本项目供个人学习和自用，公开发布或商用前请取得相应授权。
- `Resources/` 里的快捷指令由本机 `shortcuts sign -m anyone` 用个人 Apple ID 签名；其他设备若导入失败，可用 `Design/make_shortcut.py` 重新生成并签名。
