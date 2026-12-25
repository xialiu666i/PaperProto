using System;
using System.Threading;
using System.Windows;
using PaperProto.Windows.Services;
using PaperProto.Windows.Views;

namespace PaperProto.Windows;

public partial class App : Application
{
    private const string MutexName = @"Local\PaperProto.Windows.SingleInstance";
    private const string ShowEventName = @"Local\PaperProto.Windows.ShowWindow";

    /// <summary>全局服务容器（启动时创建一次）</summary>
    public static AppServices Services { get; private set; } = null!;

    private Mutex? _instanceMutex;
    private EventWaitHandle? _showEvent;
    private bool _ownsMutex;

    protected override void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);

        AppUpdate.WaitForPreviousInstance(e.Args);

        // 单实例：已有实例在运行时，通知它把窗口唤到前台，然后自己退出
        bool createdNew;
        _instanceMutex = new Mutex(true, MutexName, out createdNew);
        if (!createdNew)
        {
            try
            {
                using var existing = EventWaitHandle.OpenExisting(ShowEventName);
                existing.Set();
            }
            catch { }
            _instanceMutex.Dispose();
            _instanceMutex = null;
            Shutdown(0);
            return;
        }
        _ownsMutex = true;
        TrayService.InitializeShell(e.Args.Length == 2 && e.Args[0] == "--after-update");

        _showEvent = new EventWaitHandle(false, EventResetMode.AutoReset, ShowEventName);
        var listener = new Thread(() =>
        {
            try
            {
                while (_showEvent.WaitOne())
                {
                    Dispatcher.BeginInvoke(new Action(() => (MainWindow as MainWindow)?.BringToFront()));
                }
            }
            catch
            {
                // 退出时句柄被释放，线程结束
            }
        })
        {
            IsBackground = true,
            Name = "PaperProto.InstanceListener",
        };
        listener.Start();

        DispatcherUnhandledException += (_, args) =>
        {
            args.Handled = true;
            try
            {
                (MainWindow as MainWindow)?.ShowToast("出现错误：" + args.Exception.Message, true);
            }
            catch { }
        };

        Services = new AppServices();

        // 主题色跟随当前桌面壁纸（首屏前同步提取一次）
        Services.Theme.Refresh();

        // 清理已不存在的缓存文件对应的记录（例如用户在资源管理器里手动删了 wallpapers 里的图片）
        if (Services.CacheRootReady)
        {
            Services.CacheLibrary.PruneMissingFiles();
        }

        // 开机自启项同步为当前 exe 路径（程序被移动过也能指向正确位置）
        if (Services.Settings.Value.AutoStart)
        {
            AutoStartService.SetEnabled(true);
        }

        var window = new MainWindow(Services);
        MainWindow = window;
        window.Show();
    }

    protected override void OnExit(ExitEventArgs e)
    {
        try
        {
            if (_ownsMutex) _instanceMutex?.ReleaseMutex();
        }
        catch { }
        _instanceMutex?.Dispose();
        _showEvent?.Dispose();
        base.OnExit(e);
    }
}
