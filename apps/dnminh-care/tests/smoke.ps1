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
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint id);
    /// Class and process of the window at this place.
    public static object[] Under(int x, int y) {
        var h = WindowFromPoint(new POINT { X = x, Y = y }); uint id; GetWindowThreadProcessId(h, out id);
        var s = new System.Text.StringBuilder(64); GetClassNameW(h, s, 64);
        return new object[] { s.ToString(), (int)id };
    }
    [DllImport("user32.dll")] static extern void keybd_event(byte k, byte scan, uint flags, UIntPtr extra);
    public static void Escape() { keybd_event(0x1B, 0, 0, UIntPtr.Zero); keybd_event(0x1B, 0, 2, UIntPtr.Zero); }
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

# Above whatever else this machine has open, so clicks land where they should.
function Raise([IntPtr] $h) { [void][Win]::SetWindowPos($h, [IntPtr](-1), 0, 0, 0, 0, 0x13); Start-Sleep -Milliseconds 200 }
# A part of the window as a short text: the same text means the same picture.
function Look([IntPtr] $h, [int] $x, [int] $y, [int] $w, [int] $t) {
    $r = Rect $h
    $b = New-Object System.Drawing.Bitmap $w, $t
    $g = [System.Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen($r.L + $x, $r.T + $y, 0, 0, $b.Size)
    $s = New-Object IO.MemoryStream
    $b.Save($s, [System.Drawing.Imaging.ImageFormat]::Bmp)
    $g.Dispose(); $b.Dispose()
    [BitConverter]::ToString([Security.Cryptography.SHA256]::HashData($s.ToArray()), 0, 6)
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
function Put([string] $p, [int] $days, [int] $kb, [int] $seed) {
    New-Item -ItemType Directory -Force (Split-Path $p) | Out-Null
    $bytes = New-Object byte[] ($kb * 1000); (New-Object Random $seed).NextBytes($bytes)
    [IO.File]::WriteAllBytes($p, $bytes)
    $when = (Get-Date).AddDays(-$days)
    (Get-Item -LiteralPath $p).CreationTime = $when; (Get-Item -LiteralPath $p).LastWriteTime = $when
}
foreach ($f in $files) {
    Put (Join-Path $down $f[0]) $f[1] $f[2] $(if ($f[0] -like 'Bài tập*') { 7 } else { $f[0].GetHashCode() })
}
$before = Get-ChildItem $down -Recurse -File | ForEach-Object { $_.FullName } | Sort-Object
# The same film twice, one that only looks like it, and what a chat app leaves behind.
$film = Join-Path ([Environment]::GetFolderPath('MyVideos')) 'Đà Lạt\Chuyến đi.mp4'
$spare = Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'Chuyến đi (1).mp4'
Put $film 200 41000 5
Put $spare 90 41000 5
Put (Join-Path (Split-Path $film) 'Chuyến đi khác.mp4') 90 41000 6
$zalo = Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'Zalo Received Files'
1..14 | ForEach-Object { Put (Join-Path $zalo "z$_$(('.jpg', '.pdf', '.docx', '.mp4')[$_ % 4])") (20 + $_) (30 * $_) $_ }

# A program without a window that holds on to memory, like many that start with Windows.
$idle = Join-Path $env:LOCALAPPDATA 'Programs\PhotoSync\PhotoSync.exe'
New-Item -ItemType Directory -Force (Split-Path $idle) | Out-Null
$code = @'
using System; using System.Threading;
[assembly: System.Reflection.AssemblyTitle("PhotoSync")]
[assembly: System.Reflection.AssemblyProduct("PhotoSync")]
static class P { static byte[][] a; static void Main(string[] args) {
    a = new byte[args.Length > 0 ? 300 : 900][]; var r = new Random(1);
    // Half noise, half zeros: about what the memory of real programs compresses to.
    for (int i = 0; i < a.Length; i++) { a[i] = new byte[1 << 20]; var b = new byte[2048]; for (int k = 0; k < 1 << 20; k += 4096) { r.NextBytes(b); Buffer.BlockCopy(b, 0, a[i], k, 2048); } }
    // At work without looking at its memory again: only the CPU tells that it is busy.
    for (long n = 0; args.Length > 0; n++) if (n < 0) break;
    Thread.Sleep(Timeout.Infinite); GC.KeepAlive(a);
} }
'@
$env:CODE = $code; $env:TARGET = $idle
powershell -NoProfile -Command 'Add-Type -TypeDefinition $env:CODE -OutputAssembly $env:TARGET -OutputType WindowsApplication'
Start-Process $idle
$busy = Join-Path $env:LOCALAPPDATA 'Programs\ClipRender\ClipRender.exe'
New-Item -ItemType Directory -Force (Split-Path $busy) | Out-Null
Copy-Item $idle $busy

Write-Host "        modes: $([Win]::Resolution(1920, 1200))"
Start-Sleep -Milliseconds 800
Add-Type -AssemblyName System.Windows.Forms
$screen = [System.Windows.Forms.SystemInformation]::PrimaryMonitorSize
$width, $height = $screen.Width, $screen.Height
# A fresh Windows 11 greets with questions about privacy, then opens its Start menu.
$calm = 0
foreach ($i in 1..40) {
    $class, $id = [Win]::Under($width / 2, $height / 2)
    if ($class -eq 'Windows.UI.Core.CoreWindow') {
        $calm = 0
        $name = (Get-Process -Id $id).Name
        Write-Host "        closing $name"
        if ($name -eq 'WWAHost') { Stop-Process -Name WWAHost, UserOOBEBroker -Force -ErrorAction SilentlyContinue } else { [Win]::Escape() }
    } elseif (++$calm -ge 7) { break }
    Start-Sleep -Milliseconds 700
}
(New-Object -ComObject Shell.Application).MinimizeAll()
Start-Sleep -Milliseconds 1000
Shot 'desktop'
Note 'Windows' ((Get-CimInstance Win32_OperatingSystem).Caption + ' ' + [Environment]::OSVersion.Version)
Note 'Screen' "$width x $height"
Note 'Installer (MB)' ([math]::Round((Get-Item $Setup).Length / 1MB, 2))

# ---- What an antivirus makes of an unsigned program that tends to other programs. ----
$mp = Get-ChildItem "$env:ProgramData\Microsoft\Windows Defender\Platform\*\MpCmdRun.exe", "$env:ProgramFiles\Windows Defender\MpCmdRun.exe" -ErrorAction SilentlyContinue | Select-Object -Last 1
if ($mp) {
    & $mp -SignatureUpdate | Out-Null
    $said = & $mp -Scan -ScanType 3 -File (Resolve-Path $Setup).Path -DisableRemediation | Out-String
    Note 'Microsoft Defender' ("{0}, signatures {1}" -f (($said -split "`r?`n" | Where-Object { $_ -match 'threat|fail|error' }) -join ' '), (Get-MpComputerStatus -ErrorAction SilentlyContinue).AntivirusSignatureVersion)
    Check 'Microsoft Defender finds nothing in it' ($LASTEXITCODE -ne 2)
}

# ---- Install. ----
$home_dir = Join-Path $env:LOCALAPPDATA 'Programs\DNMINH Care'
$exe = Join-Path $home_dir 'dnminh-care.exe'
$entry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\DNMINH Care'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$menu = Join-Path ([Environment]::GetFolderPath('Programs')) 'DNMINH Care.lnk'
$desk = Join-Path ([Environment]::GetFolderPath('Desktop')) 'DNMINH Care.lnk'
function Autostart { (Get-ItemProperty $run -ErrorAction SilentlyContinue).'DNMINH Care' }

# The test signed in long ago; let the app take it for a moment ago, so that it measures what started since.
$env:DNMINH_CARE_SIGNED_IN = '1000000'
Start-Process $Setup
Check 'the installer opens' (Wait-For { Shown 'DNMINH.Care.Setup' } 10)
Start-Sleep -Milliseconds 700
$h = Window 'DNMINH.Care.Setup'
Raise $h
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
$w, $tall = [math]::Min(1160, $width), [math]::Min(800, $height - 48)
[void][Win]::SetWindowPos($h, [IntPtr](-1), [int](($width - $w) / 2), [int](($height - 48 - $tall) / 2), $w, $tall, 0)
function Go([string] $page) { Start-Process $exe "--page $page" }
# In the window's own coordinates, as seen on the screenshots.
function Tap([int] $x, [int] $y) { $r = Rect $h; $s = [Win]::Click($r.L + $x, $r.T + $y); Start-Sleep -Milliseconds 700; $s }
# Since 1.4.0 the measurements of the local drives have a file of their own.
$growth = Join-Path $env:LOCALAPPDATA 'DNMINH Care\growth-local.json'
$t = Get-Date
Go 'space'
while (-not (Test-Path $growth) -and ((Get-Date) - $t).TotalSeconds -lt 420) { Start-Sleep -Milliseconds 500; Shot 'measuring' $h }
Note 'Measuring the disks (s)' ([math]::Round(((Get-Date) - $t).TotalSeconds, 1))
Check 'the disks get measured' (Test-Path $growth)
Start-Sleep -Milliseconds 500
if (Test-Path $growth) { Note 'What it remembers (KB)' ([math]::Round((Get-Item $growth).Length / 1KB)) }
$t = Get-Date
Check 'large files get compared' (Wait-For { Test-Path (Join-Path $env:LOCALAPPDATA 'DNMINH Care\twins.json') } 60)
Note 'Comparing large files (s)' ([math]::Round(((Get-Date) - $t).TotalSeconds, 1))

# ---- Look at every page. ----
[void][Win]::SetCursorPos(10, 10)
$pages = 'home', 'perf', 'memory', 'background:0', 'background:1', 'space:0', 'space:1', 'space:2', 'space:3', 'sort', 'apps:0', 'apps:1', 'power', 'dock', 'settings'
foreach ($p in $pages) {
    Go $p
    Start-Sleep -Milliseconds 1100
    Shot "light-$($p -replace ':', '-')" $h
}
Theme 0
foreach ($p in 'home', 'perf', 'memory', 'background:0', 'space:0', 'space:1', 'space:2', 'sort', 'apps:0', 'power', 'dock', 'settings') {
    Go $p
    Start-Sleep -Milliseconds 900
    Shot "dark-$($p -replace ':', '-')" $h
}
[void][Win]::PostMessageW($h, 0x8002, [IntPtr](($height - 60) * 65536 + $width - 300), [IntPtr] 0x7B)
Start-Sleep -Milliseconds 700
Shot 'dark-tray'
[void][Win]::PostMessageW($h, 0x1F, [IntPtr]::Zero, [IntPtr]::Zero)
Theme 1
Check 'still running after all pages' (Shown)

# ---- A button inside a row of a list: it gets the click, and the folder opens. ----
function Folders { @((New-Object -ComObject Shell.Application).Windows() | Where-Object { $_.LocationURL -like 'file:*' }) }
Go 'space:2'
Start-Sleep -Milliseconds 1200
$open = @(Folders).Count
# Below the tabs and the drives come the line that picks the drives to compare, the heading
# "Trùng nhau", and then the first row.
Write-Host "        click: $(Tap 1082 312)"
Check 'the folder button in a list opens the folder' (Wait-For { @(Folders).Count -gt $open } 20)
Folders | ForEach-Object { Write-Host "        opened: $($_.LocationURL)"; $_.Quit() }
[void](Wait-For { @(Folders).Count -eq 0 } 5)
Raise $h
Go 'home'
Start-Sleep -Seconds 4
Measure-App 'Open' 10

# ---- Hand back idle memory. ----
function Held([string] $name = 'PhotoSync') { $p = Get-Process $name -ErrorAction SilentlyContinue; if ($p) { [int]($p.WorkingSet64 / 1MB) } else { 0 } }
function Free { [int]((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory / 1KB) }
$render = Start-Process $busy 'busy' -PassThru
[void](Wait-For { (Held 'ClipRender') -gt 300 } 20)
Start-Sleep -Seconds 5
Note 'An idle program holds (MB)' (Held)
Note 'A busy one holds (MB)' (Held 'ClipRender')
$had = Free
Shot 'optimize-before' $h
Write-Host "        click: $(Tap 319 372)"
Start-Sleep -Milliseconds 3200
Shot 'optimize-after' $h
Note 'After "Tối ưu" it holds (MB)' (Held)
Note 'More memory available (MB)' ((Free) - $had)
Check 'the button takes memory from an idle program' ((Held) -lt 200)
Check 'and leaves it running' (@(Get-Process PhotoSync -ErrorAction SilentlyContinue).Count -eq 1)
Note 'The busy one still holds (MB)' (Held 'ClipRender')
Check 'a program at work keeps its memory' ((Held 'ClipRender') -gt 290)
Stop-Process -Id $render.Id

# ---- Walk into a folder on the map and back. ----
Go 'space:1'
Start-Sleep -Milliseconds 900
$was = Look $h 100 196 260 36
[void](Tap 200 400)
Shot 'map-inside' $h
Check 'a tile of the map opens at once' ((Look $h 100 196 260 36) -ne $was)

# ---- Remove the second copy of the film. ----
Go 'space:2'
Start-Sleep -Milliseconds 1200
[void](Tap 137 262)
Shot 'twins-ticked' $h
[void](Tap ($w - 118) 205)
Shot 'twins-ask' $h
[void](Tap ([int]($w / 2) + 118) ([int]($tall / 2) + 58))
Check 'the second copy goes' (Wait-For { -not (Test-Path -LiteralPath $spare) } 5)
Check 'the first copy stays' (Test-Path -LiteralPath $film)
Start-Sleep -Milliseconds 600
Shot 'twins-gone' $h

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
$lost = @(Compare-Object $before $again)
$lost | ForEach-Object { Write-Host "        $($_.SideIndicator) $($_.InputObject)" }
Check 'undo puts every file back, the recycled ones too' ($lost.Count -eq 0)

# ---- The quick way reads the drives' own tables. ----
# Here the app has administrator rights already, so Windows has nothing to ask.
Go 'space:2'
Start-Sleep -Milliseconds 1200
$stamp = if (Test-Path $growth) { (Get-Item $growth).LastWriteTimeUtc } else { [datetime]::MinValue }
$t = Get-Date
Write-Host "        click: $(Tap 1073 62)"
Shot 'quick' $h
$quick = Wait-For { (Test-Path $growth) -and (Get-Item $growth).LastWriteTimeUtc -gt $stamp } 300
Note 'Measuring the quick way (s)' ([math]::Round(((Get-Date) - $t).TotalSeconds, 1))
Check 'the quick way measures the disks too' $quick
Go 'space:1'
Start-Sleep -Milliseconds 1500
Shot 'quick-map' $h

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

# ---- Closed for good and wanted again at once. ----
# A program that starts with Windows and works hard from its first second.
Set-ItemProperty $run 'ClipRender' "`"$busy`" busy"
$render = Start-Process $busy 'busy' -PassThru
Start-Sleep -Seconds 4
$old = (Mine | Select-Object -First 1).Id
Start-Process $exe '--quit' -Wait
Start-Process $exe
Check 'it opens again right after closing' (Wait-For { (Shown) -and -not (Get-Process -Id $old -ErrorAction SilentlyContinue) } 25)
$h = Window
$state = Join-Path $env:LOCALAPPDATA 'DNMINH Care\state.json'
# The app watches the first three minutes of a desktop. One that crashed and came back a moment ago keeps it waiting.
$shell = Get-Process explorer -ErrorAction SilentlyContinue | Sort-Object StartTime | Select-Object -First 1
$age = if ($shell) { ((Get-Date) - $shell.StartTime).TotalSeconds } else { 0 }
Note 'Desktop up for (s)' ([math]::Round($age))
$measured = Wait-For { (Test-Path $state) -and ((Get-Content $state -Raw) -like '*cliprender*') } (20 + [math]::Max(0, 180 - $age))
if (-not $measured) {
    $boot = if (Test-Path $state) { (Get-Content $state -Raw | ConvertFrom-Json).boot }
    Write-Host "        remembered at $($boot.at): $(($boot.costs | ForEach-Object { "$(Split-Path $_.path -Leaf) $($_.cpu)" }) -join ', ')"
    Get-Process ClipRender, explorer -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "        $($_.Name) $($_.Id) since $($_.StartTime)" }
}
Check 'what starts with Windows gets measured' $measured
Go 'background:1'
Start-Sleep -Milliseconds 1500
Shot 'startup-cost' $h
Stop-Process -Id $render.Id
Remove-ItemProperty $run 'ClipRender'

# ---- Install over a running copy, as an update does. ----
[void][Win]::SetWindowPos($h, [IntPtr](-2), 0, 0, 0, 0, 3)
$old = (Mine | Select-Object -First 1).Id
Set-ItemProperty $entry DisplayVersion '1.0.0'
Start-Process $Setup
Check 'the installer opens beside the app' (Wait-For { Shown 'DNMINH.Care.Setup' } 10)
Start-Sleep -Milliseconds 700
$s = Window 'DNMINH.Care.Setup'
Raise $s
Shot 'update' $s
$r = Rect $s
[void][Win]::Click(($r.L + $r.R) / 2, $r.B - 58)
Check 'the update replaces the running copy' (Wait-For { (Shown) -and (@(Mine | Where-Object Id -eq $old).Count -eq 0) } 30)
Check 'the new version is registered' ((Get-ItemProperty $entry).DisplayVersion -eq (Get-Item $exe).VersionInfo.ProductVersion)
Check 'what it learned stays' (Test-Path $growth)
$alone = Wait-For { @(Get-ChildItem $home_dir).Count -eq 1 } 30
if (-not $alone) { Write-Host "        beside it: $((Get-ChildItem $home_dir).Name -join ', ')" }
Check 'nothing is left beside it' $alone

# ---- Remove. ----
Stop-Process -Name PhotoSync -ErrorAction SilentlyContinue
Start-Process $exe '--uninstall'
Check 'the removal window opens' (Wait-For { Shown 'DNMINH.Care.Setup' } 25)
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
