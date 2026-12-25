# presses play/pause in the first app's preview twice and reports what the player says
param([int]$N=0)
$e=(Get-Process MistralShell|sort CPU -desc|select -First 1).Path; & $e --open "6:$N"; Start-Sleep -m 1300
$l=(& "$PSScriptRoot\rect.ps1"|?{$_ -like '*Preview*'}); if(!($l -match ': (-?\d+),(-?\d+) (\d+)x(\d+)')){'no preview';exit}; $x=[int]$Matches[1];$y=[int]$Matches[2];$w=[int]$Matches[3];$h=[int]$Matches[4]
$cx=[int]($w/2); $cy=[int]($h-(34+6+20)*1.25); $sp='p1 {0},{1},{2},{3}' -f $x,$y,$w,$h
& "$PSScriptRoot\msg.ps1" -T 'Mistral Shell Preview' -S "C $($x+$cx) $($y+$cy)","c $cx $cy",'s 900',"p $sp","c $cx $cy",'s 900',("p "+$sp.Replace('p1','p2')),'C 5 1070','o 10:0'
