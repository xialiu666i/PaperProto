using System;
using System.Collections.Generic;
using System.Text.Json.Serialization;

namespace PaperProto.Windows.Models;

public sealed class PhotoURLs
{
    public string? Full { get; set; }
    public string? Raw { get; set; }
    public string? Thumb { get; set; }
    public string? Small { get; set; }
    public string? Wp { get; set; }
}

public sealed class PaperPhoto
{
    public string Id { get; set; } = "";
    public string? Type { get; set; }
    public string? Color { get; set; }
    public string? BlurHash { get; set; }
    public string? Creator { get; set; }
    public PhotoURLs Urls { get; set; } = new();
    public int? Width { get; set; }
    public int? Height { get; set; }
    public string? Link { get; set; }
    public bool? Linkable { get; set; }
    public string? Heading { get; set; }

    /// <summary>原图宽高比（宽 / 高）</summary>
    [JsonIgnore]
    public double AspectRatio
    {
        get
        {
            if (Width is > 0 && Height is > 0) return Width.Value / (double)Height.Value;
            return 1;
        }
    }

    /// <summary>网格里展示用的比例，避免极端长图把单列撑得过高</summary>
    [JsonIgnore]
    public double GridAspectRatio => Math.Clamp(AspectRatio, 0.62, IsUltraWide ? 3.6 : 1.78);

    /// <summary>是否竖屏（高 &gt; 宽）</summary>
    [JsonIgnore]
    public bool IsPortrait => Width is > 0 && Height is > 0 && Height > Width;

    /// <summary>是否横屏（宽 &gt; 高）</summary>
    [JsonIgnore]
    public bool IsLandscape => Width is > 0 && Height is > 0 && Width > Height;

    // 用原图像素判定，兼容 2560×1080、3440×1440 等标为 21:9 的不同面板。
    // 缺少尺寸时 AspectRatio 为 1，不能进入超宽屏轮换。
    public const double UltraWideRatio = 2.3;

    [JsonIgnore]
    public bool IsUltraWide => AspectRatio >= UltraWideRatio;

    // 将 21:9 和 32:9 分开匹配，避免填充桌面时裁掉近三分之一。
    // 发现页不指定主屏，展示两类图片。自动轮换在超宽主屏上仅使用对应类别。
    public static string UltraWideFamily(double aspect) => aspect >= 3 ? "32x9" : "21x9";

    public bool Matches(string orientation, double screenAspect = 0) => orientation switch
    {
        "ultrawide" => IsUltraWide && (screenAspect < UltraWideRatio
            || UltraWideFamily(AspectRatio) == UltraWideFamily(screenAspect)),
        "landscape" => IsLandscape,
        "portrait" => IsPortrait,
        _ => true,
    };

    [JsonIgnore]
    public string? ResolutionText => Width is > 0 && Height is > 0 ? $"{Width} × {Height}" : null;

    /// <summary>长边 ≥ 5120 记 5K，≥ 3840 记 4K，其余不显示角标</summary>
    [JsonIgnore]
    public string? ResolutionLabel
    {
        get
        {
            if (Width is not > 0 || Height is not > 0) return null;
            int longest = Math.Max(Width.Value, Height.Value);
            if (longest >= 5120) return "5K";
            if (longest >= 3840) return "4K";
            return null;
        }
    }

    [JsonIgnore]
    public string Source => Id.Split('-', 2)[0] switch
    {
        "wh" => "wallhaven",
        "wiki" => "commons",
        "nasa" => "nasa",
        "eso" => "eso",
        "met" => "met",
        _ => "photography",
    };

    [JsonIgnore]
    public string TitleText
    {
        get
        {
            if (!string.IsNullOrEmpty(Heading)) return Heading!;
            if (!string.IsNullOrEmpty(Creator)) return Creator!;
            return "未命名壁纸";
        }
    }

    [JsonIgnore]
    public string CreatorText => string.IsNullOrEmpty(Creator) ? TitleText : Creator!;

    [JsonIgnore]
    public string? LinkUrl => Linkable != false && !string.IsNullOrEmpty(Link) ? Link : null;

    [JsonIgnore]
    public string? ThumbUrl => FirstNonEmpty(Urls?.Thumb, Urls?.Small, Urls?.Full);

    [JsonIgnore]
    public string? PreviewUrl => FirstNonEmpty(Urls?.Small, Urls?.Thumb, Urls?.Full);

    [JsonIgnore]
    public string? FullUrl => FirstNonEmpty(Urls?.Full, Urls?.Wp, Urls?.Raw, Urls?.Small, Urls?.Thumb);

    private static string? FirstNonEmpty(params string?[] values)
    {
        foreach (var v in values)
        {
            if (!string.IsNullOrWhiteSpace(v)) return v;
        }
        return null;
    }
}

public sealed record PhotoPage(List<PaperPhoto> Entries, int? NextPage);
