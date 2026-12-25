using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using PaperProto.Windows.Converters;
using PaperProto.Windows.Models;
using PaperProto.Windows.Services;

namespace PaperProto.Windows.Views;

/// <summary>
/// 壁纸详情覆盖层：大图预览（先 small 后原图）、标题/作者/精确分辨率/4K 5K 角标、
/// 保存到本地、设为桌面壁纸、收藏、打开原图链接；支持 ←/→ 切换上一张/下一张。
/// </summary>
public partial class DetailView : UserControl
{
    private AppServices _services = null!;
    private MainWindow _host = null!;
    private PaperPhoto? _photo;
    private List<PaperPhoto> _siblings = new();
    private int _index = -1;
    private int _loadGeneration;
    private CancellationTokenSource? _loadCts;
    private bool _isSetting;
    private bool _isSaving;

    public DetailView()
    {
        InitializeComponent();
        IsVisibleChanged += (_, _) =>
        {
            // 关闭到托盘时释放详情位图，恢复窗口后从原图缓存重建同一张预览。
            if (_photo == null || !IsOpen) return;
            if (IsVisible) StartImageLoad(_photo);
            else ReleaseImage();
        };
    }

    public void Init(AppServices services, MainWindow host)
    {
        _services = services;
        _host = host;
    }

    public bool IsOpen => Visibility == Visibility.Visible;

    public void Show(PaperPhoto photo, IReadOnlyList<PaperPhoto>? siblings = null)
    {
        _siblings = siblings?.Where(p => p != null).ToList() ?? new List<PaperPhoto>();
        _index = _siblings.FindIndex(p => p.Id == photo.Id);
        if (_index < 0)
        {
            _siblings.Insert(0, photo);
            _index = 0;
        }
        Visibility = Visibility.Visible;
        LoadPhoto(photo);
    }

    public void Close()
    {
        ReleaseImage();
        _photo = null;
        _siblings.Clear();
        Visibility = Visibility.Collapsed;
    }

    private void ReleaseImage()
    {
        _loadGeneration++;
        try { _loadCts?.Cancel(); } catch { }
        _loadCts?.Dispose();
        _loadCts = null;
        PhotoImage.Source = null;
    }

    public void GoPrev() => Step(-1);

    public void GoNext() => Step(1);

    private void Step(int delta)
    {
        if (_siblings.Count <= 1) return;
        _index = (_index + delta + _siblings.Count) % _siblings.Count;
        LoadPhoto(_siblings[_index]);
    }

    // MARK: - 加载

    private void LoadPhoto(PaperPhoto photo)
    {
        _photo = photo;

        // 文本信息
        TitleText.Text = photo.TitleText;
        bool hasCreatorLine = !string.IsNullOrEmpty(photo.Creator) && !string.Equals(photo.Creator, photo.TitleText, StringComparison.Ordinal);
        CreatorText.Text = photo.Creator ?? "";
        CreatorText.Visibility = hasCreatorLine ? Visibility.Visible : Visibility.Collapsed;

        string? tier = photo.ResolutionLabel;
        BadgeBorder.Visibility = tier != null ? Visibility.Visible : Visibility.Collapsed;
        BadgeText.Text = tier ?? "";
        BadgeText.Foreground = tier == "5K"
            ? (Brush)FindResource("Badge5KBrush")
            : (Brush)FindResource("Badge4KBrush");

        string? resolution = photo.ResolutionText;
        ResolutionBorder.Visibility = resolution != null ? Visibility.Visible : Visibility.Collapsed;
        ResolutionText.Text = photo.IsUltraWide
            ? $"{resolution}  ·  {PaperPhoto.UltraWideFamily(photo.AspectRatio).Replace('x', ':')}"
            : resolution ?? "";

        LinkButton.Visibility = photo.LinkUrl != null ? Visibility.Visible : Visibility.Collapsed;
        PrevButton.Visibility = NextButton.Visibility = _siblings.Count > 1 ? Visibility.Visible : Visibility.Collapsed;

        Backdrop.Background = HexBrushConverter.TryCreate(photo.Color) ?? new SolidColorBrush(Color.FromRgb(10, 10, 12));
        UpdateFavoriteUi();

        ResetSaveUi();
        StartImageLoad(photo);
    }

    private void StartImageLoad(PaperPhoto photo)
    {
        ReleaseImage();
        _loadCts = new CancellationTokenSource();
        ImageSpinner.Visibility = Visibility.Visible;
        _ = LoadImagesAsync(photo, _loadGeneration, _loadCts.Token);
    }

