# Windows 版实现规格（PaperProto → Windows）

> 给 Windows 上的 AI agent / 开发者的交接文档。目标：在 Windows 上做一个 **pap.er 风格的桌面壁纸应用**，接口与功能对齐本仓库的 iOS 版原型（SwiftUI）。
>
> 先读这份文档 + 本仓库的 iOS 源码（下面「参考资料」有对应文件清单），再动手。

## 1. 目标与范围

- 一个 Windows 桌面应用（托盘常驻），浏览 pap.er 在线壁纸库：瀑布流、4K/5K 角标、详情预览、**一键设为桌面壁纸**、收藏、已缓存壁纸库、随机壁纸、**按间隔自动换壁纸**（Windows 上可以真正后台自动换，不像 iOS 要绕快捷指令）、多屏同一张/每屏同图、设置页。
- 个人学习原型，**非官方**，不商用、不上架商店。窗口标题/关于里写明数据来源与声明（见第 9 节）。
- 不做：账号体系、上传/分享壁纸、Windows 动态壁纸（视频/Vista DreamScene 类）、锁屏壁纸。

## 2. 技术栈（建议，二选一，优先第一个）

| 方案 | 说明 |
|---|---|
| **C# + WPF (.NET 8, `net8.0-windows`)** ✅ 推荐 | `dotnet new wpf` 直接可跑；仅依赖 .NET SDK，agent 在 Windows 上 `dotnet build` / `dotnet publish -r win-x64 --self-contained -p:PublishSingleFile=true` 出一个 exe，最稳 |
| C# + WinUI 3 (Windows App SDK, unpackaged) | 原生 Fluent / Mica 更好看，但要处理 `WindowsPackageType=None`、`WindowsAppSDKSelfContained=true` 等坑；如果环境里 WinUI 3 跑不起来就退回 WPF |

视觉参照本仓库 `Screenshots/preview/*.jpg`（iOS 版截图）和 `Screenshots/preview/06-home-icon-name.jpg`（图标，黑底白「p.」）。深色界面为主（近黑 `#000000` 背景、卡片 `#FFFFFF14`、圆角 16–20、白色主按钮 + 半透明次按钮）。

图标：`PaperProto/Assets.xcassets/AppIcon.appiconset/appicon.png`（1024×1024，黑底白「p.」），转成 `.ico`（16/32/48/64/128/256）和任务栏/托盘图标。

## 3. 数据接口（已验证，直接照抄）

### 3.1 基本信息

- **GraphQL 端点（POST）**：主 `https://api.paperapp.net/graphql`，备用 `https://paper.nsns.in/graphql`（主失败/超时自动切备用，同 iOS 版 `PaperAPI.swift`）
- 请求头 `Content-Type: application/json`，body `{"query": "...", "variables": {...}}`
- **必须 POST**：GET（把 query 放 URL）会返回 403
- **无需鉴权**，公开只读；`User-Agent: PaperProto-Windows/0.1`
- 超时 20s；响应是 `{"data": ...}` 或 `{"errors":[{"message":...}]}`

### 3.2 栏目列表

```graphql
query Lists { lists { id name type link position description } }
```

返回 3 个栏目（ID 固定，也可以启动时动态拉取）：

| name | id |
|---|---|
| Discover | `37cbb42f-c0e0-4a62-8232-9c1bbdc757fe` |
| Latest | `f91f9660-4168-4ca0-91dd-690e170a8b49` |
| Portrait | `018a2304-9e21-444e-aeac-a28e590ad7c5` |

### 3.3 壁纸列表（分页）

```graphql
query Photos($after: String, $listId: ID, $filters: PhotosFiltersInput) {
  photos(after: $after, listId: $listId, filters: $filters) {
    after
    before
    listId
    entries {
      id type color blurHash creator
      urls { full raw thumb small wp }
      width height link linkable heading
    }
  }
}
```

