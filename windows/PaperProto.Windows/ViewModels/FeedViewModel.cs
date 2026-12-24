using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.ComponentModel;
using System.Linq;
using System.Runtime.CompilerServices;
using System.Threading;
using System.Threading.Tasks;
using PaperProto.Windows.Models;
using PaperProto.Windows.Services;

namespace PaperProto.Windows.ViewModels;

/// <summary>
/// 壁纸首页的列表状态机（对齐 iOS 版 FeedViewModel）：
/// - 首次加载读取 settings.StartCursor（上次刷新到的随机页），重启后接着显示同一批
/// - 刷新：随机挑 1–24 页换一批，并记住起始页
/// - 触底加载下一页（after 就是页码字符串），超范围回到第 1 页
/// - 切换「仅竖屏」后清空起始页，从第 1 页重新拉取
/// </summary>
public sealed class FeedViewModel : INotifyPropertyChanged
{
    private readonly AppServices _services;
    private readonly string _listName;
    private readonly string _fallbackListId;

    private CancellationTokenSource? _cts;
    private string _listId;
    private string? _after;
    private int _generation;
    private bool _didLoad;
    private bool _isFetchingMore;

    public ObservableCollection<PhotoItem> Photos { get; } = new();

    public bool PortraitOnly { get; private set; }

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

    public FeedViewModel(AppServices services, string listName, string fallbackListId, bool portraitOnly)
    {
        _services = services;
        _listName = listName;
        _fallbackListId = fallbackListId;
        _listId = fallbackListId;
        PortraitOnly = portraitOnly;
    }

    public async Task LoadIfNeededAsync()
    {
        if (_didLoad) return;
        _didLoad = true;
        string? saved = _services.Settings.Value.StartCursor;
        await FetchAsync(string.IsNullOrEmpty(saved) ? null : saved).ConfigureAwait(true);
    }

    /// <summary>切换「仅竖屏」后重新拉取当前栏目（筛选变了，页码重新从第一页开始）</summary>
    public async Task SetPortraitOnlyAsync(bool value)
    {
        if (PortraitOnly == value) return;
        PortraitOnly = value;
        _didLoad = true;
        _services.Settings.Update(s => s.StartCursor = null);
        await FetchAsync(null).ConfigureAwait(true);
    }

    /// <summary>刷新：随机挑一页，换一批壁纸</summary>
    public async Task RefreshAsync()
    {
        _didLoad = true;
        int page = Random.Shared.Next(1, 25);
        string? current = _services.Settings.Value.StartCursor;
        if (page > 1 && string.Equals(current, page.ToString(), StringComparison.Ordinal))
        {
            page = Random.Shared.Next(1, 25);
        }
        await FetchAsync(page <= 1 ? null : page.ToString()).ConfigureAwait(true);
    }

    /// <summary>错误态重试：按当前游标重新拉取</summary>
    public async Task RetryAsync()
    {
        _didLoad = true;
        string? saved = _services.Settings.Value.StartCursor;
        await FetchAsync(string.IsNullOrEmpty(saved) ? null : saved).ConfigureAwait(true);
    }

    private async Task FetchAsync(string? cursor)
    {
        int generation = ++_generation;
        _cts?.Cancel();
        _cts?.Dispose();
        var cts = new CancellationTokenSource();
        _cts = cts;
        IsLoading = true;
        ErrorMessage = null;
        IsLoadingMore = false;
        _isFetchingMore = false;

        try
        {
            string? resolved = await _services.Api.ListIdAsync(_listName, cts.Token).ConfigureAwait(true);
            if (!string.IsNullOrEmpty(resolved)) _listId = resolved!;

            var page = await _services.Api.PhotosAsync(_listId, cursor, PortraitOnly, cts.Token).ConfigureAwait(true);
            if (generation != _generation) return;

            if (page.Entries.Count == 0 && cursor != null)
            {
                // 随机页超出范围：退回第一页
                var first = await _services.Api.PhotosAsync(_listId, null, PortraitOnly, cts.Token).ConfigureAwait(true);
                if (generation != _generation) return;
                Apply(first.Entries, first.After);
                _services.Settings.Update(s => s.StartCursor = null);
            }
            else
            {
                Apply(page.Entries, page.After);
                // 记住这一批是从哪一页拉到的，下次打开直接回到同一批
                string? saveCursor = string.IsNullOrEmpty(cursor) ? null : cursor;
                if (_services.Settings.Value.StartCursor != saveCursor)
                {
                    _services.Settings.Update(s => s.StartCursor = saveCursor);
                }
            }
        }
        catch (OperationCanceledException)
        {
            if (generation != _generation) return;
        }
        catch (Exception ex)
        {
            if (generation != _generation) return;
            ErrorMessage = ex.Message;
            _didLoad = false;
            if (Photos.Count > 0)
            {
                ToastRequested?.Invoke("刷新失败：" + ex.Message);
            }
        }
        finally
        {
            if (generation == _generation) IsLoading = false;
        }
    }

    private void Apply(List<PaperPhoto> entries, string? after)
    {
        Photos.Clear();
        foreach (var photo in entries)
        {
            Photos.Add(new PhotoItem(photo) { IsFavorite = _services.Library.IsFavorite(photo.Id) });
        }
        _after = after;
        OnPropertyChanged(nameof(HasPhotos));
        OnPropertyChanged(nameof(ShowFullLoading));
        OnPropertyChanged(nameof(ShowError));
    }

    /// <summary>滚动位置接近底部时调用：自动加载下一页</summary>
    public void LoadMoreOnScroll(double verticalOffset, double viewportHeight, double extentHeight)
    {
        if (extentHeight <= 0) return;
        if (verticalOffset + viewportHeight < extentHeight - 700) return;
        if (_isFetchingMore || IsLoading) return;
        if (string.IsNullOrEmpty(_after) || Photos.Count == 0) return;
        _ = LoadMoreAsync();
    }

    private async Task LoadMoreAsync()
    {
        if (_isFetchingMore) return;
        _isFetchingMore = true;
        IsLoadingMore = true;
        int generation = _generation;
        string? cursor = _after;
        try
        {
            var page = await _services.Api.PhotosAsync(_listId, cursor, PortraitOnly).ConfigureAwait(true);
            if (generation != _generation) return;
            var existing = new HashSet<string>(Photos.Select(p => p.Id));
            int added = 0;
            foreach (var photo in page.Entries)
            {
                if (existing.Add(photo.Id))
                {
                    Photos.Add(new PhotoItem(photo) { IsFavorite = _services.Library.IsFavorite(photo.Id) });
                    added++;
                }
            }
            if (added > 0)
            {
                OnPropertyChanged(nameof(HasPhotos));
                // 没有新内容或游标没前进时停止翻页，避免反复请求
                _after = page.After == cursor ? null : page.After;
            }
            else
            {
                _after = null;
            }
        }
        catch (OperationCanceledException)
        {
        }
        catch
        {
            // 加载更多失败不打断浏览，下次滚动到底部会再试
        }
        finally
        {
            _isFetchingMore = false;
            if (generation == _generation) IsLoadingMore = false;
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
