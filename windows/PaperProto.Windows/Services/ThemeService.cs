using System;
using System.IO;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Microsoft.Win32;

namespace PaperProto.Windows.Services;

/// <summary>
/// 主题色跟随壁纸：从当前桌面壁纸提取主色（按色相分桶、按饱和度 × 明度加权），
/// 调成适合深色界面的亮度和饱和度后写入应用资源（AccentBrush / AccentForegroundBrush / AccentSoftBrush / AccentGlowBrush）。
/// 壁纸更换（App 内设置或系统里更换）后自动重新提取。
/// </summary>
public sealed class ThemeService
{
    public static readonly Color DefaultAccent = Color.FromRgb(0xD6, 0xFF, 0x29);

    private readonly SettingsService _settings;

    public ThemeService(SettingsService settings)
    {
        _settings = settings;
    }

    private ResourceDictionary? _lightPalette;
    public bool IsDark { get; private set; } = true;

    // 仅覆盖界面资源。桌面取色和向 Windows 写入主题色仍由原来的独立开关控制。
    public void RefreshAppearance()
    {
        bool dark = _settings.Value.Appearance switch
        {
            "dark" => true,
            "light" => false,
            _ => Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                                   "AppsUseLightTheme", 1) is 0,
        };
        if (dark == IsDark) return;
        var dictionaries = Application.Current.Resources.MergedDictionaries;
        _lightPalette ??= new ResourceDictionary { Source = new Uri("pack://application:,,,/Themes/Light.xaml") };
        if (dark) dictionaries.Remove(_lightPalette);
        else dictionaries.Add(_lightPalette);
        IsDark = dark;
        System.Diagnostics.Trace.WriteLine($"[岚屿] 外观 {_settings.Value.Appearance}，深色={dark}");
    }

    private string? _lastWallpaperPath;
    private DateTime _lastWriteTime = DateTime.MinValue;
    private int _version;

    /// <summary>当前主题色（不透明）</summary>
    public Color Accent { get; private set; } = DefaultAccent;

    /// <summary>主题色上的文字 / 图标颜色（按对比度自动取黑或白）</summary>
    public Color AccentForeground { get; private set; } = Colors.Black;

    public string AccentHex => $"#{Accent.R:X2}{Accent.G:X2}{Accent.B:X2}";

    /// <summary>主题色变化时触发（UI 线程）</summary>
    public event Action? Changed;

    // MARK: - 刷新

    /// <summary>同步刷新（启动时调用一次，避免首屏闪烁）</summary>
    public void Refresh()
    {
        string? path = GetCurrentWallpaperPath();
        if (path != null && ExtractAccentFromFile(path) is Color accent)
        {
            Apply(accent, path, GetWriteTime(path));
            if (_settings.Value.SyncSystemAccent) _ = SyncSystemAccentAsync();
        }
        // 上次关闭时若退出过快或写入失败，保留的备份仍可用于恢复。
        if (!_settings.Value.SyncSystemAccent && SystemAccentService.HasBackup(AppPaths.SystemAccentBackupFile))
            _ = SyncSystemAccentAsync();
    }

    /// <summary>从刚设置的文件取色。启动和窗口激活时才需要查询系统路径。</summary>
    public async Task<bool?> RefreshAsync(bool force = false, string? appliedPath = null)
    {
        string? path = appliedPath ?? GetCurrentWallpaperPath();
        if (path == null) return false;
        DateTime writeTime = GetWriteTime(path);
        if (!force && appliedPath == null && path == _lastWallpaperPath && writeTime == _lastWriteTime)
            return null;

        int version = ++_version;
        var accent = await Task.Run(() => ExtractAccentFromFile(path));
        if (version != _version) return null;
        if (!accent.HasValue)
        {
            System.Diagnostics.Trace.WriteLine("[岚屿] 壁纸解码或取色失败，保留当前配色");
            return false;
        }
        Apply(accent.Value, path, writeTime);
        return !_settings.Value.SyncSystemAccent || await SyncSystemAccentAsync();
    }

    private static DateTime GetWriteTime(string? path)
    {
        try
        {
            if (!string.IsNullOrEmpty(path) && File.Exists(path)) return File.GetLastWriteTimeUtc(path!);
        }
        catch { }
        return DateTime.MinValue;
    }

    /// <summary>当前桌面壁纸文件：优先注册表 Wallpaper，空则退回系统转码后的 TranscodedWallpaper</summary>
    public static string? GetCurrentWallpaperPath()
    {
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(@"Control Panel\Desktop");
            if (key?.GetValue("Wallpaper") is string path && !string.IsNullOrWhiteSpace(path) && File.Exists(path))
            {
                return path;
            }
        }
        catch { }
        try
        {
            string transcoded = Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData),
                @"Microsoft\Windows\Themes\TranscodedWallpaper");
            if (File.Exists(transcoded)) return transcoded;
        }
        catch { }
        return null;
    }

    // MARK: - 应用资源

    private void Apply(Color accent, string path, DateTime writeTime)
    {
        _lastWallpaperPath = path;
        _lastWriteTime = writeTime;
        Accent = accent;
        AccentForeground = PickForeground(accent);

        var resources = Application.Current?.Resources;
        if (resources != null)
        {
            resources["AccentBrush"] = Freeze(new SolidColorBrush(accent));
            resources["AccentForegroundBrush"] = Freeze(new SolidColorBrush(AccentForeground));
            resources["AccentSoftBrush"] = Freeze(new SolidColorBrush(Color.FromArgb(0x38, accent.R, accent.G, accent.B)));

            var glow = new RadialGradientBrush
            {
                GradientOrigin = new Point(0.05, 0),
                Center = new Point(0.05, 0),
                RadiusX = 0.95,
                RadiusY = 0.9,
            };
            glow.GradientStops.Add(new GradientStop(Color.FromArgb(0x52, accent.R, accent.G, accent.B), 0));
            glow.GradientStops.Add(new GradientStop(Color.FromArgb(0x00, accent.R, accent.G, accent.B), 1));
            resources["AccentGlowBrush"] = Freeze(glow);
        }

        Changed?.Invoke();
    }

    private readonly SemaphoreSlim _systemLock = new(1, 1);

    public async Task<bool> SyncSystemAccentAsync()
    {
        // 写入、广播和恢复串行执行。等前一次操作结束再读开关和颜色，防止旧任务覆盖恢复结果。
        await _systemLock.WaitAsync();
        try
        {
            string backup = AppPaths.SystemAccentBackupFile;
            if (!_settings.Value.SyncSystemAccent)
                return await Task.Run(() => SystemAccentService.Restore(backup));

            if (_lastWallpaperPath == null) return false;
            Color accent = Accent;
            return await Task.Run(() => SystemAccentService.Apply(accent, backup));
        }
        finally
        {
            _systemLock.Release();
        }
    }

    private static T Freeze<T>(T freezable) where T : Freezable
    {
        freezable.Freeze();
        return freezable;
    }

    /// <summary>主题色上的文字颜色：按 WCAG 对比度取黑或白（相对亮度 &gt; 0.179 用深色字）</summary>
    public static Color PickForeground(Color background)
    {
        double luminance = RelativeLuminance(background);
        return luminance > 0.179 ? Color.FromRgb(0x0B, 0x0B, 0x0D) : Colors.White;
    }

    private static double RelativeLuminance(Color c)
    {
        static double Linear(byte v)
        {
            double s = v / 255.0;
            return s <= 0.04045 ? s / 12.92 : Math.Pow((s + 0.055) / 1.055, 2.4);
        }
        return 0.2126 * Linear(c.R) + 0.7152 * Linear(c.G) + 0.0722 * Linear(c.B);
    }

    // MARK: - 主色提取

    public static Color? ExtractAccentFromFile(string path)
    {
        var bitmap = ImageLoader.DecodeFile(path, 64, 128);
        return bitmap == null ? null : ExtractAccent(bitmap);
    }

    /// <summary>
    /// 从图片提取主题色：忽略过暗和接近灰的像素，按色相分成 12 个桶，
    /// 取权重最高（饱和度 × 明度，越鲜艳权重越高）的桶内的加权平均色，
    /// 再把饱和度 / 亮度调整到适合深色界面的范围。
    /// 灰度壁纸使用中性灰，避免把应用默认的青柠色写入系统。
    /// </summary>
    public static Color? ExtractAccent(BitmapSource source)
    {
        try
        {
            var converted = new FormatConvertedBitmap(source, PixelFormats.Bgra32, null, 0);
            int width = converted.PixelWidth;
            int height = converted.PixelHeight;
            if (width <= 0 || height <= 0) return null;
            var pixels = new byte[width * height * 4];
            converted.CopyPixels(pixels, width * 4, 0);

            uint argb = GalleryCore.Accent(pixels, pixels.Length);
            return Color.FromRgb((byte)(argb >> 16), (byte)(argb >> 8), (byte)argb);
        }
        catch (Exception ex)
        {
            System.Diagnostics.Trace.WriteLine($"[岚屿] 提取壁纸主色失败：{ex.Message}");
            return null;
        }
    }
}
