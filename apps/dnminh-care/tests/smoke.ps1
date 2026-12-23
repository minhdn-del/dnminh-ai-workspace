# Installs the finished program on this computer, uses it like a person would, measures it,
# and removes it again. Meant for a throwaway Windows machine: it adds files to Downloads.
param(
    [Parameter(Mandatory)] [string] $Setup,
    [Parameter(Mandatory)] [string] $Out
)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force $Out | Out-Null

Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Win {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct DEVMODE {
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string name;
        public ushort spec, driver, size, extra; public uint fields;
        public int x, y; public uint orientation, output;
        public short color, duplex, yres, tt, collate;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string form;
        public ushort log; public uint bpp, w, h, flags, freq, a, b, c, d, e, f, g, i;
    }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int hh, uint f);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
    [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(POINT p);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassNameW(IntPtr h, System.Text.StringBuilder s, int n);
    [DllImport("user32.dll", SetLastError = true)] public static extern uint SendInput(uint n, INPUT[] i, int size);
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)] public struct MOUSE { public int x, y; public uint data, flags, time; public UIntPtr extra; }
    [StructLayout(LayoutKind.Sequential)] public struct INPUT { public uint type; public MOUSE m; }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int ChangeDisplaySettingsW(ref DEVMODE m, uint f);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool EnumDisplaySettingsW(string d, int n, ref DEVMODE m);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, string l, uint f, uint t, out IntPtr r);
    // Picks the roomiest screen this machine offers, up to a normal laptop's.
    public static string Resolution(uint most_w, uint most_h) {
        var best = new DEVMODE(); var all = new System.Collections.Generic.SortedSet<string>();
        for (int n = 0; ; n++) {
            var m = new DEVMODE(); m.size = (ushort)Marshal.SizeOf(m);
            if (!EnumDisplaySettingsW(null, n, ref m)) break;
            all.Add(m.w + "x" + m.h);
            if (m.w <= most_w && m.h <= most_h && (ulong)m.w * m.h > (ulong)best.w * best.h) best = m;
        }
        best.fields = 0x80000 | 0x100000;
        int r = ChangeDisplaySettingsW(ref best, 0);
        return string.Join(" ", all) + " -> " + best.w + "x" + best.h + " (" + r + ")";
    }
    static uint Mouse(uint flags, int x = 0, int y = 0, int data = 0) {
        var i = new INPUT[1]; i[0].m = new MOUSE { x = x, y = y, data = (uint)data, flags = flags };
        return SendInput(1, i, Marshal.SizeOf(typeof(INPUT)));
    }
    [DllImport("user32.dll")] static extern int GetSystemMetrics(int n);
    /// Moves there like a hand would, presses and lets go. Returns what was under the pointer.
    public static string Click(int x, int y) {
        int w = GetSystemMetrics(0), h = GetSystemMetrics(1);
        for (int k = 4; k >= 0; k--) {
            Mouse(0x8001, (int)(((long)(x + k) * 65536 + w / 2) / w), (int)(((long)(y + k) * 65536 + h / 2) / h));
            System.Threading.Thread.Sleep(30);
        }
        POINT p; GetCursorPos(out p);
        var s = new System.Text.StringBuilder(64); GetClassNameW(WindowFromPoint(p), s, 64);
        System.Threading.Thread.Sleep(80);
        uint a = Mouse(2); System.Threading.Thread.Sleep(60); uint b = Mouse(4);
        return p.X + "," + p.Y + " " + s + " " + a + b;
    }
}
'@
[Win]::SetProcessDPIAware() | Out-Null

