using System;
using System.Collections.ObjectModel;
using System.Linq;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Threading;
using PaperProto.Windows.Controls;
using PaperProto.Windows.Services;
using PaperProto.Windows.ViewModels;

namespace PaperProto.Windows.Views;

/// <summary>「已缓存」页：%LOCALAPPDATA%\PaperProto\wallpapers\ 里下载过的壁纸（最近在前），可预览、收藏、一键设为壁纸</summary>
public partial class CachedView : UserControl
{
    private readonly AppServices _services;
    private readonly MainWindow _host;
    private readonly ObservableCollection<PhotoItem> _items = new();

    public CachedView(AppServices services, MainWindow host)
    {
        _services = services;
        _host = host;
        InitializeComponent();
        Items.ItemsSource = _items;
        // 浏览详情和自动轮换都会更新缓存记录，离开本页后避免反复重建隐藏的卡片列表。
        Loaded += (_, _) =>
        {
            _services.CacheLibrary.Changed += OnCacheLibraryChanged;
            _services.Library.Changed += SyncFavorites;
            Rebuild();
        };
        Unloaded += (_, _) =>
        {
            _services.CacheLibrary.Changed -= OnCacheLibraryChanged;
            _services.Library.Changed -= SyncFavorites;
        };
    }

    private void OnCacheLibraryChanged()
    {
        // 记录可能在后台线程变化（如自动换壁纸），切回 UI 线程刷新
        if (!Dispatcher.CheckAccess())
        {
            Dispatcher.BeginInvoke(new Action(Rebuild));
            return;
        }
        Rebuild();
    }

    private void Rebuild()
    {
        var entries = _services.CacheLibrary.Snapshot();
        _items.Clear();
        foreach (var entry in entries)
        {
            _items.Add(new PhotoItem(entry.Photo) { IsFavorite = _services.Library.IsFavorite(entry.Photo.Id) });
        }
        CountText.Text = $"{entries.Count} 张 · 最近缓存的排在最前";
        bool empty = entries.Count == 0;
        EmptyPanel.Visibility = empty ? Visibility.Visible : Visibility.Collapsed;
        Scroller.Visibility = empty ? Visibility.Collapsed : Visibility.Visible;
    }

    private void SyncFavorites()
    {
        foreach (var item in _items)
        {
            item.IsFavorite = _services.Library.IsFavorite(item.Id);
        }
    }

    private void OnCardClicked(object sender, RoutedEventArgs e)
    {
        if (e is not PhotoRoutedEventArgs args) return;
        var siblings = _items.Select(i => i.Photo).ToList();
        _host.ShowDetail(args.Photo, siblings);
    }

    private void OnFavoriteClicked(object sender, RoutedEventArgs e)
    {
        if (e is not PhotoRoutedEventArgs args) return;
        bool nowFavorite = _services.Library.ToggleFavorite(args.Photo);
        _host.ShowToast(nowFavorite ? "已加入收藏" : "已取消收藏");
    }

    private async void OnSetWallpaperClicked(object sender, RoutedEventArgs e)
    {
        if (e is not PhotoRoutedEventArgs args) return;
        var item = _items.FirstOrDefault(i => i.Photo.Id == args.Photo.Id);
        if (item == null || item.IsSettingWallpaper) return;
        item.IsSettingWallpaper = true;
        try
        {
            await _services.Wallpaper.SetWallpaperAsync(item.Photo);
            _host.ShowToast("已设为桌面壁纸");
        }
        catch (Exception ex)
        {
            _host.ShowToast("设置壁纸失败：" + ex.Message, true);
        }
        finally
        {
            item.IsSettingWallpaper = false;
        }
    }
}
