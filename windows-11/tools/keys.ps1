# presses the hidden-icons arrow in our dock and reports where Windows' flyout landed
Add-Type @"
using System;using System.Text;using System.Runtime.InteropServices;
public static class K{public struct R{public int l,t,r,b;}
[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string c,string t);static IntPtr Fly(){return FindWindow("TopLevelWindowForOverflowXamlIsland",null);}[DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out R r);[DllImport("user32.dll")]public static extern bool SetProcessDPIAware();[DllImport("user32.dll")]public static extern bool IsWindowVisible(IntPtr h);[DllImport("user32.dll")]public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
public static string S(){var h=Fly();if(h==IntPtr.Zero||!IsWindowVisible(h))return "hidden";R r;GetWindowRect(h,out r);return r.l+","+r.t+" "+(r.r-r.l)+"x"+(r.b-r.t);}
public static void C(string t,int sx,int sy){var h=FindWindow("MistralShellWindow",t);R r;GetWindowRect(h,out r);var l=(IntPtr)(((sy-r.t)<<16)|(sx-r.l));PostMessage(h,0x200,IntPtr.Zero,l);PostMessage(h,0x201,(IntPtr)1,l);System.Threading.Thread.Sleep(70);PostMessage(h,0x202,IntPtr.Zero,l);}}
"@
[K]::SetProcessDPIAware()|Out-Null; "start: "+[K]::S()
[K]::C('Mistral Shell Dock',$args[0],973); $o=@(); 1..26|%{$o+=[K]::S(); Start-Sleep -m 50}; "tray flyout over 1.3 s: "+(($o|group|%{"$($_.Name) x$($_.Count)"}) -join ' | ')
& "$PSScriptRoot\shot.ps1" -Out "$env:TEMP\tray.png" -R '900,640,900,380'
[K]::C('Mistral Shell Dock',$args[0],973); Start-Sleep -m 700; "after 2nd press: "+[K]::S()
