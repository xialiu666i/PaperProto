using System;
using System.IO;

namespace PaperProto.Windows.Services;

/// <summary>
/// 本地存储路径约定（见 WINDOWS_PORT_SPEC.md 第 6 节）。
/// 设置 / 收藏 / 记录固定在 %APPDATA%\PaperProto；原图与缩略图缓存的位置可以在设置页更改（默认 %LOCALAPPDATA%\PaperProto）。
/// </summary>
public static class AppPaths
{
    public static string RoamingDir { get; } = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "PaperProto");

    /// <summary>默认缓存根目录：%LOCALAPPDATA%\PaperProto</summary>
    public static string DefaultCacheRoot { get; } = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "PaperProto");

    /// <summary>当前缓存根目录（默认 %LOCALAPPDATA%\PaperProto，可在设置里改为自定义文件夹）</summary>
    public static string CacheRoot { get; private set; } = DefaultCacheRoot;

    public static bool IsCustomCacheRoot =>
        !string.Equals(CacheRoot, DefaultCacheRoot, StringComparison.OrdinalIgnoreCase);

    /// <summary>原图缓存目录：&lt;缓存位置&gt;\wallpapers\&lt;photoId&gt;.jpg</summary>
    public static string WallpapersDir => Path.Combine(CacheRoot, "wallpapers");

    /// <summary>缩略图 / 预览图缓存目录：&lt;缓存位置&gt;\thumbs\</summary>
    public static string ThumbsDir => Path.Combine(CacheRoot, "thumbs");

    public static string SettingsFile { get; } = Path.Combine(RoamingDir, "settings.json");
    public static string FavoritesFile { get; } = Path.Combine(RoamingDir, "favorites.json");
    public static string CachedFile { get; } = Path.Combine(RoamingDir, "cached.json");
    public static string ListsCacheFile { get; } = Path.Combine(RoamingDir, "lists.json");

    /// <summary>同步 Windows 系统主题色前的原始值备份（关闭同步时用于恢复）</summary>
    public static string SystemAccentBackupFile { get; } = Path.Combine(RoamingDir, "system-accent-backup.json");

    /// <summary>
    /// 设置缓存根目录（null / 空 = 默认目录）。会尝试创建目录；
    /// 自定义目录不可用（例如磁盘未连接 / 无权限）时退回默认目录并返回 false。
    /// </summary>
    public static bool SetCacheRoot(string? customDir)
    {
        string target = NormalizeRoot(customDir);
        try
        {
            Directory.CreateDirectory(target);
            Directory.CreateDirectory(Path.Combine(target, "wallpapers"));
            Directory.CreateDirectory(Path.Combine(target, "thumbs"));
            CacheRoot = target;
            return true;
        }
        catch
        {
            CacheRoot = DefaultCacheRoot;
            try
            {
                Directory.CreateDirectory(DefaultCacheRoot);
                Directory.CreateDirectory(Path.Combine(DefaultCacheRoot, "wallpapers"));
                Directory.CreateDirectory(Path.Combine(DefaultCacheRoot, "thumbs"));
            }
            catch { }
            return string.Equals(target, DefaultCacheRoot, StringComparison.OrdinalIgnoreCase);
        }
    }

    public static string NormalizeRoot(string? customDir)
    {
        if (string.IsNullOrWhiteSpace(customDir)) return DefaultCacheRoot;
        try
        {
            return Path.GetFullPath(customDir!.Trim()).TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);
        }
        catch
        {
            return DefaultCacheRoot;
        }
    }

    public static void EnsureDirectories()
    {
        Directory.CreateDirectory(RoamingDir);
        try
        {
            Directory.CreateDirectory(CacheRoot);
            Directory.CreateDirectory(WallpapersDir);
            Directory.CreateDirectory(ThumbsDir);
        }
        catch { }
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
