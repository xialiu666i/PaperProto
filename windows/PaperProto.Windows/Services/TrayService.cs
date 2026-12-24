using System;
using System.Drawing;
using System.Threading;
using System.Windows.Forms;

namespace PaperProto.Windows.Services;

/// <summary>
/// 系统托盘图标（右下角通知区域）：双击显示主窗口；
/// 右键菜单：显示主窗口 / 立即换一张 / 暂停自动换壁纸（勾选）/ 退出。
/// </summary>
public sealed class TrayService : IDisposable
{
    private readonly NotifyIcon _notifyIcon;
    private readonly ToolStripMenuItem _pauseItem;
    private readonly SettingsService _settings;
    private readonly SynchronizationContext? _uiContext;
    private bool _disposed;

    public TrayService(AppServices services, Action showWindow, Action changeNow, Action exit)
    {
        _settings = services.Settings;
        _uiContext = SynchronizationContext.Current;

        var menu = new ContextMenuStrip();
        var showItem = new ToolStripMenuItem("显示主窗口");
        showItem.Click += (_, _) => showWindow();
        var changeItem = new ToolStripMenuItem("立即换一张");
        changeItem.Click += (_, _) => changeNow();
        _pauseItem = new ToolStripMenuItem("暂停自动换壁纸")
        {
            CheckOnClick = true,
            Checked = services.Settings.Value.AutoChangePaused,
        };
        _pauseItem.Click += (_, _) => services.AutoWallpaper.SetPaused(_pauseItem.Checked);
        var exitItem = new ToolStripMenuItem("退出");
        exitItem.Click += (_, _) => exit();

        menu.Items.Add(showItem);
        menu.Items.Add(new ToolStripSeparator());
        menu.Items.Add(changeItem);
        menu.Items.Add(_pauseItem);
        menu.Items.Add(new ToolStripSeparator());
        menu.Items.Add(exitItem);

        _notifyIcon = new NotifyIcon
        {
            Icon = LoadIcon(),
            Text = "PaperProto — pap.er 风格桌面壁纸",
            ContextMenuStrip = menu,
            Visible = true,
        };
        _notifyIcon.DoubleClick += (_, _) => showWindow();

        _settings.Changed += OnSettingsChanged;
    }

    private void OnSettingsChanged()
    {
        if (_disposed) return;
        if (_uiContext != null) _uiContext.Post(_ => SyncPauseItem(), null);
        else SyncPauseItem();
    }

    private void SyncPauseItem()
    {
        if (_disposed) return;
        bool paused = _settings.Value.AutoChangePaused;
        if (_pauseItem.Checked != paused) _pauseItem.Checked = paused;
    }

    /// <summary>弹出托盘气泡通知（窗口隐藏到托盘时用于提示结果）</summary>
    public void ShowBalloon(string title, string text)
    {
        if (_disposed) return;
        try
        {
            _notifyIcon.ShowBalloonTip(3000, title, text, ToolTipIcon.None);
        }
        catch { }
    }

    private static Icon LoadIcon()
    {
        try
        {
            var uri = new Uri("pack://application:,,,/Assets/app.ico");
            var stream = System.Windows.Application.GetResourceStream(uri)?.Stream;
            if (stream != null)
            {
                using (stream)
                {
                    return new Icon(stream);
                }
            }
        }
        catch { }
        try
        {
            string? exe = Environment.ProcessPath;
            if (!string.IsNullOrEmpty(exe))
            {
                var icon = Icon.ExtractAssociatedIcon(exe!);
                if (icon != null) return icon;
            }
        }
        catch { }
        return SystemIcons.Application;
    }

    public void Dispose()
    {
        if (_disposed) return;
        _disposed = true;
        _settings.Changed -= OnSettingsChanged;
        try
        {
            _notifyIcon.Visible = false;
            _notifyIcon.Dispose();
        }
        catch { }
    }
}
