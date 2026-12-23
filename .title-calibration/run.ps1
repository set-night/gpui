$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class TitleCalibration {
    [StructLayout(LayoutKind.Sequential)]
    struct Point { public int x, y; }
    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern IntPtr CreateWindowExW(uint ex, string Class, string title, uint style,
        int x, int y, int width, int height, IntPtr parent, IntPtr menu, IntPtr instance, IntPtr param);
    [StructLayout(LayoutKind.Sequential)]
    struct Placement {
        public uint size, flags, show;
        public Point min, max;
        public int left, top, right, bottom;
    }
    [DllImport("user32.dll")] static extern bool GetWindowPlacement(IntPtr hwnd, ref Placement placement);
    [DllImport("user32.dll")] static extern bool SetWindowPlacement(IntPtr hwnd, ref Placement placement);
    [DllImport("user32.dll")] static extern IntPtr GetActiveWindow();
    [DllImport("user32.dll")] static extern IntPtr SendMessageW(IntPtr hwnd, uint message, IntPtr wparam, IntPtr lparam);
    [DllImport("uxtheme.dll", CharSet = CharSet.Unicode)] static extern int SetWindowTheme(IntPtr hwnd, string app, string classes);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool SetWindowTextW(IntPtr hwnd, string title);
    [DllImport("user32.dll")] static extern bool DestroyWindow(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr hwnd, int command);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr hwnd, IntPtr behind, int x, int y, int w, int h, uint flags);
    [DllImport("user32.dll")] static extern bool RedrawWindow(IntPtr hwnd, IntPtr rect, IntPtr region, uint flags);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point point);
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr hwnd, ref Point point);
    [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr hwnd);
    [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr hwnd, IntPtr dc);
    [DllImport("gdi32.dll")] static extern uint GetPixel(IntPtr dc, int x, int y);
    [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr hwnd, int attribute, ref int enabled, int size);
    [DllImport("dwmapi.dll")] static extern int DwmFlush();

    static void Sample(IntPtr hwnd, Action pump, string phase) {
        Point client = new Point();
        if (!ClientToScreen(hwnd, ref client) || client.y < 116) throw new Exception("No caption");
        Point sample = new Point { x = 290, y = (100 + client.y) / 2 };
        uint color = 0;
        for (int i = 0; i < 6; i++) {
            pump();
            Marshal.ThrowExceptionForHR(DwmFlush());
            if (WindowFromPoint(sample) != hwnd) throw new Exception("Test window is occluded");
            IntPtr dc = GetDC(IntPtr.Zero);
            try { color = GetPixel(dc, sample.x, sample.y); }
            finally { ReleaseDC(IntPtr.Zero, dc); }
        }
        Console.WriteLine("{0}: {1:x8}", phase, color);
        if (color == uint.MaxValue) throw new Exception("Pixel acquisition failed");
    }

    public static void Run(Action pump) {
        IntPtr nil = IntPtr.Zero;
        IntPtr hwnd = CreateWindowExW(8, "STATIC", "GPUI Win32 calibration", 0xcf0000,
            100, 100, 460, 340, nil, nil, nil, nil);
        if (hwnd == nil) throw new System.ComponentModel.Win32Exception();
        try {
            int darkMode = 0;
            Marshal.ThrowExceptionForHR(DwmSetWindowAttribute(hwnd, 20, ref darkMode, 4));
            ShowWindow(hwnd, 4);
            Sample(hwnd, pump, "initial light");
            darkMode = 1;
            Marshal.ThrowExceptionForHR(DwmSetWindowAttribute(hwnd, 20, ref darkMode, 4));
            Sample(hwnd, pump, "after setting dark");
            var placement = new Placement { size = (uint)Marshal.SizeOf<Placement>() };
            if (!GetWindowPlacement(hwnd, ref placement)) throw new Exception("GetWindowPlacement failed");
            if (!SetWindowPlacement(hwnd, ref placement)) throw new Exception("SetWindowPlacement failed");
            Sample(hwnd, pump, "after SetWindowPlacement same placement");
            bool active = GetActiveWindow() == hwnd;
            SendMessageW(hwnd, 0x86, active ? nil : (IntPtr)1, nil);
            SendMessageW(hwnd, 0x86, active ? (IntPtr)1 : nil, nil);
            Sample(hwnd, pump, "after WM_NCACTIVATE opposite and restore");
            int policy = 0;
            Marshal.ThrowExceptionForHR(DwmSetWindowAttribute(hwnd, 2, ref policy, 4));
            Sample(hwnd, pump, "after default nonclient rendering policy");
            policy = 1;
            Marshal.ThrowExceptionForHR(DwmSetWindowAttribute(hwnd, 2, ref policy, 4));
            policy = 0;
            Marshal.ThrowExceptionForHR(DwmSetWindowAttribute(hwnd, 2, ref policy, 4));
            Sample(hwnd, pump, "after cycling nonclient rendering policy");
            if (!SetWindowPos(hwnd, nil, 0, 0, 461, 340, 0x216)) throw new Exception("SetWindowPos failed");
            if (!SetWindowPos(hwnd, nil, 0, 0, 460, 340, 0x216)) throw new Exception("SetWindowPos failed");
            Sample(hwnd, pump, "after one pixel width change and restore");
            ShowWindow(hwnd, 0);
            ShowWindow(hwnd, 4);
            Sample(hwnd, pump, "dark after hide/show");
            darkMode = 0;
            Marshal.ThrowExceptionForHR(DwmSetWindowAttribute(hwnd, 20, ref darkMode, 4));
            Sample(hwnd, pump, "after setting light");
            ShowWindow(hwnd, 0);
            ShowWindow(hwnd, 4);
            Sample(hwnd, pump, "light after hide/show");
        } finally {
            DestroyWindow(hwnd);
        }
    }
}
'@
[TitleCalibration]::Run([Action]{ [System.Windows.Forms.Application]::DoEvents() })
