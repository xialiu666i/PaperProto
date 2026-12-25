using System;
using System.Collections.Generic;
using System.Linq;
using System.Text.Json.Serialization;

namespace PaperProto.Windows.Models;

/// <summary>%APPDATA%\PaperProto\settings.json 的结构</summary>
public sealed class AppSettings
{
    /// <summary>随机来源：online / favorites</summary>
    public string RandomSource { get; set; } = "online";

    public string Appearance { get; set; } = "system";
    public string? AutoSources { get; set; }

    // 默认跟随发现页；自选轮换源后只继承清晰度，主题搜索仍只适用于发现页。
    [JsonIgnore]
    public GalleryFilter RotationGallery => AutoSources == null ? Gallery : Gallery with { Source = AutoSources, Topic = "" };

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
            Appearance = Appearance,
            AutoSources = AutoSources,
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
public sealed record GalleryFilter(string Source = "all", string Topic = "", bool HighResolution = false, bool Latest = false)
{
    public static readonly Dictionary<string, string> Sources = new()
    {
        ["photography"] = "精选摄影", ["wallhaven"] = "Wallhaven", ["commons"] = "维基精选",
        ["nasa"] = "NASA", ["eso"] = "ESO 星空", ["met"] = "大都会艺术",
    };

    public static string[] Selected(string value)
    {
        // 旧版 mixed 固定代表摄影与 Wallhaven。多选按固定顺序保存，保证设置比较稳定。
        if (value == "mixed") return new[] { "photography", "wallhaven" };
        if (value == "all") return Sources.Keys.ToArray();
        var ids = value.Split(',', StringSplitOptions.RemoveEmptyEntries);
        return Sources.Keys.Where(ids.Contains).ToArray();
    }

    [JsonIgnore]
    public string[] ActiveSources => Topic.Length == 0 ? Selected(Source) : new[] { "wallhaven" };
}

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
