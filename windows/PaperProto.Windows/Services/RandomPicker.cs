using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using PaperProto.Windows.Models;

namespace PaperProto.Windows.Services;

/// <summary>随机挑一张壁纸（首页「随机」按钮、托盘「立即换一张」与自动换壁纸共用）</summary>
public sealed class RandomPicker
{
    private readonly PaperApi _api;
    private readonly LibraryService _library;

    public RandomPicker(PaperApi api, LibraryService library)
    {
        _api = api;
        _library = library;
    }

    /// <param name="orientation">any / landscape / portrait</param>
    /// <param name="useFavorites">true 从「我的收藏」里挑，false 从在线栏目随机</param>
    public async Task<PaperPhoto?> PickAsync(string orientation, bool useFavorites, CancellationToken ct = default)
    {
        if (useFavorites)
        {
            return PickFromFavorites(orientation);
        }

        try
        {
            return await PickOnlineAsync(orientation, ct).ConfigureAwait(false);
        }
        catch (OperationCanceledException) when (ct.IsCancellationRequested)
        {
            throw;
        }
        catch
        {
            // 在线失败时退回收藏里随机一张（没有收藏则把原错误抛给调用方）
            var fallback = PickFromFavorites(orientation);
            if (fallback != null) return fallback;
            throw;
        }
    }

    private PaperPhoto? PickFromFavorites(string orientation)
    {
        var favorites = _library.Snapshot();
        if (favorites.Count == 0) return null;
        var filtered = Filter(favorites, orientation).ToList();
        var pool = filtered.Count > 0 ? filtered : favorites;
        return pool[Random.Shared.Next(pool.Count)];
    }

    private async Task<PaperPhoto?> PickOnlineAsync(string orientation, CancellationToken ct)
    {
        if (orientation == "portrait")
        {
            // 在线随机接口不支持按方向筛选：多取一批再挑竖屏的
            var batch = await _api.RandomPhotosAsync(12, ct).ConfigureAwait(false);
            var hit = batch.FirstOrDefault(p => p.IsPortrait);
            if (hit != null) return hit;
            // 一批里没有竖屏的，退回「竖屏」栏目随机取一张
            string listId = await _api.ListIdAsync(PaperLists.PortraitName, ct).ConfigureAwait(false) ?? PaperLists.Portrait;
            var page = await _api.PhotosAsync(listId, null, portraitOnly: true, ct).ConfigureAwait(false);
            var pool = page.Entries.Where(p => p.IsPortrait).ToList();
            if (pool.Count == 0) pool = page.Entries;
            return pool.Count > 0 ? pool[Random.Shared.Next(pool.Count)] : null;
        }

        if (orientation == "landscape")
        {
            var batch = await _api.RandomPhotosAsync(12, ct).ConfigureAwait(false);
            var hit = batch.FirstOrDefault(p => p.IsLandscape);
            if (hit != null) return hit;
            // 一批里没有横屏的，从「发现」栏目里随机挑一张横图
            string listId = await _api.ListIdAsync(PaperLists.DiscoverName, ct).ConfigureAwait(false) ?? PaperLists.Discover;
            var page = await _api.PhotosAsync(listId, null, portraitOnly: false, ct).ConfigureAwait(false);
            var pool = page.Entries.Where(p => p.IsLandscape).ToList();
            if (pool.Count > 0) return pool[Random.Shared.Next(pool.Count)];
            return batch.FirstOrDefault();
        }

        var single = await _api.RandomPhotosAsync(1, ct).ConfigureAwait(false);
        return single.FirstOrDefault();
    }

    private static IEnumerable<PaperPhoto> Filter(IEnumerable<PaperPhoto> photos, string orientation)
    {
        return orientation switch
        {
            "portrait" => photos.Where(p => p.IsPortrait),
            "landscape" => photos.Where(p => p.IsLandscape),
            _ => photos,
        };
    }
}
