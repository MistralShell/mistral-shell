# opens a small window, minimizes and restores it, checks that it always comes back to its place
Add-Type @"
using System;using System.Runtime.InteropServices;
public static class W{public struct R{public int l,t,r,b;}[DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out R r);[DllImport("user32.dll")]public static extern bool ShowWindowAsync(IntPtr h,int c);[DllImport("user32.dll")]public static extern bool IsIconic(IntPtr h);
public struct A{public int c,m;}[DllImport("user32.dll")]public static extern bool SystemParametersInfo(int a,int p,ref A i,int f);
public static string P(IntPtr h){R r;GetWindowRect(h,out r);return r.l+","+r.t+" "+(r.r-r.l)+"x"+(r.b-r.t)+(IsIconic(h)?" min":"");}
public static int Anim(){var a=new A{c=8};SystemParametersInfo(0x48,8,ref a,0);return a.m;}}
"@
"windows' own animation: $([W]::Anim()) (0 = ours is on)"
$p=Start-Process charmap -PassThru; $h=[IntPtr]::Zero; while($h -eq [IntPtr]::Zero){Start-Sleep -m 15;$p.Refresh();$h=$p.MainWindowHandle}
$o=@(); 1..14|%{ $o+=[W]::P($h); Start-Sleep -m 50 }; "open:     " + (($o|select -Unique) -join ' | '); "          ends at "+$o[-1]
[W]::ShowWindowAsync($h,6)|Out-Null; Start-Sleep -m 700; "minimize: "+[W]::P($h)
[W]::ShowWindowAsync($h,9)|Out-Null; $o=@(); 1..14|%{ $o+=[W]::P($h); Start-Sleep -m 50 }; "restore:  " + (($o|select -Unique) -join ' | '); "          ends at "+$o[-1]
Stop-Process -Id $p.Id
