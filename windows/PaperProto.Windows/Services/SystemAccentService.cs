using System;
using System.Diagnostics;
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
    // 旧版备份的 AutoColorization 对应 DWM，不能当成 Desktop 下的同名设置恢复。
    public uint? AutoColorization { get; set; }
    public uint? AccentColorMenu { get; set; }
    public uint? StartColorMenu { get; set; }
    public bool HasDesktopSettings { get; set; }
    public uint? DesktopAutoColorization { get; set; }
    public byte[]? AccentPalette { get; set; }
}

/// <summary>同步当前用户的个性化主题色。开始菜单、任务栏和边框的显示开关由 Windows 管理。</summary>
public static class SystemAccentService
{
    private const string DesktopKey = @"Control Panel\Desktop";
    private const string DwmKey = @"Software\Microsoft\Windows\DWM";
    private const string ExplorerAccentKey = @"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";

    public static bool HasBackup(string backupPath) => File.Exists(backupPath);

    public static bool Apply(Color accent, string backupPath)
    {
        try
        {
            var current = ReadCurrent();
            if (!HasBackup(backupPath))
                JsonUtil.WriteFileAtomic(backupPath, current);
            else
            {
                var original = ReadBackup(backupPath);
                if (!original.HasDesktopSettings)
                {
                    // 升级已有备份时只补录旧版从未写过的值，保留最初的系统配色。
                    original.DesktopAutoColorization = current.DesktopAutoColorization;
                    original.AccentPalette = current.AccentPalette;
                    original.HasDesktopSettings = true;
                    JsonUtil.WriteFileAtomic(backupPath, original);
                }
            }

            // DWM 和 Explorer 的主题色用 ABGR，窗口颜色和变更消息用 ARGB。
            uint abgr = 0xFF000000u | ((uint)accent.B << 16) | ((uint)accent.G << 8) | accent.R;
            uint argb = 0xC4000000u | ((uint)accent.R << 16) | ((uint)accent.G << 8) | accent.B;
            var next = new SystemAccentBackup
            {
                AccentColor = abgr,
                ColorizationColor = argb,
                ColorizationAfterglow = argb,
                AutoColorization = current.AutoColorization,
                AccentColorMenu = abgr,
                StartColorMenu = abgr,
                HasDesktopSettings = true,
                // 岚屿负责取色，避免 Windows 随后用自己的取色结果覆盖。
                DesktopAutoColorization = 0,
                AccentPalette = BuildPalette(accent, current.AccentPalette),
            };
            Write(next, current);
            Trace.WriteLine($"[岚屿] Windows 主题色已写入 {accent}");
            return true;
        }
        catch (Exception ex)
        {
            Trace.WriteLine($"[岚屿] Windows 主题色同步失败：{ex.Message}");
            return false;
        }
    }

    public static bool Restore(string backupPath)
    {
        if (!HasBackup(backupPath)) return true;
        try
        {
            Write(ReadBackup(backupPath), ReadCurrent());
            File.Delete(backupPath);
            Trace.WriteLine("[岚屿] 已恢复 Windows 配色和自动取色设置");
            return true;
        }
        catch (Exception ex)
        {
            Trace.WriteLine($"[岚屿] Windows 配色恢复失败，保留备份：{ex.Message}");
            return false;
        }
    }

    private static SystemAccentBackup ReadBackup(string path) =>
        JsonUtil.ReadFile<SystemAccentBackup>(path) ?? throw new InvalidDataException("无法读取系统配色备份");

