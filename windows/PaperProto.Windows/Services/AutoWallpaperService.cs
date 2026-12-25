using System;
using System.Diagnostics;
using System.Threading;
using System.Threading.Tasks;
using PaperProto.Windows.Models;

namespace PaperProto.Windows.Services;

/// <summary>
/// 自动换壁纸：托盘常驻 + 每 15 秒检查一次「上次更换时间 + 间隔」是否到期（用时间戳减法判断，
/// 睡眠唤醒后不会漂移）。到点后随机挑一张 → 下载原图 → 设为桌面壁纸 → 记入历史（最近 50 条，避免连续重复）。
/// </summary>
public sealed class AutoWallpaperService : IDisposable
{
    private readonly SettingsService _settings;
    private readonly RandomPicker _picker;
    private readonly WallpaperService _wallpaper;
    private readonly CacheLibraryService _cacheLibrary;
    private readonly SemaphoreSlim _changeLock = new(1, 1);
    private Timer? _timer;
    private int _ticking;
    private DateTime _lastFailureAt = DateTime.MinValue;
    private static readonly TimeSpan FailureBackoff = TimeSpan.FromMinutes(2);

    /// <summary>换壁纸成功：参数为壁纸与触发来源（auto / manual / tray）</summary>
    public event Action<PaperPhoto, string>? Changed;

    /// <summary>换壁纸失败：参数为错误信息</summary>
    public event Action<string>? Failed;

    public AutoWallpaperService(SettingsService settings, RandomPicker picker, WallpaperService wallpaper, CacheLibraryService cacheLibrary)
    {
        _settings = settings;
        _picker = picker;
        _wallpaper = wallpaper;
        _cacheLibrary = cacheLibrary;
    }

    public void Start()
    {
        _timer ??= new Timer(_ => _ = TickAsync(), null, TimeSpan.FromSeconds(3), TimeSpan.FromSeconds(15));
    }

    public bool IsPaused => _settings.Value.AutoChangePaused;

    public void SetPaused(bool paused)
    {
        _settings.Update(s => s.AutoChangePaused = paused);
    }

    /// <summary>下一次自动更换的时间；未开启或已暂停时返回 null</summary>
    public DateTime? NextDueAt
    {
        get
        {
            var s = _settings.Value;
            if (!s.AutoChange.Enabled || s.AutoChangePaused) return null;
            if (s.LastChangeAt == null) return DateTime.Now;
            return s.LastChangeAt.Value.AddMinutes(s.AutoChange.IntervalMinutes);
        }
    }

    private async Task TickAsync()
    {
        if (Interlocked.Exchange(ref _ticking, 1) == 1) return;
        try
        {
            var s = _settings.Value;
            if (!s.AutoChange.Enabled || s.AutoChangePaused) return;
            if (DateTime.Now - _lastFailureAt < FailureBackoff) return;
            DateTime due = (s.LastChangeAt ?? DateTime.MinValue).AddMinutes(Math.Max(1, s.AutoChange.IntervalMinutes));
            if (DateTime.Now < due) return;
            var photo = await ChangeNowAsync("auto").ConfigureAwait(false);
            if (photo == null) _lastFailureAt = DateTime.Now;
        }
        catch
        {
            _lastFailureAt = DateTime.Now;
        }
        finally
        {
            Interlocked.Exchange(ref _ticking, 0);
        }
    }

    /// <summary>立即换一张（自动到期 / 托盘菜单 / 设置页按钮共用）</summary>
    public async Task<PaperPhoto?> ChangeNowAsync(string trigger, CancellationToken ct = default)
    {
        await _changeLock.WaitAsync(ct).ConfigureAwait(false);
        try
        {
            var s = _settings.Value;
            string orientation = s.AutoChange.Orientation;
            var gallery = s.RotationGallery;
            bool useFavorites = s.RandomSource == "favorites";

            double screenAspect = 0;
            if (orientation == "ultrawide" && System.Windows.Forms.Screen.PrimaryScreen is { } primary)
            {
                var bounds = primary.Bounds;
                screenAspect = (double)bounds.Width / bounds.Height;
            }

            var photo = await _picker.PickAsync(gallery, orientation, useFavorites, ct, s.History, screenAspect).ConfigureAwait(false);
            if (photo == null)
            {
                Trace.WriteLine($"[岚屿] 跳过轮换 trigger={trigger} orientation={orientation} screen={screenAspect:F2} favorites={useFavorites}");
                Failed?.Invoke(RandomPicker.EmptyMessage(orientation, useFavorites));
                return null;
            }

            await _wallpaper.SetWallpaperAsync(photo, ct, orientation, gallery).ConfigureAwait(false);

            _settings.Update(st =>
            {
                st.LastChangeAt = DateTime.Now;
                st.History.Remove(photo.Id);
                st.History.Insert(0, photo.Id);
                if (st.History.Count > 50) st.History.RemoveRange(50, st.History.Count - 50);
            });
            _cacheLibrary.Record(photo);
            Changed?.Invoke(photo, trigger);
            return photo;
        }
        catch (OperationCanceledException)
        {
            return null;
        }
        catch (Exception ex)
        {
            Failed?.Invoke(ex.Message);
            return null;
        }
        finally
        {
            _changeLock.Release();
        }
    }

    public void Dispose()
    {
        _timer?.Dispose();
        _timer = null;
    }
}
