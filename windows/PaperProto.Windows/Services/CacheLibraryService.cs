using System;
using System.Collections.Generic;
using System.Linq;
using PaperProto.Windows.Models;

namespace PaperProto.Windows.Services;

/// <summary>
/// 已缓存图片记录：原图成功写入本地缓存（%LOCALAPPDATA%\PaperProto\wallpapers）后记下对应的壁纸信息，
/// 供「已缓存」列表展示、收藏与一键设壁纸（%APPDATA%\PaperProto\cached.json，最近在前，上限 300 条）。
/// </summary>
public sealed class CacheLibraryService
{
    public const int Limit = 300;

    private readonly string _path;
    private readonly object _gate = new();

    public List<CachedEntry> Entries { get; private set; } = new();

    /// <summary>记录变化时触发（可能在后台线程触发，订阅方自行切回 UI 线程）</summary>
    public event Action? Changed;

    public CacheLibraryService(string path)
    {
        _path = path;
        var loaded = JsonUtil.ReadFile<List<CachedEntry>>(path);
        if (loaded != null)
        {
            Entries = loaded.Where(e => e?.Photo != null && !string.IsNullOrEmpty(e.Photo.Id)).ToList();
        }
    }

    /// <summary>记录一张已缓存原图的壁纸（最近的在最前）</summary>
    public void Record(PaperPhoto photo)
    {
        if (photo == null || string.IsNullOrEmpty(photo.Id)) return;
        bool changed = false;
        lock (_gate)
        {
            int index = Entries.FindIndex(e => e.Photo.Id == photo.Id);
            if (index == 0)
            {
                // 已在最前：只更新时间
                if (Entries[0].Time != DateTime.Now)
                {
                    Entries[0] = new CachedEntry { Photo = photo, Time = DateTime.Now };
                    changed = true;
                }
            }
            else
            {
                if (index > 0) Entries.RemoveAt(index);
                Entries.Insert(0, new CachedEntry { Photo = photo, Time = DateTime.Now });
                if (Entries.Count > Limit) Entries = Entries.Take(Limit).ToList();
                changed = true;
            }
            if (changed) SaveLocked();
        }
        if (changed) Changed?.Invoke();
    }

    /// <summary>清空图片缓存时一并清掉记录</summary>
    public void Clear()
    {
        lock (_gate)
        {
            if (Entries.Count == 0) return;
            Entries.Clear();
            SaveLocked();
        }
        Changed?.Invoke();
    }

    /// <summary>移除已经不存在的本地文件对应的记录（例如文件被手动删除）</summary>
    public void PruneMissingFiles()
    {
        bool changed = false;
        lock (_gate)
        {
            int removed = Entries.RemoveAll(e => !System.IO.File.Exists(AppPaths.WallpaperPath(e.Photo.Id)));
            changed = removed > 0;
            if (changed) SaveLocked();
        }
        if (changed) Changed?.Invoke();
    }

    public List<CachedEntry> Snapshot()
    {
        lock (_gate) return Entries.ToList();
    }

    private void SaveLocked()
    {
        try { JsonUtil.WriteFileAtomic(_path, Entries); } catch { /* ignore */ }
    }
}
