// Window liveness and passive pixel capture only. No WebView2/DOM interfaces.
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public static class InstallSmokeWindow
{
    private delegate bool EnumWindowsProc(IntPtr window, IntPtr parameter);
    [StructLayout(LayoutKind.Sequential)] private struct Rect { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)] private struct MonitorInfo { public uint Size; public Rect Monitor, Work; public uint Flags; }
    [DllImport("user32.dll")] private static extern bool EnumWindows(EnumWindowsProc callback, IntPtr parameter);
    [DllImport("user32.dll")] private static extern bool EnumChildWindows(IntPtr parent, EnumWindowsProc callback, IntPtr parameter);
    [DllImport("user32.dll")] private static extern IntPtr GetParent(IntPtr window);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] private static extern int GetClassName(IntPtr window, StringBuilder name, int maximum);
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
    [DllImport("user32.dll")] private static extern IntPtr MonitorFromWindow(IntPtr window, uint flags);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] private static extern bool GetMonitorInfo(IntPtr monitor, ref MonitorInfo info);
    [DllImport("dwmapi.dll")] private static extern int DwmGetWindowAttribute(IntPtr window, uint attribute, out Rect value, uint valueSize);
    [DllImport("dwmapi.dll")] private static extern int DwmFlush();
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

    public static long[] WryChildren(IntPtr parent, uint processId, bool visibleOnly)
    {
        uint parentOwner;
        GetWindowThreadProcessId(parent, out parentOwner);
        if (parentOwner != processId) throw new InvalidOperationException("Window owner changed");
        var found = new List<long>();
        EnumChildWindows(parent, delegate(IntPtr window, IntPtr parameter) {
            uint owner;
            GetWindowThreadProcessId(window, out owner);
            if (owner != processId || GetParent(window) != parent || (visibleOnly && !IsWindowVisible(window))) return true;
            var name = new StringBuilder(64);
            GetClassName(window, name, name.Capacity);
            // This is the native container class in the vendored WRY source.
            // No browser/DOM interface or page window text is queried.
            if (name.ToString() == "WRY_WEBVIEW") found.Add(window.ToInt64());
            return true;
        }, IntPtr.Zero);
        return found.ToArray();
    }

    public static string Capture(IntPtr window, string destination)
    {
        // Use the monitor work area so the taskbar never covers the app. DWM's
        // visible frame excludes GetWindowRect's invisible resize borders.
        var info = new MonitorInfo();
        info.Size = (uint)Marshal.SizeOf(typeof(MonitorInfo));
        IntPtr monitor = MonitorFromWindow(window, 2);
        if (monitor == IntPtr.Zero || !GetMonitorInfo(monitor, ref info)) return "monitor_work_area_unavailable";
        Rect work = info.Work;
        int workWidth = work.Right - work.Left, workHeight = work.Bottom - work.Top;
        if (workWidth < 950 || workHeight < 650) return "work_area_too_small";
        ShowWindow(window, 9);
        if (!SetWindowPos(window, IntPtr.Zero, work.Left + 8, work.Top + 8, Math.Min(1280, workWidth - 16), Math.Min(800, workHeight - 16), 0x14)) return "window_position_unavailable";
        SetForegroundWindow(window);
        Thread.Sleep(350);
        DwmFlush();
        if (GetForegroundWindow() != window) return "window_not_foreground";
        Rect rect;
        // DWMWA_EXTENDED_FRAME_BOUNDS = 9. Do not fall back to an outer rectangle
        // that could capture desktop strips or the taskbar.
        if (DwmGetWindowAttribute(window, 9, out rect, (uint)Marshal.SizeOf(typeof(Rect))) != 0) return "dwm_frame_unavailable";
        if (rect.Left < work.Left || rect.Top < work.Top || rect.Right > work.Right || rect.Bottom > work.Bottom) return "window_outside_work_area";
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
