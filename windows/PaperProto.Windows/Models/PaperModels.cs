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
    public double GridAspectRatio => Math.Min(Math.Max(AspectRatio, 0.62), 1.45);

    /// <summary>是否竖屏（高 &gt; 宽）</summary>
    [JsonIgnore]
    public bool IsPortrait => Width is > 0 && Height is > 0 && Height > Width;

    /// <summary>是否横屏（宽 &gt; 高）</summary>
    [JsonIgnore]
    public bool IsLandscape => Width is > 0 && Height is > 0 && Width > Height;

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
    public string TitleText
    {
        get
        {
            if (!string.IsNullOrEmpty(Heading)) return Heading!;
            if (!string.IsNullOrEmpty(Creator)) return Creator!;
            return "pap.er";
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

public sealed class PaperList
{
    public string Id { get; set; } = "";
    public string Name { get; set; } = "";
    public string? Type { get; set; }
    public string? Link { get; set; }
    public int? Position { get; set; }
    public string? Description { get; set; }
}

public sealed class PhotoPage
{
    public string? After { get; set; }
    public string? Before { get; set; }
    public string? ListId { get; set; }
    public List<PaperPhoto> Entries { get; set; } = new();
}

/// <summary>pap.er 接口的栏目 ID（按名字解析失败时的兜底）</summary>
public static class PaperLists
{
    public const string DiscoverName = "Discover";
    public const string LatestName = "Latest";
    public const string PortraitName = "Portrait";

    public const string Discover = "37cbb42f-c0e0-4a62-8232-9c1bbdc757fe";
    public const string Latest = "f91f9660-4168-4ca0-91dd-690e170a8b49";
    public const string Portrait = "018a2304-9e21-444e-aeac-a28e590ad7c5";
}
