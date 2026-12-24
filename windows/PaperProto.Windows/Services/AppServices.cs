namespace PaperProto.Windows.Services;

/// <summary>应用级服务容器（在 App.OnStartup 中创建一次）</summary>
public sealed class AppServices
{
    public SettingsService Settings { get; }
    public LibraryService Library { get; }
    public CacheLibraryService CacheLibrary { get; }
    public PaperApi Api { get; }
    public ImageLoader Images { get; }
    public WallpaperService Wallpaper { get; }
    public RandomPicker RandomPicker { get; }
    public AutoWallpaperService AutoWallpaper { get; }

    public AppServices()
    {
        AppPaths.EnsureDirectories();
        Settings = new SettingsService(AppPaths.SettingsFile);
        Library = new LibraryService(AppPaths.FavoritesFile);
        CacheLibrary = new CacheLibraryService(AppPaths.CachedFile);
        Api = new PaperApi(AppPaths.ListsCacheFile);
        Images = new ImageLoader();
        Wallpaper = new WallpaperService(Settings, CacheLibrary, Images);
        RandomPicker = new RandomPicker(Api, Library);
        AutoWallpaper = new AutoWallpaperService(Settings, RandomPicker, Wallpaper, CacheLibrary);
    }
}
