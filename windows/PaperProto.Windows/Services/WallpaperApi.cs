using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using System.Net;
using System.Net.Http;
using System.Net.Http.Json;
using System.Text.Json;
using System.Text.Json.Serialization;
using System.Threading;
using System.Threading.Tasks;
using PaperProto.Windows.Models;

namespace PaperProto.Windows.Services;

public sealed class WallpaperException : Exception
{
    public WallpaperException(string message) : base(message) { }
}

public sealed class WallpaperApi
{
    private readonly HttpClient _http = new(new HttpClientHandler { AutomaticDecompression = DecompressionMethods.All })
    {
        BaseAddress = new Uri("https://wallhaven.cc/api/v1/"),
        Timeout = TimeSpan.FromSeconds(20),
    };

    public WallpaperApi()
    {
        _http.DefaultRequestHeaders.UserAgent.ParseAdd("Lanyu-Windows/0.1");
    }

    private sealed record SearchResult(List<Wallpaper> Data, Pagination Meta);
    private sealed record Pagination([property: JsonPropertyName("last_page")] int LastPage);
    private sealed record Thumbnails(string? Original, string? Large);
    private sealed record Wallpaper(string Id, string Purity, string Path, string Url, Thumbnails Thumbs,
        List<string>? Colors, [property: JsonPropertyName("dimension_x")] int Width,
        [property: JsonPropertyName("dimension_y")] int Height);

    public async Task<PhotoPage> PhotosAsync(GalleryFilter filter, string orientation, int page, bool random,
        CancellationToken ct, double screenAspect = 0)
    {
        if (filter.Source == "photography")
            return await PhotographyAsync(filter, orientation, page, random, ct, screenAspect).ConfigureAwait(false);
        if (filter.Source == "wallhaven")
            return await WallhavenAsync(filter, orientation, page, random, ct, screenAspect).ConfigureAwait(false);

        // 综合模式并行取两页，单源失败时仍可浏览另一源。交错排列，避免每页前半段全来自一个图库。
        var photography = AvailableAsync(PhotographyAsync(filter, orientation, page, random, ct, screenAspect));
        var wallhaven = AvailableAsync(WallhavenAsync(filter, orientation, page, random, ct, screenAspect));
        var pages = await Task.WhenAll(photography, wallhaven).ConfigureAwait(false);
        ct.ThrowIfCancellationRequested();
        if (pages[0] == null && pages[1] == null) throw new WallpaperException("暂时无法连接图库，请检查网络后重试");
        var entries = new List<PaperPhoto>();
        for (int i = 0; i < Math.Max(pages[0]?.Entries.Count ?? 0, pages[1]?.Entries.Count ?? 0); i++)
        {
            foreach (var source in pages)
                if (source != null && i < source.Entries.Count) entries.Add(source.Entries[i]);
        }
        return new PhotoPage(entries, pages.Any(p => p?.NextPage != null) ? page + 1 : null);
    }

    private static async Task<PhotoPage?> AvailableAsync(Task<PhotoPage> request)
    {
        try { return await request.ConfigureAwait(false); }
        catch (WallpaperException ex)
        {
            Trace.WriteLine($"[岚屿] 综合图库单源不可用 {ex.Message}");
            return null;
        }
    }

    // 摄影库的两条线路有独立的栏目编号，切换线路时一起切换，保留旧照片 ID 以复用收藏和缓存。
    private static readonly (string Url, string Discover, string Latest)[] PhotographyEndpoints =
    {
        ("https://api.paperapp.net/graphql", "37cbb42f-c0e0-4a62-8232-9c1bbdc757fe", "f91f9660-4168-4ca0-91dd-690e170a8b49"),
        ("https://paper.nsns.in/graphql", "2244936390884196352", "2416408299759992832"),
    };

    private sealed record PhotographyPage(List<PaperPhoto> Entries, string? After);
    private sealed record PhotographyData(PhotographyPage? Photos, List<PaperPhoto>? RandomPhotos);
    private sealed record PhotographyResult(PhotographyData? Data);

