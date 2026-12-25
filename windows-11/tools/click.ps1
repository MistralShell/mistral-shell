param([int]$X, [int]$Y, [ValidateSet('left','right')][string]$Button = 'left', [int]$WaitMs = 600, [string]$Shot, [int]$H = 560)
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class ClickM { [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y); [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
 [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e); }
"@
[ClickM]::SetProcessDPIAware() | Out-Null
[ClickM]::SetCursorPos($X, $Y) | Out-Null; Start-Sleep -Milliseconds 200
[ClickM]::SetCursorPos($X + 1, $Y) | Out-Null; Start-Sleep -Milliseconds 120
$down, $up = if ($Button -eq 'right') { 8, 16 } else { 2, 4 }
[ClickM]::mouse_event($down, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 50
[ClickM]::mouse_event($up, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds $WaitMs
if ($Shot) { powershell -ExecutionPolicy Bypass -File "$PSScriptRoot\shot.ps1" -Out $Shot -H $H }
