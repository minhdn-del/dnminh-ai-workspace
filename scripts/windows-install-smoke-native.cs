// Window liveness and passive pixel capture only. No WebView2/DOM interfaces.
using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public static class InstallSmokeWindow
{
    private delegate bool EnumWindowsProc(IntPtr window, IntPtr parameter);
    [StructLayout(LayoutKind.Sequential)] private struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] private static extern bool EnumWindows(EnumWindowsProc callback, IntPtr parameter);
    [DllImport("user32.dll")] private static extern uint GetWindowThreadProcessId(IntPtr window, out uint processId);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] private static extern int GetWindowText(IntPtr window, StringBuilder text, int maximum);
    [DllImport("user32.dll")] private static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] private static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] private static extern IntPtr SendMessageTimeout(IntPtr window, uint message, UIntPtr wParam, IntPtr lParam, uint flags, uint timeout, out UIntPtr result);
    [DllImport("user32.dll")] private static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] private static extern bool ShowWindow(IntPtr window, int command);
    [DllImport("user32.dll")] private static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] private static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] private static extern bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int width, int height, uint flags);
    [DllImport("user32.dll")] private static extern int GetSystemMetrics(int index);
    [DllImport("user32.dll")] private static extern IntPtr GetDC(IntPtr window);
    [DllImport("user32.dll")] private static extern int ReleaseDC(IntPtr window, IntPtr dc);
    [DllImport("gdi32.dll")] private static extern bool BitBlt(IntPtr destination, int x, int y, int width, int height, IntPtr source, int sourceX, int sourceY, uint operation);

    public static void Initialize() { SetProcessDPIAware(); }

    public static IntPtr Find(uint processId)
    {
        IntPtr found = IntPtr.Zero;
        EnumWindows(delegate(IntPtr window, IntPtr parameter) {
            uint owner;
            GetWindowThreadProcessId(window, out owner);
            if (owner != processId || !IsWindowVisible(window)) return true;
            var title = new StringBuilder(256);
            GetWindowText(window, title, title.Capacity);
            Rect rect;
            if (title.ToString() == "DNMINH AI Workspace" && GetWindowRect(window, out rect)
                && rect.Right - rect.Left >= 800 && rect.Bottom - rect.Top >= 500)
            { found = window; return false; }
            return true;
        }, IntPtr.Zero);
        return found;
    }

    public static bool Responding(IntPtr window, uint processId)
    {
        uint owner;
        GetWindowThreadProcessId(window, out owner);
        UIntPtr result;
        return owner == processId && IsWindowVisible(window)
            && SendMessageTimeout(window, 0, UIntPtr.Zero, IntPtr.Zero, 2, 500, out result) != IntPtr.Zero;
    }

    public static string Capture(IntPtr window, string destination)
    {
        // Capture only this foreground window's rectangle; never a whole desktop.
        // GDI screen pixels include hardware-composited native child webviews.
        int screenWidth = GetSystemMetrics(0), screenHeight = GetSystemMetrics(1);
        if (screenWidth < 950 || screenHeight < 650) return "desktop_too_small";
        ShowWindow(window, 9);
        SetWindowPos(window, IntPtr.Zero, 16, 16, Math.Min(1280, screenWidth - 32), Math.Min(800, screenHeight - 32), 0x14);
        SetForegroundWindow(window);
        Thread.Sleep(350);
        if (GetForegroundWindow() != window) return "window_not_foreground";
        Rect rect;
        if (!GetWindowRect(window, out rect) || rect.Left < 0 || rect.Top < 0
            || rect.Right > screenWidth || rect.Bottom > screenHeight) return "window_outside_desktop";
        int width = rect.Right - rect.Left, height = rect.Bottom - rect.Top;
        if (width < 800 || height < 500) return "invalid_window_bounds";
        IntPtr screen = GetDC(IntPtr.Zero);
        if (screen == IntPtr.Zero) return "desktop_capture_unavailable";
        try {
            using (var bitmap = new Bitmap(width, height, PixelFormat.Format24bppRgb))
            using (var graphics = Graphics.FromImage(bitmap)) {
                IntPtr target = graphics.GetHdc();
                bool copied;
                try { copied = BitBlt(target, 0, 0, width, height, screen, rect.Left, rect.Top, 0x40CC0020); }
                finally { graphics.ReleaseHdc(target); }
                if (!copied) return "desktop_capture_unavailable";
                bitmap.Save(destination, ImageFormat.Png);
            }
        } finally { ReleaseDC(IntPtr.Zero, screen); }
        return "saved_for_visual_review";
    }
}
