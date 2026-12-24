using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows.Media;
using Microsoft.Win32;

namespace PaperProto.Windows.Services;

/// <summary>系统主题色的原始值备份（system-accent-backup.json）</summary>
public sealed class SystemAccentBackup
{
    public uint? AccentColor { get; set; }
    public uint? ColorizationColor { get; set; }
    public uint? ColorizationAfterglow { get; set; }
    public uint? AutoColorization { get; set; }
    public uint? AccentColorMenu { get; set; }
    public uint? StartColorMenu { get; set; }
}

/// <summary>
/// 把主题色同步到 Windows 系统主题色（设置 → 个性化 → 颜色 → 主题色）：
/// 写 HKCU\Software\Microsoft\Windows\DWM（AccentColor = 0xAABBGGRR、ColorizationColor / ColorizationAfterglow = 0xC4RRGGBB、
/// AutoColorization = 0）和 HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Accent（AccentColorMenu / StartColorMenu = 0xAABBGGRR），
/// 并广播设置变更让任务栏 / 开始菜单 / 窗口高亮立即刷新。
/// 首次写入前把原来的值备份到 system-accent-backup.json，关闭同步时恢复。
/// </summary>
public static class SystemAccentService
{
    private const string DwmKey = @"Software\Microsoft\Windows\DWM";
    private const string ExplorerAccentKey = @"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";

    public static bool HasBackup(string backupPath) => File.Exists(backupPath);

    /// <summary>把颜色写入 Windows 系统主题色</summary>
    public static bool Apply(Color accent, string backupPath)
    {
        try
        {
            EnsureBackup(backupPath);
            uint abgr = 0xFF000000u | ((uint)accent.B << 16) | ((uint)accent.G << 8) | accent.R;
            uint argb = 0xC4000000u | ((uint)accent.R << 16) | ((uint)accent.G << 8) | accent.B;
            using (var key = Registry.CurrentUser.OpenSubKey(DwmKey, writable: true) ?? Registry.CurrentUser.CreateSubKey(DwmKey))
            {
                if (key != null)
                {
                    key.SetValue("AccentColor", unchecked((int)abgr), RegistryValueKind.DWord);
                    key.SetValue("ColorizationColor", unchecked((int)argb), RegistryValueKind.DWord);
                    key.SetValue("ColorizationAfterglow", unchecked((int)argb), RegistryValueKind.DWord);
                    key.SetValue("AutoColorization", 0, RegistryValueKind.DWord);
                }
            }
            using (var key = Registry.CurrentUser.OpenSubKey(ExplorerAccentKey, writable: true) ?? Registry.CurrentUser.CreateSubKey(ExplorerAccentKey))
            {
                if (key != null)
                {
                    key.SetValue("AccentColorMenu", unchecked((int)abgr), RegistryValueKind.DWord);
                    key.SetValue("StartColorMenu", unchecked((int)abgr), RegistryValueKind.DWord);
                }
            }
            Broadcast(accent);
            return true;
        }
        catch
        {
            return false;
        }
    }

    /// <summary>恢复首次同步前的系统主题色（没有备份时不做任何事）</summary>
    public static bool Restore(string backupPath)
    {
        var backup = JsonUtil.ReadFile<SystemAccentBackup>(backupPath);
        if (backup == null) return false;
        try
        {
            RestoreValue(DwmKey, "AccentColor", backup.AccentColor);
            RestoreValue(DwmKey, "ColorizationColor", backup.ColorizationColor);
            RestoreValue(DwmKey, "ColorizationAfterglow", backup.ColorizationAfterglow);
            RestoreValue(DwmKey, "AutoColorization", backup.AutoColorization);
            RestoreValue(ExplorerAccentKey, "AccentColorMenu", backup.AccentColorMenu);
            RestoreValue(ExplorerAccentKey, "StartColorMenu", backup.StartColorMenu);

            Color restored = Colors.White;
            if (backup.AccentColor.HasValue)
            {
                uint v = backup.AccentColor.Value; // 0xAABBGGRR
                restored = Color.FromRgb((byte)(v & 0xFF), (byte)((v >> 8) & 0xFF), (byte)((v >> 16) & 0xFF));
            }
            Broadcast(restored);
            try { File.Delete(backupPath); } catch { }
            return true;
        }
        catch
        {
            return false;
        }
    }

    private static void EnsureBackup(string backupPath)
    {
        if (File.Exists(backupPath)) return;
        var backup = new SystemAccentBackup
        {
            AccentColor = ReadValue(DwmKey, "AccentColor"),
            ColorizationColor = ReadValue(DwmKey, "ColorizationColor"),
            ColorizationAfterglow = ReadValue(DwmKey, "ColorizationAfterglow"),
            AutoColorization = ReadValue(DwmKey, "AutoColorization"),
            AccentColorMenu = ReadValue(ExplorerAccentKey, "AccentColorMenu"),
            StartColorMenu = ReadValue(ExplorerAccentKey, "StartColorMenu"),
        };
        try { JsonUtil.WriteFileAtomic(backupPath, backup); } catch { }
    }

    private static uint? ReadValue(string subKey, string name)
    {
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(subKey);
            object? value = key?.GetValue(name);
            if (value == null) return null;
            return value is int i ? unchecked((uint)i) : Convert.ToUInt32(value);
        }
        catch
        {
            return null;
        }
    }

    private static void RestoreValue(string subKey, string name, uint? value)
    {
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(subKey, writable: true) ?? Registry.CurrentUser.CreateSubKey(subKey);
            if (key == null) return;
            if (value.HasValue) key.SetValue(name, unchecked((int)value.Value), RegistryValueKind.DWord);
            else key.DeleteValue(name, throwOnMissingValue: false);
        }
        catch { }
    }

    private static void Broadcast(Color accent)
    {
        try
        {
            SendMessageTimeoutString(new IntPtr(HWND_BROADCAST), WM_SETTINGCHANGE, IntPtr.Zero, "ImmersiveColorSet", SMTO_ABORTIFHUNG, 500, out _);
            uint colorRef = ((uint)accent.B << 16) | ((uint)accent.G << 8) | accent.R; // COLORREF = 0x00BBGGRR
            SendMessageTimeoutInt(new IntPtr(HWND_BROADCAST), WM_DWMCOLORIZATIONCOLORCHANGED, new IntPtr(unchecked((int)colorRef)), IntPtr.Zero, SMTO_ABORTIFHUNG, 500, out _);
        }
        catch { }
    }

    private const uint HWND_BROADCAST = 0xFFFF;
    private const uint WM_SETTINGCHANGE = 0x001A;
    private const uint WM_DWMCOLORIZATIONCOLORCHANGED = 0x0320;
    private const uint SMTO_ABORTIFHUNG = 0x0002;

    [DllImport("user32.dll", EntryPoint = "SendMessageTimeoutW", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern IntPtr SendMessageTimeoutString(IntPtr hWnd, uint msg, IntPtr wParam, string lParam, uint flags, uint timeout, out IntPtr result);

    [DllImport("user32.dll", EntryPoint = "SendMessageTimeoutW", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern IntPtr SendMessageTimeoutInt(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam, uint flags, uint timeout, out IntPtr result);
}