    private static SystemAccentBackup ReadCurrent()
    {
        using var desktop = Registry.CurrentUser.OpenSubKey(DesktopKey);
        using var dwm = Registry.CurrentUser.OpenSubKey(DwmKey);
        using var explorer = Registry.CurrentUser.OpenSubKey(ExplorerAccentKey);
        return new SystemAccentBackup
        {
            AccentColor = ReadValue(dwm, "AccentColor"),
            ColorizationColor = ReadValue(dwm, "ColorizationColor"),
            ColorizationAfterglow = ReadValue(dwm, "ColorizationAfterglow"),
            AutoColorization = ReadValue(dwm, "AutoColorization"),
            AccentColorMenu = ReadValue(explorer, "AccentColorMenu"),
            StartColorMenu = ReadValue(explorer, "StartColorMenu"),
            HasDesktopSettings = true,
            DesktopAutoColorization = ReadValue(desktop, "AutoColorization"),
            AccentPalette = (byte[]?)explorer?.GetValue("AccentPalette"),
        };
    }

    private static uint? ReadValue(RegistryKey? key, string name) =>
        unchecked((uint?)(int?)key?.GetValue(name));

    private static byte[] BuildPalette(Color color, byte[]? previous)
    {
        // Explorer 前七个 RGBX 色阶从浅到深，第四个是主色。保留末尾的系统色和填充字节。
        var palette = previous is { Length: 32 } ? (byte[])previous.Clone() : new byte[32];
        for (int i = 0; i < 7; i++)
        {
            double mix = Math.Abs(i - 3) * 0.2;
            byte Shade(byte channel) => (byte)Math.Round(channel * (1 - mix) + (i < 3 ? 255 : 0) * mix);
            palette[4 * i] = Shade(color.R);
            palette[4 * i + 1] = Shade(color.G);
            palette[4 * i + 2] = Shade(color.B);
        }
        return palette;
    }

    private static void Write(SystemAccentBackup next, SystemAccentBackup current)
    {
        // 先取得所有写权限。中途失败时回滚到本次操作前的状态，磁盘备份仍保留首次同步前的值。
        using var desktop = Registry.CurrentUser.CreateSubKey(DesktopKey);
        using var dwm = Registry.CurrentUser.CreateSubKey(DwmKey);
        using var explorer = Registry.CurrentUser.CreateSubKey(ExplorerAccentKey);
        void SetValues(SystemAccentBackup values)
        {
            if (values.HasDesktopSettings)
            {
                SetValue(desktop, "AutoColorization", values.DesktopAutoColorization);
                if (values.AccentPalette != null)
                    explorer.SetValue("AccentPalette", values.AccentPalette, RegistryValueKind.Binary);
                else
                    explorer.DeleteValue("AccentPalette", false);
            }
            SetValue(dwm, "AccentColor", values.AccentColor);
            SetValue(dwm, "ColorizationColor", values.ColorizationColor);
            SetValue(dwm, "ColorizationAfterglow", values.ColorizationAfterglow);
            SetValue(dwm, "AutoColorization", values.AutoColorization);
            SetValue(explorer, "AccentColorMenu", values.AccentColorMenu);
            SetValue(explorer, "StartColorMenu", values.StartColorMenu);
        }

        try { SetValues(next); }
        catch
        {
            SetValues(current);
            throw;
        }
        Broadcast(next.ColorizationColor);
    }

    private static void SetValue(RegistryKey key, string name, uint? value)
    {
        if (value.HasValue) key.SetValue(name, unchecked((int)value.Value), RegistryValueKind.DWord);
        else key.DeleteValue(name, false);
    }

    private static void Broadcast(uint? argb)
    {
        var all = new IntPtr(HWND_BROADCAST);
        if (SendMessageTimeoutString(all, WM_SETTINGCHANGE, IntPtr.Zero, "ImmersiveColorSet", SMTO_ABORTIFHUNG, 500, out _) == IntPtr.Zero)
            Trace.WriteLine($"[岚屿] 系统配色广播未完成：{Marshal.GetLastWin32Error()}");
        if (argb.HasValue && SendMessageTimeoutInt(all, WM_DWMCOLORIZATIONCOLORCHANGED, new IntPtr(argb.Value), IntPtr.Zero, SMTO_ABORTIFHUNG, 500, out _) == IntPtr.Zero)
            Trace.WriteLine($"[岚屿] 窗口配色广播未完成：{Marshal.GetLastWin32Error()}");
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
