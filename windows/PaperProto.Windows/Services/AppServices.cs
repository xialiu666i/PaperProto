namespace PaperProto.Windows.Services;

/// <summary>应用级服务容器（在 App.OnStartup 中创建一次）</summary>
public sealed class AppServices
{
    public SettingsService Settings { get; }
    public LibraryService Library { get; }
    public CacheLibraryService CacheLibrary { get; }
    public WallpaperApi Api { get; }
    public ImageLoader Images { get; }
    public WallpaperService Wallpaper { get; }
    public RandomPicker RandomPicker { get; }
    public AutoWallpaperService AutoWallpaper { get; }
    public ThemeService Theme { get; }
    public CacheLocationService CacheLocation { get; }

    /// <summary>缓存目录是否可用（自定义位置所在磁盘未连接 / 无权限时会退回默认目录）</summary>
    public bool CacheRootReady { get; }

    public AppServices()
    {
        Settings = new SettingsService(AppPaths.SettingsFile);
        // 缓存位置：默认 %LOCALAPPDATA%\PaperProto，可在设置里改为自定义文件夹
        CacheRootReady = AppPaths.SetCacheRoot(Settings.Value.CacheDir);
        AppPaths.EnsureDirectories();

        Library = new LibraryService(AppPaths.FavoritesFile);
        CacheLibrary = new CacheLibraryService(AppPaths.CachedFile);
        Api = new WallpaperApi();
        Images = new ImageLoader();
        Wallpaper = new WallpaperService(Settings, CacheLibrary, Images);
        Theme = new ThemeService(Settings);
        // 下载和轮换可能在后台完成。统一在 UI 线程排队，避免跨线程修改 WPF 资源。
        var dispatcher = System.Windows.Application.Current.Dispatcher;
        Wallpaper.WallpaperApplied += path => dispatcher.InvokeAsync(() => Theme.RefreshAsync(appliedPath: path));
        CacheLocation = new CacheLocationService(Settings, Wallpaper);
        RandomPicker = new RandomPicker(Api, Library);
        AutoWallpaper = new AutoWallpaperService(Settings, RandomPicker, Wallpaper, CacheLibrary);
    }
}
