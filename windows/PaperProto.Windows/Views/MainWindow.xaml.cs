using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Threading;
using PaperProto.Windows.Models;
using PaperProto.Windows.Services;

namespace PaperProto.Windows.Views;

/// <summary>
/// 主窗口：左侧导航（壁纸 / 收藏 / 已缓存 / 设置）+ 内容区 + 详情覆盖层 + Toast + 确认弹层；
/// 托盘常驻，点关闭按钮最小化到托盘。
/// </summary>
public partial class MainWindow : Window
{
    private readonly AppServices _services;
    private readonly FeedView _feedView;
    private FavoritesView? _favoritesView;
    private CachedView? _cachedView;
    private SettingsView? _settingsView;
    private DateTime _nextCheck;
    private bool _checking;
    private string _updateStatus = "启动时自动检查新版本";
    internal AppUpdate? AvailableUpdate { get; private set; }
    private readonly TrayService _tray;
    private readonly DispatcherTimer _toastTimer;
    private bool _ready;
    private bool _navigating;
    private bool _reallyExit;
    private bool _trayHintShown;
    private string _currentSection = "feed";
    private Action? _confirmAction;

    public MainWindow(AppServices services)
    {
        _services = services;
        services.Theme.RefreshAppearance();
        InitializeComponent();
        RestoreWindowBounds();

        _feedView = new FeedView(services);
        DetailOverlay.Init(services, this);

        _toastTimer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(2.8) };
        _toastTimer.Tick += (_, _) =>
        {
            _toastTimer.Stop();
            ToastBorder.Visibility = Visibility.Collapsed;
        };

        _tray = new TrayService(services, BringToFront, OnTrayChangeNow, ExitApplication);

        _services.AutoWallpaper.Changed += OnAutoWallpaperChanged;
        _services.AutoWallpaper.Failed += OnAutoWallpaperFailed;
        _services.AutoWallpaper.Start();

        Application.Current.SessionEnding += (_, _) => _reallyExit = true;

