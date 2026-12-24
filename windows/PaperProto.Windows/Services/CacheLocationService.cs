using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;

namespace PaperProto.Windows.Services;

/// <summary>
/// 缓存位置管理：原图（wallpapers）与缩略图（thumbs）默认在 %LOCALAPPDATA%\PaperProto，
/// 可以在设置页改到任意文件夹（支持跨盘）；更改时把已缓存的文件迁移过去，并同步修正桌面壁纸路径。
/// </summary>
public sealed class CacheLocationService
{
    private static readonly string[] SubDirs = { "wallpapers", "thumbs" };

    private readonly SettingsService _settings;
    private readonly WallpaperService _wallpaper;

    public CacheLocationService(SettingsService settings, WallpaperService wallpaper)
    {
        _settings = settings;
        _wallpaper = wallpaper;
    }

    public string CurrentRoot => AppPaths.CacheRoot;
    public string DefaultRoot => AppPaths.DefaultCacheRoot;
    public bool IsCustom => AppPaths.IsCustomCacheRoot;

    /// <summary>
    /// 更改缓存位置（null / 空 = 恢复默认）。成功返回 true，message 为给用户的提示。
    /// </summary>
    public bool ChangeTo(string? newRoot, out string message)
    {
        string oldRoot = AppPaths.CacheRoot;
        string targetRoot = AppPaths.NormalizeRoot(newRoot);
        bool toDefault = string.Equals(targetRoot, AppPaths.DefaultCacheRoot, StringComparison.OrdinalIgnoreCase);

        if (string.Equals(oldRoot, targetRoot, StringComparison.OrdinalIgnoreCase))
        {
            // 位置没变：只确保设置与当前一致
            string? want = toDefault ? null : targetRoot;
            if (!string.Equals(_settings.Value.CacheDir, want, StringComparison.OrdinalIgnoreCase))
            {
                _settings.Update(s => s.CacheDir = want);
            }
            message = toDefault ? "已使用默认缓存位置" : "缓存位置未变化";
            return true;
        }

        // 1. 确认目标目录可用
        try
        {
            Directory.CreateDirectory(targetRoot);
            foreach (string sub in SubDirs) Directory.CreateDirectory(Path.Combine(targetRoot, sub));
        }
        catch (Exception ex)
        {
            message = "无法使用该文件夹：" + ex.Message;
            return false;
        }

        // 2. 迁移已缓存的文件（wallpapers / thumbs）
        //    跨盘时 File.Move 可能复制成功但删源失败（文件被占用），此时退回「复制 + 稍后删源」
        int moved = 0;
        int failed = 0;
        var leftovers = new List<string>();
        foreach (string sub in SubDirs)
        {
            string oldDir = Path.Combine(oldRoot, sub);
            string newDir = Path.Combine(targetRoot, sub);
            if (!Directory.Exists(oldDir)) continue;
            foreach (string file in Directory.EnumerateFiles(oldDir))
            {
                string dest = Path.Combine(newDir, Path.GetFileName(file));
                bool ok = false;
                try
                {
                    if (File.Exists(dest)) File.Delete(dest);
                    File.Move(file, dest);
                    ok = true;
                }
                catch
                {
                    try
                    {
                        File.Copy(file, dest, overwrite: true);
                        ok = true;
                        leftovers.Add(file);
                    }
                    catch
                    {
                        ok = false;
                    }
                }
                if (ok) moved++;
                else failed++;
            }
        }

        // 3. 切换根目录
        AppPaths.SetCacheRoot(toDefault ? null : targetRoot);

        // 4. 如果当前桌面壁纸文件在旧缓存目录里，把注册表路径改到新目录并重新应用，避免壁纸失效
        try { _wallpaper.RetargetCurrentWallpaper(oldRoot, targetRoot); } catch { }

        // 5. 再尝试删除旧目录里剩下的文件（之前被占用的桌面壁纸文件重新应用后一般已释放）
        foreach (string file in leftovers)
        {
            try { if (File.Exists(file)) File.Delete(file); } catch { }
        }
        foreach (string sub in SubDirs)
        {
            try
            {
                string oldDir = Path.Combine(oldRoot, sub);
                if (Directory.Exists(oldDir) && !Directory.EnumerateFileSystemEntries(oldDir).Any())
                {
                    Directory.Delete(oldDir);
                }
            }
            catch { }
        }

        // 6. 保存设置
        _settings.Update(s => s.CacheDir = toDefault ? null : targetRoot);

        message = moved > 0 ? $"缓存位置已更改，已迁移 {moved} 个文件" : "缓存位置已更改";
        if (failed > 0) message += $"（{failed} 个文件未能迁移）";
        return true;
    }
}
