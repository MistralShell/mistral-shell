# state of Windows' hidden-icons flyout
Add-Type 'using System;using System.Runtime.InteropServices;public static class Y{[DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern IntPtr FindWindow(string c,string t);[DllImport("user32.dll")]static extern bool IsWindowVisible(IntPtr h);public static bool Open(){return IsWindowVisible(FindWindow("TopLevelWindowForOverflowXamlIsland",null));}}'
"flyout open: $([Y]::Open())"
