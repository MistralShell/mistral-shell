# processor use (% of ONE core) for several themes, 5 s each, then the busiest programs on the PC
param([string]$Themes='11,1,3,25',[int]$Back=11)
$p=Get-Process MistralShell|sort CPU -desc|select -First 1; $e=$p.Path
foreach($t in $Themes.Split(',')){ & $e --open "12:$t"; Start-Sleep -m 700; $p.Refresh(); $a=$p.CPU; $s=[Diagnostics.Stopwatch]::StartNew(); Start-Sleep 5; $p.Refresh(); "theme {0,2}: {1,5:n1}% of one core, {2:n0} MB" -f $t,(($p.CPU-$a)/$s.Elapsed.TotalSeconds*100),($p.PrivateMemorySize64/1MB) }
& $e --open "12:$Back"
$x=@{}; Get-Process|%{$x[$_.Id]=$_.CPU}; Start-Sleep 4; Get-Process|?{$x[$_.Id]}|%{[pscustomobject]@{n=$_.Name;c=[math]::Round(($_.CPU-$x[$_.Id])/4*100)}}|sort c -desc|select -First 6|%{"$($_.n) $($_.c)%"}; "cores: $env:NUMBER_OF_PROCESSORS"
