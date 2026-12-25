using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Threading;
using System.Threading.Tasks;
using Microsoft.Win32;
using PaperProto.Windows.Models;

namespace PaperProto.Windows.Services;

/// <summary>
/// Windows 桌面壁纸：下载原图到本地缓存，然后通过 IDesktopWallpaper（多屏统一）/ SystemParametersInfo 设置壁纸。
/// </summary>
public sealed class WallpaperService
{
    private readonly SettingsService _settings;
    private readonly CacheLibraryService _cacheLibrary;
    private readonly ImageLoader _images;
    private readonly SemaphoreSlim _ensureLock = new(1, 1);
    private readonly SemaphoreSlim _setLock = new(1, 1);

    /// <summary>桌面壁纸应用成功后触发（用于刷新主题色）</summary>
    public event Action<string>? WallpaperApplied;

    public WallpaperService(SettingsService settings, CacheLibraryService cacheLibrary, ImageLoader images)
    {
        _settings = settings;
        _cacheLibrary = cacheLibrary;
        _images = images;
    }

    /// <summary>
    /// 确保原图已缓存到 %LOCALAPPDATA%\PaperProto\wallpapers\&lt;photoId&gt;.jpg，并记入「已缓存」。
    /// 返回本地文件路径。
    /// </summary>
    public async Task<string> EnsureOriginalAsync(PaperPhoto photo, CancellationToken ct = default)
    {
        if (photo == null || string.IsNullOrEmpty(photo.Id)) throw new WallpaperException("无效的壁纸");
        string path = AppPaths.WallpaperPath(photo.Id);
        if (File.Exists(path) && new FileInfo(path).Length > 0)
        {
            _cacheLibrary.Record(photo);
            return path;
        }

        string? url = photo.FullUrl;
        if (string.IsNullOrWhiteSpace(url)) throw new WallpaperException("无效的地址");

        await _ensureLock.WaitAsync(ct).ConfigureAwait(false);
        try
        {
            if (File.Exists(path) && new FileInfo(path).Length > 0)
            {
                _cacheLibrary.Record(photo);
                return path;
            }

            Directory.CreateDirectory(AppPaths.WallpapersDir);
            string tmp = path + ".part";
            try
            {
                await DownloadWithRetryAsync(url, tmp, ct).ConfigureAwait(false);
                NormalizeToJpeg(tmp);
                ct.ThrowIfCancellationRequested();
                File.Move(tmp, path, overwrite: true);
            }
            finally
            {
                File.Delete(tmp);
            }
            _cacheLibrary.Record(photo);
            return path;
        }
        finally
        {
            _ensureLock.Release();
        }
    }

    private async Task DownloadWithRetryAsync(string url, string tmp, CancellationToken ct)
    {
        Exception? last = null;
        for (int attempt = 0; attempt < 3; attempt++)
        {
            ct.ThrowIfCancellationRequested();
            try
            {
                await _images.DownloadFileAsync(url, tmp, ct, timeoutSeconds: 90).ConfigureAwait(false);
                return;
            }
            catch (OperationCanceledException) when (ct.IsCancellationRequested)
            {
                throw;
            }
            catch (Exception ex)
            {
                last = ex;
                System.Diagnostics.Trace.WriteLine($"[岚屿] 原图下载第 {attempt + 1} 次失败：{ex.Message}");
                try { await Task.Delay(600 * (attempt + 1), ct).ConfigureAwait(false); } catch { }
            }
        }
        throw last ?? new WallpaperException("图片下载失败");
    }

