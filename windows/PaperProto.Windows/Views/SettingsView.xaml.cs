using System;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Threading;
using PaperProto.Windows.Services;

namespace PaperProto.Windows.Views;

/// <summary>设置页：随机壁纸 / 自动换壁纸 / 壁纸库 / 关于（对照 iOS 版 SettingsView 与 WINDOWS_PORT_SPEC 第 5 节）</summary>
public partial class SettingsView : UserControl
{
    private static readonly (int Minutes, string Label)[] Intervals =
    {
        (30, "每 30 分钟"),
        (60, "每 1 小时"),
        (120, "每 2 小时"),
        (240, "每 4 小时"),
        (360, "每 6 小时"),
        (720, "每 12 小时"),
        (1440, "每 24 小时"),
    };

    private readonly AppServices _services;
    private readonly MainWindow _host;
    private readonly DispatcherTimer _statusTimer;
    private bool _loading = true;
    private bool _changingNow;
    private DateTime _nextCheck;
    private AppUpdate? _availableUpdate;
    private CancellationTokenSource? _download;

    public SettingsView(AppServices services, MainWindow host)
    {
        _services = services;
        _host = host;
        InitializeComponent();
        AppVersionText.Text = $"{AppUpdate.Current} · Windows";

        IntervalCombo.ItemsSource = Intervals.Select(i => i.Label).ToList();

        LoadFromSettings();

        _services.Settings.Changed += OnSettingsChanged;
        _services.Library.Changed += OnLibraryChanged;
        _services.CacheLibrary.Changed += OnCacheLibraryChanged;
        _services.AutoWallpaper.Changed += OnAutoChanged;
        _services.AutoWallpaper.Failed += OnAutoFailed;
        _services.Theme.Changed += OnThemeChanged;

        _statusTimer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(20) };
        _statusTimer.Tick += (_, _) => RefreshAutoStatus();
        Loaded += (_, _) => _statusTimer.Start();
        Unloaded += (_, _) => _statusTimer.Stop();

