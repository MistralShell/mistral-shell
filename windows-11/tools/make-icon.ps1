param([string]$Out)
Add-Type -AssemblyName System.Drawing
function New-RoundRect([float]$x,[float]$y,[float]$w,[float]$h,[float]$r){
  $p = New-Object System.Drawing.Drawing2D.GraphicsPath
  $d = $r*2
  $p.AddArc($x,$y,$d,$d,180,90); $p.AddArc($x+$w-$d,$y,$d,$d,270,90)
  $p.AddArc($x+$w-$d,$y+$h-$d,$d,$d,0,90); $p.AddArc($x,$y+$h-$d,$d,$d,90,90)
  $p.CloseFigure(); return $p
}
$sizes = 256,64,48,32,16
$pngs = @()
foreach($s in $sizes){
  $bmp = New-Object System.Drawing.Bitmap $s,$s
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = 'AntiAlias'; $g.Clear([System.Drawing.Color]::Transparent)
  $k = $s/256.0
  $bg = New-RoundRect (8*$k) (8*$k) (240*$k) (240*$k) (60*$k)
  $br = New-Object System.Drawing.Drawing2D.LinearGradientBrush ([System.Drawing.PointF]::new(0,0)),([System.Drawing.PointF]::new($s,$s)),([System.Drawing.Color]::FromArgb(255,124,92,255)),([System.Drawing.Color]::FromArgb(255,40,200,255))
  $g.FillPath($br,$bg)
  $hl = New-Object System.Drawing.Drawing2D.LinearGradientBrush ([System.Drawing.PointF]::new(0,0)),([System.Drawing.PointF]::new(0,$s*0.6)),([System.Drawing.Color]::FromArgb(90,255,255,255)),([System.Drawing.Color]::FromArgb(0,255,255,255))
  $g.FillPath($hl,$bg)
  $dock = New-RoundRect (40*$k) (150*$k) (176*$k) (52*$k) (26*$k)
  $g.FillPath((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(235,255,255,255))),$dock)
  $dot = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255,124,92,255))
  foreach($i in 0..2){ $g.FillEllipse($dot, (70+$i*46)*$k, 160*$k, 32*$k, 32*$k) }
  $g.FillEllipse((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255,255,255,255))), 98*$k, 72*$k, 60*$k, 60*$k)
  $g.Dispose()
  $ms = New-Object System.IO.MemoryStream
  $bmp.Save($ms,[System.Drawing.Imaging.ImageFormat]::Png)
  $pngs += ,($ms.ToArray()); $bmp.Dispose()
}
$fs = [System.IO.File]::Create($Out); $bw = New-Object System.IO.BinaryWriter $fs
$bw.Write([UInt16]0); $bw.Write([UInt16]1); $bw.Write([UInt16]$sizes.Count)
$offset = 6 + 16*$sizes.Count
for($i=0;$i -lt $sizes.Count;$i++){
  $s=$sizes[$i]; $b = if($s -ge 256){0}else{$s}
  $bw.Write([byte]$b); $bw.Write([byte]$b); $bw.Write([byte]0); $bw.Write([byte]0)
  $bw.Write([UInt16]1); $bw.Write([UInt16]32); $bw.Write([UInt32]$pngs[$i].Length); $bw.Write([UInt32]$offset)
  $offset += $pngs[$i].Length
}
foreach($p in $pngs){ $bw.Write($p) }
$bw.Close()
