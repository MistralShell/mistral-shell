param([int]$ProcId)
Add-Type @"
using System; using System.Text; using System.Runtime.InteropServices;
public static class W {
  public delegate bool P(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(P p, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int m);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  public struct RECT { public int L,T,R,B; }
}
"@
[W]::SetProcessDPIAware() | Out-Null
[W]::EnumWindows({ param($h,$l) $pid2=0; [W]::GetWindowThreadProcessId($h,[ref]$pid2) | Out-Null
  if($pid2 -eq $ProcId){ $r=New-Object W+RECT; [W]::GetWindowRect($h,[ref]$r)|Out-Null; $sb=New-Object Text.StringBuilder 200; [W]::GetWindowText($h,$sb,200)|Out-Null
    Write-Host ("{0} vis={1} [{2},{3} - {4},{5}] '{6}'" -f $h,[W]::IsWindowVisible($h),$r.L,$r.T,$r.R,$r.B,$sb) }
  $true }, [IntPtr]::Zero) | Out-Null

