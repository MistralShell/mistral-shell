param([string]$Out, [int]$H = 300, [string]$R = '') # R = "x,y,w,h" crop
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type 'using System.Runtime.InteropServices; public static class Dpi { [DllImport("user32.dll")] public static extern bool SetProcessDPIAware(); }'
[Dpi]::SetProcessDPIAware() | Out-Null
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$q = if ($R) { $R.Split(',') | % { [int]$_ } } else { 0, ($b.Bottom - $H), $b.Width, $H }
$bmp = New-Object System.Drawing.Bitmap $q[2], $q[3]
$g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($q[0], $q[1], 0, 0, $bmp.Size); $bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
