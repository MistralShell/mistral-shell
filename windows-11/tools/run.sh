# (re)start the dev build; prints pid, new log lines. usage: tools/run.sh [args]
cd "$(dirname "$0")/.."; E="$PWD/target/x86_64-pc-windows-gnullvm/${P:-debug}/MistralShell.exe"
"$E" --open 9; sleep 1; L="$APPDATA/MistralShell/error.log"; n=$(wc -l < "$L" 2>/dev/null || echo 0); ("$E" "$@" >/dev/null 2>&1 &) ; sleep ${T:-3}
powershell -NoProfile -c "Get-Process MistralShell -EA 0 | %{ '{0}  cpu {1:n1}s  {2:n0} MB private  {3:n0} MB ws' -f \$_.Id,\$_.CPU,(\$_.PrivateMemorySize64/1MB),(\$_.WorkingSet64/1MB) }"; tail -n +$((n+1)) "$L"
