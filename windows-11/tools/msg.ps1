# Virtual input for tests: never touches the real mouse. -T window title, steps: "m x y" move, "c x y" click, "r x y" right click, "w x y n" wheel, "t text", "k vk", "s ms", "p name H" screenshot, "o a[:b]" --open
param([string]$T,[string[]]$S)
Add-Type @"
using System;using System.Runtime.InteropServices;
public static class U{[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string c,string t);[DllImport("user32.dll")]public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);[DllImport("user32.dll")]public static extern bool SetProcessDPIAware();
public static void P(string t,uint m,long w,int x,int y){var h=FindWindow("MistralShellWindow",t);if(h==IntPtr.Zero)Console.WriteLine("no window "+t);PostMessage(h,m,(IntPtr)w,(IntPtr)((y<<16)|(x&0xffff)));}}
"@
[U]::SetProcessDPIAware()|Out-Null
$exe=(Get-Process MistralShell|sort CPU -desc|select -First 1).Path; $sp="$env:TEMP"
foreach($s in $S){ $a=$s.Split(' '); switch -CaseSensitive ($a[0]) {
 'd' {[U]::P($T,0x201,1,$a[1],$a[2])} 'u' {[U]::P($T,0x202,0,$a[1],$a[2])}
 'C' {$v=([int]$a[1] -shl 16) -bor [int]$a[2]; & $exe --open "10:$v" | Out-Null; Start-Sleep -m 80}
 'm' {[U]::P($T,0x200,0,$a[1],$a[2])} 'c' {[U]::P($T,0x200,0,$a[1],$a[2]);[U]::P($T,0x201,1,$a[1],$a[2]);Start-Sleep -m 60;[U]::P($T,0x202,0,$a[1],$a[2])}
 'r' {[U]::P($T,0x200,0,$a[1],$a[2]);[U]::P($T,0x204,2,$a[1],$a[2]);[U]::P($T,0x205,0,$a[1],$a[2])} 'w' {[U]::P($T,0x201,1,$a[1],$a[2]);[U]::P($T,0x20A,([int]$a[3]*120) -shl 16,0,0);[U]::P($T,0x202,0,$a[1],$a[2])}
 't' {foreach($c in $s.Substring(2).ToCharArray()){[U]::P($T,0x102,[int]$c,0,0)}} 'k' {[U]::P($T,0x100,[int]$a[1],0,0)} 's' {Start-Sleep -m $a[1]} 'T' {$T=$s.Substring(2)} 'o' {& $exe --open $a[1]}
 'p' {& "$PSScriptRoot\shot.ps1" -Out "$sp\$($a[1]).png" -R $a[2]} } }
