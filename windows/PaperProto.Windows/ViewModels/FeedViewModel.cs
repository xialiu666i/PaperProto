using System;
using System.Collections.ObjectModel;
using System.ComponentModel;
using System.Diagnostics;
using System.Linq;
using System.Runtime.CompilerServices;
using System.Threading;
using System.Threading.Tasks;
using PaperProto.Windows.Models;
using PaperProto.Windows.Services;

namespace PaperProto.Windows.ViewModels;

/// <summary>发现页记住起始页。切换方向会取消整批请求，包括在途的下一页。</summary>
public sealed class FeedViewModel : INotifyPropertyChanged
{
    private readonly AppServices _services;
    private CancellationTokenSource? _cts;
    private int? _nextPage;
    private bool _didLoad;

    public ObservableCollection<PhotoItem> Photos { get; } = new();

    public GalleryFilter Gallery => _services.Settings.Value.Gallery;
    public string Orientation => _services.Settings.Value.FeedOrientation;

    private bool _isLoading;
    public bool IsLoading
    {
        get => _isLoading;
        private set { if (_isLoading == value) return; _isLoading = value; OnPropertyChanged(); OnPropertyChanged(nameof(ShowFullLoading)); }
    }

    private bool _isLoadingMore;
    public bool IsLoadingMore
    {
        get => _isLoadingMore;
        private set { if (_isLoadingMore == value) return; _isLoadingMore = value; OnPropertyChanged(); }
    }

    private string? _errorMessage;
    public string? ErrorMessage
    {
        get => _errorMessage;
        private set { if (_errorMessage == value) return; _errorMessage = value; OnPropertyChanged(); OnPropertyChanged(nameof(ShowError)); OnPropertyChanged(nameof(ShowFullLoading)); }
    }

    public bool HasPhotos => Photos.Count > 0;
    public bool ShowFullLoading => IsLoading && !HasPhotos && ErrorMessage == null;
    public bool ShowError => !HasPhotos && ErrorMessage != null;

    public event Action<string>? ToastRequested;

    public FeedViewModel(AppServices services)
    {
        _services = services;
    }

    public Task LoadIfNeededAsync() => _didLoad ? Task.CompletedTask : RetryAsync();

    public Task SetFilterAsync(string orientation, GalleryFilter filter)
    {
        if (Orientation == orientation && Gallery == filter) return Task.CompletedTask;
        _services.Settings.Update(s =>
        {
            s.FeedOrientation = orientation;
            s.Gallery = filter;
            s.StartCursor = null;
        });
        // 条件改变后立即移除旧结果，网络失败时也不能把旧图当作新筛选的结果。
        Photos.Clear();
        _nextPage = null;
        return FetchAsync(1);
    }

    public Task RefreshAsync()
    {
        int page = Random.Shared.Next(1, 25);
        if (page == StartPage) page = page % 24 + 1;
        return FetchAsync(page);
    }

    private int StartPage => int.TryParse(_services.Settings.Value.StartCursor, out int page) && page > 0 ? page : 1;

    public Task RetryAsync() => FetchAsync(StartPage);

    private async Task FetchAsync(int page)
    {
        _didLoad = true;
        _cts?.Cancel();
        _cts?.Dispose();
        _cts = new CancellationTokenSource();
        var ct = _cts.Token;
        IsLoading = true;
        ErrorMessage = null;
        IsLoadingMore = false;
        try
        {
            var result = await ReadPageAsync(page, ct);
            if (result.Entries.Count == 0 && page != 1)
            {
                page = 1;
                result = await ReadPageAsync(page, ct);
            }
            ct.ThrowIfCancellationRequested();
            Photos.Clear();
            Append(result);
            if (!HasPhotos) ErrorMessage = RandomPicker.EmptyMessage(Orientation, false);
            string? start = page == 1 ? null : page.ToString();
            if (_services.Settings.Value.StartCursor != start)
                _services.Settings.Update(s => s.StartCursor = start);
        }
        catch (OperationCanceledException) when (ct.IsCancellationRequested) { }
        catch (Exception ex)
        {
            if (ct.IsCancellationRequested) return;
            Trace.WriteLine($"[岚屿] 发现页加载失败 {Orientation} page={page} {ex.Message}");
            ErrorMessage = ex.Message;
            _didLoad = false;
            if (HasPhotos) ToastRequested?.Invoke("刷新失败：" + ex.Message);
        }
        finally
        {
            if (!ct.IsCancellationRequested) IsLoading = false;
        }
    }

    private async Task<PhotoPage> ReadPageAsync(int page, CancellationToken ct)
    {
        // 服务端筛选与原图尺寸可能有偏差，有限度地跳过空页，避免不停请求图库。
        for (int attempt = 1; ; attempt++)
        {
            var result = await _services.Api.PhotosAsync(Gallery, Orientation, page, false, ct);
            ct.ThrowIfCancellationRequested();
            if (result.Entries.Count > 0 || result.NextPage == null || attempt == 3) return result;
            page = result.NextPage.Value;
        }
    }

    private void Append(PhotoPage page)
    {
        var existing = Photos.Select(item => item.Id).ToHashSet();
        int before = Photos.Count;
        foreach (var photo in page.Entries)
        {
            if (existing.Add(photo.Id))
                Photos.Add(new PhotoItem(photo) { IsFavorite = _services.Library.IsFavorite(photo.Id) });
        }
        _nextPage = Photos.Count > before ? page.NextPage : null;
        OnPropertyChanged(nameof(HasPhotos));
        OnPropertyChanged(nameof(ShowFullLoading));
        OnPropertyChanged(nameof(ShowError));
    }

    public void LoadMoreOnScroll(double verticalOffset, double viewportHeight, double extentHeight)
    {
        if (extentHeight <= 0 || verticalOffset + viewportHeight < extentHeight - 700) return;
        if (IsLoading || IsLoadingMore || !_nextPage.HasValue || _cts == null) return;
        _ = LoadMoreAsync(_nextPage.Value, _cts.Token);
    }

    private async Task LoadMoreAsync(int page, CancellationToken ct)
    {
        IsLoadingMore = true;
        try
        {
            Append(await ReadPageAsync(page, ct));
        }
        catch (OperationCanceledException) when (ct.IsCancellationRequested) { }
        catch (Exception ex)
        {
            Trace.WriteLine($"[岚屿] 翻页失败 {Orientation} page={page} {ex.Message}");
        }
        finally
        {
            if (!ct.IsCancellationRequested) IsLoadingMore = false;
        }
    }

    /// <summary>收藏状态变化后，同步列表里所有条目的心形</summary>
    public void SyncFavorites()
    {
        foreach (var item in Photos)
        {
            item.IsFavorite = _services.Library.IsFavorite(item.Id);
        }
    }

    public event PropertyChangedEventHandler? PropertyChanged;

    private void OnPropertyChanged([CallerMemberName] string? name = null)
    {
        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));
    }
}
