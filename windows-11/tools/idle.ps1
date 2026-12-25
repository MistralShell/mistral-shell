param([int]$Sec=8) # CPU of the running shell over a few seconds, percent of one core
$p=Get-Process MistralShell|sort CPU -desc|select -First 1; $a=$p.CPU; Start-Sleep $Sec; $p.Refresh(); $b=$p.CPU; "{0:n1}% of one core, {1:n0} MB private, handles {2}" -f (($b-$a)/$Sec*100),($p.PrivateMemorySize64/1MB),$p.HandleCount
$e=$p.Path; & $e --open 8; Start-Sleep 5; & $e --open 8; Start-Sleep -m 300; Get-Content "$env:APPDATA\MistralShell\error.log" -Tail 1