- 首屏变量：`{"listId": "<栏目ID>"}` → 返回 30 条，`after: "2"`
- 翻页：`{"after": "2", "listId": ...}` → 第 2 页，`after: "3"`……**`after` 就是页码字符串**（第 N 页传 `String(N)`，`after` 字段返回下一页页码）
- 实测 `after` 传 2/3/5/10/20 都正常返回不同页；超范围返回空 `entries`（要处理：回到第 1 页）
- 方向筛选：`filters: {"orien": "portrait"}` 只返回竖图（高 > 宽）；不传 = 全部方向。`filters` 还支持 `rez` / `bri` 字段，但实测传 `4k/5k/8k` 没有过滤效果，**不要依赖**，分辨率判断客户端算
- 「换一批 / 刷新」：随机取页码（1–24）请求一页，并记住当前起始页（下次启动接着显示同一批），做法同 iOS 的 `FeedViewModel`

### 3.4 随机壁纸

```graphql
query RandomPhotos($count: Int, $screens: [String]) {
  randomPhotos(count: $count, screens: $screens) {
    id type color blurHash creator
    urls { full raw thumb small wp }
    width height link linkable heading
  }
}
```

- 返回**数组**；`count` 可传 1 或 12
- 混合方向，`screens` 参数实测不能按方向筛 → **客户端自己按 `width/height` 筛**（参考 iOS `RandomPicker.swift`：想要横屏/竖屏时取一批挑第一条满足的，一批没有就退回对应栏目随机取一条）
- 在线失败时退回收藏里随机一张（iOS 同款逻辑）

### 3.5 图片 CDN

- `urls.thumb`（约 5–40 KB，网格用）、`urls.small`（预览用）、`urls.full` / `urls.wp`（原图，2–8 MB，设为壁纸/保存用）、`urls.raw`（少用）
- 域名 `https://img.paperapp.net/...`，均为 jpg；加载中占位用 `photo.color`（十六进制，如 `#40260c`）

### 3.6 分辨率角标规则（pap.er 同款）

- `longest = max(width, height)`：`≥ 5120` → **5K**（蓝 `#59C7FA`），`≥ 3840` → **4K**（橙 `#FFA629`），否则不显示角标
- 角标样式：深色半透明圆角小方块（黑 38% 不透明度，圆角 6），11pt 粗体字；详情里同时显示精确分辨率 `宽 × 高`

## 4. Windows 桌面壁纸（核心）

### 4.1 设置壁纸

1. 先把原图（`urls.full`）下载到本地缓存：`%LOCALAPPDATA%\PaperProto\wallpapers\<photoId>.jpg`（已是 .jpg 就直接落盘；其它格式可先用 GDI+/WIC 转 jpg/png）
2. 填充方式（居中裁剪铺满）：注册表
   `HKCU\Control Panel\Desktop`：`WallpaperStyle = "10"`（10=填充，6=适应，2=拉伸），`TileWallpaper = "0"`
3. 调用 Win32：
   ```csharp
   [DllImport("user32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
   static extern bool SystemParametersInfo(uint uiAction, uint uiParam, string pvParam, uint fWinIni);
   const uint SPI_SETDESKWALLPAPER = 0x0014, SPIF_UPDATEINIFILE = 0x01, SPIF_SENDCHANGE = 0x02;
   SystemParametersInfo(SPI_SETDESKWALLPAPER, 0, path, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
   ```
4. **多屏**（每屏同一张 / 每屏不同 / 统一）：Windows 8.1+ COM 接口 `IDesktopWallpaper`
   - CLSID `{C2CF3110-460E-4FC1-B9D0-8A9C0C9CC4BD}`，IID `{B92B56A9-8B55-4E14-9A89-0199BBB6F93B}`（用 `[ComImport]` 声明）
   - `SetWallpaper(monitorID, path)`：`monitorID = null` 表示所有屏同一张；`GetMonitorDevicePathCount()` / `GetMonitorDevicePathAt(i)` 枚举每屏；`SetPosition(DESKTOP_WALLPAPER_POSITION.Fill)` 设填充
   - 实现前先用 Windows SDK 头文件/文档核对一下 GUID 与方法签名（不同 Windows SDK 版本可能有细节差异）
