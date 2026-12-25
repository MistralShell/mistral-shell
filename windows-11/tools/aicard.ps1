# opens the AI widget's options in the settings, wherever that window is, and scrolls them
$e=(Get-Process MistralShell|sort CPU -desc|select -First 1).Path; & $e --open 3:0; Start-Sleep -m 1200
$l=(& "$PSScriptRoot\rect.ps1"|?{$_ -like 'Mistral Shell:*'}|select -Last 1); if(!($l -match ': (-?\d+),(-?\d+)')){'no settings';exit}; $x=[int]$Matches[1];$y=[int]$Matches[2]
$r="$($x+1140),$($y+460),660,300"
& "$PSScriptRoot\msg.ps1" -T 'Mistral Shell' -S "C $($x+1714) $($y+493)","c 1714 493",'s 600',"p p3 $r","C $($x+1440) $($y+640)","m 1440 640","w 1160 640 -3",'s 700',"p p4 $r",'C 5 1070','o 10:0'
