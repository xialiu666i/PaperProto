using System;
using System.Collections.Generic;
using System.Linq;
using System.Net.Http;
using System.Text;
using System.Text.Json;
using System.Text.Json.Serialization;
using System.Threading;
using System.Threading.Tasks;
using PaperProto.Windows.Models;

namespace PaperProto.Windows.Services;

public sealed class PaperApiException : Exception
{
    public PaperApiException(string message) : base(message) { }
}

/// <summary>
/// 与 macOS 版 pap.er 相同的数据接口（GraphQL，主/备双线路）。
/// 原型阶段直接复用其公开的只读查询；正式发布需替换为自有内容源。
/// </summary>
public sealed class PaperApi
{
    private static readonly string[] Endpoints =
    {
        "https://api.paperapp.net/graphql",
        "https://paper.nsns.in/graphql",
    };

    private const string PhotoFields = @"
      id
      type
      color
      blurHash
      creator
      urls { full raw thumb small wp }
      width
      height
      link
      linkable
      heading";

    private const string PhotosQuery = @"
    query Photos($after: String, $listId: ID, $filters: PhotosFiltersInput) {
      photos(after: $after, listId: $listId, filters: $filters) {
        after
        before
        listId
        entries {" + PhotoFields + @"
        }
      }
    }";

    private const string RandomQuery = @"
    query RandomPhotos($count: Int) {
      randomPhotos(count: $count) {" + PhotoFields + @"
      }
    }";

    private const string ListsQuery = "query Lists { lists { id name type link position description } }";

    private readonly HttpClient _http;
    private readonly string _listsCachePath;
    private List<PaperList>? _cachedLists;

    public PaperApi(string listsCachePath)
    {
        _listsCachePath = listsCachePath;
        var handler = new HttpClientHandler { AutomaticDecompression = System.Net.DecompressionMethods.All };
        _http = new HttpClient(handler) { Timeout = Timeout.InfiniteTimeSpan };
        _http.DefaultRequestHeaders.UserAgent.ParseAdd("PaperProto-Windows/0.1");
    }

    // MARK: - Queries

    public async Task<List<PaperList>> ListsAsync(CancellationToken ct = default)
    {
        if (_cachedLists != null) return _cachedLists;
        var data = await RequestAsync<ListsData>(ListsQuery, new Dictionary<string, object?>(), ct).ConfigureAwait(false);
        var lists = data.Lists ?? new List<PaperList>();
        _cachedLists = lists;
        try { JsonUtil.WriteFileAtomic(_listsCachePath, lists); } catch { /* 缓存写失败不影响使用 */ }
        return lists;
    }

    /// <summary>按栏目名解析栏目 ID（接口变动时也能跟着走）；失败时回退到本地缓存</summary>
    public async Task<string?> ListIdAsync(string name, CancellationToken ct = default)
    {
        try
        {
            var lists = await ListsAsync(ct).ConfigureAwait(false);
            return Match(name, lists);
        }
        catch (OperationCanceledException) when (ct.IsCancellationRequested)
        {
            throw;
        }
        catch
        {
            var cached = LoadCachedLists();
            return cached != null ? Match(name, cached) : null;
        }
    }

    private List<PaperList>? LoadCachedLists()
    {
        if (_cachedLists != null) return _cachedLists;
        var cached = JsonUtil.ReadFile<List<PaperList>>(_listsCachePath);
        if (cached != null) _cachedLists = cached;
        return cached;
    }

    private static string? Match(string name, List<PaperList> lists)
    {
        // 备用线路的栏目命名不同（Explore / Newest / Vertical），做一层别名映射
        string[] aliases = name.ToLowerInvariant() switch
        {
            "discover" => new[] { "discover", "explore" },
            "latest" => new[] { "latest", "newest" },
            "portrait" => new[] { "portrait", "vertical" },
            _ => new[] { name.ToLowerInvariant() },
        };
        foreach (var alias in aliases)
        {
            var hit = lists.FirstOrDefault(l => string.Equals(l.Name, alias, StringComparison.OrdinalIgnoreCase));
            if (hit != null && !string.IsNullOrEmpty(hit.Id)) return hit.Id;
        }
        return null;
    }

