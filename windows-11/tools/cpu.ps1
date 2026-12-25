# CPU per 3 s window, with mouse position and activity counters
Add-Type -AssemblyName System.Windows.Forms
$p=Get-Process MistralShell|sort CPU -desc|select -First 1; $e=$p.Path; & $e --open 8; 1..12|%{ $a=$p.CPU; $near=0; 1..10|%{ if([Windows.Forms.Cursor]::Position.Y -gt 680){$near++}; Start-Sleep -m 300 }; $p.Refresh(); & $e --open 8; Start-Sleep -m 150; "{0,5:n1}%  mouse low {1}/10  {2}" -f (($p.CPU-$a)/3*100),$near,(Get-Content "$env:APPDATA\MistralShell\error.log" -Tail 1).Substring(22) }
