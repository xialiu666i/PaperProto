using System;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Net.Http;
using System.Security.Cryptography;
using System.Text.Json;
using System.Threading;
using System.Threading.Tasks;

namespace PaperProto.Windows.Services;

internal sealed record AppUpdate(Version Version, long Size, string Digest)
{
    private const string Releases = "https://github.com/xialiu666i/PaperProto/releases";
    public const string LatestPage = Releases + "/latest";
    public static readonly Version Current = new(typeof(AppUpdate).Assembly.GetName().Version!.ToString(3));
    private static readonly HttpClient Http = new() { Timeout = TimeSpan.FromSeconds(15) };

    // 单文件发布时 Location 为空。开发构建只打开发布页，避免覆盖 dotnet 宿主或多文件构建。
#pragma warning disable IL3000
    public static bool CanInstall => typeof(AppUpdate).Assembly.Location.Length == 0 && Environment.ProcessPath != null;
#pragma warning restore IL3000

    static AppUpdate()
    {
        Http.DefaultRequestHeaders.UserAgent.ParseAdd($"Lanyu-Windows/{Current}");
    }

    public static async Task<AppUpdate?> CheckAsync()
    {
        // 公开 API 可能因共享出口限流。随正式版上传的清单沿用 GitHub 字段和校验格式。
        try
        {
            return Parse(await Http.GetStringAsync("https://api.github.com/repos/xialiu666i/PaperProto/releases/latest"));
        }
        catch (Exception ex)
        {
            Trace.WriteLine($"[岚屿] 发布接口不可用，改读更新清单：{ex.Message}");
            return Parse(await Http.GetStringAsync(LatestPage + "/download/Lanyu-update.json"));
        }
    }

    internal static AppUpdate? Parse(string json)
    {
        using var document = JsonDocument.Parse(json);
        var release = document.RootElement;
        string tag = release.GetProperty("tag_name").GetString() ?? "";
        if (release.GetProperty("draft").GetBoolean() || release.GetProperty("prerelease").GetBoolean()
            || !tag.StartsWith('v') || !Version.TryParse(tag[1..], out var version)
            || version.Build < 0 || version.Revision >= 0 || $"v{version}" != tag)
            throw new InvalidDataException("无效的正式版本号");

        Trace.WriteLine($"[岚屿] 检查更新，当前 {Current}，发布 {version}");
        if (version <= Current) return null;
        var asset = release.GetProperty("assets").EnumerateArray()
            .Single(item => item.GetProperty("name").GetString() == $"Lanyu-Windows-{version}-x64.exe");
        long size = asset.GetProperty("size").GetInt64();
        string digest = asset.GetProperty("digest").GetString() ?? "";
        if (size <= 0 || !digest.StartsWith("sha256:", StringComparison.Ordinal) || digest.Length != 71
            || !digest[7..].All(Uri.IsHexDigit))
            throw new InvalidDataException("缺少安装包大小或 SHA-256");
        return new AppUpdate(version, size, digest[7..]);
    }

    public async Task InstallAsync(IProgress<int> progress, CancellationToken cancellation)
    {
        if (!CanInstall || Version <= Current) throw new InvalidOperationException();
        string exe = Environment.ProcessPath!;
        string staged = exe + $".{Guid.NewGuid():N}.part";
        try
        {
            // 只拼接本仓库固定的版本化地址，清单中的外部 URL 不参与下载。
            string url = $"{Releases}/download/v{Version}/Lanyu-Windows-{Version}-x64.exe";
            Trace.WriteLine($"[岚屿] 下载 Windows 更新 {Version}，{Size} 字节");
            using var timeout = CancellationTokenSource.CreateLinkedTokenSource(cancellation);
            timeout.CancelAfter(TimeSpan.FromMinutes(15));
            using var input = await Http.GetStreamAsync(url, timeout.Token);
            await SaveVerifiedAsync(input, staged, progress, timeout.Token);
            cancellation.ThrowIfCancellationRequested();
            ReplaceAndStart(exe, staged);
        }
        finally
        {
            try { File.Delete(staged); }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                Trace.WriteLine($"[岚屿] 清理下载临时文件失败：{ex.Message}");
            }
        }
    }

    internal async Task SaveVerifiedAsync(Stream input, string staged, IProgress<int> progress, CancellationToken ct)
    {
        using var hash = IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
        await using var output = new FileStream(staged, FileMode.CreateNew, FileAccess.Write, FileShare.None, 81920, true);
        byte[] buffer = new byte[81920];
        long received = 0;
        int percent = 0;
        int count;
        while ((count = await input.ReadAsync(buffer, ct).ConfigureAwait(false)) != 0)
        {
            received += count;
            if (received > Size) throw new InvalidDataException("更新包大小不符");
            hash.AppendData(buffer, 0, count);
            await output.WriteAsync(buffer.AsMemory(0, count), ct).ConfigureAwait(false);
            int next = (int)(received * 100 / Size);
            if (next == percent) continue;
            percent = next;
            progress.Report(percent);
        }
        if (received != Size || !Convert.ToHexString(hash.GetHashAndReset()).Equals(Digest, StringComparison.OrdinalIgnoreCase))
            throw new InvalidDataException("更新包校验失败");
    }

    internal static void ReplaceAndStart(string exe, string staged)
    {
        // 在同一目录改名，保留原路径和开机启动项。启动失败时把旧文件移回原位。
        string backup = exe + ".lanyu-backup";
        File.Move(exe, backup, overwrite: true);
        try
        {
            File.Move(staged, exe);
            using var process = Process.Start(new ProcessStartInfo(exe)
            {
                UseShellExecute = false,
                ArgumentList = { "--after-update", Environment.ProcessId.ToString() }
            }) ?? throw new IOException("无法启动新版");
            Trace.WriteLine("[岚屿] 已启动新版，准备退出旧进程");
        }
        catch (Exception ex)
        {
            Trace.WriteLine($"[岚屿] 替换或启动失败，恢复旧版：{ex.Message}");
            File.Move(backup, exe, overwrite: true);
            throw;
        }
    }

    public static void WaitForPreviousInstance(string[] args)
    {
        // 新版必须等旧进程释放单实例互斥量，否则会被当作第二次启动而立即退出。
        if (args.Length != 2 || args[0] != "--after-update" || !int.TryParse(args[1], out int pid)) return;
        try
        {
            using var previous = Process.GetProcessById(pid);
            previous.WaitForExit(30000);
        }
        catch (ArgumentException) { /* 旧版已退出 */ }
    }
}
