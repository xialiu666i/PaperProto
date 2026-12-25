using System;
using System.Diagnostics;
using System.IO;
using System.Net.Http;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Media.Imaging;
using PaperProto.Windows.Models;

namespace PaperProto.Windows.Services;

/// <summary>
/// 位图只由可见卡片持有，压缩文件使用磁盘缓存（%LOCALAPPDATA%\PaperProto\thumbs\）。
/// 网格缩略图（thumb）与详情预览图（small）会写入磁盘缓存；原图由 WallpaperService 写入 wallpapers\。
/// </summary>
public sealed class ImageLoader
{
    private readonly HttpClient _http;
    // 同一路径总在同一队列，避免卡片与详情同时写入缓存。快速滚动时最多四张并行解码。
    private readonly SemaphoreSlim[] _queues = { new(1), new(1), new(1), new(1) };

    public ImageLoader()
    {
        var handler = new HttpClientHandler { AutomaticDecompression = System.Net.DecompressionMethods.All };
        _http = new HttpClient(handler) { Timeout = Timeout.InfiniteTimeSpan };
        _http.DefaultRequestHeaders.UserAgent.ParseAdd("Lanyu-Windows/0.1");
    }

    // MARK: - 图片加载

    public Task<BitmapSource?> GetThumbAsync(PaperPhoto photo, int width, int height, CancellationToken ct) =>
        Task.Run(() => LoadAsync(AppPaths.ThumbPath(photo.Id), photo.ThumbUrl, width, height, true, ct), ct);

    public Task<BitmapSource?> GetSmallAsync(PaperPhoto photo, CancellationToken ct)
    {
        string path = photo.PreviewUrl == photo.ThumbUrl ? AppPaths.ThumbPath(photo.Id) : AppPaths.SmallPath(photo.Id);
        return Task.Run(() => LoadAsync(path, photo.PreviewUrl, 1400, 1000, false, ct), ct);
    }

    private async Task<BitmapSource?> LoadAsync(string path, string? url, int width, int height, bool fill, CancellationToken ct)
    {
        var queue = _queues[(uint)path.GetHashCode() % _queues.Length];
        await queue.WaitAsync(ct).ConfigureAwait(false);
        try
        {
            // 命中缓存时同样在工作线程检查文件和解码，避免慢磁盘阻塞滚动。
            if (File.Exists(path))
            {
                var cached = DecodeFile(path, width, height, fill);
                if (cached != null) return cached;
                ct.ThrowIfCancellationRequested();
                Trace.WriteLine("[岚屿] 缩略图缓存解码失败，重新下载");
            }
            if (string.IsNullOrWhiteSpace(url)) return null;
            Directory.CreateDirectory(Path.GetDirectoryName(path)!);
            string tmp = path + ".part";
            try
            {
                await DownloadFileAsync(url, tmp, ct, 45).ConfigureAwait(false);
                ct.ThrowIfCancellationRequested();
                var image = DecodeFile(tmp, width, height, fill);
                if (image != null) File.Move(tmp, path, overwrite: true);
                return image;
            }
            finally
            {
                File.Delete(tmp);
            }
        }
        catch (OperationCanceledException) when (ct.IsCancellationRequested) { throw; }
        catch (Exception ex)
        {
            Trace.WriteLine($"[岚屿] 预览加载失败：{ex.Message}");
            return null;
        }
        finally
        {
            queue.Release();
        }
    }

    /// <summary>压缩图流式落盘，避免原图及副本同时占用托管大对象堆。</summary>
    public async Task DownloadFileAsync(string url, string path, CancellationToken ct, int timeoutSeconds)
    {
        using var timeout = CancellationTokenSource.CreateLinkedTokenSource(ct);
        timeout.CancelAfter(TimeSpan.FromSeconds(timeoutSeconds));
        using var request = new HttpRequestMessage(HttpMethod.Get, url);
        try
        {
            using var response = await _http.SendAsync(request, HttpCompletionOption.ResponseHeadersRead, timeout.Token).ConfigureAwait(false);
            if (!response.IsSuccessStatusCode)
                throw new WallpaperException($"图片下载失败（HTTP {(int)response.StatusCode}）");
            await using var file = new FileStream(path, FileMode.Create, FileAccess.Write, FileShare.None, 81920, true);
            await response.Content.CopyToAsync(file, timeout.Token).ConfigureAwait(false);
            if (file.Length == 0) throw new WallpaperException("图片下载失败：内容为空");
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

    public static Task<BitmapSource?> DecodeFileAsync(string path, int width, int height, CancellationToken ct)
    {
        return Task.Run(() => DecodeFile(path, width, height), ct);
    }

    public static BitmapSource? DecodeFile(string path, int width, int height, bool fill = false)
    {
        try
        {
            // 不向 WIC 暴露文件句柄，避免位图存活期间内存映射阻止清理、覆盖或迁移缓存。
            using var stream = new BufferedStream(File.OpenRead(path));
            // 按文件实际尺寸缩放，CDN 缩略图的比例可能与原图不同。
            var frame = BitmapFrame.Create(stream, BitmapCreateOptions.DelayCreation, BitmapCacheOption.None);
            int decodeWidth = GalleryCore.DecodeWidth(frame.PixelWidth, frame.PixelHeight, width, height, fill);
            if (decodeWidth <= 0) return null;
            stream.Position = 0;
            var bitmap = new BitmapImage();
            bitmap.BeginInit();
            bitmap.CacheOption = BitmapCacheOption.OnLoad;
            bitmap.DecodePixelWidth = decodeWidth;
            bitmap.StreamSource = stream;
            bitmap.EndInit();
            bitmap.Freeze();
            return bitmap;
        }
        catch (Exception ex)
        {
            Trace.WriteLine($"[岚屿] 图片解码失败：{ex.Message}");
            return null;
        }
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

    /// <summary>清空磁盘图片缓存（不影响收藏）</summary>
    public void ClearCaches()
    {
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
