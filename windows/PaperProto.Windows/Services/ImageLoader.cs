using System;
using System.Collections.Concurrent;
using System.IO;
using System.Net.Http;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Media.Imaging;
using PaperProto.Windows.Models;

namespace PaperProto.Windows.Services;

/// <summary>
/// 轻量图片加载器：内存缓存 + 磁盘缓存（%LOCALAPPDATA%\PaperProto\thumbs\）。
/// 网格缩略图（thumb）与详情预览图（small）会写入磁盘缓存；原图由 WallpaperService 写入 wallpapers\。
/// </summary>
public sealed class ImageLoader
{
    private readonly HttpClient _http;
    private readonly ConcurrentDictionary<string, BitmapSource> _memory = new();
    private readonly ConcurrentDictionary<string, Task<BitmapSource?>> _inflight = new();

    public ImageLoader()
    {
        var handler = new HttpClientHandler { AutomaticDecompression = System.Net.DecompressionMethods.All };
        _http = new HttpClient(handler) { Timeout = Timeout.InfiniteTimeSpan };
        _http.DefaultRequestHeaders.UserAgent.ParseAdd("Lanyu-Windows/0.1");
    }

    // MARK: - 图片加载

    /// <summary>网格缩略图（约 5–40 KB）</summary>
    public Task<BitmapSource?> GetThumbAsync(PaperPhoto photo, CancellationToken ct = default)
    {
        return LoadAsync("thumb:" + photo.Id, AppPaths.ThumbPath(photo.Id), photo.ThumbUrl, 720, ct);
    }

    /// <summary>详情预览图（small，先显示，随后由原图替换）</summary>
    public Task<BitmapSource?> GetSmallAsync(PaperPhoto photo, CancellationToken ct = default)
    {
        // 新图库的预览与缩略图共用同一文件，复用已解码的卡片图片。
        if (photo.PreviewUrl == photo.ThumbUrl) return GetThumbAsync(photo, ct);
        return LoadAsync("small:" + photo.Id, AppPaths.SmallPath(photo.Id), photo.PreviewUrl, 1400, ct);
    }

    private Task<BitmapSource?> LoadAsync(string key, string filePath, string? url, int decodeWidth, CancellationToken ct)
    {
        if (_memory.TryGetValue(key, out var cached)) return Task.FromResult<BitmapSource?>(cached);
        // 同一个 key 的并发请求合并成一次下载/解码
        return _inflight.GetOrAdd(key, _ => LoadCoreAsync(key, filePath, url, decodeWidth));
    }

    private async Task<BitmapSource?> LoadCoreAsync(string key, string filePath, string? url, int decodeWidth)
    {
        try
        {
            // 1. 磁盘缓存
            if (File.Exists(filePath))
            {
                try
                {
                    byte[] cachedBytes = await File.ReadAllBytesAsync(filePath).ConfigureAwait(false);
                    var cachedBitmap = Decode(cachedBytes, decodeWidth);
                    if (cachedBitmap != null)
                    {
                        PutMemory(key, cachedBitmap);
                        return cachedBitmap;
                    }
                }
                catch { /* 缓存损坏，删除后重新下载 */ }
                try { File.Delete(filePath); } catch { }
            }

            if (string.IsNullOrWhiteSpace(url)) return null;

            // 2. 下载
            byte[] data;
            try
            {
                data = await DownloadBytesAsync(url!, CancellationToken.None, timeoutSeconds: 45).ConfigureAwait(false);
            }
            catch
            {
                return null;
            }
            if (data.Length == 0) return null;

            var bitmap = Decode(data, decodeWidth);
            if (bitmap == null) return null;
            PutMemory(key, bitmap);

            // 3. 写磁盘缓存（失败不影响显示）
            try
            {
                Directory.CreateDirectory(Path.GetDirectoryName(filePath)!);
                string tmp = filePath + ".part";
                await File.WriteAllBytesAsync(tmp, data).ConfigureAwait(false);
                File.Move(tmp, filePath, overwrite: true);
            }
            catch { }
            return bitmap;
        }
        catch
        {
            return null;
        }
        finally
        {
            _inflight.TryRemove(key, out _);
        }
    }

