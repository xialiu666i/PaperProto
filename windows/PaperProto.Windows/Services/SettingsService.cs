using System;
using PaperProto.Windows.Models;

namespace PaperProto.Windows.Services;

/// <summary>设置读写（%APPDATA%\PaperProto\settings.json），每次修改立即落盘</summary>
public sealed class SettingsService
{
    private readonly string _path;

    public AppSettings Value { get; private set; }

    /// <summary>设置发生变化时触发（UI 线程）</summary>
    public event Action? Changed;

    public SettingsService(string path)
    {
        _path = path;
        Value = JsonUtil.ReadFile<AppSettings>(path) ?? new AppSettings();
        Normalize();
    }

    private void Normalize()
    {
        Value.AutoChange ??= new AutoChangeSettings();
        Value.History ??= new System.Collections.Generic.List<string>();
        if (Value.RandomSource != "online" && Value.RandomSource != "favorites") Value.RandomSource = "online";
        if (Value.AutoChange.Orientation != "any" && Value.AutoChange.Orientation != "landscape" && Value.AutoChange.Orientation != "portrait")
            Value.AutoChange.Orientation = "any";
        if (Value.AutoChange.IntervalMinutes <= 0) Value.AutoChange.IntervalMinutes = 60;
    }

    public void Save()
    {
        try { JsonUtil.WriteFileAtomic(_path, Value); } catch { /* 写失败不打断使用 */ }
        Changed?.Invoke();
    }

    public void Update(Action<AppSettings> mutate)
    {
        mutate(Value);
        Normalize();
        Save();
    }
}