    private async Task LoadImagesAsync(PaperPhoto photo, int generation, CancellationToken ct)
    {
        // 1. 先显示 small 预览图（本地缓存命中时很快）
        try
        {
            var small = await _services.Images.GetSmallAsync(photo, ct);
            if (generation != _loadGeneration) return;
            if (small != null && PhotoImage.Source == null)
            {
                PhotoImage.Source = small;
                ImageSpinner.Visibility = Visibility.Collapsed;
            }
        }
        catch (OperationCanceledException)
        {
            return;
        }
        catch
        {
            // 预览图失败不影响后续原图加载
        }

        // 2. 原图：下载到 wallpapers\（同时记入「已缓存」），解码后替换预览
        try
        {
            string path = await _services.Wallpaper.EnsureOriginalAsync(photo, ct);
            if (generation != _loadGeneration) return;
            var dpi = VisualTreeHelper.GetDpi(this);
            int width = Math.Clamp((int)Math.Ceiling(ActualWidth * dpi.DpiScaleX), 1200, 3840);
            int height = Math.Clamp((int)Math.Ceiling(ActualHeight * dpi.DpiScaleY), 900, 2160);
            var full = await ImageLoader.DecodeFileAsync(path, width, height, ct);
            if (generation != _loadGeneration) return;
            if (full != null)
            {
                PhotoImage.Source = full;
            }
            ImageSpinner.Visibility = Visibility.Collapsed;
        }
        catch (OperationCanceledException)
        {
        }
        catch (Exception ex)
        {
            if (generation != _loadGeneration) return;
            ImageSpinner.Visibility = Visibility.Collapsed;
            if (PhotoImage.Source == null)
            {
                _host.ShowToast("原图加载失败：" + ex.Message, true);
            }
        }
    }

    private void UpdateFavoriteUi()
    {
        if (_photo == null) return;
        bool favorite = _services.Library.IsFavorite(_photo.Id);
        FavGlyph.Stroke = favorite ? (Brush)FindResource("HeartRedBrush") : Brushes.White;
        FavGlyph.Fill = favorite ? FavGlyph.Stroke : Brushes.Transparent;
    }

    private void ResetSaveUi()
    {
        SaveLabel.Text = "保存到本地";
        SaveIcon.Data = (Geometry)FindResource("SaveShape");
        SaveButton.IsEnabled = true;
        _isSaving = false;
    }

    // MARK: - 顶栏操作

    private void OnCloseClick(object sender, RoutedEventArgs e) => Close();

    private void OnOpenLinkClick(object sender, RoutedEventArgs e)
    {
        string? url = _photo?.LinkUrl;
        if (string.IsNullOrEmpty(url)) return;
        try
        {
            Process.Start(new ProcessStartInfo(url!) { UseShellExecute = true });
        }
        catch (Exception ex)
        {
            _host.ShowToast("无法打开链接：" + ex.Message, true);
        }
    }

    private void OnFavoriteClick(object sender, RoutedEventArgs e)
    {
        if (_photo == null) return;
        bool nowFavorite = _services.Library.ToggleFavorite(_photo);
        UpdateFavoriteUi();
        _host.ShowToast(nowFavorite ? "已加入收藏" : "已取消收藏");
    }

    private void OnPrevClick(object sender, RoutedEventArgs e) => GoPrev();

    private void OnNextClick(object sender, RoutedEventArgs e) => GoNext();

    // MARK: - 底部操作

    private async void OnSetWallpaperClick(object sender, RoutedEventArgs e)
    {
        if (_photo == null || _isSetting) return;
        _isSetting = true;
        SetButton.IsEnabled = false;
        SetLabel.Text = "设置中…";
        try
        {
            await _services.Wallpaper.SetWallpaperAsync(_photo);
            _host.ShowToast("已设为桌面壁纸");
        }
        catch (Exception ex)
        {
            _host.ShowToast("设置壁纸失败：" + ex.Message, true);
        }
        finally
        {
            _isSetting = false;
            SetButton.IsEnabled = true;
            SetLabel.Text = "设为桌面壁纸";
        }
    }

    private async void OnSaveClick(object sender, RoutedEventArgs e)
    {
        if (_photo == null || _isSaving) return;
        var dialog = new Microsoft.Win32.SaveFileDialog
        {
            Title = "保存壁纸到本地",
            Filter = "JPEG 图片 (*.jpg)|*.jpg",
            DefaultExt = ".jpg",
            FileName = SuggestFileName(_photo),
            InitialDirectory = Environment.GetFolderPath(Environment.SpecialFolder.MyPictures),
            OverwritePrompt = true,
        };
        if (dialog.ShowDialog(Window.GetWindow(this)) != true) return;

        _isSaving = true;
        SaveButton.IsEnabled = false;
        SaveLabel.Text = "保存中…";
        SaveIcon.Data = (Geometry)FindResource("SaveShape");
        var photo = _photo;
        string dest = dialog.FileName;
        try
        {
            await _services.Wallpaper.SaveToFileAsync(photo, dest);
            SaveLabel.Text = "已保存";
            SaveIcon.Data = (Geometry)FindResource("CheckShape");
            _host.ShowToast("已保存到 " + dest);
        }
        catch (Exception ex)
        {
            SaveLabel.Text = "保存到本地";
            _host.ShowToast("保存失败：" + ex.Message, true);
        }
        finally
        {
            _isSaving = false;
            SaveButton.IsEnabled = true;
        }
    }

    private static string SuggestFileName(PaperPhoto photo)
    {
        string id = string.IsNullOrEmpty(photo.Id) ? "paper" : photo.Id;
        if (id.Length > 8) id = id.Substring(0, 8);
        return $"岚屿-{id}.jpg";
    }
}