    private void PutMemory(string key, BitmapSource bitmap)
    {
        if (_memory.Count > 700) _memory.Clear();
        _memory[key] = bitmap;
    }

    /// <summary>下载原始字节（不降采样）</summary>
    public async Task<byte[]> DownloadBytesAsync(string url, CancellationToken ct = default, int timeoutSeconds = 90)
    {
        using var timeout = CancellationTokenSource.CreateLinkedTokenSource(ct);
        timeout.CancelAfter(TimeSpan.FromSeconds(timeoutSeconds));
        using var request = new HttpRequestMessage(HttpMethod.Get, url);
        try
        {
            using var response = await _http.SendAsync(request, HttpCompletionOption.ResponseHeadersRead, timeout.Token).ConfigureAwait(false);
            if (!response.IsSuccessStatusCode)
                throw new WallpaperException($"图片下载失败（HTTP {(int)response.StatusCode}）");
            return await response.Content.ReadAsByteArrayAsync(timeout.Token).ConfigureAwait(false);
        }
        catch (OperationCanceledException) when (!ct.IsCancellationRequested)
        {
            throw new WallpaperException("图片下载超时");
        }
        catch (HttpRequestException ex)
        {
            throw new WallpaperException("图片下载失败：" + ex.Message);
        }
    }

    // MARK: - 解码

    /// <summary>把图片字节解码成冻结的 BitmapSource（可在后台线程调用）；decodeWidth 为降采样后的宽度</summary>
    public static BitmapSource? Decode(byte[] data, int decodeWidth)
    {
        if (data == null || data.Length == 0) return null;
        try
        {
            using var stream = new MemoryStream(data);
            var bitmap = new BitmapImage();
            bitmap.BeginInit();
            bitmap.CacheOption = BitmapCacheOption.OnLoad;
            if (decodeWidth > 0) bitmap.DecodePixelWidth = decodeWidth;
            bitmap.StreamSource = stream;
            bitmap.EndInit();
            bitmap.Freeze();
            return bitmap;
        }
        catch
        {
            return null;
        }
    }

    /// <summary>读取并解码本地图片文件</summary>
    public static Task<BitmapSource?> DecodeFileAsync(string path, int decodeWidth)
    {
        return Task.Run<BitmapSource?>(() =>
        {
            try
            {
                if (!File.Exists(path)) return null;
                byte[] bytes = File.ReadAllBytes(path);
                return Decode(bytes, decodeWidth);
            }
            catch
            {
                return null;
            }
        });
    }

    // MARK: - 缓存管理

    /// <summary>磁盘图片缓存（缩略图 + 原图）占用的字节数</summary>
    public static long GetCacheSize()
    {
        long total = 0;
        foreach (string dir in new[] { AppPaths.WallpapersDir, AppPaths.ThumbsDir })
        {
            try
            {
                if (!Directory.Exists(dir)) continue;
                foreach (string file in Directory.EnumerateFiles(dir))
                {
                    try { total += new FileInfo(file).Length; } catch { }
                }
            }
            catch { }
        }
        return total;
    }

    /// <summary>清空内存与磁盘图片缓存（不影响收藏）</summary>
    public void ClearCaches()
    {
        _memory.Clear();
        foreach (string dir in new[] { AppPaths.WallpapersDir, AppPaths.ThumbsDir })
        {
            try
            {
                if (!Directory.Exists(dir)) continue;
                foreach (string file in Directory.EnumerateFiles(dir))
                {
                    try { File.Delete(file); } catch { }
                }
            }
            catch { }
        }
        try
        {
            Directory.CreateDirectory(AppPaths.WallpapersDir);
            Directory.CreateDirectory(AppPaths.ThumbsDir);
        }
        catch { }
    }

    public static string FormatBytes(long bytes)
    {
        string[] units = { "B", "KB", "MB", "GB" };
        double value = bytes;
        int unit = 0;
        while (value >= 1024 && unit < units.Length - 1)
        {
            value /= 1024;
            unit++;
        }
        return unit == 0 ? $"{bytes} B" : $"{value:0.#} {units[unit]}";
    }
}
