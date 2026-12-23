# Temporary: how fast does Windows give back what an idle program no longer holds?
$ErrorActionPreference = 'Continue'
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class M {
  [DllImport("psapi.dll", SetLastError=true)] static extern bool EmptyWorkingSet(IntPtr h);
  [DllImport("kernel32.dll", SetLastError=true)] static extern IntPtr OpenProcess(uint a, bool i, int pid);
  [DllImport("kernel32.dll", SetLastError=true)] static extern bool SetProcessInformation(IntPtr h, int c, ref uint v, int n);
  [StructLayout(LayoutKind.Sequential)] public struct MEM { public uint len, load; public ulong tot, avail, a, b, c, d, e; }
  [DllImport("kernel32.dll")] static extern bool GlobalMemoryStatusEx(ref MEM m);
  [DllImport("ntdll.dll")] static extern int NtQuerySystemInformation(int c, IntPtr p, int n, out int r);
  [DllImport("ntdll.dll")] static extern int NtSetSystemInformation(int c, ref int v, int n);
  [DllImport("ntdll.dll")] static extern int RtlAdjustPrivilege(int p, bool on, bool thread, out bool was);
  public static int Admin() { bool w; int r = RtlAdjustPrivilege(13, true, false, out w); bool q; RtlAdjustPrivilege(5, true, false, out q); return r; }
  public static string Trim(int pid) { var h = OpenProcess(0x1F0FFF, false, pid); return EmptyWorkingSet(h) + " " + Marshal.GetLastWin32Error(); }
  public static bool Low(int pid, uint p) { var h = OpenProcess(0x1F0FFF, false, pid); return SetProcessInformation(h, 0, ref p, 4); }
  public static int List(int what) { return NtSetSystemInformation(80, ref what, 4); }
  public static ulong Avail() { var m = new MEM(); m.len = (uint)Marshal.SizeOf(m); GlobalMemoryStatusEx(ref m); return m.avail >> 20; }
  public static string Read() {
    var m = new MEM(); m.len = (uint)Marshal.SizeOf(m); GlobalMemoryStatusEx(ref m);
    IntPtr p = Marshal.AllocHGlobal(256); int r; int s = NtQuerySystemInformation(80, p, 176, out r);
    Func<int, long> q = i => Marshal.ReadInt64(p, i * 8) * 4096 >> 20;
    long standby = 0; for (int i = 5; i < 13; i++) standby += q(i);
    string t = string.Format("load {0}%  avail {1,6}  free {2,6}  modified {3,6}  standby {4,6}  low standby {5,6} (st {6:x})", m.load, m.avail >> 20, q(0) + q(1), q(2), standby, q(5) + q(6) + q(7) + q(8), s);
    Marshal.FreeHGlobal(p); return t;
  }
}
'@
"privilege: $([M]::Admin())"
(Get-CimInstance Win32_OperatingSystem).Caption
Get-MMAgent | Out-String
Get-CimInstance Win32_PageFileUsage | Format-List Name, AllocatedBaseSize, CurrentUsage | Out-String
$fill = @'
param($mb, $kind)
Add-Type "using System; public static class F { public static byte[][] Go(int mb, bool noise) { var a = new byte[mb][]; var r = new Random(1); var one = new byte[1 << 20]; if (noise) r.NextBytes(one); else for (int i = 0; i < one.Length; i++) one[i] = (byte)(i / 64 % 40 + 48); for (int i = 0; i < mb; i++) { a[i] = new byte[1 << 20]; Buffer.BlockCopy(one, 0, a[i], 0, 1 << 20); for (int k = 0; k < 1 << 20; k += 4096) a[i][k] = (byte)(i + k); } return a; } }"
$x = [F]::Go($mb, $kind -eq 'noise'); 'full'; Start-Sleep 600; $x.Length
'@
Set-Content fill.ps1 $fill
function Hold([int] $mb, [string] $kind) {
    $i = New-Object System.Diagnostics.ProcessStartInfo 'pwsh', "-NoProfile -File fill.ps1 $mb $kind"
    $i.RedirectStandardOutput = $true; $i.UseShellExecute = $false
    $p = [System.Diagnostics.Process]::Start($i)
    [void]$p.StandardOutput.ReadLine(); $p
}
function Watch([int] $seconds, $p) {
    $t = Get-Date
    foreach ($s in 0, 0.3, 1, 2, 4, 7, 10, 15, 20, 30, 45, 60) {
        if ($s -gt $seconds) { break }
        while (((Get-Date) - $t).TotalSeconds -lt $s) { Start-Sleep -Milliseconds 20 }
        $p.Refresh()
        $z = Get-Process 'Memory Compression' -ErrorAction SilentlyContinue
        "  {0,4} s  app {1,5}  store {2,5}  {3}" -f $s, [int]($p.WorkingSet64 / 1MB), [int]($z.WorkingSet64 / 1MB), [M]::Read()
    }
}
function Round([string] $name, [int] $mb, [string] $kind, [int] $seconds, [scriptblock] $then) {
    "`n== $name"
    $p = Hold $mb $kind
    Start-Sleep 2
    "  before        $([M]::Read())"
    & $then $p
    Watch $seconds $p
    $p.Kill(); $p.WaitForExit(); Start-Sleep 1
}
Round 'A: 2 GB noise, plenty of memory' 2000 noise 30 { param($p) "  trim $([M]::Trim($p.Id))" }
Round 'B: the same with very low memory priority first' 2000 noise 15 { param($p) "  low $([M]::Low($p.Id, 1)) trim $([M]::Trim($p.Id))" }
Round 'C: trim, then flush the modified list as administrator' 2000 noise 10 { param($p) "  trim $([M]::Trim($p.Id))"; Start-Sleep 1; "  $([M]::Read())"; "  flush $([M]::List(3))" }
"`n== compression on"
Enable-MMAgent -MemoryCompression 2>&1 | Out-String
(Get-MMAgent).MemoryCompression
Round 'D: 2 GB text, plenty of memory' 2000 text 30 { param($p) "  trim $([M]::Trim($p.Id))" }
$hog = [math]::Max(100, [M]::Avail() - 4200)
"`nhog of $hog MB"
$h = Hold $hog text
Round 'E: 2 GB text with 2 GB left' 2000 text 60 { param($p) "  trim $([M]::Trim($p.Id))" }
Round 'F: 2 GB noise with 2 GB left' 2000 noise 30 { param($p) "  trim $([M]::Trim($p.Id))" }
$more = Hold ([math]::Max(100, [M]::Avail() - 2900)) text
Round 'G: 2 GB text with 900 MB left' 2000 text 30 { param($p) "  trim $([M]::Trim($p.Id))" }
$h.Kill(); $more.Kill()
