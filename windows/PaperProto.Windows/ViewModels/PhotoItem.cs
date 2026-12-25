using System;
using System.ComponentModel;
using System.Runtime.CompilerServices;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Media.Imaging;
using PaperProto.Windows.Models;

namespace PaperProto.Windows.ViewModels;

/// <summary>卡片展示用的壁纸条目（包装 PaperPhoto + 运行时状态）</summary>
public sealed class PhotoItem : INotifyPropertyChanged
{
    public PaperPhoto Photo { get; }

    public PhotoItem(PaperPhoto photo)
    {
        Photo = photo;
    }

    public string Id => Photo.Id;
    public double GridAspectRatio => Photo.GridAspectRatio;
    public string ColorHex => string.IsNullOrWhiteSpace(Photo.Color) ? "#242424" : Photo.Color!;
    public string? ResolutionLabel => Photo.ResolutionLabel;
    public string? RatioLabel => Photo.IsUltraWide ? PaperPhoto.UltraWideFamily(Photo.AspectRatio).Replace('x', ':') : null;
    public string Caption => string.IsNullOrWhiteSpace(Photo.Creator) ? Photo.ResolutionText ?? Photo.TitleText : Photo.Creator;

    private BitmapSource? _thumb;
    public BitmapSource? Thumb
    {
        get => _thumb;
        set
        {
            if (ReferenceEquals(_thumb, value)) return;
            _thumb = value;
            OnPropertyChanged();
        }
    }

    private bool _isFavorite;
    public bool IsFavorite
    {
        get => _isFavorite;
        set
        {
            if (_isFavorite == value) return;
            _isFavorite = value;
            OnPropertyChanged();
        }
    }

    private bool _isSettingWallpaper;
    public bool IsSettingWallpaper
    {
        get => _isSettingWallpaper;
        set
        {
            if (_isSettingWallpaper == value) return;
            _isSettingWallpaper = value;
            OnPropertyChanged();
        }
    }

    private CancellationTokenSource? _thumbRequest;
    private int _requestedWidth;

    public async Task LoadThumbAsync(int width, int height)
    {
        // 拖动窗口时只在清晰度明显不足时升级，避免每移动一个像素就重解码。
        if ((_thumbRequest != null || Thumb != null) && width <= _requestedWidth * 1.25) return;
        _thumbRequest?.Cancel();
        using var request = new CancellationTokenSource();
        _thumbRequest = request;
        _requestedWidth = width;
        try
        {
            var bitmap = await App.Services.Images.GetThumbAsync(Photo, width, height, request.Token);
            if (!request.IsCancellationRequested && bitmap != null) Thumb = bitmap;
        }
        catch (OperationCanceledException) when (request.IsCancellationRequested) { }
        finally
        {
            if (_thumbRequest == request) _thumbRequest = null;
        }
    }

    public void ReleaseThumb()
    {
        // 滚出视口、切页或隐藏到托盘后，迟到的下载结果也不能把位图挂回列表。
        _thumbRequest?.Cancel();
        _thumbRequest = null;
        Thumb = null;
    }

    public event PropertyChangedEventHandler? PropertyChanged;

    private void OnPropertyChanged([CallerMemberName] string? name = null)
    {
        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));
    }
}
