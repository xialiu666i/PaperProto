using System;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;
using PaperProto.Windows.Models;
using PaperProto.Windows.ViewModels;

namespace PaperProto.Windows.Controls;

/// <summary>壁纸卡片点击事件参数（带对应的壁纸）</summary>
public sealed class PhotoRoutedEventArgs : RoutedEventArgs
{
    public PaperPhoto Photo { get; }

    public PhotoRoutedEventArgs(RoutedEvent routedEvent, PaperPhoto photo) : base(routedEvent)
    {
        Photo = photo;
    }
}

/// <summary>
/// 瀑布流壁纸卡片：圆角图片 + 4K/5K 角标 + 心形收藏 + 原始尺寸或作者，hover 时底部出现「设为壁纸」。
/// 点击卡片 / 心形 / 设为壁纸 分别抛出冒泡路由事件，由外层视图统一处理。
/// </summary>
public partial class WallpaperCard : UserControl
{
    public static readonly RoutedEvent CardClickedEvent = EventManager.RegisterRoutedEvent(
        nameof(CardClicked), RoutingStrategy.Bubble, typeof(RoutedEventHandler), typeof(WallpaperCard));

    public static readonly RoutedEvent FavoriteClickedEvent = EventManager.RegisterRoutedEvent(
        nameof(FavoriteClicked), RoutingStrategy.Bubble, typeof(RoutedEventHandler), typeof(WallpaperCard));

    public static readonly RoutedEvent SetWallpaperClickedEvent = EventManager.RegisterRoutedEvent(
        nameof(SetWallpaperClicked), RoutingStrategy.Bubble, typeof(RoutedEventHandler), typeof(WallpaperCard));

    public event RoutedEventHandler CardClicked
    {
        add => AddHandler(CardClickedEvent, value);
        remove => RemoveHandler(CardClickedEvent, value);
    }

    public event RoutedEventHandler FavoriteClicked
    {
        add => AddHandler(FavoriteClickedEvent, value);
        remove => RemoveHandler(FavoriteClickedEvent, value);
    }

    public event RoutedEventHandler SetWallpaperClicked
    {
        add => AddHandler(SetWallpaperClickedEvent, value);
        remove => RemoveHandler(SetWallpaperClickedEvent, value);
    }

    public WallpaperCard()
    {
        InitializeComponent();
        DataContextChanged += (_, e) =>
        {
            if (e.OldValue is PhotoItem previous) previous.ReleaseThumb();
            ScheduleThumb();
        };
        IsVisibleChanged += (_, _) =>
        {
            if (IsVisible) ScheduleThumb();
            else if (DataContext is PhotoItem item) item.ReleaseThumb();
        };
        SizeChanged += (_, _) => ScheduleThumb();
    }

    private bool _thumbScheduled;

    private void ScheduleThumb()
    {
        // 容器复用时先换数据再布局。合并这一帧的变化，避免按上一张图的高度解码。
        if (_thumbScheduled || !IsVisible) return;
        _thumbScheduled = true;
        Dispatcher.BeginInvoke(System.Windows.Threading.DispatcherPriority.Loaded, new Action(UpdateThumb));
    }

    private void UpdateThumb()
    {
        _thumbScheduled = false;
        if (!IsVisible || DataContext is not PhotoItem item) return;
        if (ActualWidth <= 0 || ActualHeight <= 0) return;
        var dpi = VisualTreeHelper.GetDpi(this);
        _ = item.LoadThumbAsync((int)Math.Ceiling(ActualWidth * dpi.DpiScaleX),
                               (int)Math.Ceiling(ActualHeight * dpi.DpiScaleY));
    }

    private void OnRootClick(object sender, MouseButtonEventArgs e)
    {
        if (e.ChangedButton != MouseButton.Left) return;
        if (DataContext is PhotoItem item)
        {
            RaiseEvent(new PhotoRoutedEventArgs(CardClickedEvent, item.Photo));
        }
    }

    private void OnFavoriteClick(object sender, RoutedEventArgs e)
    {
        e.Handled = true;
        if (DataContext is PhotoItem item)
        {
            RaiseEvent(new PhotoRoutedEventArgs(FavoriteClickedEvent, item.Photo));
        }
    }

    private void OnSetWallpaperClick(object sender, RoutedEventArgs e)
    {
        e.Handled = true;
        if (DataContext is PhotoItem item && !item.IsSettingWallpaper)
        {
            RaiseEvent(new PhotoRoutedEventArgs(SetWallpaperClickedEvent, item.Photo));
        }
    }

    // MARK: - hover 动画

    private void OnMouseEnter(object sender, MouseEventArgs e) => ShowHoverButton();

    private void OnMouseLeave(object sender, MouseEventArgs e) => HideHoverButton();

    private void ShowHoverButton()
    {
        HoverButton.Visibility = Visibility.Visible;
        HoverButton.IsHitTestVisible = true;
        var animation = new DoubleAnimation(1, TimeSpan.FromMilliseconds(140));
        HoverButton.BeginAnimation(OpacityProperty, animation);
    }

    private void HideHoverButton()
    {
        HoverButton.IsHitTestVisible = false;
        var animation = new DoubleAnimation(0, TimeSpan.FromMilliseconds(120));
        animation.Completed += (_, _) =>
        {
            if (IsMouseOver) return;
            HoverButton.Visibility = Visibility.Collapsed;
            HoverButton.BeginAnimation(OpacityProperty, null);
            HoverButton.Opacity = 0;
        };
        HoverButton.BeginAnimation(OpacityProperty, animation);
    }
}
