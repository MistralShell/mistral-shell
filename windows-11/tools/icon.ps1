# assets/logo-full.png -> dock.ico (all sizes) and logo128.png (used inside the app)
Add-Type -AssemblyName System.Drawing
$a=Join-Path $PSScriptRoot '..\assets'; $b=[Drawing.Bitmap]::FromFile((Resolve-Path "$a\logo-full.png")); $sizes=16,20,24,32,40,48,64,128,256; $data=@()
foreach($s in $sizes){ if($s -le 48){$r=New-Object Drawing.Rectangle 62,150,900,820}else{$r=New-Object Drawing.Rectangle 20,40,984,984}
 $i=New-Object Drawing.Bitmap $s,$s; $g=[Drawing.Graphics]::FromImage($i); $g.InterpolationMode='HighQualityBicubic'; $g.PixelOffsetMode='HighQuality'; $h=[int]($s*$r.Height/$r.Width)
 $g.DrawImage($b,(New-Object Drawing.Rectangle 0,([int](($s-$h)/2)),$s,$h),$r,[Drawing.GraphicsUnit]::Pixel); $m=New-Object IO.MemoryStream; $i.Save($m,[Drawing.Imaging.ImageFormat]::Png); $data+=,$m.ToArray()
 if($s -eq 128){[IO.File]::WriteAllBytes("$a\logo128.png",$m.ToArray())} }
$out=New-Object IO.MemoryStream; $w=New-Object IO.BinaryWriter $out; $w.Write([uint16]0);$w.Write([uint16]1);$w.Write([uint16]$sizes.Count);$o=6+16*$sizes.Count
for($n=0;$n -lt $sizes.Count;$n++){$s=$sizes[$n];$w.Write([byte]($s%256));$w.Write([byte]($s%256));$w.Write([uint16]0);$w.Write([uint16]1);$w.Write([uint16]32);$w.Write([uint32]$data[$n].Length);$w.Write([uint32]$o);$o+=$data[$n].Length}
$data|%{$w.Write([byte[]]$_)}; [IO.File]::WriteAllBytes("$a\dock.ico",$out.ToArray())
$t=New-Object Drawing.Bitmap 480,150; $g=[Drawing.Graphics]::FromImage($t); $g.Clear([Drawing.Color]::FromArgb(45,45,48)); $x=6; foreach($n in 0,2,3,5,6,7){$i=[Drawing.Image]::FromStream((New-Object IO.MemoryStream (,[byte[]]$data[$n])));$g.DrawImage($i,$x,10,$i.Width,$i.Height);$x+=$i.Width+10}; if($args[0]){$t.Save($args[0])}
