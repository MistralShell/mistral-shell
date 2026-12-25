# checks the taskbar shortcut: normal, with the main program frozen, and after the main program is killed (only the copy started from this project)
Add-Type 'using System;using System.Runtime.InteropServices;public static class G{[DllImport("user32.dll")]static extern void keybd_event(byte k,byte s,uint f,IntPtr e);[DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern IntPtr FindWindow(string c,string t);[DllImport("user32.dll")]static extern bool IsWindowVisible(IntPtr h);[DllImport("ntdll.dll")]public static extern int NtSuspendProcess(IntPtr h);[DllImport("ntdll.dll")]public static extern int NtResumeProcess(IntPtr h);public static bool Bar(){return IsWindowVisible(FindWindow("Shell_TrayWnd",null));}public static void Keys(){byte[] k={0x11,0x5B,0x5A};foreach(var x in k)keybd_event(x,0,0,IntPtr.Zero);System.Threading.Thread.Sleep(40);for(int i=2;i>=0;i--)keybd_event(k[i],0,2,IntPtr.Zero);}}'
$all=Get-Process MistralShell|sort CPU -desc; $p=$all[0]; if($p.Path -notlike '*MistralShellRust*'){'not the test copy';exit}
"start: taskbar $([G]::Bar()), processes $($all.Count)"
[G]::Keys(); Start-Sleep -m 900; "after shortcut:        $([G]::Bar())"
[G]::Keys(); Start-Sleep -m 900; "after 2nd shortcut:    $([G]::Bar())"
[void][G]::NtSuspendProcess($p.Handle); [G]::Keys(); Start-Sleep -m 2500; "frozen, shortcut:      $([G]::Bar())"; [G]::Keys(); Start-Sleep -m 2500; "frozen, 2nd shortcut:  $([G]::Bar())"; [void][G]::NtResumeProcess($p.Handle); Start-Sleep -m 900; "awake again:           $([G]::Bar())"
if([G]::Bar()){[G]::Keys(); Start-Sleep -m 900}; "hidden before the kill: $([G]::Bar())"
Stop-Process -Id $p.Id -Force; Start-Sleep -m 1500; "after the kill:        $([G]::Bar()), processes left $(@(Get-Process MistralShell -EA 0).Count)"