    public async Task<PhotoPage> PhotosAsync(string listId, string? after = null, bool portraitOnly = false, CancellationToken ct = default)
    {
        var variables = new Dictionary<string, object?> { ["listId"] = listId };
        if (!string.IsNullOrEmpty(after)) variables["after"] = after;
        if (portraitOnly) variables["filters"] = new Dictionary<string, string> { ["orien"] = "portrait" };
        var data = await RequestAsync<PhotosData>(PhotosQuery, variables, ct).ConfigureAwait(false);
        var page = data.Photos ?? new PhotoPage();
        page.Entries ??= new List<PaperPhoto>();
        page.Entries.RemoveAll(p => string.IsNullOrEmpty(p.Id));
        return page;
    }

    public async Task<List<PaperPhoto>> RandomPhotosAsync(int count = 1, CancellationToken ct = default)
    {
        var variables = new Dictionary<string, object?> { ["count"] = count };
        var data = await RequestAsync<RandomData>(RandomQuery, variables, ct).ConfigureAwait(false);
        var list = data.RandomPhotos ?? new List<PaperPhoto>();
        list.RemoveAll(p => string.IsNullOrEmpty(p.Id));
        return list;
    }

    // MARK: - Transport

    private sealed class Envelope<T> where T : class
    {
        public T? Data { get; set; }
        public List<GqlError>? Errors { get; set; }
    }

    private sealed class GqlError
    {
        public string? Message { get; set; }
    }

    private sealed class ListsData
    {
        public List<PaperList>? Lists { get; set; }
    }

    private sealed class PhotosData
    {
        public PhotoPage? Photos { get; set; }
    }

    private sealed class RandomData
    {
        public List<PaperPhoto>? RandomPhotos { get; set; }
    }

    /// <summary>依次尝试主服务器、备用服务器</summary>
    private async Task<T> RequestAsync<T>(string query, Dictionary<string, object?> variables, CancellationToken ct) where T : class
    {
        Exception? lastError = null;
        foreach (string endpoint in Endpoints)
        {
            ct.ThrowIfCancellationRequested();
            try
            {
                return await RequestEndpointAsync<T>(endpoint, query, variables, ct).ConfigureAwait(false);
            }
            catch (OperationCanceledException) when (ct.IsCancellationRequested)
            {
                throw;
            }
            catch (Exception ex)
            {
                lastError = ex;
            }
        }
        throw lastError ?? new PaperApiException("网络请求失败");
    }

    private async Task<T> RequestEndpointAsync<T>(string endpoint, string query, Dictionary<string, object?> variables, CancellationToken ct) where T : class
    {
        using var timeout = CancellationTokenSource.CreateLinkedTokenSource(ct);
        timeout.CancelAfter(TimeSpan.FromSeconds(20));

        string body = JsonSerializer.Serialize(new Dictionary<string, object?>
        {
            ["query"] = query,
            ["variables"] = variables,
        }, JsonUtil.CompactOptions);

        using var request = new HttpRequestMessage(HttpMethod.Post, endpoint)
        {
            Content = new StringContent(body, Encoding.UTF8, "application/json"),
        };

        HttpResponseMessage response;
        try
        {
            response = await _http.SendAsync(request, HttpCompletionOption.ResponseContentRead, timeout.Token).ConfigureAwait(false);
        }
        catch (OperationCanceledException) when (!ct.IsCancellationRequested)
        {
            throw new PaperApiException("网络请求超时");
        }
        catch (HttpRequestException ex)
        {
            throw new PaperApiException("网络连接失败：" + ex.Message);
        }

        using (response)
        {
            if (!response.IsSuccessStatusCode)
                throw new PaperApiException($"网络请求失败（HTTP {(int)response.StatusCode}）");

            string text;
            try
            {
                text = await response.Content.ReadAsStringAsync(timeout.Token).ConfigureAwait(false);
            }
            catch (OperationCanceledException) when (!ct.IsCancellationRequested)
            {
                throw new PaperApiException("网络请求超时");
            }

            Envelope<T>? envelope;
            try
            {
                envelope = JsonSerializer.Deserialize<Envelope<T>>(text, JsonUtil.CompactOptions);
            }
            catch
            {
                throw new PaperApiException("数据解析失败");
            }

            string? serverMessage = envelope?.Errors?.FirstOrDefault()?.Message;
            if (!string.IsNullOrEmpty(serverMessage))
                throw new PaperApiException(serverMessage!);
            if (envelope?.Data == null)
                throw new PaperApiException("数据解析失败");
            return envelope.Data;
        }
    }
}