        _ready = true;
        Loaded += async (_, _) =>
        {
            NavigateTo("feed");
            await _feedView.InitializeAsync();
        };
    }

    // MARK: - 窗口外观

    internal void RefreshAppearance()
    {
        _services.Theme.RefreshAppearance();
        var hwnd = new WindowInteropHelper(this).Handle;
        if (hwnd == IntPtr.Zero) return;
        int dark = _services.Theme.IsDark ? 1 : 0;
        DwmSetWindowAttribute(hwnd, 20, ref dark, sizeof(int));
        DwmSetWindowAttribute(hwnd, 19, ref dark, sizeof(int));
    }

    protected override void OnActivated(EventArgs e)
    {
        base.OnActivated(e);
        RefreshAppearance();
        // 窗口回到前台时检查桌面壁纸是否变了（例如用户在系统设置里换了壁纸），是的话重新提取主题色
        _ = _services.Theme.RefreshAsync();
        if (_ready) _ = CheckForUpdatesAsync();
    }

    // 启动时只请求版本信息。设置页按需创建，首次打开时直接使用最近一次检查结果。
    internal async Task CheckForUpdatesAsync(bool manual = false)
    {
        if (_checking || _settingsView?.Downloading == true || (!manual && DateTime.UtcNow < _nextCheck)) return;
        _checking = true;
        _updateStatus = "正在检查新版本…";
        _settingsView?.ShowUpdateStatus(_updateStatus, true);
        try
        {
            AvailableUpdate = await AppUpdate.CheckAsync();
            _nextCheck = DateTime.UtcNow.AddDays(1);
            _updateStatus = AvailableUpdate == null ? "已是最新版本" : $"发现新版本 {AvailableUpdate.Version}";
            UpdateDot.Visibility = AvailableUpdate == null ? Visibility.Collapsed : Visibility.Visible;
        }
        catch (Exception ex)
        {
            _nextCheck = DateTime.UtcNow.AddMinutes(15);
            _updateStatus = "检查失败，请重试或查看发布页";
            ClearUpdate();
            System.Diagnostics.Trace.WriteLine($"[岚屿] 检查更新失败：{ex.Message}");
        }
        finally
        {
            _checking = false;
            _settingsView?.ShowUpdateStatus(_updateStatus, false);
        }
    }

    internal void ClearUpdate()
    {
        AvailableUpdate = null;
        UpdateDot.Visibility = Visibility.Collapsed;
    }

    protected override void OnSourceInitialized(EventArgs e)
    {
        base.OnSourceInitialized(e);
        _tray.Attach(new WindowInteropHelper(this).Handle);
        try
        {
            var hwnd = new WindowInteropHelper(this).Handle;
            RefreshAppearance();
            // Windows 11：窗口四角圆角（DWMWA_WINDOW_CORNER_PREFERENCE = 33，DWMWCP_ROUND = 2）；旧系统会忽略
            int corner = 2;
            DwmSetWindowAttribute(hwnd, 33, ref corner, sizeof(int));
            // 自绘标题栏（WindowStyle=None）：最大化时把窗口限制在显示器工作区内，避免内容被屏幕边缘裁掉
            HwndSource.FromHwnd(hwnd)?.AddHook(WndProc);
        }
        catch { }
    }

    [DllImport("dwmapi.dll")]
    private static extern int DwmSetWindowAttribute(IntPtr hwnd, int attr, ref int attrValue, int attrSize);

    // MARK: - 自绘标题栏（最小化 / 最大化 / 关闭）

    private void OnMinimizeClick(object sender, RoutedEventArgs e)
    {
        WindowState = WindowState.Minimized;
    }

    private void OnMaximizeClick(object sender, RoutedEventArgs e)
    {
        WindowState = WindowState == WindowState.Maximized ? WindowState.Normal : WindowState.Maximized;
    }

    private void OnCloseClick(object sender, RoutedEventArgs e)
    {
        // 走 Closing：默认最小化到托盘（托盘菜单「退出」才是真正退出）
        Close();
    }

    private void OnWindowStateChanged(object? sender, EventArgs e)
    {
        bool maximized = WindowState == WindowState.Maximized;
        if (MaxGlyph != null) MaxGlyph.Visibility = maximized ? Visibility.Collapsed : Visibility.Visible;
        if (RestoreGlyph != null) RestoreGlyph.Visibility = maximized ? Visibility.Visible : Visibility.Collapsed;
        if (MaxButton != null) MaxButton.ToolTip = maximized ? "还原" : "最大化";
    }

    // MARK: - 最大化边界（WM_GETMINMAXINFO）

    private const int WM_GETMINMAXINFO = 0x0024;
    private const uint MONITOR_DEFAULTTONEAREST = 0x00000002;

    [StructLayout(LayoutKind.Sequential)]
    private struct POINT
    {
        public int X;
        public int Y;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct MINMAXINFO
    {
        public POINT ptReserved;
        public POINT ptMaxSize;
        public POINT ptMaxPosition;
        public POINT ptMinTrackSize;
        public POINT ptMaxTrackSize;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct RECT
    {
        public int Left;
        public int Top;
        public int Right;
        public int Bottom;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct MONITORINFO
    {
        public int cbSize;
        public RECT rcMonitor;
        public RECT rcWork;
        public int dwFlags;
    }

    [DllImport("user32.dll")]
    private static extern IntPtr MonitorFromWindow(IntPtr hwnd, uint dwFlags);

    [DllImport("user32.dll", CharSet = CharSet.Auto)]
    private static extern bool GetMonitorInfo(IntPtr hMonitor, ref MONITORINFO lpmi);

    private IntPtr WndProc(IntPtr hwnd, int msg, IntPtr wParam, IntPtr lParam, ref bool handled)
    {
        // WM_SETTINGCHANGE / WM_THEMECHANGED：系统切换明暗时，在 UI 线程重新取值。
        if ((msg == 0x001A || msg == 0x031A) && _services.Settings.Value.Appearance == "system")
            Dispatcher.BeginInvoke(new Action(RefreshAppearance));
        if (msg == WM_GETMINMAXINFO)
        {
            try
            {
                var mmi = Marshal.PtrToStructure<MINMAXINFO>(lParam);
                IntPtr monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                if (monitor != IntPtr.Zero)
                {
                    var info = new MONITORINFO { cbSize = Marshal.SizeOf<MONITORINFO>() };
                    if (GetMonitorInfo(monitor, ref info))
                    {
                        mmi.ptMaxPosition.X = info.rcWork.Left - info.rcMonitor.Left;
                        mmi.ptMaxPosition.Y = info.rcWork.Top - info.rcMonitor.Top;
                        mmi.ptMaxSize.X = info.rcWork.Right - info.rcWork.Left;
                        mmi.ptMaxSize.Y = info.rcWork.Bottom - info.rcWork.Top;
                        Marshal.StructureToPtr(mmi, lParam, true);
                    }
                }
            }
            catch { }
        }
        return IntPtr.Zero;
    }

    private void RestoreWindowBounds()
    {
        var b = _services.Settings.Value.WindowBounds;
        if (b == null) return;
        if (b.Width >= MinWidth && b.Height >= MinHeight)
        {
            Width = Math.Min(b.Width, SystemParameters.VirtualScreenWidth);
            Height = Math.Min(b.Height, SystemParameters.VirtualScreenHeight);
        }
        if (!double.IsNaN(b.Left) && !double.IsNaN(b.Top))
        {
            double vl = SystemParameters.VirtualScreenLeft;
            double vt = SystemParameters.VirtualScreenTop;
            double vw = SystemParameters.VirtualScreenWidth;
            double vh = SystemParameters.VirtualScreenHeight;
            // 至少有一部分窗口落在可见屏幕范围内才恢复位置
            if (b.Left + 120 > vl && b.Left < vl + vw - 120 && b.Top + 60 > vt && b.Top < vt + vh - 60)
            {
                WindowStartupLocation = WindowStartupLocation.Manual;
                Left = b.Left;
                Top = b.Top;
            }
        }
        if (b.Maximized) WindowState = WindowState.Maximized;
    }

    private void SaveWindowBounds()
    {
        Rect rect = WindowState == WindowState.Normal ? new Rect(Left, Top, Width, Height) : RestoreBounds;
        if (rect.IsEmpty || double.IsNaN(rect.Left) || double.IsNaN(rect.Top)) return;
        bool maximized = WindowState == WindowState.Maximized;
        _services.Settings.Update(s => s.WindowBounds = new WindowBounds
        {
            Left = rect.Left,
            Top = rect.Top,
            Width = rect.Width,
            Height = rect.Height,
            Maximized = maximized,
        });
    }

    /// <summary>把窗口带到前台（二次启动 / 托盘双击 / 托盘菜单「显示主窗口」）</summary>
    public void BringToFront()
    {
        if (!IsVisible) Show();
        if (WindowState == WindowState.Minimized) WindowState = WindowState.Normal;
        Activate();
        Topmost = true;
        Topmost = false;
        Focus();
    }

    // MARK: - 导航

    private void OnNavChecked(object sender, RoutedEventArgs e)
    {
        if (_navigating || !_ready) return;
        if (sender is FrameworkElement fe && fe.Tag is string section)
        {
            ShowSection(section);
        }
    }

    public void NavigateTo(string section)
    {
        _navigating = true;
        try
        {
            NavFeed.IsChecked = section == "feed";
            NavFavorites.IsChecked = section == "favorites";
            NavCached.IsChecked = section == "cached";
            NavSettings.IsChecked = section == "settings";
        }
        finally
        {
            _navigating = false;
        }
        ShowSection(section);
    }

    private void ShowSection(string section)
    {
        if (DetailOverlay.IsOpen) DetailOverlay.Close();
        switch (section)
        {
            case "favorites":
                _currentSection = "favorites";
                ContentHost.Content = _favoritesView ??= new FavoritesView(_services, this);
                break;
            case "cached":
                _currentSection = "cached";
                ContentHost.Content = _cachedView ??= new CachedView(_services, this);
                break;
            case "settings":
                _currentSection = "settings";
                if (_settingsView == null)
                {
                    _settingsView = new SettingsView(_services, this);
                    _settingsView.ShowUpdateStatus(_updateStatus, _checking);
                }
                ContentHost.Content = _settingsView;
                _settingsView.RefreshAll();
                break;
            default:
                _currentSection = "feed";
                ContentHost.Content = _feedView;
                if (!_feedView.HasLoadedOnce) _ = _feedView.InitializeAsync();
                break;
        }
    }

    // MARK: - 详情

    public void ShowDetail(PaperPhoto photo, IReadOnlyList<PaperPhoto>? siblings = null)
    {
        DetailOverlay.Show(photo, siblings);
    }

    // MARK: - Toast

    public void ShowToast(string message, bool isError = false)
    {
        if (!Dispatcher.CheckAccess())
        {
            Dispatcher.BeginInvoke(new Action(() => ShowToast(message, isError)));
            return;
        }
        ToastText.Text = message;
        ToastIcon.Data = (System.Windows.Media.Geometry)FindResource(isError ? "AlertShape" : "CheckShape");
        ToastIcon.Stroke = isError ? System.Windows.Media.Brushes.Salmon : System.Windows.Media.Brushes.LightGreen;
        ToastBorder.BorderBrush = isError
            ? new System.Windows.Media.SolidColorBrush(System.Windows.Media.Color.FromArgb(0x66, 0xFF, 0x45, 0x3A))
            : new System.Windows.Media.SolidColorBrush(System.Windows.Media.Color.FromArgb(0x26, 0xFF, 0xFF, 0xFF));
        ToastBorder.Visibility = Visibility.Visible;
        _toastTimer.Stop();
        _toastTimer.Start();
    }

    // MARK: - 确认弹层

    public void ShowConfirm(string title, string message, string confirmText, Action onConfirm)
    {
        ConfirmTitle.Text = title;
        ConfirmMessage.Text = message;
        ConfirmOkButton.Content = confirmText;
        _confirmAction = onConfirm;
        ConfirmOverlay.Visibility = Visibility.Visible;
    }

    private void HideConfirm()
    {
        ConfirmOverlay.Visibility = Visibility.Collapsed;
        _confirmAction = null;
    }

    private void OnConfirmCancel(object sender, RoutedEventArgs e) => HideConfirm();

    private void OnConfirmOk(object sender, RoutedEventArgs e)
    {
        var action = _confirmAction;
        HideConfirm();
        action?.Invoke();
    }

    // MARK: - 自动换壁纸通知

    private void OnAutoWallpaperChanged(PaperPhoto photo, string trigger)
    {
        Dispatcher.BeginInvoke(new Action(() =>
        {
            string text = trigger == "auto" ? $"已自动更换壁纸：{photo.CreatorText}" : $"已更换桌面壁纸：{photo.CreatorText}";
            ShowToast(text);
            if (!IsVisible || WindowState == WindowState.Minimized)
            {
                _tray.ShowBalloon("岚屿已更换壁纸", photo.CreatorText);
            }
        }));
    }

    private void OnAutoWallpaperFailed(string message)
    {
        Dispatcher.BeginInvoke(new Action(() =>
        {
            ShowToast(message, true);
            if (!IsVisible || WindowState == WindowState.Minimized)
            {
                _tray.ShowBalloon("自动换壁纸失败", message);
            }
        }));
    }

    private async void OnTrayChangeNow()
    {
        await _services.AutoWallpaper.ChangeNowAsync("tray");
    }

    // MARK: - 键盘快捷键

    private void OnPreviewKeyDown(object sender, KeyEventArgs e)
    {
        if (DetailOverlay.IsOpen)
        {
            if (e.Key == Key.Escape)
            {
                DetailOverlay.Close();
                e.Handled = true;
            }
            else if (e.Key == Key.Left)
            {
                DetailOverlay.GoPrev();
                e.Handled = true;
            }
            else if (e.Key == Key.Right)
            {
                DetailOverlay.GoNext();
                e.Handled = true;
            }
            return;
        }

        if (ConfirmOverlay.Visibility == Visibility.Visible)
        {
            if (e.Key == Key.Escape)
            {
                HideConfirm();
                e.Handled = true;
            }
            return;
        }

        if (e.Key == Key.R && (Keyboard.Modifiers & ModifierKeys.Control) == ModifierKeys.Control && _currentSection == "feed")
        {
            _ = _feedView.RefreshAsync();
            e.Handled = true;
        }
    }

    // MARK: - 关闭到托盘 / 退出

    private void OnWindowClosing(object? sender, System.ComponentModel.CancelEventArgs e)
    {
        if (_reallyExit) return;
        e.Cancel = true;
        SaveWindowBounds();
        Hide();
        if (!_trayHintShown)
        {
            _trayHintShown = true;
            _tray.ShowBalloon("岚屿仍在后台运行", "点托盘图标可重新打开窗口；右键菜单可退出或暂停自动换壁纸。");
        }
    }

    protected override void OnClosed(EventArgs e)
    {
        _tray.Dispose();
        base.OnClosed(e);
    }

    public void ExitApplication()
    {
        _reallyExit = true;
        SaveWindowBounds();
        _services.AutoWallpaper.Dispose();
        Close();
        Application.Current.Shutdown();
    }
}
