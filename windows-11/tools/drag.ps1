param([int]$X1, [int]$Y1, [int]$X2, [int]$Y2, [string]$Shot)
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class DragM { [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y); [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
 [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e); }
"@
[DragM]::SetProcessDPIAware() | Out-Null
[DragM]::SetCursorPos($X1, $Y1) | Out-Null; Start-Sleep -Milliseconds 150
[DragM]::mouse_event(0x2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 120
$n = 40
for ($i = 1; $i -le $n; $i++) {
  [DragM]::SetCursorPos([int]($X1 + ($X2 - $X1) * $i / $n), [int]($Y1 + ($Y2 - $Y1) * $i / $n)) | Out-Null
  Start-Sleep -Milliseconds 18
}
Start-Sleep -Milliseconds 400
if ($Shot) { powershell -ExecutionPolicy Bypass -File "$PSScriptRoot\shot.ps1" -Out ($Shot -replace '\.png$', '-hover.png') }
[DragM]::mouse_event(0x4, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 900
[DragM]::SetCursorPos(300, 300) | Out-Null
Start-Sleep -Milliseconds 500
if ($Shot) { powershell -ExecutionPolicy Bypass -File "$PSScriptRoot\shot.ps1" -Out $Shot }