    /// <summary>CDN 基本都是 jpg；遇到其它格式（png/webp 等）时用 WIC 转成 jpg 再落盘</summary>
    private static void NormalizeToJpeg(string path)
    {
        string converted = path + ".jpg";
        try
        {
            using (var input = new BufferedStream(File.OpenRead(path)))
            {
                if (input.ReadByte() == 0xFF && input.ReadByte() == 0xD8 && input.ReadByte() == 0xFF) return;
                input.Position = 0;
                var decoder = System.Windows.Media.Imaging.BitmapDecoder.Create(
                    input, System.Windows.Media.Imaging.BitmapCreateOptions.PreservePixelFormat,
                    System.Windows.Media.Imaging.BitmapCacheOption.None);
                var encoder = new System.Windows.Media.Imaging.JpegBitmapEncoder { QualityLevel = 92 };
                encoder.Frames.Add(decoder.Frames[0]);
                using var output = File.Create(converted);
                encoder.Save(output);
            }
            File.Move(converted, path, overwrite: true);
        }
        catch (Exception ex)
        {
            System.Diagnostics.Trace.WriteLine($"[岚屿] JPEG 转换失败，保留原格式：{ex.Message}");
        }
        finally
        {
            File.Delete(converted);
        }
    }

    /// <summary>把一张壁纸设为桌面壁纸（下载原图 → 设置填充方式 → 应用）</summary>
    public async Task SetWallpaperAsync(PaperPhoto photo, CancellationToken ct = default, string? expectedOrientation = null,
        GalleryFilter? expectedGallery = null)
    {
        string path = await EnsureOriginalAsync(photo, ct).ConfigureAwait(false);
        bool multiMonitorSingle = _settings.Value.AutoChange.MultiMonitorSingle;

        await _setLock.WaitAsync(ct).ConfigureAwait(false);
        try
        {
            bool ok = false;
            for (int attempt = 0; attempt < 2 && !ok; attempt++)
            {
                ct.ThrowIfCancellationRequested();
                // 下载大图期间可能切换筛选。仅轮换任务校验最新设置，手动指定的图片不受限制。
                if (expectedOrientation != null && (_settings.Value.AutoChange.Orientation != expectedOrientation
                    || _settings.Value.RotationGallery != expectedGallery))
                {
                    System.Diagnostics.Trace.WriteLine("[岚屿] 轮换筛选已更改，放弃旧的下载结果");
                    throw new OperationCanceledException();
                }
                ok = TryApplyWallpaper(path, multiMonitorSingle);
                if (!ok) await Task.Delay(250, ct).ConfigureAwait(false);
            }
            if (!ok) throw new WallpaperException("设置桌面壁纸失败，请稍后重试");
            // 在释放换图锁前按成功顺序发出路径，避免回读仍指向上一张的系统壁纸缓存。
            WallpaperApplied?.Invoke(path);
        }
        finally
        {
            _setLock.Release();
        }
    }

