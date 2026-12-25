using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using PaperProto.Windows.Models;

namespace PaperProto.Windows.Services;

/// <summary>发现页随机预览、托盘和定时轮换共用同一套筛选。</summary>
public sealed class RandomPicker
{
    private readonly WallpaperApi _api;
    private readonly LibraryService _library;

    public RandomPicker(WallpaperApi api, LibraryService library)
    {
        _api = api;
        _library = library;
    }

    public async Task<PaperPhoto?> PickAsync(GalleryFilter filter, string orientation, bool useFavorites, CancellationToken ct = default,
        IReadOnlyList<string>? history = null, double screenAspect = 0)
    {
        ct.ThrowIfCancellationRequested();
        if (!useFavorites)
        {
            try
            {
                var page = await _api.PhotosAsync(filter, orientation, 1, true, ct, screenAspect).ConfigureAwait(false);
                if (page.Entries.Count == 0 && filter.ActiveSources.SequenceEqual(new[] { "photography" }))
                    page = await _api.PhotosAsync(filter, orientation, Random.Shared.Next(1, 9), false, ct, screenAspect).ConfigureAwait(false);
                if (page.Entries.Count > 0) return Choose(page.Entries, history);
                return null;
            }
            catch (WallpaperException ex) when (filter.Topic.Length == 0)
            {
                Trace.WriteLine($"[岚屿] 在线随机失败，查找符合 {orientation} 的收藏：{ex.Message}");
                var fallback = PickFromFavorites(filter, orientation, screenAspect, history, onlineFallback: true);
                if (fallback != null) return fallback;
                throw;
            }
        }
        return PickFromFavorites(filter, orientation, screenAspect, history);
    }

    private PaperPhoto? PickFromFavorites(GalleryFilter filter, string orientation, double screenAspect, IReadOnlyList<string>? history, bool onlineFallback = false)
    {
        var sources = filter.ActiveSources;
        var matches = _library.Snapshot().Where(p => (!onlineFallback || sources.Contains(p.Source))
            && p.Matches(orientation, screenAspect)
            && (!filter.HighResolution || p.ResolutionLabel != null)).ToList();
        return matches.Count > 0 ? Choose(matches, history) : null;
    }

    private static PaperPhoto Choose(List<PaperPhoto> matches, IReadOnlyList<string>? history)
    {
        // 一批候选内优先选未使用过的图。小收藏库循环时只放宽历史限制，始终保持屏幕比例。
        if (history is { Count: > 0 })
        {
            var fresh = matches.Where(p => !history.Contains(p.Id)).ToList();
            if (fresh.Count > 0) matches = fresh;
            else if (matches.Count > 1) matches.RemoveAll(p => p.Id == history[0]);
        }
        return matches[Random.Shared.Next(matches.Count)];
    }

    public static string EmptyMessage(string orientation, bool favorites)
    {
        string source = favorites ? "我的收藏中" : "暂时";
        return orientation == "ultrawide"
            ? $"{source}没有匹配的超宽屏壁纸"
            : $"{source}没有符合筛选条件的壁纸";
    }
}
