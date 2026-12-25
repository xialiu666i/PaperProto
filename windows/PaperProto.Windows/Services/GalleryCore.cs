using System.Runtime.InteropServices;

namespace PaperProto.Windows.Services;

internal static class GalleryCore
{
    // 与 lanyu-core 中的 repr(C) 一致。调用期间固定托管数组，Rust 不保存指针。
    [StructLayout(LayoutKind.Sequential)]
    internal struct LayoutCell
    {
        public double Aspect, X, Y, Width, Height, MaxBottom;
    }

    [StructLayout(LayoutKind.Sequential)]
    internal struct Viewport
    {
        public int First, End;
    }

    [DllImport("lanyu_core", EntryPoint = "lanyu_layout", CallingConvention = CallingConvention.Cdecl)]
    internal static extern double Layout([In, Out] LayoutCell[] cells, int count, double width, double wideRatio);

    [DllImport("lanyu_core", EntryPoint = "lanyu_viewport", CallingConvention = CallingConvention.Cdecl)]
    internal static extern Viewport VisibleRange([In] LayoutCell[] cells, int count, double top, double height);

    [DllImport("lanyu_core", EntryPoint = "lanyu_accent", CallingConvention = CallingConvention.Cdecl)]
    internal static extern uint Accent([In] byte[] pixels, int length);

    [DllImport("lanyu_core", EntryPoint = "lanyu_decode_width", CallingConvention = CallingConvention.Cdecl)]
    internal static extern int DecodeWidth(int width, int height, int targetWidth, int targetHeight,
        [MarshalAs(UnmanagedType.I1)] bool fill);
}