    private async Task<PhotoPage> PhotographyAsync(GalleryFilter filter, string orientation, int page, bool random,
        CancellationToken ct, double screenAspect)
    {
        const string fields = "id type color creator width height heading link linkable urls { full raw thumb small wp }";
        const string listing = "query Photos($after: String, $listId: ID, $filters: PhotosFiltersInput) { " +
            "photos(after: $after, listId: $listId, filters: $filters) { after entries { " + fields + " } } }";
        const string shuffle = "query RandomPhotos($count: Int) { randomPhotos(count: $count) { " + fields + " } }";
        foreach (var endpoint in PhotographyEndpoints)
        {
            ct.ThrowIfCancellationRequested();
            var variables = new Dictionary<string, object>();
            if (random) variables["count"] = 24;
            else
            {
                variables["listId"] = filter.Latest ? endpoint.Latest : endpoint.Discover;
                if (page > 1) variables["after"] = page.ToString();
                if (orientation == "portrait") variables["filters"] = new { orien = "portrait" };
            }

            try
            {
                var request = new { query = random ? shuffle : listing, variables };
                using var response = await _http.PostAsJsonAsync(endpoint.Url, request, ct).ConfigureAwait(false);
                response.EnsureSuccessStatusCode();
                var result = await response.Content.ReadFromJsonAsync<PhotographyResult>(JsonUtil.CompactOptions, ct).ConfigureAwait(false);
                var source = random ? result?.Data?.RandomPhotos : result?.Data?.Photos?.Entries;
                if (source == null) throw new JsonException("摄影图库缺少图片列表");
                var matches = source.Where(p => !string.IsNullOrWhiteSpace(p.Id) && p.FullUrl != null
                    && p.Matches(orientation, screenAspect) && (!filter.HighResolution || p.ResolutionLabel != null)).ToList();
                Trace.WriteLine($"[岚屿] 摄影 {orientation} 第 {page} 页，匹配 {matches.Count}/{source.Count}");
                int? next = int.TryParse(result?.Data?.Photos?.After, out int after) && after > page ? after : null;
                return new PhotoPage(matches, next);
            }
            catch (Exception ex) when (!ct.IsCancellationRequested && ex is HttpRequestException or JsonException or OperationCanceledException)
            {
                Trace.WriteLine($"[岚屿] 摄影线路不可用 {ex.GetType().Name}");
            }
        }
        throw new WallpaperException("摄影图库暂时不可用，请稍后重试");
    }

    private async Task<PhotoPage> WallhavenAsync(GalleryFilter filter, string orientation, int page, bool random,
        CancellationToken ct, double screenAspect)
    {
        // 服务端对未知比例会返回全部图片。先请求具体比例，再以原图尺寸复核。
        string ratios = orientation switch
        {
            "ultrawide" when screenAspect >= PaperPhoto.UltraWideRatio => "&ratios=" + PaperPhoto.UltraWideFamily(screenAspect),
            "ultrawide" => "&ratios=21x9,32x9",
            "portrait" => "&ratios=portrait",
            "landscape" => "&ratios=landscape",
            _ => "",
        };
        string sort = random ? "random" : filter.Latest ? "date_added" : "favorites";
        string topic = filter.Topic switch
        {
            "" => "",
            "anime" => "&categories=010",
            _ => "&q=" + Uri.EscapeDataString(filter.Topic),
        };
        string query = $"search?purity=100&sorting={sort}{ratios}{topic}&page={page}";
        try
        {
            using var response = await _http.GetAsync(query, ct).ConfigureAwait(false);
            if (response.StatusCode == HttpStatusCode.TooManyRequests)
                throw new WallpaperException("图库请求过于频繁，请稍后重试");
            if (!response.IsSuccessStatusCode)
                throw new WallpaperException($"图库请求失败（HTTP {(int)response.StatusCode}）");

            var result = await response.Content.ReadFromJsonAsync<SearchResult>(JsonUtil.CompactOptions, ct).ConfigureAwait(false);
            if (result?.Data == null || result.Meta == null) throw new WallpaperException("图库数据不完整");

            var entries = result.Data
                .Where(item => item.Purity == "sfw" && !string.IsNullOrWhiteSpace(item.Id)
                    && !string.IsNullOrWhiteSpace(item.Path) && item.Width > 0 && item.Height > 0)
                .Select(ToPhoto)
                .Where(photo => photo.Matches(orientation, screenAspect) && (!filter.HighResolution || photo.ResolutionLabel != null))
                .ToList();
            Trace.WriteLine($"[岚屿] 图库 {orientation} {sort} 第 {page} 页，匹配 {entries.Count}/{result.Data.Count}");
            return new PhotoPage(entries, page < result.Meta.LastPage ? page + 1 : null);
        }
        catch (OperationCanceledException) when (!ct.IsCancellationRequested)
        {
            Trace.WriteLine($"[岚屿] 图库请求超时 {orientation} page={page}");
            throw new WallpaperException("图库请求超时，请检查网络后重试");
        }
        catch (HttpRequestException ex)
        {
            Trace.WriteLine($"[岚屿] 图库连接失败 {ex.Message}");
            throw new WallpaperException("无法连接在线图库，请检查网络后重试");
        }
        catch (JsonException ex)
        {
            Trace.WriteLine($"[岚屿] 图库响应解析失败 {ex.Message}");
            throw new WallpaperException("无法读取图库数据");
        }
    }

    private static PaperPhoto ToPhoto(Wallpaper item)
    {
        // large 是固定 16:9 裁切，original 保留全景构图。新 ID 加来源前缀以免覆盖旧收藏和缓存。
        string? thumb = item.Thumbs?.Original ?? item.Thumbs?.Large;
        return new PaperPhoto
        {
            Id = "wh-" + item.Id,
            Width = item.Width,
            Height = item.Height,
            Color = item.Colors?.FirstOrDefault(),
            Link = item.Url,
            Heading = $"Wallhaven · {item.Id}",
            Urls = new PhotoURLs { Full = item.Path, Thumb = thumb, Small = thumb },
        };
    }
}
