using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Linq;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using PaperProto.Windows.Controls;
using PaperProto.Windows.Models;
using PaperProto.Windows.Services;
using PaperProto.Windows.ViewModels;

namespace PaperProto.Windows.Views;

/// <summary>「壁纸」首页：Discover 栏目瀑布流 + 仅竖屏开关 + 随机 + 刷新换一批</summary>
public partial class FeedView : UserControl
{
    private readonly AppServices _services;
    private readonly FeedViewModel _vm;
    private bool _initialized;
    private bool _randomLoading;

    public bool HasLoadedOnce => _initialized;

    public FeedView(AppServices services)
    {
        _services = services;
        InitializeComponent();

        _vm = new FeedViewModel(services, PaperLists.DiscoverName, PaperLists.Discover, services.Settings.Value.PortraitOnly);
        _vm.PropertyChanged += OnVmPropertyChanged;
        _vm.ToastRequested += message => Host?.ShowToast(message, true);
        FeedItems.ItemsSource = _vm.Photos;

        _services.Library.Changed += OnLibraryChanged;

        PortraitToggle.IsChecked = _vm.PortraitOnly;
        UpdatePortraitHint();
        UpdateState();
    }

    private MainWindow? Host => Window.GetWindow(this) as MainWindow;

    public async Task InitializeAsync()
    {
        if (_initialized) return;
        _initialized = true;
        await _vm.LoadIfNeededAsync();
    }

    public async Task RefreshAsync()
    {
        Scroller.ScrollToTop();
        await _vm.RefreshAsync();
    }

    // MARK: - 状态

    private void OnVmPropertyChanged(object? sender, PropertyChangedEventArgs e)
    {
        UpdateState();
    }

    private void UpdateState()
    {
        LoadingPanel.Visibility = _vm.ShowFullLoading ? Visibility.Visible : Visibility.Collapsed;
        ErrorPanel.Visibility = _vm.ShowError ? Visibility.Visible : Visibility.Collapsed;
        if (!string.IsNullOrEmpty(_vm.ErrorMessage)) ErrorText.Text = _vm.ErrorMessage!;
        MorePanel.Visibility = _vm.IsLoadingMore ? Visibility.Visible : Visibility.Collapsed;
        RefreshButton.IsEnabled = !_vm.IsLoading;
    }

    private void UpdatePortraitHint(bool? value = null)
    {
        bool on = value ?? _vm.PortraitOnly;
        PortraitHint.Text = on ? "只显示竖屏壁纸" : "显示全部方向的壁纸";
    }

    private void OnLibraryChanged()
    {
        _vm.SyncFavorites();
    }

    // MARK: - 顶部操作

    private async void OnPortraitToggleClick(object sender, RoutedEventArgs e)
    {
        bool value = PortraitToggle.IsChecked == true;
        _services.Settings.Update(s => s.PortraitOnly = value);
        UpdatePortraitHint(value);
        Scroller.ScrollToTop();
        await _vm.SetPortraitOnlyAsync(value);
    }

    private async void OnRefreshClick(object sender, RoutedEventArgs e)
    {
        await RefreshAsync();
    }

    private void OnRetryClick(object sender, RoutedEventArgs e)
    {
        _ = _vm.RetryAsync();
    }

    private async void OnRandomClick(object sender, RoutedEventArgs e)
    {
        if (_randomLoading) return;
        _randomLoading = true;
        RandomButton.IsEnabled = false;
        RandomContent.Visibility = Visibility.Collapsed;
        RandomSpinner.Visibility = Visibility.Visible;
        try
        {
            bool portraitOnly = _vm.PortraitOnly;
            bool useFavorites = _services.Settings.Value.RandomSource == "favorites";
            var photo = await _services.RandomPicker.PickAsync(portraitOnly ? "portrait" : "any", useFavorites);
            if (photo != null)
            {
                Host?.ShowDetail(photo);
            }
            else
            {
                Host?.ShowToast(useFavorites ? "还没有收藏的壁纸，先去收藏几张吧" : "没有拿到随机壁纸，稍后再试", true);
            }
        }
        catch (Exception ex)
        {
            Host?.ShowToast("随机壁纸加载失败：" + ex.Message, true);
        }
        finally
        {
            _randomLoading = false;
            RandomButton.IsEnabled = true;
            RandomContent.Visibility = Visibility.Visible;
            RandomSpinner.Visibility = Visibility.Collapsed;
        }
    }

    // MARK: - 卡片事件

    private void OnCardClicked(object sender, RoutedEventArgs e)
    {
        if (e is not PhotoRoutedEventArgs args) return;
        var siblings = _vm.Photos.Select(i => i.Photo).ToList();
        Host?.ShowDetail(args.Photo, siblings);
    }

    private void OnFavoriteClicked(object sender, RoutedEventArgs e)
    {
        if (e is not PhotoRoutedEventArgs args) return;
        bool nowFavorite = _services.Library.ToggleFavorite(args.Photo);
        Host?.ShowToast(nowFavorite ? "已加入收藏" : "已取消收藏");
    }

    private async void OnSetWallpaperClicked(object sender, RoutedEventArgs e)
    {
        if (e is not PhotoRoutedEventArgs args) return;
        var item = _vm.Photos.FirstOrDefault(i => i.Photo.Id == args.Photo.Id);
        if (item == null || item.IsSettingWallpaper) return;
        item.IsSettingWallpaper = true;
        try
        {
            await _services.Wallpaper.SetWallpaperAsync(item.Photo);
            Host?.ShowToast("已设为桌面壁纸");
        }
        catch (Exception ex)
        {
            Host?.ShowToast("设置壁纸失败：" + ex.Message, true);
        }
        finally
        {
            item.IsSettingWallpaper = false;
        }
    }

    // MARK: - 滚动加载更多

    private void OnScrollChanged(object sender, ScrollChangedEventArgs e)
    {
        if (e.ExtentHeight <= 0) return;
        _vm.LoadMoreOnScroll(e.VerticalOffset, e.ViewportHeight, e.ExtentHeight);
    }
}
