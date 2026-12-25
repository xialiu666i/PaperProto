using System;
using System.Collections.ObjectModel;
using System.Linq;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using PaperProto.Windows.Controls;
using PaperProto.Windows.Services;
using PaperProto.Windows.ViewModels;

namespace PaperProto.Windows.Views;

/// <summary>「收藏」页：两列（自适应多列）瀑布流，同首页卡片，可取消收藏</summary>
public partial class FavoritesView : UserControl
{
    private readonly AppServices _services;
    private readonly MainWindow _host;
    private readonly ObservableCollection<PhotoItem> _items = new();

    public FavoritesView(AppServices services, MainWindow host)
    {
        _services = services;
        _host = host;
        InitializeComponent();
        Items.ItemsSource = _items;
        // 只在页面挂载时维护列表，隐藏的页面无需响应每次收藏变化。
        Loaded += (_, _) =>
        {
            _services.Library.Changed += Rebuild;
            Rebuild();
        };
        Unloaded += (_, _) => _services.Library.Changed -= Rebuild;
    }

    private void Rebuild()
    {
        var favorites = _services.Library.Snapshot();
        _items.Clear();
        foreach (var photo in favorites)
        {
            _items.Add(new PhotoItem(photo) { IsFavorite = true });
        }
        CountText.Text = $"{favorites.Count} 张";
        EmptyPanel.Visibility = favorites.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        Scroller.Visibility = favorites.Count == 0 ? Visibility.Collapsed : Visibility.Visible;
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
        _services.Library.ToggleFavorite(args.Photo);
        _host.ShowToast("已取消收藏");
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