$failed = [System.Collections.Generic.List[string]]::new()
$facts = [ordered]@{}
function Check([string] $what, [bool] $ok) {
    if ($ok) { Write-Host "ok      $what" } else { Write-Host "FAILED  $what"; $failed.Add($what) }
}
function Note([string] $name, $value) {
    $facts[$name] = $value
    Write-Host ("        {0}: {1}" -f $name, $value)
}
function Wait-For([scriptblock] $test, [double] $seconds) {
    $end = (Get-Date).AddSeconds($seconds)
    while ((Get-Date) -lt $end) { if (& $test) { return $true }; Start-Sleep -Milliseconds 100 }
    return [bool](& $test)
}
# PowerShell would turn $null into an empty title, which matches nothing.
function Window([string] $class = 'DNMINH.Care') { [Win]::FindWindowW($class, [NullString]::Value) }
function Shown([string] $class = 'DNMINH.Care') { $h = Window $class; ($h -ne 0) -and [Win]::IsWindowVisible($h) }
function Rect([IntPtr] $h) { $r = New-Object Win+RECT; [void][Win]::GetWindowRect($h, [ref] $r); $r }
function Shot([string] $name, [IntPtr] $h = [IntPtr]::Zero) {
    if ($h -eq 0) { $x, $y, $w, $t = 0, 0, $width, $height }
    else { $r = Rect $h; $x, $y, $w, $t = $r.L, $r.T, ($r.R - $r.L), ($r.B - $r.T) }
    $b = New-Object System.Drawing.Bitmap $w, $t
    $g = [System.Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen($x, $y, 0, 0, $b.Size)
    $b.Save((Join-Path $Out "$name.png"))
    $g.Dispose(); $b.Dispose()
}
function Mine { Get-Process dnminh-care* -ErrorAction SilentlyContinue }
function Measure-App([string] $name, [double] $seconds) {
    $p = Mine | Select-Object -First 1
    $a = $p.TotalProcessorTime; $t = Get-Date
    Start-Sleep -Seconds $seconds
    $p.Refresh()
    $cpu = 100 * ($p.TotalProcessorTime - $a).TotalSeconds / ((Get-Date) - $t).TotalSeconds / [Environment]::ProcessorCount
    $set = (Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($p.Id)").WorkingSetPrivate
    Note "$name, RAM as in Task Manager (MB)" ([math]::Round($set / 1MB, 1))
    Note "$name, committed (MB)" ([math]::Round($p.PrivateMemorySize64 / 1MB, 1))
    Note "$name, CPU of the whole machine (%)" ([math]::Round($cpu, 2))
    Note "$name, threads and handles" "$($p.Threads.Count), $($p.HandleCount)"
}
function Theme([int] $light) {
    $k = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
    New-Item -Force $k | Out-Null
    Set-ItemProperty $k AppsUseLightTheme $light -Type DWord
    Set-ItemProperty $k SystemUsesLightTheme $light -Type DWord
    $r = [IntPtr]::Zero
    [void][Win]::SendMessageTimeoutW([IntPtr]0xffff, 0x1A, [IntPtr]::Zero, 'ImmersiveColorSet', 2, 2000, [ref] $r)
}

# ---- A Downloads folder nobody has looked after for a while. ----
$down = Join-Path $env:USERPROFILE 'Downloads'
$text = 'Nội dung của một file tải về. ' * 400
$files = @(
    @('Hóa đơn điện tháng 3.pdf', 60, 40), @('Hợp đồng thuê nhà.pdf', 45, 120), @('Báo cáo quý 2.docx', 30, 90), @('Bài tập (1).docx', 9, 70),
    @('Bài tập.docx', 9, 70), @('Lương 2026.xlsx', 12, 30), @('Thuyết trình cuối kỳ.pptx', 80, 300), @('IMG_2034.jpg', 45, 800), @('IMG_2035.jpg', 45, 810),
    @('Screenshot 2026-05-01 101010.png', 80, 120), @('clip du lịch.mp4', 75, 9000), @('nhạc chill.mp3', 70, 3000), @('Unconfirmed 1234.crdownload', 20, 5000),
    @('ZoomInstallerFull.exe', 90, 7000), @('font đẹp.ttf', 100, 60), @('invoice_8841.pdf', 33, 44), @('data.csv', 25, 12), @('mới tải.pdf', 0, 5)
)
foreach ($f in $files) {
    $p = Join-Path $down $f[0]
    $seed = if ($f[0] -like 'Bài tập*') { 7 } else { $f[0].GetHashCode() }
    $bytes = New-Object byte[] ($f[2] * 1000); (New-Object Random $seed).NextBytes($bytes)
    [IO.File]::WriteAllBytes($p, $bytes)
    $when = (Get-Date).AddDays(-$f[1])
    (Get-Item -LiteralPath $p).CreationTime = $when; (Get-Item -LiteralPath $p).LastWriteTime = $when
}
$before = Get-ChildItem $down -Recurse -File | ForEach-Object { $_.FullName } | Sort-Object

Write-Host "        modes: $([Win]::Resolution(1920, 1200))"
Start-Sleep -Milliseconds 800
Add-Type -AssemblyName System.Windows.Forms
$screen = [System.Windows.Forms.SystemInformation]::PrimaryMonitorSize
$width, $height = $screen.Width, $screen.Height
Note 'Windows' ((Get-CimInstance Win32_OperatingSystem).Caption + ' ' + [Environment]::OSVersion.Version)
Note 'Screen' "$width x $height"
Note 'Installer (MB)' ([math]::Round((Get-Item $Setup).Length / 1MB, 2))

# ---- Install. ----
$home_dir = Join-Path $env:LOCALAPPDATA 'Programs\DNMINH Care'
$exe = Join-Path $home_dir 'dnminh-care.exe'
$entry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\DNMINH Care'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$menu = Join-Path ([Environment]::GetFolderPath('Programs')) 'DNMINH Care.lnk'
$desk = Join-Path ([Environment]::GetFolderPath('Desktop')) 'DNMINH Care.lnk'
function Autostart { (Get-ItemProperty $run -ErrorAction SilentlyContinue).'DNMINH Care' }

Start-Process $Setup
Check 'the installer opens' (Wait-For { Shown 'DNMINH.Care.Setup' } 10)
Start-Sleep -Milliseconds 700
$h = Window 'DNMINH.Care.Setup'
Shot 'setup' $h
$r = Rect $h
$t = Get-Date
Write-Host "        click: $([Win]::Click(($r.L + $r.R) / 2, $r.B - 58))"
Check 'one click installs and opens the app' (Wait-For { Shown } 15)
Note 'Click to open window (s)' ([math]::Round(((Get-Date) - $t).TotalSeconds, 1))
Check 'the installer closes by itself' (Wait-For { -not (Shown 'DNMINH.Care.Setup') } 5)
Check 'the program is in place' (Test-Path $exe)
if (-not (Test-Path $exe)) { Shot 'not-installed'; exit 1 }
Check 'it is listed under installed apps' ((Get-ItemProperty $entry -ErrorAction SilentlyContinue).DisplayVersion -eq (Get-Item $exe).VersionInfo.ProductVersion)
Check 'Start menu shortcut' (Test-Path $menu)
Check 'Desktop shortcut' (Test-Path $desk)
Check 'shortcut leads to the program' ((New-Object -ComObject WScript.Shell).CreateShortcut($menu).TargetPath -eq $exe)
Check 'starts with Windows' ((Autostart) -like "*$exe*--hidden*")

# ---- The first measurement of the disks, with someone watching. ----
$h = Window
Shot 'first-look'
$w, $t = [math]::Min(1160, $width), [math]::Min(800, $height - 48)
[void][Win]::SetWindowPos($h, [IntPtr](-1), [int](($width - $w) / 2), [int](($height - 48 - $t) / 2), $w, $t, 0)
function Go([string] $page) { Start-Process $exe "--page $page" }
# In the window's own coordinates, as seen on the screenshots.
function Tap([int] $x, [int] $y) { $r = Rect $h; $s = [Win]::Click($r.L + $x, $r.T + $y); Start-Sleep -Milliseconds 700; $s }
$growth = Join-Path $env:LOCALAPPDATA 'DNMINH Care\growth.json'
$t = Get-Date
Go 'space'
while (-not (Test-Path $growth) -and ((Get-Date) - $t).TotalSeconds -lt 180) { Start-Sleep -Milliseconds 500; Shot 'measuring' $h }
Note 'Measuring the disks (s)' ([math]::Round(((Get-Date) - $t).TotalSeconds, 1))
Check 'the disks get measured' (Test-Path $growth)
Start-Sleep -Milliseconds 500
if (Test-Path $growth) { Note 'What it remembers (KB)' ([math]::Round((Get-Item $growth).Length / 1KB)) }

# ---- Look at every page. ----
$pages = 'home', 'memory', 'background', 'space', 'sort', 'apps', 'power', 'settings'
$tabs = @{ background = @(, @(284, 'startup')); space = @(@(250, 'junk'), @(326, 'large')); apps = @(, @(273, 'all')) }
foreach ($p in $pages) {
    Go $p
    Start-Sleep -Milliseconds 1200
    Shot "light-$p" $h
    foreach ($tab in $tabs[$p]) {
        [void](Tap $tab[0] 64)
        Shot "light-$p-$($tab[1])" $h
    }
    if ($tabs[$p]) { [void](Tap 150 64) }
    [void][Win]::SetCursorPos(10, 10)
}
Theme 0
foreach ($p in $pages) {
    Go $p
    Start-Sleep -Milliseconds 900
    Shot "dark-$p" $h
}
[void][Win]::PostMessageW($h, 0x8002, [IntPtr](($height - 60) * 65536 + $width - 300), [IntPtr] 0x7B)
Start-Sleep -Milliseconds 700
Shot 'dark-tray'
[void][Win]::PostMessageW($h, 0x1F, [IntPtr]::Zero, [IntPtr]::Zero)
Theme 1
Check 'still running after all pages' (Shown)
Go 'home'
Start-Sleep -Seconds 4
Measure-App 'Open' 10

# ---- Tidy Downloads, then take it back. ----
Go 'sort'
Start-Sleep -Milliseconds 1200
Write-Host "        click: $(Tap ($w - 90) 64)"
Shot 'sort-running' $h
Start-Sleep -Milliseconds 2000
Shot 'sort-done' $h
$after = Get-ChildItem $down -Recurse -File | ForEach-Object { $_.FullName } | Sort-Object
Check 'the sort button moved files' (@(Compare-Object $before $after).Count -gt 10)
$after | ForEach-Object { $_.Substring($down.Length + 1) } | Out-File (Join-Path $Out 'downloads-after.txt')
Write-Host "        click: $(Tap ([int]($w / 2) + 153) 749)"
Start-Sleep -Milliseconds 2000
Shot 'sort-undone' $h
$again = Get-ChildItem $down -Recurse -File | ForEach-Object { $_.FullName } | Sort-Object
Check 'undo puts every file back, the recycled ones too' (@(Compare-Object $before $again).Count -eq 0)

# ---- In the notification area. ----
[void][Win]::PostMessageW($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
Check 'closing hides the window' (Wait-For { -not (Shown) } 4)
Check 'and keeps it running' (@(Mine).Count -eq 1)
Start-Sleep -Seconds 4
Measure-App 'Hidden' 20
Start-Process $exe
Check 'opening it again brings the window back' (Wait-For { Shown } 4)
Start-Sleep -Milliseconds 600
Shot 'again' $h

# ---- Remove. ----
[void][Win]::SetWindowPos($h, [IntPtr](-2), 0, 0, 0, 0, 3)
Start-Process $exe '--uninstall'
Check 'the removal window opens' (Wait-For { Shown 'DNMINH.Care.Setup' } 6)
Start-Sleep -Milliseconds 700
Shot 'remove' (Window 'DNMINH.Care.Setup')
[void][Win]::PostMessageW((Window 'DNMINH.Care.Setup'), 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
Start-Sleep -Milliseconds 500
Start-Process $exe '--uninstall --silent' -Wait
Check 'everything stops' (Wait-For { @(Mine).Count -eq 0 } 30)
Check 'the program is gone' (-not (Test-Path $home_dir))
Check 'its data is gone' (-not (Test-Path (Join-Path $env:LOCALAPPDATA 'DNMINH Care')))
Check 'the shortcuts are gone' (-not (Test-Path $menu) -and -not (Test-Path $desk))
Check 'the registry is clean' (-not (Test-Path $entry) -and -not (Autostart))
Check 'no copy is left in Temp' (Wait-For { -not (Get-ChildItem $env:TEMP -Filter 'dnminh-care-remove*' -ErrorAction SilentlyContinue) } 5)

$facts.GetEnumerator() | ForEach-Object { "$($_.Key): $($_.Value)" } | Out-File (Join-Path $Out 'facts.txt')
if ($failed.Count) { Write-Host "`n$($failed.Count) failed:"; $failed | ForEach-Object { Write-Host "  $_" }; exit 1 }
Write-Host "`nAll good."
