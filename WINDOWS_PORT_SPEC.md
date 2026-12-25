# 岚屿 Windows 版实现规格

## 1. 目标与范围

使用 WPF 和 .NET 8 提供桌面壁纸浏览、收藏、原图缓存、托盘和定时轮换。构建与发布步骤见 [Windows 说明](windows/README.md)。

## 2. 图标与布局

应用、任务栏和托盘使用同一套透明圆角图标。发现页支持跟随系统、浅色和深色三种设置，按当前桌面壁纸的主色标识选中项。超宽屏图库会增加列宽，卡片展示原图尺寸和比例类别。

## 3. 在线图库与筛选

- 发现页和在线轮换各自保存图库选择，轮换默认跟随发现页。轮换时每个有匹配结果的图库提供一张随机候选。
- 维基共享资源与 NASA 使用在线列表，ESO 与大都会艺术从共享的 Resources/gallery.json 读取官方图片链接、尺寸和署名。
- 选择器打开时检查列表及缩略图和原图的文件头，保留十分钟结果，可手动重试。检测时忽略筛选条件。


- 综合模式并行请求勾选的图库并交错排图。不可用的来源暂时跳过，其余来源继续展示。精选摄影使用主备线路及各自的栏目编号，推荐和最新分别对应两个栏目。
- 具体主题使用 Wallhaven 的 q 或 categories 条件，返回全部主题后恢复多选。4K+ 在原图尺寸上复核长边至少 3840 像素。
- 通过 GET 访问 https://wallhaven.cc/api/v1/search，传入 purity=100。发现页推荐按 favorites 排序，最新按 date_added 排序，随机预览及轮换按 random 取一批候选。
- 首页显示全部、横屏、竖屏、超宽屏。在线请求按需使用 ratios=landscape、portrait 或 21x9,32x9。按返回的 dimension_x 和 dimension_y 复核，超宽屏要求宽高比至少为 2.3。
- 轮换和托盘换图使用独立比例。超宽主屏按 21:9 和 32:9 分组，宽高比达到 3 时按 32:9 组匹配。普通主屏可从两个组中选取。
- 未指定主题时，在线失败可从匹配的收藏中取图。历史去重只在符合比例的候选集合内执行。无结果时保留桌面及上次更换时间。
- 原图使用 path，优先选取保留构图的 thumbs.original 缩略图，来源链接使用 url。Wallhaven 记录以 wh- 为 ID 前缀，旧版收藏和缓存仍可读取。
- 按页码翻页，到 meta.last_page 停止。切换筛选时取消旧请求并重置起始页。换一批会在第 1–24 页之间重新选择。
- 长边达到 3840 像素时显示 4K，达到 5120 像素时显示 5K。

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
- 随机来源：在线随机 / 我的收藏；比例可选不限、横屏、竖屏或超宽屏，默认不限
- 开机自启：勾选时写 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`，值 `PaperProto` = `"<exe 完整路径>"`（取消则删除）
- 单实例：`Mutex`（`Global\PaperProto` 或本地命名），二次启动时唤起已有窗口
- 睡眠唤醒/长时间倒计时：优先用减法的记录时间戳判断是否到期（`lastChangeAt + interval <= now`），避免睡醒后计时器漂移

## 5. 界面与交互

- 侧栏提供发现、我的收藏、已缓存图片和设置。发现页的筛选固定在滚动区外，随机一张沿用当前筛选。
- 卡片支持收藏和设为壁纸。详情页支持查看原图、打开来源、收藏、保存和设为桌面壁纸。
- 按 Esc 退出详情，左右方向键切图，Ctrl+R 刷新发现页。
- 设置页管理随机来源、轮换、外观、壁纸库和缓存位置。

## 6. 本地存储

- `%APPDATA%\PaperProto\settings.json`：{ randomSource, feedOrientation(首页), autoChange: { enabled, intervalMinutes, orientation, multiMonitorSingle }, autoStart, startCursor, windowBounds }
- `%APPDATA%\PaperProto\favorites.json`：收藏列表（Photo 对象数组，含 id/urls/width/height/creator/color/heading/link）
- `%APPDATA%\PaperProto\cached.json`：已缓存记录（最近在前，上限 300 条，带 time）
- `%LOCALAPPDATA%\PaperProto\wallpapers\`：原图文件 `<photoId>.jpg`
- `%LOCALAPPDATA%\PaperProto\thumbs\`：缩略图缓存（可选，文件名 `<id>-thumb.jpg`）
- 设置「清除缓存」：删 `wallpapers/`、`thumbs/` + 清空 `cached.json`

## 7. 验收清单

- [ ] 超宽筛选在首屏、翻页和随机预览中均排除普通横图。旧版竖屏偏好可迁移。
- [ ] 超宽主屏按对应比例轮换。没有匹配的收藏时保持原壁纸。
- [ ] 首页加载一页、滚到底加载下一页、下拉/按钮刷新换一批且重启后保持那一批
- [ ] 卡片左上 4K（白）/5K（青柠）角标计算正确（长边 ≥5120→5K，≥3840→4K）
- [ ] 卡片一键设为桌面壁纸成功（填充显示），多屏模式「所有屏同一张」生效
- [ ] 详情页显示大图、精确分辨率、作者，可保存到本地
- [ ] 收藏 / 取消收藏持久化；已缓存列表可预览与设为壁纸；清除缓存生效
- [ ] 随机按钮可用（来源、方向筛选生效）；网络失败回退匹配的收藏、有错误提示可重试
- [ ] 托盘菜单可用，关闭窗口最小化到托盘；自动换壁纸按间隔触发并可暂停
- [ ] 开机自启勾选/取消正确写入/删除注册表项；二次启动唤起已有窗口
- [ ] `dotnet publish -c Release -r win-x64 --self-contained -p:PublishSingleFile=true` 产出可运行 exe
