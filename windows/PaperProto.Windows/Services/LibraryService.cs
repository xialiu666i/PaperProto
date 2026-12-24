using System;
using System.Collections.Generic;
using System.Linq;
using PaperProto.Windows.Models;

namespace PaperProto.Windows.Services;

/// <summary>本地收藏库（%APPDATA%\PaperProto\favorites.json）</summary>
public sealed class LibraryService
{
    private readonly string _path;
    private readonly object _gate = new();

    public List<PaperPhoto> Favorites { get; private set; } = new();

    /// <summary>收藏变化时触发（UI 线程）</summary>
    public event Action? Changed;

    public LibraryService(string path)
    {
        _path = path;
        var loaded = JsonUtil.ReadFile<List<PaperPhoto>>(path);
        if (loaded != null)
        {
            Favorites = loaded.Where(p => p != null && !string.IsNullOrEmpty(p.Id)).ToList();
        }
    }

    public bool IsFavorite(string id)
    {
        lock (_gate) return Favorites.Any(p => p.Id == id);
    }

    /// <summary>切换收藏状态，返回切换后是否已收藏</summary>
    public bool ToggleFavorite(PaperPhoto photo)
    {
        bool nowFavorite;
        lock (_gate)
        {
            int index = Favorites.FindIndex(p => p.Id == photo.Id);
            if (index >= 0)
            {
                Favorites.RemoveAt(index);
                nowFavorite = false;
            }
            else
            {
                Favorites.Insert(0, photo);
                nowFavorite = true;
            }
            SaveLocked();
        }
        Changed?.Invoke();
        return nowFavorite;
    }

    public void ClearAll()
    {
        lock (_gate)
        {
            if (Favorites.Count == 0) return;
            Favorites.Clear();
            SaveLocked();
        }
        Changed?.Invoke();
    }

    /// <summary>取一份收藏快照（供后台线程随机挑选）</summary>
    public List<PaperPhoto> Snapshot()
    {
        lock (_gate) return Favorites.ToList();
    }

    private void SaveLocked()
    {
        try { JsonUtil.WriteFileAtomic(_path, Favorites); } catch { /* ignore */ }
    }
}
