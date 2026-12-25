# 岚屿 · Windows x64

Windows 客户端由 Rust 实现，使用 Windows 原生窗口、托盘和系统计时器。下载 [最新发布版](https://github.com/xialiu666i/PaperProto/releases/latest) 的 Windows EXE 即可运行。

## 开机后自动换壁纸

1. 在「设置」开启「开机自启」和「定时换壁纸」，选择间隔、随机来源和轮换比例。
2. 登录后只启动托盘。需要浏览壁纸时双击托盘图标，或再次运行 EXE。
3. 点窗口关闭按钮可释放图库和预览占用的内存。右键托盘可立即换图、暂停或恢复轮换。「退出」会结束所有常驻任务。

超宽屏轮换根据主屏尺寸区分 21:9 和 32:9。在线随机可混搭六个图库，默认跟随发现页，支持单独选择。收藏模式优先使用本地已有原图。找不到匹配图片时保留当前壁纸。

## 界面

| 超宽屏 | 壁纸预览 |
|---|---|
| ![](Screenshots/01-feed.jpg) | ![](Screenshots/02-detail.jpg) |
| **定时轮换与开机自启** | **缓存与更新** |
| ![](Screenshots/03-settings.jpg) | ![](Screenshots/04-appearance-cache.jpg) |
| **浅色** | **深色** |
| ![](Screenshots/05-light.jpg) | ![](Screenshots/06-dark.jpg) |

截图来自 CrossOver 中运行的 Rust 客户端，采用壁纸主题色 `#CD6762`。普通窗口使用圆角，最大化时铺满工作区。拖动顶部空白处可移动窗口，双击可最大化或还原。设置中的三张预览分别对应跟随系统、浅色和深色。

发现页支持比例、主题、4K+ 和最新筛选。鼠标移到图片上可查看署名或分辨率、收藏图片和设置壁纸。按 Ctrl+R 刷新，详情页用左右键切图，Esc 返回。

## 进程与存储

同一个 EXE 按启动参数执行不同工作。

| 启动方式 | 生命周期 |
|---|---|
| 普通启动 | 建立或复用托盘实例，然后打开或唤起图库 |
| `--startup` | 登录时只创建隐藏的托盘窗口，读取设置，等待系统消息 |
| `--ui` | 用户打开图库后才加载界面、列表、预览和软件更新检查，关窗退出 |
| `--rotate` / `--now` | 托盘发起的定时或手动换图任务，执行完成后退出 |
| `--apply` | 单独设置用户从图库选中的壁纸，完成后退出任务，图库留在当前页面 |

暂停或关闭自动轮换时，托盘撤销轮换定时器。启用时按上次成功时间安排下一次触发。休眠唤醒后重新计算，错过多个间隔只补换一张。失败时等待两分钟再试。

继续使用旧版的数据路径。配置、收藏、已缓存记录、系统配色备份及运行日志在 `%APPDATA%\PaperProto` 下。默认图片目录是 `%LOCALAPPDATA%\PaperProto` 的 `wallpapers` 和 `thumbs`。关闭同步 Windows 主题色会恢复最初的配色备份。

## 编译

准备 Rust 稳定工具链（x86_64-pc-windows-msvc）、Visual Studio C++ 生成工具和 Windows SDK，在仓库根目录执行。

```powershell
cargo test --locked --manifest-path windows\Cargo.toml
powershell -ExecutionPolicy Bypass -File windows\publish.ps1
```

产物为 `windows\dist\win-x64\岚屿.exe`。构建脚本嵌入多尺寸 ICO 和文件版本。托盘与窗口的原生消息处理位于 `src/resident.rs`、`src/shell.rs` 和 `src/ui/window.rs`。图片加载、图库和系统配色分别位于 `src/pictures.rs`、`src/gallery.rs` 和 `src/system.rs`。