        _loading = false;
        RefreshAutoStatus();
        RefreshLibraryStats();
        RefreshThemeUi();
        RefreshCacheDirUi();
    }

    /// <summary>切换到设置页时刷新一遍（缓存大小 / 状态 / 数量 / 主题色 / 缓存位置）</summary>
    public void RefreshAll()
    {
        LoadFromSettings();
        RefreshAutoStatus();
        RefreshLibraryStats();
        RefreshThemeUi();
        RefreshCacheDirUi();
        _ = RefreshCacheSizeAsync();
    }

    // MARK: - 软件更新

    internal async Task CheckForUpdatesAsync(bool manual = false)
    {
        if (!UpdateButton.IsEnabled || _download != null || (!manual && DateTime.UtcNow < _nextCheck)) return;
        UpdateButton.IsEnabled = false;
        UpdateStatus.Text = "正在检查新版本…";
        try
        {
            _availableUpdate = await AppUpdate.CheckAsync();
            _nextCheck = DateTime.UtcNow.AddDays(1);
            _host.UpdateDot.Visibility = _availableUpdate == null ? Visibility.Collapsed : Visibility.Visible;
            UpdateStatus.Text = _availableUpdate == null ? "已是最新版本" : $"发现新版本 {_availableUpdate.Version}";
            UpdateButton.Content = _availableUpdate == null ? "检查更新" : "立即更新";
        }
        catch (Exception ex)
        {
            _nextCheck = DateTime.UtcNow.AddMinutes(15);
            _availableUpdate = null;
            _host.UpdateDot.Visibility = Visibility.Collapsed;
            UpdateButton.Content = "检查更新";
            UpdateStatus.Text = "检查失败，请重试或查看发布页";
            Trace.WriteLine($"[岚屿] 检查更新失败：{ex.Message}");
        }
        finally
        {
            UpdateButton.IsEnabled = true;
        }
    }

    private void OnReleasePageClick(object sender, RoutedEventArgs e)
    {
        try { Process.Start(new ProcessStartInfo(AppUpdate.LatestPage) { UseShellExecute = true }); }
        catch (Exception ex)
        {
            Trace.WriteLine($"[岚屿] 打开发布页失败：{ex.Message}");
            _host.ShowToast("无法打开浏览器", true);
        }
    }

    private async void OnUpdateClick(object sender, RoutedEventArgs e)
    {
        if (_download != null)
        {
            _download.Cancel();
            return;
        }
        if (_availableUpdate is not { } update)
        {
            await CheckForUpdatesAsync(manual: true);
            return;
        }
        if (!AppUpdate.CanInstall)
        {
            OnReleasePageClick(sender, e);
            return;
        }
        _host.ShowConfirm($"更新至岚屿 {update.Version}？",
            $"将下载 {update.Size / 1048576.0:F1} MiB，校验通过后替换当前程序并重启。收藏和设置会保留。",
            "下载并重启", () => _ = InstallUpdateAsync(update));
    }

    private async Task InstallUpdateAsync(AppUpdate update)
    {
        using var download = new CancellationTokenSource();
        _download = download;
        UpdateButton.Content = "取消下载";
        UpdateStatus.Text = "正在连接 GitHub…";
        var progress = new Progress<int>(percent =>
        {
            if (_download == download)
                UpdateStatus.Text = percent < 100 ? $"正在下载 {percent}%" : "正在校验更新包…";
        });
        try
        {
            await update.InstallAsync(progress, download.Token);
        }
        catch (Exception ex)
        {
            Trace.WriteLine($"[岚屿] 更新中止：{ex.Message}");
            if (download.IsCancellationRequested)
            {
                UpdateStatus.Text = $"已取消下载 {update.Version}";
                UpdateButton.Content = "立即更新";
                return;
            }
            UpdateStatus.Text = ex switch
            {
                InvalidDataException => "更新包校验失败，请重新检查",
                UnauthorizedAccessException => "目录不可写，请从发布页手动更新",
                _ => "更新失败，请重试或查看发布页"
            };
            _host.UpdateDot.Visibility = Visibility.Collapsed;
            UpdateButton.Content = "检查更新";
            _availableUpdate = null;
            return;
        }
        finally
        {
            _download = null;
        }
        _host.ExitApplication();
    }

    // MARK: - 从设置加载到界面

    private void LoadFromSettings()
    {
        bool prev = _loading;
        _loading = true;
        try
        {
            var s = _services.Settings.Value;
            foreach (RadioButton choice in AppearanceOptions.Children)
                choice.IsChecked = (string)choice.Tag == s.Appearance;
            RotationCard.Visibility = s.RandomSource == "favorites" ? Visibility.Collapsed : Visibility.Visible;
            RotationSources.Content = s.AutoSources == null ? "跟随发现页" : $"自选图库 · {s.RotationGallery.ActiveSources.Length}";
            SourceOnline.IsChecked = s.RandomSource != "favorites";
            SourceFavorites.IsChecked = s.RandomSource == "favorites";

            AutoEnabledToggle.IsChecked = s.AutoChange.Enabled;
            int idx = Array.FindIndex(Intervals, i => i.Minutes == s.AutoChange.IntervalMinutes);
            if (idx < 0)
            {
                idx = 1;
                if (s.AutoChange.IntervalMinutes != Intervals[idx].Minutes)
                {
                    _services.Settings.Update(st => st.AutoChange.IntervalMinutes = Intervals[idx].Minutes);
                }
            }
            IntervalCombo.SelectedIndex = idx;

            foreach (RadioButton choice in AutoFormats.Children)
                choice.IsChecked = (string)choice.Tag == s.AutoChange.Orientation;

            MultiMonitorToggle.IsChecked = s.AutoChange.MultiMonitorSingle;
            AutoStartToggle.IsChecked = s.AutoStart;
            SyncAccentToggle.IsChecked = s.SyncSystemAccent;
        }
        finally
        {
            _loading = prev;
        }
    }

    private void OnSettingsChanged()
    {
        if (!Dispatcher.CheckAccess())
        {
            Dispatcher.BeginInvoke(new Action(OnSettingsChanged));
            return;
        }
        LoadFromSettings();
        RefreshAutoStatus();
    }

    private void OnLibraryChanged()
    {
        if (!Dispatcher.CheckAccess())
        {
            Dispatcher.BeginInvoke(new Action(OnLibraryChanged));
            return;
        }
        RefreshLibraryStats();
    }

    private void OnCacheLibraryChanged()
    {
        if (!Dispatcher.CheckAccess())
        {
            Dispatcher.BeginInvoke(new Action(OnCacheLibraryChanged));
            return;
        }
        RefreshLibraryStats();
        _ = RefreshCacheSizeAsync();
    }

    private void OnAutoChanged(Models.PaperPhoto photo, string trigger)
    {
        if (!Dispatcher.CheckAccess())
        {
            Dispatcher.BeginInvoke(new Action(() => OnAutoChanged(photo, trigger)));
            return;
        }
        RefreshAutoStatus();
    }

    private void OnAutoFailed(string message)
    {
        if (!Dispatcher.CheckAccess())
        {
            Dispatcher.BeginInvoke(new Action(() => OnAutoFailed(message)));
            return;
        }
        RefreshAutoStatus();
    }

    // MARK: - 随机来源

    private void OnRotationSourcesClick(object sender, RoutedEventArgs e)
    {
        var selected = SourcePicker.Choose(_services.Api, _services.Settings.Value.AutoSources, true, _host);
        if (selected != null) _services.Settings.Update(s => s.AutoSources = selected == "" ? null : selected);
    }

    private void OnAppearanceClick(object sender, RoutedEventArgs e)
    {
        _services.Settings.Update(s => s.Appearance = (string)((RadioButton)sender).Tag);
        _host.RefreshAppearance();
    }

    private void OnRandomSourceChanged(object sender, RoutedEventArgs e)
    {
        if (_loading) return;
        string source = SourceFavorites.IsChecked == true ? "favorites" : "online";
        _services.Settings.Update(s => s.RandomSource = source);
    }

    // MARK: - 自动换壁纸

    private void OnAutoEnabledClick(object sender, RoutedEventArgs e)
    {
        if (_loading) return;
        bool on = AutoEnabledToggle.IsChecked == true;
        _services.Settings.Update(s =>
        {
            s.AutoChange.Enabled = on;
            if (on)
            {
                s.AutoChangePaused = false;
                // 从开启时刻起算一个完整间隔（若之前从未换过）
                s.LastChangeAt ??= DateTime.Now;
            }
        });
        _host.ShowToast(on ? "已开启自动换壁纸" : "已关闭自动换壁纸");
        RefreshAutoStatus();
    }

    private void OnIntervalChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_loading) return;
        int idx = IntervalCombo.SelectedIndex;
        if (idx < 0 || idx >= Intervals.Length) return;
        int minutes = Intervals[idx].Minutes;
        if (_services.Settings.Value.AutoChange.IntervalMinutes == minutes) return;
        _services.Settings.Update(s => s.AutoChange.IntervalMinutes = minutes);
        RefreshAutoStatus();
    }

    private void OnOrientationChanged(object sender, RoutedEventArgs e)
    {
        if (_loading) return;
        string orientation = (string)((RadioButton)sender).Tag;
        System.Diagnostics.Trace.WriteLine($"[岚屿] 自动轮换筛选 {orientation}");
        _services.Settings.Update(s => s.AutoChange.Orientation = orientation);
    }

    private void OnMultiMonitorClick(object sender, RoutedEventArgs e)
    {
        if (_loading) return;
        bool on = MultiMonitorToggle.IsChecked == true;
        _services.Settings.Update(s => s.AutoChange.MultiMonitorSingle = on);
    }

    private void OnAutoStartClick(object sender, RoutedEventArgs e)
    {
        if (_loading) return;
        bool on = AutoStartToggle.IsChecked == true;
        bool ok = AutoStartService.SetEnabled(on);
        if (!ok)
        {
            AutoStartToggle.IsChecked = !on;
            _host.ShowToast("写入开机自启项失败", true);
            return;
        }
        _services.Settings.Update(s => s.AutoStart = on);
        _host.ShowToast(on ? "已开启开机自启" : "已关闭开机自启");
    }

    private void RefreshAutoStatus()
    {
        var s = _services.Settings.Value;
        var auto = s.AutoChange;
        if (!auto.Enabled)
        {
            AutoStatusTitle.Text = "自动换壁纸未开启";
            AutoStatusText.Text = "开启后将按所选比例和间隔更换桌面。";
            return;
        }
        if (s.AutoChangePaused)
        {
            AutoStatusTitle.Text = "已暂停";
            AutoStatusText.Text = "可在托盘图标（右下角通知区域）的右键菜单里恢复自动换壁纸";
            return;
        }

        string intervalLabel = Intervals.FirstOrDefault(i => i.Minutes == auto.IntervalMinutes).Label ?? $"每 {auto.IntervalMinutes} 分钟";
        string lastText = s.LastChangeAt.HasValue ? $"上次更换：{s.LastChangeAt.Value:MM-dd HH:mm}" : "尚未更换过";
        DateTime? next = _services.AutoWallpaper.NextDueAt;
        AutoStatusTitle.Text = "下次更换";
        if (next.HasValue)
        {
            string nextText = next.Value <= DateTime.Now ? "即将更换" : $"下次更换：{next.Value:MM-dd HH:mm}";
            AutoStatusText.Text = $"{lastText} · {nextText}（{intervalLabel}）";
        }
        else
        {
            AutoStatusText.Text = lastText;
        }
    }

    private async void OnChangeNowClick(object sender, RoutedEventArgs e)
    {
        if (_changingNow) return;
        _changingNow = true;
        ChangeNowButton.IsEnabled = false;
        ChangeNowContent.Visibility = Visibility.Collapsed;
        ChangeNowSpinner.Visibility = Visibility.Visible;
        try
        {
            await _services.AutoWallpaper.ChangeNowAsync("manual");
        }
        finally
        {
            _changingNow = false;
            ChangeNowButton.IsEnabled = true;
            ChangeNowContent.Visibility = Visibility.Visible;
            ChangeNowSpinner.Visibility = Visibility.Collapsed;
            RefreshAutoStatus();
        }
    }

    // MARK: - 外观（主题色跟随壁纸）

    private void OnThemeChanged()
    {
        if (!Dispatcher.CheckAccess())
        {
            Dispatcher.BeginInvoke(new Action(OnThemeChanged));
            return;
        }
        RefreshThemeUi();
    }

    private void RefreshThemeUi()
    {
        AccentHexText.Text = _services.Theme.AccentHex;
    }

    private async void OnSyncAccentClick(object sender, RoutedEventArgs e)
    {
        if (_loading) return;
        bool on = SyncAccentToggle.IsChecked == true;
        _services.Settings.Update(s => s.SyncSystemAccent = on);
        SyncAccentToggle.IsEnabled = false;
        bool ok = await _services.Theme.SyncSystemAccentAsync();
        SyncAccentToggle.IsEnabled = true;
        if (ok)
            _host.ShowToast(on ? "已同步 Windows 主题色" : "已关闭同步并恢复原配色");
        else
            _host.ShowToast(on ? "同步失败，请重新提取主题色" : "恢复失败，原配色备份已保留", true);
    }

    private async void OnReextractAccentClick(object sender, RoutedEventArgs e)
    {
        bool? ok = await _services.Theme.RefreshAsync(force: true);
        if (ok.HasValue)
            _host.ShowToast(ok.Value ? "已根据当前桌面壁纸更新主题色" : "主题色提取或同步失败", !ok.Value);
    }

    // MARK: - 壁纸库

    private void RefreshCacheDirUi()
    {
        string root = _services.CacheLocation.CurrentRoot;
        CacheDirText.Text = _services.CacheLocation.IsCustom ? root : "系统默认位置";
        CacheDirText.ToolTip = root;
        ResetCacheDirButton.Visibility = _services.CacheLocation.IsCustom ? Visibility.Visible : Visibility.Collapsed;
    }

    private void OnChangeCacheDirClick(object sender, RoutedEventArgs e)
    {
        var dialog = new Microsoft.Win32.OpenFolderDialog
        {
            Title = "选择缓存文件夹",
            InitialDirectory = _services.CacheLocation.CurrentRoot,
            Multiselect = false,
        };
        if (dialog.ShowDialog(Window.GetWindow(this)) != true) return;
        ApplyCacheLocation(dialog.FolderName);
    }

    private void OnResetCacheDirClick(object sender, RoutedEventArgs e)
    {
        ApplyCacheLocation(null);
    }

    private void ApplyCacheLocation(string? folder)
    {
        bool ok = _services.CacheLocation.ChangeTo(folder, out string message);
        if (!ok)
        {
            _host.ShowToast(message, true);
            return;
        }
        RefreshCacheDirUi();
        RefreshLibraryStats();
        _ = RefreshCacheSizeAsync();
        _host.ShowToast(message);
    }

    private void RefreshLibraryStats()
    {
        int favorites = _services.Library.Favorites.Count;
        int cached = _services.CacheLibrary.Entries.Count;
        FavoritesCountText.Text = $"{favorites} 张";
        CachedCountText.Text = $"{cached} 张";
        ClearFavoritesButton.IsEnabled = favorites > 0;
    }

    private async Task RefreshCacheSizeAsync()
    {
        long size = await Task.Run(() => ImageLoader.GetCacheSize());
        CacheSizeText.Text = ImageLoader.FormatBytes(size);
    }

    private void OnOpenCachedClick(object sender, RoutedEventArgs e)
    {
        _host.NavigateTo("cached");
    }

    private void OnClearCacheClick(object sender, RoutedEventArgs e)
    {
        _host.ShowConfirm("清除图片缓存？", "会删除已下载的原图与缩略图缓存，并清空「已缓存图片」记录；收藏不受影响。", "清除", () =>
        {
            _services.Images.ClearCaches();
            _services.CacheLibrary.Clear();
            RefreshLibraryStats();
            _ = RefreshCacheSizeAsync();
            _host.ShowToast("图片缓存已清除");
        });
    }

    private void OnClearFavoritesClick(object sender, RoutedEventArgs e)
    {
        if (_services.Library.Favorites.Count == 0) return;
        _host.ShowConfirm("清空所有收藏？", "收藏的壁纸列表会被清空，已缓存的原图不受影响。", "清空收藏", () =>
        {
            _services.Library.ClearAll();
            _host.ShowToast("收藏已清空");
        });
    }
}
