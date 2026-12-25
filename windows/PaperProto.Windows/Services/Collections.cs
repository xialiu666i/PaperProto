using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using System.Net;
using System.Net.Http;
using System.Net.Http.Headers;
using System.Net.Http.Json;
using System.Text.Json;
using System.Text.Json.Serialization;
using System.Text.RegularExpressions;
using System.Threading;
using System.Threading.Tasks;
using PaperProto.Windows.Models;

namespace PaperProto.Windows.Services;

public sealed partial class WallpaperApi
{
    // 精选集只包含经过实测的官方链接和图片元数据，两端共享同一份文件。
    private static readonly Lazy<Dictionary<string, List<PaperPhoto>>> Curated = new(() =>
    {
        using var stream = typeof(WallpaperApi).Assembly.GetManifestResourceStream("gallery.json");
        if (stream == null) throw new WallpaperException("安装包缺少精选图库");
        return JsonSerializer.Deserialize<Dictionary<string, List<PaperPhoto>>>(stream, JsonUtil.CompactOptions) ?? new();
    });

    private async Task<PhotoPage> CollectionsAsync(string source, GalleryFilter filter, string orientation,
        int page, bool random, CancellationToken ct, double screenAspect)
    {
        ct.ThrowIfCancellationRequested();
        bool Matches(PaperPhoto p) => p.Matches(orientation, screenAspect) && (!filter.HighResolution || p.ResolutionLabel != null);
        if (source is "met" or "eso")
        {
            var pool = Curated.Value[source].Where(Matches).ToList();
            if (random) return new PhotoPage(pool, null);
            int offset = (page - 1) * 16;
            return new PhotoPage(pool.Skip(offset).Take(16).ToList(), offset + 16 < pool.Count ? page + 1 : null);
        }

        if (random) page = Random.Shared.Next(1, 5);
        var result = source == "commons"
            ? await CommonsAsync(page, filter.Latest, ct).ConfigureAwait(false)
            : await NasaAsync(page, ct).ConfigureAwait(false);
        result.Entries.RemoveAll(p => !Matches(p));
        Trace.WriteLine($"[岚屿] {source} 第 {page} 页，匹配 {result.Entries.Count}");
        return result;
    }

    private sealed record WikiField(string Value);
    private sealed record WikiImage(int Width, int Height, long Size, string Mime, string Url, string ThumbUrl,
        string DescriptionUrl, Dictionary<string, WikiField>? ExtMetadata);
    private sealed record WikiFile(long PageId, string Title, WikiImage[]? ImageInfo);
    private sealed record WikiQuery(WikiFile[] Pages);
    private sealed record WikiResult(WikiQuery? Query, JsonElement? Continue);

    private async Task<PhotoPage> CommonsAsync(int page, bool latest, CancellationToken ct)
    {
        string url = "https://commons.wikimedia.org/w/api.php?action=query&generator=search" +
            "&gsrsearch=filetype%3Abitmap%20incategory%3A%22Featured_pictures_of_landscapes%22" +
            $"&gsrnamespace=6&gsrlimit=40&gsroffset={(page - 1) * 40}" +
            "&prop=imageinfo&iiprop=size%7Curl%7Cextmetadata%7Cmime&iiurlwidth=500" +
            "&iiextmetadatafilter=Artist%7CLicenseShortName&format=json&formatversion=2";
        if (latest) url += "&gsrsort=create_timestamp_desc";
        using var request = new HttpRequestMessage(HttpMethod.Get, url);
        request.Headers.UserAgent.ParseAdd("Lanyu/0.1 (+https://github.com/xialiu666i/PaperProto)");
        using var response = await _http.SendAsync(request, ct).ConfigureAwait(false);
        response.EnsureSuccessStatusCode();
        var result = await response.Content.ReadFromJsonAsync<WikiResult>(JsonUtil.CompactOptions, ct).ConfigureAwait(false);
        var entries = new List<PaperPhoto>();
        foreach (var file in result?.Query?.Pages ?? Array.Empty<WikiFile>())
        {
            var image = file.ImageInfo?.FirstOrDefault();
            if (image == null || image.Mime is not ("image/jpeg" or "image/png") ||
                image.Size > 32_000_000 || (long)image.Width * image.Height > 60_000_000 ||
                string.IsNullOrEmpty(image.ThumbUrl) || image.ExtMetadata == null ||
                !image.ExtMetadata.TryGetValue("LicenseShortName", out var license)) continue;

            string artist = image.ExtMetadata.GetValueOrDefault("Artist")?.Value ?? "Wikimedia Commons";
            artist = WebUtility.HtmlDecode(Regex.Replace(artist, "<[^>]+>", "")).Trim();
            entries.Add(new PaperPhoto
            {
                Id = $"wiki-{file.PageId}", Width = image.Width, Height = image.Height,
                Heading = file.Title.Replace("File:", ""), Creator = $"{artist} · {license.Value}",
                Link = image.DescriptionUrl, Urls = new PhotoURLs { Thumb = image.ThumbUrl, Full = image.Url },
            });
        }
        return new PhotoPage(entries, result?.Continue != null ? page + 1 : null);
    }

