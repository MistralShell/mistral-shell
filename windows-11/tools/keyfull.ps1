# Windows key opens/closes our Start; dock hides for a fullscreen window and returns
Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System;using System.Runtime.InteropServices;public static class G{public struct R{public int l,t,r,b;}
[DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern IntPtr FindWindow(string c,string t);[DllImport("user32.dll")]static extern bool GetWindowRect(IntPtr h,out R r);[DllImport("user32.dll")]public static extern bool SetProcessDPIAware();[DllImport("user32.dll")]static extern bool IsWindowVisible(IntPtr h);[DllImport("user32.dll")]static extern void keybd_event(byte k,byte s,uint f,UIntPtr e);
public static string S(string t){var h=FindWindow("MistralShellWindow",t);if(h==IntPtr.Zero)return "none";R r;GetWindowRect(h,out r);return "vis="+IsWindowVisible(h)+" "+r.l+","+r.t+" "+(r.r-r.l)+"x"+(r.b-r.t);}
public static void Win(){keybd_event(0x5B,0,1,UIntPtr.Zero);System.Threading.Thread.Sleep(60);keybd_event(0x5B,0,3,UIntPtr.Zero);}}
"@
[G]::SetProcessDPIAware()|Out-Null; $d="$env:TEMP"
"start before: "+[G]::S('Mistral Shell Start'); [G]::Win(); Start-Sleep -m 900; "after Win: "+[G]::S('Mistral Shell Start')
& "$PSScriptRoot\shot.ps1" -Out "$d\k1.png" -H 900; [G]::Win(); Start-Sleep -m 900; "after 2nd Win: "+[G]::S('Mistral Shell Start')
"dock: "+[G]::S('Mistral Shell Dock')
$f=New-Object Windows.Forms.Form; $f.FormBorderStyle='None'; $f.BackColor='DarkGreen'; $f.TopMost=$false; $f.StartPosition='Manual'; $f.Bounds=[Windows.Forms.Screen]::PrimaryScreen.Bounds
$f.Show(); $f.Activate(); 1..40|%{[Windows.Forms.Application]::DoEvents(); Start-Sleep -m 50}
"dock in fullscreen: "+[G]::S('Mistral Shell Dock'); & "$PSScriptRoot\shot.ps1" -Out "$d\k2.png" -H 900; $f.Close(); Start-Sleep -m 1800
"dock after: "+[G]::S('Mistral Shell Dock'); & "$PSScriptRoot\shot.ps1" -Out "$d\k3.png" -H 900
