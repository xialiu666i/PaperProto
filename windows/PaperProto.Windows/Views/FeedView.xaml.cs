using System;
using System.ComponentModel;
using System.Linq;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using PaperProto.Windows.Controls;
using PaperProto.Windows.Services;
using PaperProto.Windows.Models;
using PaperProto.Windows.ViewModels;

namespace PaperProto.Windows.Views;

public partial class FeedView : UserControl
{
    private readonly AppServices _services;
    private readonly FeedViewModel _vm;
    private bool _initialized;
    private bool _randomLoading;
    private bool _syncingFilters;

    public bool HasLoadedOnce => _initialized;

    public FeedView(AppServices services)
    {
        _services = services;
        InitializeComponent();

        _vm = new FeedViewModel(services);
        _vm.PropertyChanged += OnVmPropertyChanged;
        _vm.ToastRequested += message => Host?.ShowToast(message, true);
        FeedItems.ItemsSource = _vm.Photos;

        _services.Library.Changed += OnLibraryChanged;

        foreach (RadioButton choice in FormatOptions.Children)
            choice.IsChecked = (string)choice.Tag == _vm.Orientation;
        ShowFilters(_vm.Gallery);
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

    private void OnLibraryChanged()
    {
        _vm.SyncFavorites();
    }

    // MARK: - 顶部操作

    private async void OnFormatClick(object sender, RoutedEventArgs e)
    {
        string format = (string)((RadioButton)sender).Tag;
        if (_vm.Orientation == format) return;
        System.Diagnostics.Trace.WriteLine($"[岚屿] 发现页筛选 {format}");
        Scroller.ScrollToTop();
        await _vm.SetFilterAsync(format, _vm.Gallery);
    }

    private void ShowFilters(GalleryFilter filter)
    {
        _syncingFilters = true;
        SourceCombo.SelectedValue = filter.Source;
        foreach (RadioButton item in TopicOptions.Children)
            item.IsChecked = (string)item.Tag == filter.Topic;
        HdToggle.IsChecked = filter.HighResolution;
        LatestToggle.IsChecked = filter.Latest;
        _syncingFilters = false;
    }

    private async void OnGalleryChanged(object sender, RoutedEventArgs e)
    {
        if (_syncingFilters || SourceCombo.SelectedValue is not string source) return;
        var filter = _vm.Gallery;
        if (sender is RadioButton item)
        {
            // 具体主题由 Wallhaven 检索，切换来源时同步清掉不适用的主题。
            string topic = (string)item.Tag;
            filter = filter with { Topic = topic, Source = topic.Length > 0 ? "wallhaven" : source };
        }
        else if (sender == SourceCombo)
        {
            filter = filter with { Source = source, Topic = "" };
        }
        filter = filter with { HighResolution = HdToggle.IsChecked == true, Latest = LatestToggle.IsChecked == true };
        if (filter == _vm.Gallery) return;
        ShowFilters(filter);
        Scroller.ScrollToTop();
        System.Diagnostics.Trace.WriteLine($"[岚屿] 图库筛选 {filter}");
        await _vm.SetFilterAsync(_vm.Orientation, filter);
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
            string orientation = _vm.Orientation;
            var gallery = _vm.Gallery;
            bool useFavorites = _services.Settings.Value.RandomSource == "favorites";
            var photo = await _services.RandomPicker.PickAsync(gallery, orientation, useFavorites);
            if (_vm.Orientation != orientation || _vm.Gallery != gallery) return;
            if (photo != null)
            {
                Host?.ShowDetail(photo);
            }
            else
            {
                Host?.ShowToast(RandomPicker.EmptyMessage(orientation, useFavorites), true);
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