    private sealed record NasaInfo([property: JsonPropertyName("nasa_id")] string Id, string Title, string? Center,
        [property: JsonPropertyName("secondary_creator")] string? Creator);
    private sealed record Asset(string Href, int? Width, int? Height, long? Size);
    private sealed record NasaFile(NasaInfo[] Data, Asset[]? Links);
    private sealed record NasaMeta([property: JsonPropertyName("total_hits")] int Total);
    private sealed record NasaCollection(NasaFile[] Items, NasaMeta Metadata);
    private sealed record NasaResult(NasaCollection Collection);

    private async Task<PhotoPage> NasaAsync(int page, CancellationToken ct)
    {
        string url = $"https://images-api.nasa.gov/search?q=nebula&media_type=image&page={page}&page_size=80";
        var result = await _http.GetFromJsonAsync<NasaResult>(url, JsonUtil.CompactOptions, ct).ConfigureAwait(false);
        var entries = new List<PaperPhoto>();
        foreach (var file in result!.Collection.Items)
        {
            var info = file.Data.FirstOrDefault();
            if (info == null || file.Links == null) continue;
            // 一条记录会同时提供 TIFF 和多档 JPEG，取可显示文件的实测像素用于复筛。
            var assets = file.Links.Where(x => x.Width > 0 && x.Height > 0 &&
                (long?)x.Width * x.Height <= 42_000_000 && (x.Size ?? 0) <= 30_000_000 &&
                x.Href.StartsWith("https://", StringComparison.Ordinal) &&
                Regex.IsMatch(x.Href, @"\.(jpe?g|png)$", RegexOptions.IgnoreCase)).ToList();
            var full = assets.MaxBy(x => x.Width);
            if (full == null || (full.Width < 1500 && full.Height < 1500)) continue;
            var small = assets.FirstOrDefault(x => x.Href.Contains("~small.")) ?? assets[0];
            entries.Add(new PaperPhoto
            {
                Id = "nasa-" + info.Id, Width = full.Width, Height = full.Height,
                Heading = info.Title, Creator = info.Creator ?? "NASA / " + info.Center,
                Link = "https://images.nasa.gov/details/" + info.Id,
                Urls = new PhotoURLs { Thumb = small.Href, Full = full.Href },
            });
        }
        return new PhotoPage(entries, page * 80 < result.Collection.Metadata.Total ? page + 1 : null);
    }

    private DateTime _lastCheck;
    private string[] _available = Array.Empty<string>();

    public async Task<string[]> CheckSourcesAsync(bool force)
    {
        if (!force && DateTime.UtcNow - _lastCheck < TimeSpan.FromMinutes(10)) return _available;
        var probes = GalleryFilter.Sources.Keys.Select(async source =>
        {
            // 不套用用户的筛选，避免缺少超宽图或竖图时误判图库离线。
            using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(16));
            try
            {
                var page = await LoadAvailableAsync(source, new GalleryFilter(), "any", 1, false, timeout.Token, 0);
                foreach (var item in page?.Entries.Take(2) ?? Enumerable.Empty<PaperPhoto>())
                {
                    var images = await Task.WhenAll(IsImageAsync(item.ThumbUrl, timeout.Token), IsImageAsync(item.FullUrl, timeout.Token));
                    if (images.All(valid => valid)) return source;
                }
            }
            catch (OperationCanceledException) { }
            Trace.WriteLine($"[岚屿] 本轮隐藏不可用图库 {source}");
            return null;
        });
        var results = await Task.WhenAll(probes);
        _available = results.OfType<string>().ToArray();
        _lastCheck = DateTime.UtcNow;
        return _available;
    }

    private async Task<bool> IsImageAsync(string? address, CancellationToken ct)
    {
        if (string.IsNullOrEmpty(address)) return false;
        try
        {
            using var request = new HttpRequestMessage(HttpMethod.Get, address);
            request.Headers.Range = new RangeHeaderValue(0, 511);
            using var response = await _http.SendAsync(request, HttpCompletionOption.ResponseHeadersRead, ct).ConfigureAwait(false);
            if (!response.IsSuccessStatusCode) return false;
            using var stream = await response.Content.ReadAsStreamAsync(ct).ConfigureAwait(false);
            byte[] bytes = new byte[12];
            await stream.ReadExactlyAsync(bytes, ct).ConfigureAwait(false);
            return bytes is [0xFF, 0xD8, 0xFF, ..] or [0x89, 0x50, 0x4E, 0x47, ..]
                || (bytes.AsSpan(0, 4).SequenceEqual("RIFF"u8) && bytes.AsSpan(8).SequenceEqual("WEBP"u8));
        }
        catch (Exception ex) when (ex is HttpRequestException or System.IO.IOException or OperationCanceledException)
        {
            return false;
        }
    }
}
