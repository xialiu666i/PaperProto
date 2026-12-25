using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Windows.Interop;

namespace PaperProto.Windows.Services;

/// <summary>主窗口与通知区域共用同一套图标，原生菜单只在右键打开时创建。</summary>
public sealed class TrayService : IDisposable
{
    private const int TrayCallback = 0x8000 + 1;
    private readonly int _taskbarCreated = RegisterWindowMessage("TaskbarCreated");
    private readonly AppServices _services;
    private readonly Action _showWindow;
    private readonly Action _changeNow;
    private readonly Action _exit;
    private IntPtr _hwnd;
    private Icons _icons;
    private uint _trayVersion;

    public TrayService(AppServices services, Action showWindow, Action changeNow, Action exit)
    {
        _services = services;
        _showWindow = showWindow;
        _changeNow = changeNow;
        _exit = exit;
    }

    public static void InitializeShell(bool updated)
    {
        int result = lanyu_init_shell(updated);
        if (result < 0) Trace.WriteLine($"[岚屿] 设置任务栏应用标识失败：0x{result:X8}");
    }

    public void Attach(IntPtr hwnd)
    {
        _hwnd = hwnd;
        HwndSource.FromHwnd(hwnd)!.AddHook(HandleMessage);
        RefreshIcons();
    }

    private void RefreshIcons()
    {
        if (_hwnd == IntPtr.Zero) return;
        var next = lanyu_window_icons(_hwnd);
        if (next.Small == IntPtr.Zero)
        {
            Trace.WriteLine("[岚屿] 原生图标加载失败，沿用窗口图标");
            return;
        }
        var previous = _icons;
        _icons = next;
        _trayVersion = lanyu_tray(_hwnd, next.Small, TrayCallback);
        if (_trayVersion == 0) Trace.WriteLine("[岚屿] 注册系统托盘失败");
        previous.Dispose();
    }

    private IntPtr HandleMessage(IntPtr hwnd, int msg, IntPtr wParam, IntPtr lParam, ref bool handled)
    {
        if (msg == 0x007F && _icons.Small != IntPtr.Zero) // WM_GETICON
        {
            handled = true;
            return wParam == 1 ? _icons.Large : _icons.Small;
        }
        if (msg == _taskbarCreated && _taskbarCreated != 0)
        {
            Trace.WriteLine("[岚屿] 资源管理器重启，重新注册图标");
            RefreshIcons();
        }
        else if (msg == 0x02E0) // WM_DPICHANGED，待窗口应用新缩放比例后再取尺寸
        {
            HwndSource.FromHwnd(hwnd)?.Dispatcher.BeginInvoke(new Action(RefreshIcons));
        }
        else if (msg == TrayCallback)
        {
            handled = true;
            int notification = (int)(lParam & 0xffff);
            if (notification is 0x0203 or 0x0401 or 0x0405) // 双击、键盘选择、点击气泡
                _showWindow();
            // 新托盘右键可能同时发送 WM_RBUTTONUP 和 WM_CONTEXTMENU，只响应一次。
            else if (notification == (_trayVersion == 4 ? 0x007B : 0x0205))
                OpenMenu();
        }
        return IntPtr.Zero;
    }

    private void OpenMenu()
    {
        switch (lanyu_tray_menu(_hwnd, _services.Settings.Value.AutoChangePaused))
        {
            case 1: _showWindow(); break;
            case 2: _changeNow(); break;
            case 3: _services.AutoWallpaper.SetPaused(!_services.Settings.Value.AutoChangePaused); break;
            case 4: _exit(); break;
        }
    }

    public void ShowBalloon(string title, string text)
    {
        if (_trayVersion != 0 && !lanyu_balloon(_hwnd, title, title.Length, text, text.Length))
            Trace.WriteLine("[岚屿] 托盘通知发送失败");
    }

    public void Dispose()
    {
        if (_hwnd == IntPtr.Zero) return;
        if (_trayVersion != 0) lanyu_tray(_hwnd, IntPtr.Zero, TrayCallback);
        _trayVersion = 0;
        _hwnd = IntPtr.Zero;
        _icons.Dispose();
        _icons = default;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct Icons : IDisposable
    {
        public IntPtr Small;
        public IntPtr Large;

        public void Dispose()
        {
            if (Small != IntPtr.Zero) DestroyIcon(Small);
            if (Large != IntPtr.Zero) DestroyIcon(Large);
        }
    }

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int RegisterWindowMessage(string name);
    [DllImport("user32.dll")]
    private static extern bool DestroyIcon(IntPtr icon);
    [DllImport("lanyu_core")]
    private static extern int lanyu_init_shell([MarshalAs(UnmanagedType.I1)] bool updated);
    [DllImport("lanyu_core")]
    private static extern Icons lanyu_window_icons(IntPtr hwnd);
    [DllImport("lanyu_core")]
    private static extern uint lanyu_tray(IntPtr hwnd, IntPtr icon, int message);
    [DllImport("lanyu_core", CharSet = CharSet.Unicode, ExactSpelling = true)]
    [return: MarshalAs(UnmanagedType.I1)]
    private static extern bool lanyu_balloon(IntPtr hwnd, string title, int titleLength, string text, int textLength);
    [DllImport("lanyu_core")]
    private static extern int lanyu_tray_menu(IntPtr hwnd, [MarshalAs(UnmanagedType.I1)] bool paused);
}
