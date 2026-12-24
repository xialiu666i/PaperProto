using System;
using System.IO;

namespace PaperProto.Windows.Services;

/// <summary>本地存储路径约定（见 WINDOWS_PORT_SPEC.md 第 6 节）</summary>
public static class AppPaths
{
    public static string RoamingDir { get; } = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "PaperProto");

    public static string LocalDir { get; } = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "PaperProto");

    /// <summary>原图缓存目录：%LOCALAPPDATA%\PaperProto\wallpapers\&lt;photoId&gt;.jpg</summary>
    public static string WallpapersDir { get; } = Path.Combine(LocalDir, "wallpapers");

    /// <summary>缩略图 / 预览图缓存目录：%LOCALAPPDATA%\PaperProto\thumbs\</summary>
    public static string ThumbsDir { get; } = Path.Combine(LocalDir, "thumbs");

    public static string SettingsFile { get; } = Path.Combine(RoamingDir, "settings.json");
    public static string FavoritesFile { get; } = Path.Combine(RoamingDir, "favorites.json");
    public static string CachedFile { get; } = Path.Combine(RoamingDir, "cached.json");
    public static string ListsCacheFile { get; } = Path.Combine(RoamingDir, "lists.json");

    public static void EnsureDirectories()
    {
        Directory.CreateDirectory(RoamingDir);
        Directory.CreateDirectory(LocalDir);
        Directory.CreateDirectory(WallpapersDir);
        Directory.CreateDirectory(ThumbsDir);
    }

    /// <summary>把壁纸 id 变成安全的文件名</summary>
    public static string SafeFileName(string id)
    {
        if (string.IsNullOrWhiteSpace(id)) return "unknown";
        var chars = id.ToCharArray();
        for (int i = 0; i < chars.Length; i++)
        {
            char c = chars[i];
            bool ok = (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '-' || c == '_';
            if (!ok) chars[i] = '_';
        }
        return new string(chars);
    }

    public static string WallpaperPath(string photoId) => Path.Combine(WallpapersDir, SafeFileName(photoId) + ".jpg");
    public static string ThumbPath(string photoId) => Path.Combine(ThumbsDir, SafeFileName(photoId) + "-thumb.jpg");
    public static string SmallPath(string photoId) => Path.Combine(ThumbsDir, SafeFileName(photoId) + "-small.jpg");
}