    /// <summary>
    /// 缓存位置变更后调用：如果当前桌面壁纸文件在旧缓存目录里，把注册表里的路径改到新目录并重新应用。
    /// </summary>
    public void RetargetCurrentWallpaper(string oldRoot, string newRoot)
    {
        try
        {
            string oldPrefix = oldRoot.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar) + Path.DirectorySeparatorChar;
            string? current;
            using (var key = Registry.CurrentUser.OpenSubKey(@"Control Panel\Desktop"))
            {
                current = key?.GetValue("Wallpaper") as string;
            }
            if (string.IsNullOrEmpty(current)) return;
            if (!current!.StartsWith(oldPrefix, StringComparison.OrdinalIgnoreCase)) return;
            string relative = current.Substring(oldPrefix.Length);
            string newPath = Path.Combine(newRoot, relative);
            if (!File.Exists(newPath)) return;

            try
            {
                using var key = Registry.CurrentUser.OpenSubKey(@"Control Panel\Desktop", writable: true);
                key?.SetValue("Wallpaper", newPath, RegistryValueKind.String);
            }
            catch { }
            if (TryApplyWallpaper(newPath, _settings.Value.AutoChange.MultiMonitorSingle))
                WallpaperApplied?.Invoke(newPath);
        }
        catch { }
    }

    private static bool TryApplyWallpaper(string path, bool multiMonitorSingle)
    {
        // 1. 填充方式：居中裁剪铺满（注册表 WallpaperStyle=10, TileWallpaper=0）
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(@"Control Panel\Desktop", writable: true);
            if (key != null)
            {
                key.SetValue("WallpaperStyle", "10", RegistryValueKind.String);
                key.SetValue("TileWallpaper", "0", RegistryValueKind.String);
            }
        }
        catch { /* 注册表写失败时继续尝试设置 */ }

        // 2. 多屏统一：Windows 8.1+ 的 IDesktopWallpaper，monitorID = null 表示所有显示器同一张
        if (multiMonitorSingle && TrySetViaDesktopWallpaper(path)) return true;

        // 3. 单屏 / 兜底：SystemParametersInfo
        try
        {
            return SystemParametersInfo(SPI_SETDESKWALLPAPER, 0, path, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
        }
        catch
        {
            return false;
        }
    }

    private static bool TrySetViaDesktopWallpaper(string path)
    {
        try
        {
            var desktop = (IDesktopWallpaper)new DesktopWallpaperClass();
            int hr = desktop.SetPosition(DesktopWallpaperPosition.Fill);
            if (hr < 0) return false;
            hr = desktop.SetWallpaper(null, path);
            return hr >= 0;
        }
        catch
        {
            return false;
        }
    }

    /// <summary>把原图另存到用户选择的位置</summary>
    public async Task<string> SaveToFileAsync(PaperPhoto photo, string destinationPath, CancellationToken ct = default)
    {
        string cached = await EnsureOriginalAsync(photo, ct).ConfigureAwait(false);
        string? dir = Path.GetDirectoryName(destinationPath);
        if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);
        File.Copy(cached, destinationPath, overwrite: true);
        return destinationPath;
    }

    // MARK: - Win32 / COM

    private const uint SPI_SETDESKWALLPAPER = 0x0014;
    private const uint SPIF_UPDATEINIFILE = 0x01;
    private const uint SPIF_SENDCHANGE = 0x02;

    [DllImport("user32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    private static extern bool SystemParametersInfo(uint uiAction, uint uiParam, string pvParam, uint fWinIni);

    [StructLayout(LayoutKind.Sequential)]
    private struct RECT
    {
        public int Left;
        public int Top;
        public int Right;
        public int Bottom;
    }

    private enum DesktopWallpaperPosition
    {
        Center = 0,
        Tile = 1,
        Stretch = 2,
        Fit = 3,
        Fill = 4,
        Span = 5,
    }

    [ComImport]
    [Guid("C2CF3110-460E-4FC1-B9D0-8A9C0C9CC4BD")]
    private class DesktopWallpaperClass
    {
    }

    /// <summary>shobjidl_core.h 中的 IDesktopWallpaper（vtable 顺序必须与头文件一致）</summary>
    [ComImport]
    [Guid("B92B56A9-8B55-4E14-9A89-0199BBB6F93B")]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IDesktopWallpaper
    {
        [PreserveSig] int SetWallpaper([MarshalAs(UnmanagedType.LPWStr)] string? monitorID, [MarshalAs(UnmanagedType.LPWStr)] string wallpaper);
        [PreserveSig] int GetWallpaper([MarshalAs(UnmanagedType.LPWStr)] string? monitorID, out IntPtr wallpaper);
        [PreserveSig] int GetMonitorDevicePathAt(uint monitorIndex, out IntPtr monitorID);
        [PreserveSig] int GetMonitorDevicePathCount(out uint count);
        [PreserveSig] int GetMonitorRECT([MarshalAs(UnmanagedType.LPWStr)] string? monitorID, out RECT displayRect);
        [PreserveSig] int SetBackgroundColor(uint color);
        [PreserveSig] int GetBackgroundColor(out uint color);
        [PreserveSig] int SetPosition(DesktopWallpaperPosition position);
        [PreserveSig] int GetPosition(out DesktopWallpaperPosition position);
        [PreserveSig] int SetSlideshow(IntPtr items);
        [PreserveSig] int GetSlideshow(out IntPtr items);
        [PreserveSig] int SetSlideshowOptions(uint options, uint slideshowTick);
        [PreserveSig] int GetSlideshowOptions(out uint options, out uint slideshowTick);
        [PreserveSig] int AdvanceSlideshow([MarshalAs(UnmanagedType.LPWStr)] string? monitorID, uint direction);
        [PreserveSig] int GetStatus(out uint state);
        [PreserveSig] int SetDisplayOptions(uint options);
        [PreserveSig] int GetDisplayOptions(out uint options);
    }
}
