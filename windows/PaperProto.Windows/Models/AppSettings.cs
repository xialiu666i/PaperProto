using System;
using System.Collections.Generic;

namespace PaperProto.Windows.Models;

/// <summary>%APPDATA%\PaperProto\settings.json 的结构</summary>
public sealed class AppSettings
{
    /// <summary>随机来源：online / favorites</summary>
    public string RandomSource { get; set; } = "online";

    public GalleryFilter Gallery { get; set; } = new();

    public string FeedOrientation { get; set; } = "any";

    // 旧版仅存 portraitOnly。读取后只写入新的方向字段，避免重启时覆盖用户的新选择。
    public bool PortraitOnly
    {
        set { if (value) FeedOrientation = "portrait"; }
    }

    public AutoChangeSettings AutoChange { get; set; } = new();

    public bool AutoStart { get; set; } = false;

    /// <summary>上次刷新到的随机页（页码字符串），重启后接着显示同一批</summary>
    public string? StartCursor { get; set; }

    public WindowBounds? WindowBounds { get; set; }

    /// <summary>上一次自动/手动换壁纸的时间（用于判断间隔是否到期）</summary>
    public DateTime? LastChangeAt { get; set; }

    /// <summary>最近换过的壁纸 id（最多 50 条，避免连续重复）</summary>
    public List<string> History { get; set; } = new();

    /// <summary>自动换壁纸是否被托盘菜单暂停</summary>
    public bool AutoChangePaused { get; set; } = false;

    /// <summary>缓存根目录（null / 空 = 默认 %LOCALAPPDATA%\PaperProto）；原图与缩略图存在它的 wallpapers / thumbs 子目录</summary>
    public string? CacheDir { get; set; }

    /// <summary>是否把根据壁纸提取的主题色同步到 Windows 系统主题色（默认开启）</summary>
    public bool SyncSystemAccent { get; set; } = true;

    public AppSettings Clone()
    {
        return new AppSettings
        {
            RandomSource = RandomSource,
            Gallery = Gallery,
            FeedOrientation = FeedOrientation,
            AutoChange = new AutoChangeSettings
            {
                Enabled = AutoChange.Enabled,
                IntervalMinutes = AutoChange.IntervalMinutes,
                Orientation = AutoChange.Orientation,
                MultiMonitorSingle = AutoChange.MultiMonitorSingle,
            },
            AutoStart = AutoStart,
            StartCursor = StartCursor,
            WindowBounds = WindowBounds,
            LastChangeAt = LastChangeAt,
            History = new List<string>(History),
            AutoChangePaused = AutoChangePaused,
            CacheDir = CacheDir,
            SyncSystemAccent = SyncSystemAccent,
        };
    }
}

/// 发现页与自动轮换共用在线图库条件，屏幕比例分别保存。
public sealed record GalleryFilter(string Source = "mixed", string Topic = "", bool HighResolution = false, bool Latest = false);

public sealed class AutoChangeSettings
{
    public bool Enabled { get; set; } = false;

    /// <summary>间隔（分钟）：30 / 60 / 120 / 240 / 360 / 720 / 1440</summary>
    public int IntervalMinutes { get; set; } = 60;

    /// <summary>方向：any / landscape / portrait / ultrawide</summary>
    public string Orientation { get; set; } = "any";

    /// <summary>多屏：所有显示器显示同一张壁纸</summary>
    public bool MultiMonitorSingle { get; set; } = true;
}

public sealed class WindowBounds
{
    public double Width { get; set; } = 1200;
    public double Height { get; set; } = 800;
    public double Left { get; set; } = double.NaN;
    public double Top { get; set; } = double.NaN;
    public bool Maximized { get; set; } = false;
}

/// <summary>已缓存原图的记录（cached.json）</summary>
public sealed class CachedEntry
{
    public PaperPhoto Photo { get; set; } = new();
    public DateTime Time { get; set; } = DateTime.Now;
}