5. 失败重试一次；成功后可弹托盘通知（可选）或播放轻微动画反馈

### 4.2 自动换壁纸（Windows 没有 iOS 的快捷指令限制）

- 托盘常驻（`H.NotifyIcon.Wpf` 或 `UseWindowsForms` + `NotifyIcon`），关闭主窗口 → 最小化到托盘；托盘菜单：显示主窗口 / 立即换一张 / 暂停自动换壁纸（勾选）/ 退出
- 间隔设置：每 30 分钟 / 1 / 2 / 4 / 6 / 12 / 24 小时（`DispatcherTimer` 或 `PeriodicTimer`）；到点执行：按当前「随机来源」取一张 → 下载原图 → 设为桌面壁纸 → 记录到历史（最近 50 条 id，避免连续重复）
- 随机来源：在线随机 / 我的收藏；方向筛选：不限 / 仅横屏 / 仅竖屏（桌面默认「不限」或「仅横屏」，设置里可改）
- 开机自启：勾选时写 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`，值 `PaperProto` = `"<exe 完整路径>"`（取消则删除）
- 单实例：`Mutex`（`Global\PaperProto` 或本地命名），二次启动时唤起已有窗口
- 睡眠唤醒/长时间倒计时：优先用减法的记录时间戳判断是否到期（`lastChangeAt + interval <= now`），避免睡醒后计时器漂移

## 5. UI 规格（参考 `Screenshots/preview/`）

主窗口（约 1200×800 可缩放，深色）：

- **顶部栏**：左侧「壁纸」标题；中间/右侧：栏目下拉或分段（发现 / 最新 / 竖屏——可放设置里，最简单是首页固定「发现」+ 设置里可换）；**「仅竖屏」开关**（默认关；开 = 只显示竖图）；「随机」按钮（shuffle 图标 + 文字，随机取一张直接设为壁纸并可在详情里看）；「刷新」按钮（随机页换一批）
- **瀑布流网格**：自适应列宽（约 240–280pt 一列，或 2–4 列 `UniformGrid`/自适应 `WrapPanel` + 自算两列瀑布流均可）；每列独立错落
  - 卡片：圆角 16，图片等比裁切填充；左上 **4K/5K 角标**；右上 **心形收藏**（半透明圆按钮）；底部渐变 + 作者名小标签；hover 时底部出现 **「设为壁纸」** 主按钮（一键设为桌面壁纸，无需进详情）
  - 触底自动加载下一页；下拉/按钮刷新换一批（随机页 1–24，记住起始页）
- **详情视图**（点卡片，覆盖层或单独页面）：大图预览（`small` 先显示、`full` 替换）、标题/作者/精确分辨率 + 4K/5K 角标、按钮：**设为桌面壁纸**、**保存到本地**（另存到图片文件夹）、收藏、分享原图链接；「锁屏/桌面预览」iOS 那套不需要
- **左侧或顶部导航**：壁纸 / 收藏 / 已缓存 / 设置（4 个）
  - 收藏：两列瀑布流，同首页卡片；可取消收藏
  - 已缓存：`%LOCALAPPDATA%\PaperProto\wallpapers\` 里下载过的壁纸（最近在前），可预览、收藏、一键设为壁纸
  - 设置页：
    - 随机壁纸：随机来源（在线随机 / 我的收藏）
    - 自动换壁纸：间隔（30 分钟 / 1 / 2 / 4 / 6 / 12 / 24 小时）、方向（不限 / 仅横屏 / 仅竖屏）、多屏（所有屏同一张）、开机自启
    - 壁纸库：收藏数量、已缓存数量、缓存大小 + 清除缓存（同时清记录）、清空收藏
    - 关于：版本、数据来源说明、声明
- 空态/加载态/错误态：加载中骨架或 ProgressRing；网络失败给出提示 + 重试按钮；图片失败显示 `photo.color` 占位 + 小图标
- 交互细节：键盘 `Esc` 退出详情、`←/→` 切上下张（可选）；`Ctrl+R` 刷新
- 窗口记忆：上次窗口大小/位置存 `%APPDATA%\PaperProto\settings.json`

## 6. 本地存储

- `%APPDATA%\PaperProto\settings.json`：{ randomSource, portraitOnly(首页), autoChange: { enabled, intervalMinutes, orientation, multiMonitorSingle }, autoStart, startCursor, windowBounds }
- `%APPDATA%\PaperProto\favorites.json`：收藏列表（Photo 对象数组，含 id/urls/width/height/creator/color/heading/link）
- `%APPDATA%\PaperProto\cached.json`：已缓存记录（最近在前，上限 300 条，带 time）
- `%LOCALAPPDATA%\PaperProto\wallpapers\`：原图文件 `<photoId>.jpg`
- `%LOCALAPPDATA%\PaperProto\thumbs\`：缩略图缓存（可选，文件名 `<id>-thumb.jpg`）
- 设置「清除缓存」：删 `wallpapers/`、`thumbs/` + 清空 `cached.json`

## 7. 参考资料（本仓库 iOS 实现，逻辑可直接平移）

- 接口跟筛选：`PaperProto/Model/PaperAPI.swift`、`PaperModels.swift`、`RandomPicker.swift`
- 列表状态机（刷新随机页 / 记住起始页 / 翻页 / 仅竖屏切换重置）：`PaperProto/UI/FeedViewModel.swift`
- 图片缓存与清理：`PaperProto/Model/ImageLoader.swift`、`CacheLibraryStore.swift`
- 设置项与默认值：`PaperProto/Model/SettingsStore.swift`
- 界面参考截图：`Screenshots/preview/01-feed.jpg`、`02-detail.jpg`、`07-settings.jpg`、`09-cached-images.jpg`、`10-detail-button.jpg`
- 图标：`PaperProto/Assets.xcassets/AppIcon.appiconset/appicon.png`

## 8. 里程碑建议

1. M1：GraphQL 客户端 + 瀑布流首页（分页/刷新/4K 5K 角标/仅竖屏）+ 卡片「设为壁纸」（单屏 SystemParametersInfo）
2. M2：详情 + 收藏 + 已缓存 + 保存到本地 + 多屏 IDesktopWallpaper
3. M3：托盘 + 自动换壁纸定时器 + 设置页 + 开机自启 + 单实例
4. M4：打磨（动画、空态错误态、键盘快捷键、发布 `dotnet publish` 单文件 exe 并附 README）

## 9. 声明（放关于页 + README）

- 非官方个人学习原型，与 pap.er 官方无关；pap.er 的名称、图标与在线壁纸数据（`api.paperapp.net` / `paper.nsns.in`，内容来自 Unsplash 等）版权归原作者所有
- 仅供个人学习/自用，请勿商用或上架；如需公开发布，请替换为自有或已授权的内容源

## 10. 验收清单

- [ ] 首页加载 30 条、滚到底加载下一页、下拉/按钮刷新换一批且重启后保持那一批
- [ ] 卡片左上 4K（橙）/5K（蓝）角标计算正确（长边 ≥5120→5K，≥3840→4K）
- [ ] 卡片一键设为桌面壁纸成功（填充显示），多屏模式「所有屏同一张」生效
- [ ] 详情页显示大图、精确分辨率、作者，可保存到本地
- [ ] 收藏 / 取消收藏持久化；已缓存列表可预览与设为壁纸；清除缓存生效
- [ ] 随机按钮可用（来源、方向筛选生效）；网络失败自动切备用域名、有错误提示可重试
- [ ] 托盘菜单可用，关闭窗口最小化到托盘；自动换壁纸按间隔触发并可暂停
- [ ] 开机自启勾选/取消正确写入/删除注册表项；二次启动唤起已有窗口
- [ ] `dotnet publish -c Release -r win-x64 --self-contained -p:PublishSingleFile=true` 产出可运行 exe
