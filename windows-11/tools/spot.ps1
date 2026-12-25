# moves the volume of the current player with virtual input in the quick panel's music card
$e=(Get-Process MistralShell|sort CPU -desc|select -First 1).Path; & $e --open 2:0; Start-Sleep -m 900
$r=(& "$PSScriptRoot\rect.ps1" 6>&1|?{$_ -like '*Quick Panel*'}); if(!$r){'no quick panel';exit}; $null=$r -match ': (-?\d+),(-?\d+)'; $x=[int]$Matches[1];$y=[int]$Matches[2]
function C($a){ "C $($x+$a) $($y+115)","m $a 115" }
$s=@(C 440)+@(C 456)+'s 500'+@(C 300)+'s 300'+@(C 200)+'s 200'+'p o1 1000,340,860,140'+'d 200 115'+@(C 230)+'s 100'+@(C 240)+'s 250'+'p o2 1000,340,860,140'+'u 240 115'+'s 3000'+'o 14:-1'+'s 200'+'o 14:100'+'C 5 1070'+'o 10:0'
& "$PSScriptRoot\msg.ps1" -T 'Mistral Shell Quick Panel' -S $s
