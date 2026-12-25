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

    private int _thumbLoading;

    /// <summary>加载网格缩略图（内存 / 磁盘缓存命中时几乎立即返回）</summary>
    public async Task LoadThumbAsync()
    {
        if (_thumb != null) return;
        if (Interlocked.Exchange(ref _thumbLoading, 1) == 1) return;
        try
        {
            var bitmap = await App.Services.Images.GetThumbAsync(Photo);
            if (bitmap != null) Thumb = bitmap;
        }
        finally
        {
            Interlocked.Exchange(ref _thumbLoading, 0);
        }
    }

    public event PropertyChangedEventHandler? PropertyChanged;

    private void OnPropertyChanged([CallerMemberName] string? name = null)
    {
        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));
    }
}
